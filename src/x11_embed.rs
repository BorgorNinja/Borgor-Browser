use raw_window_handle::RawWindowHandle;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConfigureWindowAux, ConnectionExt, InputFocus, MapState, PropMode, StackMode,
    Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn extract_x11_window_id(handle: RawWindowHandle) -> Option<Window> {
    match handle {
        RawWindowHandle::Xlib(h) => u32::try_from(h.window).ok().filter(|&id| id != 0),
        RawWindowHandle::Xcb(h) => Some(h.window.get()),
        _ => None,
    }
}

pub struct X11Embedder {
    conn: RustConnection,
    root: Window,
    parent_win: Window,
    gecko_win: Option<Window>,
    last_rect: Option<PixelRect>,
    atom_net_wm_pid: Atom,
    atom_motif_wm_hints: Atom,
}

impl X11Embedder {
    pub fn connect(parent_win: Window) -> Result<Self, String> {
        let (conn, screen_num) = RustConnection::connect(None)
            .map_err(|e| format!("failed to connect to X11 display: {e}"))?;
        let root = conn.setup().roots[screen_num].root;

        let atom_net_wm_pid = conn
            .intern_atom(false, b"_NET_WM_PID")
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?
            .atom;

        let atom_motif_wm_hints = conn
            .intern_atom(false, b"_MOTIF_WM_HINTS")
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?
            .atom;

        Ok(Self {
            conn,
            root,
            parent_win,
            gecko_win: None,
            last_rect: None,
            atom_net_wm_pid,
            atom_motif_wm_hints,
        })
    }

    pub fn is_attached(&self) -> bool {
        self.gecko_win.is_some()
    }

    pub fn gecko_window(&self) -> Option<Window> {
        self.gecko_win
    }

    /// Searches the X11 tree for Firefox's main mapped window belonging to `pid`
    /// and reparents it inside `self.parent_win` at `rect`.
    pub fn try_attach(&mut self, pid: u32, rect: PixelRect) -> Result<bool, String> {
        if self.gecko_win.is_some() {
            return Ok(true);
        }
        let Some(candidate) = self.find_main_window_for_pid(pid)? else {
            return Ok(false);
        };

        self.strip_wm_decorations(candidate)?;
        let _ = self.conn.unmap_window(candidate);
        self.conn
            .reparent_window(
                candidate,
                self.parent_win,
                rect.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                rect.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            )
            .map_err(|e| format!("X11 reparent_window failed: {e}"))?;

        let aux = ConfigureWindowAux::new()
            .x(rect.x)
            .y(rect.y)
            .width(rect.width.max(1))
            .height(rect.height.max(1))
            .border_width(0)
            .stack_mode(StackMode::ABOVE);

        self.conn
            .configure_window(candidate, &aux)
            .map_err(|e| format!("X11 configure_window failed: {e}"))?;
        self.conn
            .map_window(candidate)
            .map_err(|e| format!("X11 map_window failed: {e}"))?;
        self.conn
            .flush()
            .map_err(|e| format!("X11 flush failed: {e}"))?;

        self.gecko_win = Some(candidate);
        self.last_rect = Some(rect);
        Ok(true)
    }

    pub fn sync_geometry(&mut self, rect: PixelRect) -> Result<(), String> {
        let Some(win) = self.gecko_win else {
            return Ok(());
        };
        if rect.width == 0 || rect.height == 0 {
            return Ok(());
        }
        if self.last_rect == Some(rect) {
            return Ok(());
        }

        let aux = ConfigureWindowAux::new()
            .x(rect.x)
            .y(rect.y)
            .width(rect.width)
            .height(rect.height)
            .border_width(0);

        self.conn
            .configure_window(win, &aux)
            .map_err(|e| format!("X11 configure_window failed: {e}"))?;
        self.conn
            .flush()
            .map_err(|e| format!("X11 flush failed: {e}"))?;
        self.last_rect = Some(rect);
        Ok(())
    }

    pub fn focus_parent(&self) {
        let _ = self
            .conn
            .set_input_focus(InputFocus::POINTER_ROOT, self.parent_win, x11rb::CURRENT_TIME);
        let _ = self.conn.flush();
    }

    pub fn focus_gecko(&self) {
        if let Some(win) = self.gecko_win {
            let _ = self
                .conn
                .set_input_focus(InputFocus::POINTER_ROOT, win, x11rb::CURRENT_TIME);
            let _ = self.conn.flush();
        }
    }

    fn strip_wm_decorations(&self, win: Window) -> Result<(), String> {
        // Motif WM hints: flags=2 (MWM_HINTS_DECORATIONS), functions=0, decorations=0, input_mode=0, status=0
        let hints: [u32; 5] = [2, 0, 0, 0, 0];
        self.conn
            .change_property32(
                PropMode::REPLACE,
                win,
                self.atom_motif_wm_hints,
                self.atom_motif_wm_hints,
                &hints,
            )
            .map_err(|e| format!("failed setting _MOTIF_WM_HINTS: {e}"))?;
        Ok(())
    }

    fn find_main_window_for_pid(&self, target_pid: u32) -> Result<Option<Window>, String> {
        let mut best: Option<(u64, Window)> = None;
        self.scan_tree(self.root, 0, target_pid, &mut best)?;
        Ok(best.map(|(_, win)| win))
    }

    fn scan_tree(
        &self,
        win: Window,
        depth: usize,
        target_pid: u32,
        best: &mut Option<(u64, Window)>,
    ) -> Result<(), String> {
        if depth > 3 {
            return Ok(());
        }
        let Ok(tree) = self.conn.query_tree(win).map_err(|e| e.to_string()) else {
            return Ok(());
        };
        let Ok(tree_reply) = tree.reply() else {
            return Ok(());
        };

        for child in tree_reply.children {
            if child == self.parent_win {
                continue;
            }
            if let Some(area) = self.inspect_candidate(child, target_pid)
                && best.is_none_or(|(best_area, _)| area > best_area)
            {
                *best = Some((area, child));
            }
            self.scan_tree(child, depth + 1, target_pid, best)?;
        }

        Ok(())
    }

    fn inspect_candidate(&self, win: Window, target_pid: u32) -> Option<u64> {
        let prop = self
            .conn
            .get_property(false, win, self.atom_net_wm_pid, AtomEnum::CARDINAL, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let pid_val = prop.value32()?.next()?;
        if pid_val != target_pid {
            return None;
        }

        let attrs = self.conn.get_window_attributes(win).ok()?.reply().ok()?;
        if attrs.map_state != MapState::VIEWABLE {
            return None;
        }

        let geom = self.conn.get_geometry(win).ok()?.reply().ok()?;
        // Skip Firefox's tiny 10x10 hidden helper/leader window.
        if geom.width < 100 || geom.height < 100 {
            return None;
        }

        Some(u64::from(geom.width) * u64::from(geom.height))
    }
}

impl Drop for X11Embedder {
    fn drop(&mut self) {
        if let Some(win) = self.gecko_win.take() {
            let _ = self.conn.unmap_window(win);
            let _ = self.conn.flush();
        }
    }
}
