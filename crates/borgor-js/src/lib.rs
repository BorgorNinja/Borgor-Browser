use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use borgor_dom::{Document, NodeId, NodeKind};
use mozjs::context::{JSContext, RawJSContext};
use mozjs::gc::{Handle, RootedTraceableBox};
use mozjs::jsapi::{CallArgs, Heap, JSObject, OnNewGlobalHookOption, Value};
use mozjs::jsval::{BooleanValue, Int32Value, NullValue, StringValue, UndefinedValue};
use mozjs::realm::AutoRealm;
use mozjs::rooted;
use mozjs::rust::wrappers2::{
    EncodeStringToUTF8, JS_ClearPendingException, JS_DefineFunction, JS_GetPendingException,
    JS_NewGlobalObject, JS_NewStringCopyN,
};
use mozjs::rust::{
    CompileOptionsWrapper, JSEngine, JSEngineHandle, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS,
    evaluate_script,
};
use url::Url;

pub struct JsEngineOwner {
    engine: JSEngine,
}

impl JsEngineOwner {
    pub fn init() -> Result<Self, String> {
        let engine = JSEngine::init().map_err(|e| format!("SpiderMonkey init failed: {e:?}"))?;
        Ok(Self { engine })
    }

    pub fn handle(&self) -> JSEngineHandle {
        self.engine.handle()
    }
}

pub struct JsRuntimeOwner {
    runtime: Rc<RefCell<Runtime>>,
}

