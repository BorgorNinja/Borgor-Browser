#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef unsigned long XID;
typedef XID Window;
typedef XID Atom;
typedef XID Colormap;
typedef struct _XDisplay Display;

typedef struct {
    int x, y;
    int width, height;
    int border_width;
    int depth;
    void *visual;
    Window root;
    int c_class;
    int bit_gravity;
    int win_gravity;
    int backing_store;
    unsigned long backing_planes;
    unsigned long backing_pixel;
    int save_under;
    Colormap colormap;
    int map_installed;
    int map_state;
    long all_event_masks;
    long your_event_mask;
    long do_not_propagate_mask;
    int override_redirect;
    void *screen;
} BorgorXWindowAttributes;

static void *x11_handle(void) {
    static void *h = NULL;
    if (!h) {
        h = dlopen("libX11.so.6", RTLD_LAZY | RTLD_NOLOAD);
        if (!h) {
            h = dlopen("libX11.so.6", RTLD_LAZY);
        }
    }
    return h;
}

static void *resolve_x11_sym(const char *name) {
    void *sym = dlsym(RTLD_NEXT, name);
    if (!sym) {
        void *h = x11_handle();
        if (h) {
            sym = dlsym(h, name);
        }
    }
    return sym;
}

static int parse_env_int(const char *name, int fallback) {
    const char *raw = getenv(name);
    if (!raw || !*raw) {
        return fallback;
    }
    char *end = NULL;
    long val = strtol(raw, &end, 10);
    if (end == raw || *end != '\0') {
        return fallback;
    }
    return (int)val;
}

static unsigned int parse_env_uint(const char *name, unsigned int fallback) {
    int val = parse_env_int(name, (int)fallback);
    return val > 0 ? (unsigned int)val : fallback;
}

static int maybe_preembed_window(Display *dpy, Window win) {
    static int reparented_once = 0;

    if (!dpy || !win || __atomic_load_n(&reparented_once, __ATOMIC_ACQUIRE)) {
        return 0;
    }

    const char *parent_env = getenv("BORGOR_PARENT_XID");
    if (!parent_env || !*parent_env) {
        return 0;
    }
    char *end = NULL;
    Window parent_xid = (Window)strtoul(parent_env, &end, 0);
    if (end == parent_env || *end != '\0' || parent_xid == 0 || parent_xid == win) {
        return 0;
    }

    int (*fn_query_tree)(Display *, Window, Window *, Window *, Window **, unsigned int *) =
        resolve_x11_sym("XQueryTree");
    int (*fn_get_attrs)(Display *, Window, BorgorXWindowAttributes *) =
        resolve_x11_sym("XGetWindowAttributes");
    Atom (*fn_intern_atom)(Display *, const char *, int) =
        resolve_x11_sym("XInternAtom");
    int (*fn_get_prop)(Display *, Window, Atom, long, long, int, Atom, Atom *, int *,
                       unsigned long *, unsigned long *, unsigned char **) =
        resolve_x11_sym("XGetWindowProperty");
    int (*fn_free)(void *) = resolve_x11_sym("XFree");
    int (*fn_change_prop)(Display *, Window, Atom, Atom, int, int, const unsigned char *, int) =
        resolve_x11_sym("XChangeProperty");
    int (*fn_delete_prop)(Display *, Window, Atom) = resolve_x11_sym("XDeleteProperty");
    int (*fn_reparent)(Display *, Window, Window, int, int) = resolve_x11_sym("XReparentWindow");
    int (*fn_move_resize)(Display *, Window, int, int, unsigned int, unsigned int) =
        resolve_x11_sym("XMoveResizeWindow");
    int (*fn_flush)(Display *) = resolve_x11_sym("XFlush");

    if (!fn_query_tree || !fn_get_attrs || !fn_intern_atom || !fn_get_prop || !fn_free ||
        !fn_reparent || !fn_move_resize) {
        return 0;
    }

    Window root = 0;
    Window current_parent = 0;
    Window *children = NULL;
    unsigned int nchildren = 0;
    if (!fn_query_tree(dpy, win, &root, &current_parent, &children, &nchildren)) {
        return 0;
    }
    if (children) {
        fn_free(children);
    }
    if (root == 0 || current_parent != root) {
        return 0;
    }

    BorgorXWindowAttributes attrs;
    memset(&attrs, 0, sizeof(attrs));
    if (!fn_get_attrs(dpy, win, &attrs) || attrs.override_redirect) {
        return 0;
    }

    Atom role_atom = fn_intern_atom(dpy, "WM_WINDOW_ROLE", 0);
    if (!role_atom) {
        return 0;
    }
    Atom actual_type = 0;
    int actual_format = 0;
    unsigned long nitems = 0;
    unsigned long bytes_after = 0;
    unsigned char *prop = NULL;
    if (fn_get_prop(dpy, win, role_atom, 0, 32, 0, 0, &actual_type, &actual_format,
                    &nitems, &bytes_after, &prop) != 0 ||
        !prop) {
        return 0;
    }
    int is_browser_role = (actual_format == 8 && nitems > 0 && strcmp((const char *)prop, "browser") == 0);
    fn_free(prop);
    if (!is_browser_role) {
        return 0;
    }

    if (__atomic_exchange_n(&reparented_once, 1, __ATOMIC_ACQ_REL) != 0) {
        return 0;
    }

    if (fn_change_prop) {
        Atom motif_atom = fn_intern_atom(dpy, "_MOTIF_WM_HINTS", 0);
        if (motif_atom) {
            unsigned long hints[5] = {2UL, 0UL, 0UL, 0UL, 0UL};
            fn_change_prop(dpy, win, motif_atom, motif_atom, 32, 0,
                           (const unsigned char *)hints, 5);
        }
    }
    if (fn_delete_prop) {
        Atom state_atom = fn_intern_atom(dpy, "_NET_WM_STATE", 0);
        if (state_atom) {
            fn_delete_prop(dpy, win, state_atom);
        }
    }

    int init_x = parse_env_int("BORGOR_INIT_X", 0);
    int init_y = parse_env_int("BORGOR_INIT_Y", 82);
    unsigned int init_w = parse_env_uint("BORGOR_INIT_W", 1240);
    unsigned int init_h = parse_env_uint("BORGOR_INIT_H", 738);

    fn_reparent(dpy, win, parent_xid, init_x, init_y);
    fn_move_resize(dpy, win, init_x, init_y, init_w, init_h);
    if (fn_flush) {
        fn_flush(dpy);
    }
    return 1;
}

int XMapWindow(Display *dpy, Window win) {
    static int (*real_fn)(Display *, Window) = NULL;
    if (!real_fn) {
        real_fn = resolve_x11_sym("XMapWindow");
    }
    if (!real_fn) {
        return 0;
    }
    maybe_preembed_window(dpy, win);
    return real_fn(dpy, win);
}

int XMapRaised(Display *dpy, Window win) {
    static int (*real_raised)(Display *, Window) = NULL;
    static int (*real_map)(Display *, Window) = NULL;
    if (!real_raised) {
        real_raised = resolve_x11_sym("XMapRaised");
    }
    if (!real_map) {
        real_map = resolve_x11_sym("XMapWindow");
    }
    if (maybe_preembed_window(dpy, win) && real_map) {
        return real_map(dpy, win);
    }
    if (real_raised) {
        return real_raised(dpy, win);
    }
    return real_map ? real_map(dpy, win) : 0;
}
