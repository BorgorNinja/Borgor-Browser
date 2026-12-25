use std::time::{Duration, Instant};

use raw_window_handle::RawWindowHandle;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Allow, Atom, AtomEnum, ButtonIndex, ChangeWindowAttributesAux, ConfigureWindowAux,
    ConnectionExt, EventMask, GrabMode, InputFocus, MapState, ModMask, PropMode, StackMode, Window,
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
    shield_armed: bool,
    last_rect: Option<PixelRect>,
    needs_remap: bool,
    attached_at: Option<Instant>,
    atom_net_wm_pid: Atom,
    atom_net_wm_state: Atom,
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

        let atom_net_wm_state = conn
            .intern_atom(false, b"_NET_WM_STATE")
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

        let _ = conn.flush();

        Ok(Self {
            conn,
            root,
            parent_win,
            gecko_win: None,
            shield_armed: false,
            last_rect: None,
            needs_remap: false,
            attached_at: None,
            atom_net_wm_pid,
            atom_net_wm_state,
            atom_motif_wm_hints,
        })
    }

    pub fn parent_window(&self) -> Window {
        self.parent_win
    }

    pub fn is_attached(&self) -> bool {
        self.gecko_win.is_some()
    }

    pub fn is_settling(&self) -> bool {
        self.attached_at
            .is_some_and(|at| at.elapsed() < Duration::from_millis(800))
    }

    pub fn has_shield_armed(&self) -> bool {
        self.shield_armed
    }

    fn disarm_click_shield(&mut self) {
        if self.shield_armed {
            if let Some(win) = self.gecko_win {
                let _ = self
                    .conn
                    .ungrab_button(ButtonIndex::ANY, win, ModMask::ANY);
            }
            let _ = self
                .conn
                .allow_events(Allow::ASYNC_POINTER, x11rb::CURRENT_TIME);
            let _ = self.conn.flush();
            self.shield_armed = false;
        }
    }

    pub fn detach(&mut self) {
        self.disarm_click_shield();
        self.gecko_win = None;
        self.last_rect = None;
        self.needs_remap = false;
        self.attached_at = None;
    }

    pub fn gecko_window(&self) -> Option<Window> {
        self.gecko_win
    }

    /// Searches the X11 tree for Firefox's main mapped window belonging to `pid`
    /// and adopts or reparents it inside `self.parent_win` at `rect`.
    pub fn try_attach(&mut self, pid: u32, rect: PixelRect) -> Result<bool, String> {
        if self.gecko_win.is_some() {
            return Ok(true);
        }
        let Some(candidate) = self.find_main_window_for_pid(pid)? else {
            return Ok(false);
        };

        let already_parented = self
            .conn
            .query_tree(candidate)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|t| t.parent == self.parent_win);

        let _ = self.conn.change_window_attributes(
            candidate,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
        );
        self.strip_wm_decorations(candidate)?;
        let _ = self.conn.delete_property(candidate, self.atom_net_wm_state);

        if !already_parented {
            let _ = self.conn.unmap_window(candidate);
            self.conn
                .reparent_window(
                    candidate,
                    self.parent_win,
                    rect.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                    rect.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                )
                .map_err(|e| format!("X11 reparent_window failed: {e}"))?;
        }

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
        self.needs_remap = false;
        self.attached_at = Some(Instant::now());
        Ok(true)
    }

    pub fn sync_geometry(&mut self, rect: PixelRect) -> Result<(), String> {
        let Some(win) = self.gecko_win else {
            return Ok(());
        };
        if rect.width == 0 || rect.height == 0 {
            return Ok(());
        }

        let mut must_remap = self.needs_remap;
        if !must_remap && self.is_settling() {
            if let Ok(cookie) = self.conn.get_window_attributes(win)
                && let Ok(attrs) = cookie.reply()
                && attrs.map_state != MapState::VIEWABLE
            {
                must_remap = true;
            }
            if let Ok(cookie) = self.conn.query_tree(win)
                && let Ok(tree) = cookie.reply()
                && tree.parent != self.parent_win
            {
                let _ = self.strip_wm_decorations(win);
                let _ = self.conn.reparent_window(
                    win,
                    self.parent_win,
                    rect.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                    rect.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                );
                must_remap = true;
                self.last_rect = None;
            }
        }

        let geometry_changed = self.last_rect != Some(rect);
        if !geometry_changed && !must_remap {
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

        if must_remap {
            let _ = self.conn.map_window(win);
            self.needs_remap = false;
        }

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

    pub fn set_input_shield(&mut self, active: bool, _rect: PixelRect) {
        if active {
            if !self.shield_armed
                && let Some(win) = self.gecko_win
            {
                for button in [ButtonIndex::M1, ButtonIndex::M2, ButtonIndex::M3] {
                    let _ = self.conn.grab_button(
                        false,
                        win,
                        EventMask::BUTTON_PRESS,
                        GrabMode::SYNC,
                        GrabMode::ASYNC,
                        x11rb::NONE,
                        x11rb::NONE,
                        button,
                        ModMask::ANY,
                    );
                }
                self.shield_armed = true;
                self.focus_parent();
            }
        } else if self.shield_armed {
            self.disarm_click_shield();
            self.focus_gecko();
        }
    }

    pub fn poll_shield_click(&mut self) -> bool {
        let mut clicked = false;
        let mut reparent_back = false;
        let mut flush_needed = false;

        while let Ok(Some(ev)) = self.conn.poll_for_event() {
            match ev {
                Event::ButtonPress(bp) if Some(bp.event) == self.gecko_win => {
                    if (1..=3).contains(&bp.detail) {
                        clicked = true;
                        if let Some(win) = self.gecko_win {
                            let _ =
                                self.conn
                                    .ungrab_button(ButtonIndex::ANY, win, ModMask::ANY);
                        }
                        let _ = self.conn.allow_events(Allow::REPLAY_POINTER, bp.time);
                        self.shield_armed = false;
                        flush_needed = true;
                    } else {
                        let _ = self.conn.allow_events(Allow::ASYNC_POINTER, bp.time);
                        flush_needed = true;
                    }
                }
                Event::UnmapNotify(ev) if Some(ev.window) == self.gecko_win => {
                    self.needs_remap = true;
                }
                Event::ReparentNotify(ev) if Some(ev.window) == self.gecko_win => {
                    if ev.parent != self.parent_win {
                        reparent_back = true;
                        self.needs_remap = true;
                        self.last_rect = None;
                    }
                }
                Event::ConfigureNotify(ev) if Some(ev.window) == self.gecko_win => {
                    let observed = PixelRect {
                        x: i32::from(ev.x),
                        y: i32::from(ev.y),
                        width: u32::from(ev.width),
                        height: u32::from(ev.height),
                    };
                    if self.last_rect.is_some_and(|expected| expected != observed) {
                        self.last_rect = None;
                    }
                }
                Event::DestroyNotify(ev) if Some(ev.window) == self.gecko_win => {
                    self.disarm_click_shield();
                    self.gecko_win = None;
                    self.last_rect = None;
                    self.needs_remap = false;
                }
                _ => {}
            }
        }

        if reparent_back && let Some(win) = self.gecko_win {
            let rect = self.last_rect.unwrap_or(PixelRect {
                x: 0,
                y: 0,
                width: 800,
                height: 600,
            });
            let _ = self.strip_wm_decorations(win);
            let _ = self.conn.reparent_window(
                win,
                self.parent_win,
                rect.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                rect.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            );
            let _ = self.conn.map_window(win);
            flush_needed = true;
        }

        if clicked {
            if flush_needed {
                let _ = self.conn.flush();
            }
            self.focus_gecko();
        } else if flush_needed {
            let _ = self.conn.flush();
        }

        clicked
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
        self.scan_direct_children(self.parent_win, target_pid, &mut best)?;
        if best.is_none() {
            self.scan_tree(self.root, 0, target_pid, &mut best)?;
        }
        Ok(best.map(|(_, win)| win))
    }

    fn scan_direct_children(
        &self,
        parent: Window,
        target_pid: u32,
        best: &mut Option<(u64, Window)>,
    ) -> Result<(), String> {
        let Ok(tree) = self.conn.query_tree(parent).map_err(|e| e.to_string()) else {
            return Ok(());
        };
        let Ok(tree_reply) = tree.reply() else {
            return Ok(());
        };
        for child in tree_reply.children {
            if let Some(area) = self.inspect_candidate(child, target_pid)
                && best.is_none_or(|(best_area, _)| area > best_area)
            {
                *best = Some((area, child));
            }
        }
        Ok(())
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
        self.disarm_click_shield();
        if let Some(win) = self.gecko_win.take() {
            let _ = self.conn.unmap_window(win);
        }
        let _ = self.conn.flush();
    }
}