impl JsRuntimeOwner {
    pub fn new(engine_handle: JSEngineHandle) -> Self {
        Self {
            runtime: Rc::new(RefCell::new(Runtime::new(engine_handle))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleLevel {
    Log,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct ConsoleEntry {
    pub level: ConsoleLevel,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ScheduledTimer {
    pub id: u32,
    pub code: String,
    pub delay_ms: u64,
    pub fire_at: Instant,
    pub interval: bool,
}

#[derive(Debug)]
pub struct JsSharedState {
    pub doc: Document,
    pub console_logs: Vec<ConsoleEntry>,
    pub timers: Vec<ScheduledTimer>,
    pub next_timer_id: u32,
    pub pending_navigation: Option<String>,
    pub local_storage: HashMap<String, String>,
    pub session_storage: HashMap<String, String>,
    pub dark_mode: bool,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub dom_dirty: bool,
}

impl JsSharedState {
    pub fn new(doc: Document, dark_mode: bool, viewport_width: f32, viewport_height: f32) -> Self {
        Self {
            doc,
            console_logs: Vec::new(),
            timers: Vec::new(),
            next_timer_id: 1,
            pending_navigation: None,
            local_storage: HashMap::new(),
            session_storage: HashMap::new(),
            dark_mode,
            viewport_width,
            viewport_height,
            dom_dirty: false,
        }
    }
}

thread_local! {
    static ACTIVE_STATE: RefCell<Option<Arc<Mutex<JsSharedState>>>> = const { RefCell::new(None) };
}

struct ActiveStateGuard;

impl ActiveStateGuard {
    fn enter(state: Arc<Mutex<JsSharedState>>) -> Self {
        ACTIVE_STATE.with(|slot| {
            *slot.borrow_mut() = Some(state);
        });
        Self
    }
}

impl Drop for ActiveStateGuard {
    fn drop(&mut self) {
        ACTIVE_STATE.with(|slot| {
            *slot.borrow_mut() = None;
        });
    }
}

fn with_active_state<R>(f: impl FnOnce(&mut JsSharedState) -> R) -> Option<R> {
    ACTIVE_STATE.with(|slot| {
        let borrow = slot.borrow();
        let arc = borrow.as_ref()?;
        let mut guard = arc.lock().ok()?;
        Some(f(&mut guard))
    })
}

pub struct JsSession {
    // Field drop order matters: global root MUST drop before runtime!
    global: RootedTraceableBox<Heap<*mut JSObject>>,
    runtime: Rc<RefCell<Runtime>>,
    shared: Arc<Mutex<JsSharedState>>,
    user_agent: String,
}

impl JsSession {
    pub fn new(
        rt: &JsRuntimeOwner,
        doc: Document,
        dark_mode: bool,
        viewport_width: f32,
        viewport_height: f32,
        user_agent: &str,
    ) -> Result<Self, String> {
        let shared = Arc::new(Mutex::new(JsSharedState::new(
            doc,
            dark_mode,
            viewport_width,
            viewport_height,
        )));

        let global = {
            let mut rt_ref = rt.runtime.borrow_mut();
            let cx = rt_ref.cx();
            let realm_opts = RealmOptions::default();
            unsafe {
                let g_ptr = JS_NewGlobalObject(
                    cx,
                    &SIMPLE_GLOBAL_CLASS,
                    ptr::null_mut(),
                    OnNewGlobalHookOption::FireOnNewGlobalHook,
                    &*realm_opts,
                );
                assert!(!g_ptr.is_null(), "JS_NewGlobalObject returned null");
                RootedTraceableBox::from_box(Heap::boxed(g_ptr))
            }
        };

        let mut session = Self {
            global,
            runtime: rt.runtime.clone(),
            shared,
            user_agent: user_agent.to_string(),
        };
        session.register_native_functions()?;
        session.bootstrap_environment()?;
        Ok(session)
    }

    pub fn state(&self) -> Arc<Mutex<JsSharedState>> {
        self.shared.clone()
    }

    pub fn update_viewport(&self, width: f32, height: f32, dark_mode: bool) {
        if let Ok(mut st) = self.shared.lock() {
            st.viewport_width = width;
            st.viewport_height = height;
            st.dark_mode = dark_mode;
        }
    }

    fn register_native_functions(&mut self) -> Result<(), String> {
        let mut rt_ref = self.runtime.borrow_mut();
        let cx = rt_ref.cx();
        unsafe {
            let mut realm = AutoRealm::new_from_handle(cx, self.global.handle());
            let (global_handle, cx) = realm.global_and_reborrow();

            let defs: &[(&CStr, mozjs::jsapi::JSNative, u32)] = &[
                (c"__borgor_console", Some(native_console), 2),
                (c"__borgor_viewport_w", Some(native_viewport_w), 0),
                (c"__borgor_viewport_h", Some(native_viewport_h), 0),
                (c"__borgor_is_dark", Some(native_is_dark), 0),
                (c"__borgor_get_url", Some(native_get_url), 0),
                (c"__borgor_navigate", Some(native_navigate), 1),
                (c"__borgor_set_timer", Some(native_set_timer), 3),
                (c"__borgor_clear_timer", Some(native_clear_timer), 1),
                (c"__borgor_storage_get", Some(native_storage_get), 2),
                (c"__borgor_storage_set", Some(native_storage_set), 3),
                (c"__borgor_storage_remove", Some(native_storage_remove), 2),
                (c"__borgor_storage_clear", Some(native_storage_clear), 1),
                (c"__borgor_get_title", Some(native_get_title), 0),
                (c"__borgor_set_title", Some(native_set_title), 1),
                (c"__borgor_query", Some(native_query), 1),
                (c"__borgor_query_all", Some(native_query_all), 1),
                (c"__borgor_get_text", Some(native_get_text), 1),
                (c"__borgor_set_text", Some(native_set_text), 2),
                (c"__borgor_set_html", Some(native_set_html), 2),
                (c"__borgor_get_attr", Some(native_get_attr), 2),
                (c"__borgor_set_attr", Some(native_set_attr), 3),
                (c"__borgor_remove_attr", Some(native_remove_attr), 2),
                (c"__borgor_get_form_value", Some(native_get_form_value), 1),
                (c"__borgor_set_form_value", Some(native_set_form_value), 2),
                (c"__borgor_create_element", Some(native_create_element), 1),
                (c"__borgor_create_text", Some(native_create_text), 1),
                (c"__borgor_append_child", Some(native_append_child), 2),
                (c"__borgor_remove_child", Some(native_remove_child), 2),
                (c"__borgor_remove_self", Some(native_remove_self), 1),
            ];

            for &(name, func, nargs) in defs {
                let res = JS_DefineFunction(cx, global_handle, name.as_ptr(), func, nargs, 0);
                if res.is_null() {
                    return Err(format!("Failed defining native JS function {:?}", name));
                }
            }
        }
        Ok(())
    }

    fn bootstrap_environment(&mut self) -> Result<(), String> {
        let url_str = self
            .shared
            .lock()
            .map(|s| s.doc.base_url.clone())
            .unwrap_or_else(|_| "about:blank".to_string());
        let parsed = Url::parse(&url_str).unwrap_or_else(|_| Url::parse("about:blank").unwrap());
        let protocol = format!("{}:", parsed.scheme());
        let host = parsed.host_str().unwrap_or("").to_string();
        let port = parsed.port().map(|p| p.to_string()).unwrap_or_default();
        let host_with_port = if port.is_empty() {
            host.clone()
        } else {
            format!("{host}:{port}")
        };
        let origin = if parsed.scheme() == "http" || parsed.scheme() == "https" {
            format!("{}://{}", parsed.scheme(), host_with_port)
        } else {
            "null".to_string()
        };

        let init_script = format!(
            r###"
            (function(g) {{
                g.window = g;
                g.self = g;
                g.globalThis = g;
                g.innerWidth = __borgor_viewport_w();
                g.innerHeight = __borgor_viewport_h();
                g.devicePixelRatio = 1;

                g.console = {{
                    log: function() {{ __borgor_console(0, Array.prototype.slice.call(arguments).map(String).join(" ")); }},
                    info: function() {{ __borgor_console(1, Array.prototype.slice.call(arguments).map(String).join(" ")); }},
                    warn: function() {{ __borgor_console(2, Array.prototype.slice.call(arguments).map(String).join(" ")); }},
                    error: function() {{ __borgor_console(3, Array.prototype.slice.call(arguments).map(String).join(" ")); }},
                    debug: function() {{ __borgor_console(0, Array.prototype.slice.call(arguments).map(String).join(" ")); }},
                }};

                g.navigator = {{
                    userAgent: {ua},
                    appVersion: {ua},
                    platform: "Linux x86_64",
                    language: "en-US",
                    languages: ["en-US", "en"],
                    webdriver: false,
                    hardwareConcurrency: 8,
                    cookieEnabled: true,
                    onLine: true,
                    vendor: "BorgorBrowser"
                }};

                g.location = {{
                    get href() {{ return __borgor_get_url(); }},
                    set href(v) {{ __borgor_navigate(String(v)); }},
                    protocol: {protocol},
                    host: {host_with_port},
                    hostname: {host},
                    port: {port},
                    pathname: {pathname},
                    search: {search},
                    hash: {hash},
                    origin: {origin},
                    assign: function(v) {{ __borgor_navigate(String(v)); }},
                    replace: function(v) {{ __borgor_navigate(String(v)); }},
                    toString: function() {{ return __borgor_get_url(); }}
                }};

                g.__borgor_timers = Object.create(null);
                g.setTimeout = function(cb, delay) {{
                    var ms = Number(delay) || 0;
                    if (typeof cb === "function") {{
                        var slot = "__borgor_cb_" + Math.random().toString(36).slice(2);
                        g.__borgor_timers[slot] = cb;
                        return __borgor_set_timer("globalThis.__borgor_timers['" + slot + "'](); delete globalThis.__borgor_timers['" + slot + "'];", ms, false);
                    }}
                    return __borgor_set_timer(String(cb), ms, false);
                }};
                g.clearTimeout = function(id) {{ __borgor_clear_timer(Number(id) || 0); }};
                g.setInterval = function(cb, delay) {{
                    var ms = Math.max(16, Number(delay) || 16);
                    if (typeof cb === "function") {{
                        var slot = "__borgor_iv_" + Math.random().toString(36).slice(2);
                        g.__borgor_timers[slot] = cb;
                        return __borgor_set_timer("globalThis.__borgor_timers['" + slot + "']();", ms, true);
                    }}
                    return __borgor_set_timer(String(cb), ms, true);
                }};
                g.clearInterval = function(id) {{ __borgor_clear_timer(Number(id) || 0); }};
                g.requestAnimationFrame = function(cb) {{ return g.setTimeout(function() {{ cb(Date.now()); }}, 16); }};
                g.cancelAnimationFrame = function(id) {{ g.clearTimeout(id); }};

                function makeStorage(kind) {{
                    return {{
                        getItem: function(k) {{ return __borgor_storage_get(kind, String(k)); }},
                        setItem: function(k, v) {{ __borgor_storage_set(kind, String(k), String(v)); }},
                        removeItem: function(k) {{ __borgor_storage_remove(kind, String(k)); }},
                        clear: function() {{ __borgor_storage_clear(kind); }}
                    }};
                }}
                g.localStorage = makeStorage(0);
                g.sessionStorage = makeStorage(1);

                g.matchMedia = function(query) {{
                    var dark = __borgor_is_dark();
                    var q = String(query).toLowerCase();
                    var matches = q.indexOf("prefers-color-scheme: dark") !== -1 ? dark :
                                  (q.indexOf("prefers-color-scheme: light") !== -1 ? !dark : false);
                    return {{
                        media: query,
                        matches: matches,
                        addListener: function() {{}},
                        removeListener: function() {{}},
                        addEventListener: function() {{}},
                        removeEventListener: function() {{}}
                    }};
                }};

                g.Event = function(type, opts) {{
                    this.type = String(type);
                    this.bubbles = !!(opts && opts.bubbles);
                    this.cancelable = !!(opts && opts.cancelable);
                    this.defaultPrevented = false;
                }};
                g.Event.prototype.preventDefault = function() {{ this.defaultPrevented = true; }};
                g.Event.prototype.stopPropagation = function() {{}};
                g.CustomEvent = function(type, opts) {{
                    g.Event.call(this, type, opts);
                    this.detail = opts ? opts.detail : null;
                }};
                g.CustomEvent.prototype = Object.create(g.Event.prototype);

                g.__borgor_listeners = Object.create(null);
                g.addEventListener = function(type, fn) {{
                    if (typeof fn !== "function") return;
                    if (!g.__borgor_listeners[type]) g.__borgor_listeners[type] = [];
                    g.__borgor_listeners[type].push(fn);
                }};
                g.removeEventListener = function(type, fn) {{
                    var list = g.__borgor_listeners[type];
                    if (!list) return;
                    g.__borgor_listeners[type] = list.filter(function(x) {{ return x !== fn; }});
                }};
                g.dispatchEvent = function(ev) {{
                    var list = g.__borgor_listeners[ev.type] || [];
                    for (var i = 0; i < list.length; i++) {{
                        list[i].call(g, ev);
                    }}
                    return !ev.defaultPrevented;
                }};

                function BorgorElement(nodeId) {{
                    this.__nodeId = nodeId;
                    this.__listeners = Object.create(null);
                    var self = this;
                    this.classList = {{
                        add: function() {{
                            var cur = (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
                            for (var i = 0; i < arguments.length; i++) {{
                                if (cur.indexOf(arguments[i]) === -1) cur.push(arguments[i]);
                            }}
                            __borgor_set_attr(self.__nodeId, "class", cur.join(" "));
                        }},
                        remove: function() {{
                            var cur = (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
                            for (var i = 0; i < arguments.length; i++) {{
                                cur = cur.filter(function(c) {{ return c !== arguments[i]; }});
                            }}
                            __borgor_set_attr(self.__nodeId, "class", cur.join(" "));
                        }},
                        contains: function(cls) {{
                            var cur = (__borgor_get_attr(self.__nodeId, "class") || "").split(/\s+/).filter(Boolean);
                            return cur.indexOf(cls) !== -1;
                        }},
                        toggle: function(cls) {{
                            if (this.contains(cls)) {{ this.remove(cls); return false; }}
                            this.add(cls); return true;
                        }}
                    }};
                    this.style = new Proxy({{}}, {{
                        set: function(_t, prop, val) {{
                            var cssProp = String(prop).replace(/[A-Z]/g, function(m) {{ return "-" + m.toLowerCase(); }});
                            var existing = __borgor_get_attr(self.__nodeId, "style") || "";
                            var next = existing ? existing + "; " + cssProp + ": " + val : cssProp + ": " + val;
                            __borgor_set_attr(self.__nodeId, "style", next);
                            return true;
                        }}
                    }});
                }}

                Object.defineProperty(BorgorElement.prototype, "textContent", {{
                    get: function() {{ return __borgor_get_text(this.__nodeId); }},
                    set: function(v) {{ __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }}
                }});
                Object.defineProperty(BorgorElement.prototype, "innerText", {{
                    get: function() {{ return __borgor_get_text(this.__nodeId); }},
                    set: function(v) {{ __borgor_set_text(this.__nodeId, v == null ? "" : String(v)); }}
                }});
                Object.defineProperty(BorgorElement.prototype, "innerHTML", {{
                    get: function() {{ return __borgor_get_text(this.__nodeId); }},
                    set: function(v) {{ __borgor_set_html(this.__nodeId, v == null ? "" : String(v)); }}
                }});
                Object.defineProperty(BorgorElement.prototype, "id", {{
                    get: function() {{ return __borgor_get_attr(this.__nodeId, "id") || ""; }},
                    set: function(v) {{ __borgor_set_attr(this.__nodeId, "id", String(v)); }}
                }});
                Object.defineProperty(BorgorElement.prototype, "className", {{
                    get: function() {{ return __borgor_get_attr(this.__nodeId, "class") || ""; }},
                    set: function(v) {{ __borgor_set_attr(this.__nodeId, "class", String(v)); }}
                }});
                Object.defineProperty(BorgorElement.prototype, "value", {{
                    get: function() {{ return __borgor_get_form_value(this.__nodeId); }},
                    set: function(v) {{ __borgor_set_form_value(this.__nodeId, String(v)); }}
                }});
                BorgorElement.prototype.getAttribute = function(k) {{ return __borgor_get_attr(this.__nodeId, String(k)); }};
                BorgorElement.prototype.setAttribute = function(k, v) {{ __borgor_set_attr(this.__nodeId, String(k), String(v)); }};
                BorgorElement.prototype.removeAttribute = function(k) {{ __borgor_remove_attr(this.__nodeId, String(k)); }};
                BorgorElement.prototype.appendChild = function(child) {{
                    if (child && typeof child.__nodeId === "number") {{
                        __borgor_append_child(this.__nodeId, child.__nodeId);
                    }}
                    return child;
                }};
                BorgorElement.prototype.removeChild = function(child) {{
                    if (child && typeof child.__nodeId === "number") {{
                        __borgor_remove_child(this.__nodeId, child.__nodeId);
                    }}
                    return child;
                }};
                BorgorElement.prototype.remove = function() {{ __borgor_remove_self(this.__nodeId); }};
                BorgorElement.prototype.querySelector = function(sel) {{
                    var nid = __borgor_query(String(sel));
                    return nid >= 0 ? wrapNode(nid) : null;
                }};
                BorgorElement.prototype.querySelectorAll = function(sel) {{
                    return __borgor_query_all(String(sel)).split(",").filter(Boolean).map(function(n) {{ return wrapNode(Number(n)); }});
                }};
                BorgorElement.prototype.addEventListener = function(type, fn) {{
                    if (typeof fn !== "function") return;
                    if (!this.__listeners[type]) this.__listeners[type] = [];
                    this.__listeners[type].push(fn);
                }};
                BorgorElement.prototype.dispatchEvent = function(ev) {{
                    var list = this.__listeners[ev.type] || [];
                    for (var i = 0; i < list.length; i++) {{
                        list[i].call(this, ev);
                    }}
                    return !ev.defaultPrevented;
                }};
                BorgorElement.prototype.click = function() {{
                    this.dispatchEvent(new g.Event("click", {{ bubbles: true, cancelable: true }}));
                }};

                g.__borgor_elements = Object.create(null);
                function wrapNode(id) {{
                    if (id < 0) return null;
                    if (!g.__borgor_elements[id]) g.__borgor_elements[id] = new BorgorElement(id);
                    return g.__borgor_elements[id];
                }}
                g.__borgor_wrap = wrapNode;
                g.__borgor_dispatch_node_event = function(nodeId, evType) {{
                    var el = g.__borgor_elements[nodeId];
                    if (el) el.dispatchEvent(new g.Event(evType, {{ bubbles: true, cancelable: true }}));
                }};

                g.document = {{
                    readyState: "interactive",
                    get title() {{ return __borgor_get_title(); }},
                    set title(v) {{ __borgor_set_title(String(v)); }},
                    get URL() {{ return __borgor_get_url(); }},
                    get body() {{ return wrapNode(__borgor_query("body")); }},
                    get head() {{ return wrapNode(__borgor_query("head")); }},
                    get documentElement() {{ return wrapNode(__borgor_query("html")); }},
                    getElementById: function(id) {{ return wrapNode(__borgor_query("#" + id)); }},
                    querySelector: function(sel) {{ return wrapNode(__borgor_query(String(sel))); }},
                    querySelectorAll: function(sel) {{
                        return __borgor_query_all(String(sel)).split(",").filter(Boolean).map(function(n) {{ return wrapNode(Number(n)); }});
                    }},
                    getElementsByTagName: function(tag) {{
                        return __borgor_query_all(String(tag)).split(",").filter(Boolean).map(function(n) {{ return wrapNode(Number(n)); }});
                    }},
                    getElementsByClassName: function(cls) {{
                        return __borgor_query_all("." + String(cls)).split(",").filter(Boolean).map(function(n) {{ return wrapNode(Number(n)); }});
                    }},
                    createElement: function(tag) {{ return wrapNode(__borgor_create_element(String(tag))); }},
                    createTextNode: function(txt) {{ return wrapNode(__borgor_create_text(String(txt))); }},
                    addEventListener: g.addEventListener,
                    removeEventListener: g.removeEventListener,
                    dispatchEvent: g.dispatchEvent
                }};
            }})(globalThis);
            "###,
            ua = js_quote(&self.user_agent),
            protocol = js_quote(&protocol),
            host_with_port = js_quote(&host_with_port),
            host = js_quote(&host),
            port = js_quote(&port),
            pathname = js_quote(parsed.path()),
            search = js_quote(parsed.query().map(|q| format!("?{q}")).as_deref().unwrap_or("")),
            hash = js_quote(parsed.fragment().map(|f| format!("#{f}")).as_deref().unwrap_or("")),
            origin = js_quote(&origin),
        );

        self.evaluate(&init_script, "borgor://bootstrap.js")
            .map(|_| ())
    }

    pub fn evaluate(&mut self, source: &str, filename: &str) -> Result<String, String> {
        let _guard = ActiveStateGuard::enter(self.shared.clone());
        let mut rt_ref = self.runtime.borrow_mut();
        let cx = rt_ref.cx();
        let cname = CString::new(filename).unwrap_or_else(|_| c"script.js".to_owned());

        unsafe {
            let mut realm = AutoRealm::new_from_handle(cx, self.global.handle());
            let (global_handle, cx) = realm.global_and_reborrow();

            rooted!(&in(cx) let mut rval = UndefinedValue());
            let options = CompileOptionsWrapper::new(cx, cname, 1);
            let res = evaluate_script(cx, global_handle, source, rval.handle_mut(), options);
            if res.is_ok() {
                let out = js_value_to_string(cx, rval.handle());
                Ok(out)
            } else {
                rooted!(&in(cx) let mut exc = UndefinedValue());
                let err_msg = if JS_GetPendingException(cx, exc.handle_mut()) {
                    JS_ClearPendingException(cx);
                    js_value_to_string(cx, exc.handle())
                } else {
                    "Uncaught JavaScript error".to_string()
                };
                if let Ok(mut st) = self.shared.lock() {
                    st.console_logs.push(ConsoleEntry {
                        level: ConsoleLevel::Error,
                        message: err_msg.clone(),
                    });
                }
                Err(err_msg)
            }
        }
    }

    pub fn dispatch_node_event(&mut self, node_id: NodeId, event_name: &str) {
        let code = format!(
            "if (globalThis.__borgor_dispatch_node_event) globalThis.__borgor_dispatch_node_event({}, {});",
            node_id.0,
            js_quote(event_name)
        );
        let _ = self.evaluate(&code, "borgor://event.js");
    }

    pub fn fire_document_ready(&mut self) {
        let code = r#"
            if (globalThis.document) {
                globalThis.document.readyState = "complete";
                globalThis.document.dispatchEvent(new Event("DOMContentLoaded"));
                globalThis.dispatchEvent(new Event("load"));
            }
        "#;
        let _ = self.evaluate(code, "borgor://ready.js");
    }

    pub fn pump_due_timers(&mut self) -> usize {
        let now = Instant::now();
        let mut due_codes = Vec::new();
        if let Ok(mut st) = self.shared.lock() {
            let mut remaining = Vec::new();
            for mut timer in st.timers.drain(..) {
                if timer.fire_at <= now {
                    due_codes.push(timer.code.clone());
                    if timer.interval {
                        timer.fire_at = now + Duration::from_millis(timer.delay_ms.max(16));
                        remaining.push(timer);
                    }
                } else {
                    remaining.push(timer);
                }
            }
            st.timers = remaining;
        }
        let count = due_codes.len();
        for code in due_codes {
            let _ = self.evaluate(&code, "borgor://timer.js");
        }
        count
    }
}

unsafe fn js_value_to_string(cx: &mut JSContext, val: Handle<'_, Value>) -> String {
    if val.get().is_undefined() {
        return "undefined".to_string();
    }
    if val.get().is_null() {
        return "null".to_string();
    }
    let js = unsafe { mozjs::rust::ToString(cx, val) };
    rooted!(&in(cx) let rooted_str = js);
    let mut out = String::new();
    thread_local! {
        static TMP_STR: RefCell<String> = const { RefCell::new(String::new()) };
    }
    unsafe extern "C" fn capture_utf8(msg: *const c_char) {
        if msg.is_null() {
            return;
        }
        let s = unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned();
        TMP_STR.with(|slot| {
            *slot.borrow_mut() = s;
        });
    }
    unsafe {
        EncodeStringToUTF8(cx, rooted_str.handle(), capture_utf8);
    }
    TMP_STR.with(|slot| {
        std::mem::swap(&mut out, &mut *slot.borrow_mut());
    });
    out
}

unsafe fn set_return_str(cx: &mut JSContext, args: &CallArgs, s: &str) {
    let jstr = unsafe { JS_NewStringCopyN(cx, s.as_ptr() as *const c_char, s.len()) };
    if jstr.is_null() {
        args.rval().set(NullValue());
    } else {
        args.rval().set(StringValue(unsafe { &*jstr }));
    }
}

unsafe fn arg_string(cx: &mut JSContext, args: &CallArgs, idx: u32) -> String {
    if idx >= args.argc_ {
        return String::new();
    }
    let h = unsafe { Handle::from_raw(args.get(idx)) };
    unsafe { js_value_to_string(cx, h) }
}

unsafe fn arg_i32(args: &CallArgs, idx: u32) -> i32 {
    if idx >= args.argc_ {
        return -1;
    }
    let v = *args.get(idx);
    if v.is_int32() {
        v.to_int32()
    } else if v.is_number() {
        v.to_number() as i32
    } else {
        -1
    }
}

unsafe extern "C" fn native_console(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let lvl = match unsafe { arg_i32(&args, 0) } {
        1 => ConsoleLevel::Info,
        2 => ConsoleLevel::Warn,
        3 => ConsoleLevel::Error,
        _ => ConsoleLevel::Log,
    };
    let message = unsafe { arg_string(&mut cx, &args, 1) };
    with_active_state(|st| {
        st.console_logs.push(ConsoleEntry {
            level: lvl,
            message,
        });
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_viewport_w(_raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let w = with_active_state(|st| st.viewport_width as i32).unwrap_or(1280);
    args.rval().set(Int32Value(w));
    true
}

unsafe extern "C" fn native_viewport_h(_raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let h = with_active_state(|st| st.viewport_height as i32).unwrap_or(800);
    args.rval().set(Int32Value(h));
    true
}

unsafe extern "C" fn native_is_dark(_raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let dark = with_active_state(|st| st.dark_mode).unwrap_or(true);
    args.rval().set(BooleanValue(dark));
    true
}

unsafe extern "C" fn native_get_url(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let u = with_active_state(|st| st.doc.base_url.clone()).unwrap_or_default();
    unsafe { set_return_str(&mut cx, &args, &u) };
    true
}

unsafe extern "C" fn native_navigate(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let target = unsafe { arg_string(&mut cx, &args, 0) };
    with_active_state(|st| {
        st.pending_navigation = Some(target);
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_set_timer(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let code = unsafe { arg_string(&mut cx, &args, 0) };
    let delay = unsafe { arg_i32(&args, 1) }.max(0) as u64;
    let interval = if args.argc_ >= 3 {
        let v = *args.get(2);
        v.is_boolean() && v.to_boolean()
    } else {
        false
    };
    let id = with_active_state(|st| {
        let id = st.next_timer_id;
        st.next_timer_id += 1;
        st.timers.push(ScheduledTimer {
            id,
            code,
            delay_ms: delay,
            fire_at: Instant::now() + Duration::from_millis(delay),
            interval,
        });
        id as i32
    })
    .unwrap_or(0);
    args.rval().set(Int32Value(id));
    true
}

unsafe extern "C" fn native_clear_timer(_raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    if id > 0 {
        with_active_state(|st| {
            st.timers.retain(|t| t.id != id as u32);
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_storage_get(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let kind = unsafe { arg_i32(&args, 0) };
    let key = unsafe { arg_string(&mut cx, &args, 1) };
    let val = with_active_state(|st| {
        let map = if kind == 0 {
            &st.local_storage
        } else {
            &st.session_storage
        };
        map.get(&key).cloned()
    })
    .flatten();
    if let Some(s) = val {
        unsafe { set_return_str(&mut cx, &args, &s) };
    } else {
        args.rval().set(NullValue());
    }
    true
}

unsafe extern "C" fn native_storage_set(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let kind = unsafe { arg_i32(&args, 0) };
    let key = unsafe { arg_string(&mut cx, &args, 1) };
    let val = unsafe { arg_string(&mut cx, &args, 2) };
    with_active_state(|st| {
        let map = if kind == 0 {
            &mut st.local_storage
        } else {
            &mut st.session_storage
        };
        map.insert(key, val);
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_storage_remove(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let kind = unsafe { arg_i32(&args, 0) };
    let key = unsafe { arg_string(&mut cx, &args, 1) };
    with_active_state(|st| {
        let map = if kind == 0 {
            &mut st.local_storage
        } else {
            &mut st.session_storage
        };
        map.remove(&key);
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_storage_clear(_raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let kind = unsafe { arg_i32(&args, 0) };
    with_active_state(|st| {
        if kind == 0 {
            st.local_storage.clear();
        } else {
            st.session_storage.clear();
        }
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_get_title(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let t = with_active_state(|st| st.doc.title()).unwrap_or_default();
    unsafe { set_return_str(&mut cx, &args, &t) };
    true
}

unsafe extern "C" fn native_set_title(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let title = unsafe { arg_string(&mut cx, &args, 0) };
    with_active_state(|st| {
        if let Some(tid) = st.doc.first_element_by_tag("title") {
            st.doc.set_text_content(tid, &title);
            st.dom_dirty = true;
        }
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_query(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let sel = unsafe { arg_string(&mut cx, &args, 0) };
    let found = with_active_state(|st| {
        st.doc
            .query_selector_simple(&sel)
            .into_iter()
            .next()
            .map(|id| id.0 as i32)
            .unwrap_or(-1)
    })
    .unwrap_or(-1);
    args.rval().set(Int32Value(found));
    true
}

unsafe extern "C" fn native_query_all(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let sel = unsafe { arg_string(&mut cx, &args, 0) };
    let joined = with_active_state(|st| {
        st.doc
            .query_selector_simple(&sel)
            .into_iter()
            .map(|id| id.0.to_string())
            .collect::<Vec<_>>()
            .join(",")
    })
    .unwrap_or_default();
    unsafe { set_return_str(&mut cx, &args, &joined) };
    true
}

unsafe extern "C" fn native_get_text(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let text = if id >= 0 {
        with_active_state(|st| st.doc.text_content(NodeId(id as usize))).unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &text) };
    true
}

unsafe extern "C" fn native_set_text(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let text = unsafe { arg_string(&mut cx, &args, 1) };
    if id >= 0 {
        with_active_state(|st| {
            st.doc.set_text_content(NodeId(id as usize), &text);
            st.dom_dirty = true;
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_set_html(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let html = unsafe { arg_string(&mut cx, &args, 1) };
    if id >= 0 {
        with_active_state(|st| {
            st.doc.set_inner_html(NodeId(id as usize), &html);
            st.dom_dirty = true;
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_get_attr(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let name = unsafe { arg_string(&mut cx, &args, 1) };
    let val = if id >= 0 {
        with_active_state(|st| {
            st.doc
                .node(NodeId(id as usize))
                .as_element()
                .and_then(|e| e.get_attr(&name).map(str::to_string))
        })
        .flatten()
    } else {
        None
    };
    if let Some(v) = val {
        unsafe { set_return_str(&mut cx, &args, &v) };
    } else {
        args.rval().set(NullValue());
    }
    true
}

unsafe extern "C" fn native_set_attr(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let name = unsafe { arg_string(&mut cx, &args, 1) };
    let val = unsafe { arg_string(&mut cx, &args, 2) };
    if id >= 0 {
        with_active_state(|st| {
            st.doc.set_attr(NodeId(id as usize), &name, &val);
            st.dom_dirty = true;
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_remove_attr(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let name = unsafe { arg_string(&mut cx, &args, 1) };
    if id >= 0 {
        with_active_state(|st| {
            if let Some(el) = st.doc.node_mut(NodeId(id as usize)).as_element_mut() {
                el.remove_attr(&name);
                st.doc.dirty_generation += 1;
                st.dom_dirty = true;
            }
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_get_form_value(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let val = if id >= 0 {
        with_active_state(|st| st.doc.form_value(NodeId(id as usize))).unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &val) };
    true
}

unsafe extern "C" fn native_set_form_value(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let val = unsafe { arg_string(&mut cx, &args, 1) };
    if id >= 0 {
        with_active_state(|st| {
            st.doc.set_form_value(NodeId(id as usize), val);
            st.dom_dirty = true;
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_create_element(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let tag = unsafe { arg_string(&mut cx, &args, 0) };
    let id = with_active_state(|st| {
        st.doc
            .create_element(&tag, "http://www.w3.org/1999/xhtml")
            .0 as i32
    })
    .unwrap_or(-1);
    args.rval().set(Int32Value(id));
    true
}

unsafe extern "C" fn native_create_text(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let txt = unsafe { arg_string(&mut cx, &args, 0) };
    let id = with_active_state(|st| st.doc.create_text(&txt).0 as i32).unwrap_or(-1);
    args.rval().set(Int32Value(id));
    true
}

unsafe extern "C" fn native_append_child(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let parent = unsafe { arg_i32(&args, 0) };
    let child = unsafe { arg_i32(&args, 1) };
    if parent >= 0 && child >= 0 {
        with_active_state(|st| {
            st.doc
                .append_child(NodeId(parent as usize), NodeId(child as usize));
            st.dom_dirty = true;
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_remove_child(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let parent = unsafe { arg_i32(&args, 0) };
    let child = unsafe { arg_i32(&args, 1) };
    if parent >= 0 && child >= 0 {
        with_active_state(|st| {
            st.doc
                .remove_child(NodeId(parent as usize), NodeId(child as usize));
            st.dom_dirty = true;
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_remove_self(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    if id >= 0 {
        with_active_state(|st| {
            let nid = NodeId(id as usize);
            if let Some(pid) = st.doc.find_parent(nid) {
                st.doc.remove_child(pid, nid);
                st.dom_dirty = true;
            }
        });
    }
    args.rval().set(UndefinedValue());
    true
}

fn js_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[allow(dead_code)]
fn _check_node_kind(_k: NodeKind) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_js_mutates_dom_and_verifies_navigator_webdriver_false() {
        let html = r#"<!doctype html>
        <html>
          <head><title>Initial</title></head>
          <body>
            <div id="msg">Before</div>
            <button id="btn">Tap</button>
          </body>
        </html>"#;
        let engine = JsEngineOwner::init().expect("engine init");
        let rt = JsRuntimeOwner::new(engine.handle());
        let doc = Document::parse_html(html, "https://example.com/demo");
        let mut js = JsSession::new(
            &rt,
            doc,
            true,
            1280.0,
            800.0,
            "Borgor/0.3",
        )
        .expect("js init");

        let wd = js.evaluate("String(navigator.webdriver)", "test.js").unwrap();
        assert_eq!(wd, "false");

        js.evaluate(
            r#"
            console.log("hello from spidermonkey");
            localStorage.setItem("theme", "dark");
            document.title = "Updated Title";
            var msg = document.getElementById("msg");
            msg.textContent = "After JS";
            msg.classList.add("active");
            var btn = document.getElementById("btn");
            btn.addEventListener("click", function() {
                var p = document.createElement("p");
                p.id = "created";
                p.textContent = "Clicked! " + localStorage.getItem("theme");
                document.body.appendChild(p);
            });
            btn.click();
            setTimeout(function() {
                document.getElementById("msg").setAttribute("data-timer", "done");
            }, 0);
            "#,
            "app.js",
        )
        .unwrap();
        js.pump_due_timers();

        {
            let state = js.state();
            let guard = state.lock().unwrap();
            assert_eq!(guard.doc.title(), "Updated Title");
            let msg_id = guard.doc.get_element_by_id("msg").unwrap();
            assert_eq!(guard.doc.text_content(msg_id), "After JS");
            assert_eq!(
                guard.doc.node(msg_id).as_element().unwrap().get_attr("data-timer"),
                Some("done")
            );
            assert!(guard.doc.node(msg_id).as_element().unwrap().has_class("active"));
            let created_id = guard.doc.get_element_by_id("created").unwrap();
            assert_eq!(guard.doc.text_content(created_id), "Clicked! dark");
            assert!(
                guard
                    .console_logs
                    .iter()
                    .any(|e| e.message.contains("hello from spidermonkey"))
            );
        }
        drop(js);
        drop(rt);
        drop(engine);
    }
}
