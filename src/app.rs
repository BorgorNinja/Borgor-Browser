use std::ffi::CStr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use borgor_engine::{
    AddonInfo, ConsoleEntry, ConsoleLevel, EngineBackend, EngineCommand, EngineDownloadItem,
    EngineEvent, EngineSettings, EngineViewportSnapshot, FindResult, TabInfo,
};
use borgor_paint::{WebRenderViewport, render_to_rgba};
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, CursorIcon, FontId, Key, Margin, Pos2, Rect,
    RichText, Stroke, TextureHandle, TextureOptions, pos2, vec2,
};

use crate::bookmarks::BookmarkStore;
use crate::config::LaunchOptions;
use crate::history::HistoryStore;
use crate::icons::{Icon, icon_button, paint_icon};
use crate::settings::{BrowserSettings, SearchEngine, StartupMode};
use crate::start_page::{is_start_page_url, write_start_page};
use crate::url_util::normalize_with_engine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerTab {
    Bookmarks,
    History,
    Downloads,
    Addons,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DevToolsTab {
    Console,
    Dom,
    Source,
}

pub struct BorgorBrowserApp {
    options: LaunchOptions,
    settings: BrowserSettings,
    bookmarks: BookmarkStore,
    history: HistoryStore,

    backend: Option<EngineBackend>,
    start_page_url: String,
    engine_version: String,
    codec_summary: String,
    engine_status: String,
    last_error: Option<String>,

    tabs: Vec<TabInfo>,
    active_handle: String,
    current_url: String,
    current_title: String,
    address_input: String,
    address_focused: bool,
    request_address_focus: bool,

    is_loading: bool,
    load_started_at: Option<Instant>,
    can_go_back: bool,
    can_go_forward: bool,
    zoom_factor: f64,

    show_find: bool,
    find_query: String,
    find_case_sensitive: bool,
    request_find_focus: bool,
    find_result: Option<FindResult>,

    drawer_tab: Option<DrawerTab>,
    closed_tabs: Vec<(String, String)>,

    bookmarks_filter: String,
    bookmarks_path_input: String,
    show_bookmark_io: bool,
    bookmark_status: Option<String>,

    history_filter: String,

    downloads: Vec<EngineDownloadItem>,
    addons: Vec<AddonInfo>,
    userscript_name_input: String,
    userscript_code_input: String,
    addon_status: Option<String>,

    download_dir_input: String,
    settings_status: Option<String>,

    browser_fullscreen: bool,
    os_fullscreen: bool,

    devtools_open: bool,
    devtools_tab: DevToolsTab,
    devtools_js_input: String,
    console_logs: Vec<ConsoleEntry>,

    snapshot: Option<EngineViewportSnapshot>,
    webrender: Option<WebRenderViewport>,
    wr_texture_id: Option<egui::TextureId>,
    sw_texture: Option<TextureHandle>,
    last_rendered_gen: u64,
    last_rendered_size: (u32, u32),
    last_viewport_px: Option<(u32, u32)>,
    last_pointer_pos: Option<(f32, f32)>,
    drag_select_start: Option<(f32, f32)>,
    headless_ready_frames: u8,
}

impl BorgorBrowserApp {
    pub fn new(cc: &eframe::CreationContext<'_>, options: LaunchOptions) -> Self {
        let mut settings = BrowserSettings::load_or_default(&options.settings_file);
        if let Some(dark) = options.dark_mode_override {
            settings.dark_mode = dark;
        }
        if let Some(sw) = options.software_render_override {
            settings.software_render = sw;
        }
        apply_theme(&cc.egui_ctx, settings.dark_mode);

        let bookmarks = BookmarkStore::load_from_file(&options.bookmarks_file)
            .unwrap_or_else(|_| BookmarkStore::new());
        let history = HistoryStore::load_or_empty(&options.history_file);

        let data_dir = options
            .data_dir
            .clone()
            .unwrap_or_else(std::env::temp_dir);
        let start_page_url = write_start_page(&data_dir, settings.search_engine)
            .unwrap_or_else(|_| "borgor://newtab".to_string());

        let webrender = if !settings.software_render {
            if let (Some(gl), Some(gpa)) = (cc.gl.clone(), cc.get_proc_address.clone()) {
                let gpa_fn = |name: &CStr| gpa(name);
                let wake_ctx = cc.egui_ctx.clone();
                match WebRenderViewport::new_with_wake(
                    gl,
                    &gpa_fn,
                    1024,
                    680,
                    Box::new(move || wake_ctx.request_repaint()),
                ) {
                    Ok(wr) => Some(wr),
                    Err(err) => {
                        eprintln!("WebRender GL init unavailable, using CPU fallback: {err}");
                        None
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        let zoom_factor = settings.default_zoom;
        let bookmarks_path_input = options.bookmarks_file.display().to_string();
        let download_dir_input = settings.download_dir.display().to_string();

        let mut app = Self {
            options,
            settings,
            bookmarks,
            history,
            backend: None,
            start_page_url,
            engine_version: String::new(),
            codec_summary: String::new(),
            engine_status: "Starting BorgorEngine...".to_string(),
            last_error: None,
            tabs: Vec::new(),
            active_handle: String::new(),
            current_url: String::new(),
            current_title: "New Tab".to_string(),
            address_input: String::new(),
            address_focused: false,
            request_address_focus: false,
            is_loading: false,
            load_started_at: None,
            can_go_back: false,
            can_go_forward: false,
            zoom_factor,
            show_find: false,
            find_query: String::new(),
            find_case_sensitive: false,
            request_find_focus: false,
            find_result: None,
            drawer_tab: None,
            closed_tabs: Vec::new(),
            bookmarks_filter: String::new(),
            bookmarks_path_input,
            show_bookmark_io: false,
            bookmark_status: None,
            history_filter: String::new(),
            downloads: Vec::new(),
            addons: Vec::new(),
            userscript_name_input: String::new(),
            userscript_code_input: String::new(),
            addon_status: None,
            download_dir_input,
            settings_status: None,
            browser_fullscreen: false,
            os_fullscreen: false,
            devtools_open: false,
            devtools_tab: DevToolsTab::Console,
            devtools_js_input: String::new(),
            console_logs: Vec::new(),
            snapshot: None,
            webrender,
            wr_texture_id: None,
            sw_texture: None,
            last_rendered_gen: 0,
            last_rendered_size: (0, 0),
            last_viewport_px: None,
            last_pointer_pos: None,
            drag_select_start: None,
            headless_ready_frames: 0,
        };

        app.spawn_backend(&cc.egui_ctx);
        app
    }

    fn build_engine_settings(&self) -> EngineSettings {
        let home_url = match self.settings.startup_mode {
            StartupMode::StartPage => self.start_page_url.clone(),
            StartupMode::CustomHomepage => {
                let raw = self.settings.custom_homepage.trim();
                if raw.is_empty() {
                    self.start_page_url.clone()
                } else {
                    normalize_with_engine(raw, self.settings.search_engine)
                }
            }
        };
        EngineSettings {
            home_url,
            dark_mode: self.settings.dark_mode,
            do_not_track: self.settings.do_not_track,
            https_only: self.settings.https_only_mode,
            block_trackers: self.settings.tracking_protection,
            javascript_enabled: self.settings.javascript_enabled,
            block_popups: self.settings.block_popups,
            download_dir: self.settings.download_dir.clone(),
            data_dir: self.options.data_dir.clone(),
            default_zoom: self.settings.default_zoom,
            start_page_url: self.start_page_url.clone(),
        }
    }

    fn spawn_backend(&mut self, ctx: &egui::Context) {
        self.last_error = None;
        self.engine_status = "Initializing BorgorEngine...".to_string();

        if let Some(mut old) = self.backend.take() {
            old.shutdown();
        }

        let wake_ctx = ctx.clone();
        let initial_url = if !self.current_url.is_empty() && !is_start_page_url(&self.current_url) {
            Some(self.current_url.clone())
        } else {
            self.options.initial_url.clone()
        };

        let engine_settings = self.build_engine_settings();
        let backend = EngineBackend::spawn(
            engine_settings,
            initial_url,
            1024.0,
            680.0,
            Box::new(move || wake_ctx.request_repaint()),
        );
        self.backend = Some(backend);
    }

    fn send_cmd(&self, cmd: EngineCommand) {
        if let Some(backend) = &self.backend {
            backend.send(cmd);
        }
    }

    fn save_settings_and_sync(&mut self) {
        let data_dir = self
            .options
            .data_dir
            .clone()
            .unwrap_or_else(std::env::temp_dir);
        if let Ok(updated_start) = write_start_page(&data_dir, self.settings.search_engine) {
            self.start_page_url = updated_start;
        }
        if let Err(err) = self.settings.save_to_file(&self.options.settings_file) {
            self.settings_status = Some(err);
        } else {
            self.settings_status = Some("Settings saved & applied to BorgorEngine".to_string());
        }
        self.send_cmd(EngineCommand::ApplySettings(self.build_engine_settings()));
    }

    fn sync_address_bar_for_url(&mut self, url: &str) {
        if self.address_focused {
            return;
        }
        if url.is_empty() || url == "about:blank" || is_start_page_url(url) {
            self.address_input.clear();
        } else {
            self.address_input = url.to_string();
        }
    }

    fn poll_backend_events(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(backend) = &self.backend {
            while let Some(ev) = backend.try_recv() {
                events.push(ev);
            }
        }

        for ev in events {
            match ev {
                EngineEvent::Ready {
                    engine_version,
                    codec_summary,
                    start_page_url,
                } => {
                    self.engine_version = engine_version.clone();
                    self.codec_summary = codec_summary;
                    self.start_page_url = start_page_url;
                    self.engine_status = format!("{engine_version} · Ready");
                }
                EngineEvent::StateSync {
                    active_handle,
                    url,
                    title,
                    is_loading,
                    can_go_back,
                    can_go_forward,
                    zoom_factor,
                    tabs,
                    snapshot,
                    console_logs,
                    status_text,
                } => {
                    let tab_changed = self.active_handle != active_handle;
                    self.active_handle = active_handle;
                    self.tabs = tabs;
                    self.zoom_factor = zoom_factor;
                    self.console_logs = console_logs;
                    if let Some(snap) = snapshot {
                        self.snapshot = Some(snap);
                    }

                    let url_changed = !url.is_empty() && url != self.current_url;
                    if !url.is_empty() {
                        self.current_url = url;
                    }
                    if !title.is_empty() {
                        self.current_title = if is_start_page_url(&self.current_url) {
                            "New Tab".to_string()
                        } else {
                            title
                        };
                    }
                    if (url_changed || tab_changed) && !self.current_url.is_empty() {
                        let url_copy = self.current_url.clone();
                        self.sync_address_bar_for_url(&url_copy);
                    }

                    if !is_loading && self.history.record(&self.current_title, &self.current_url) {
                        let _ = self.history.save_to_file(&self.options.history_file);
                    }

                    if is_loading && !self.is_loading {
                        self.load_started_at = Some(Instant::now());
                    } else if !is_loading {
                        self.load_started_at = None;
                    }
                    self.is_loading = is_loading;
                    self.can_go_back = can_go_back;
                    self.can_go_forward = can_go_forward;

                    self.engine_status = if !status_text.is_empty() {
                        status_text
                    } else if self.is_loading {
                        format!("Loading {}...", self.current_url)
                    } else if !self.engine_version.is_empty() {
                        let active_count = self.addons.iter().filter(|a| a.enabled).count();
                        format!("BorgorEngine 0.3 · {} script(s) active", active_count)
                    } else {
                        "BorgorEngine Ready".to_string()
                    };

                    if self.options.headless_check && !is_loading && self.snapshot.is_some() {
                        self.headless_ready_frames = self.headless_ready_frames.saturating_add(1);
                    }
                    self.update_window_title(ctx);
                }
                EngineEvent::AddonsUpdated(addons) => {
                    self.addons = addons;
                }
                EngineEvent::DownloadsUpdated(downloads) => {
                    self.downloads = downloads;
                }
                EngineEvent::FindUpdated(res) => {
                    self.find_result = res;
                }
                EngineEvent::DataCleared => {
                    self.settings_status =
                        Some("Cleared history, cookies, and network cache".to_string());
                }
                EngineEvent::Error(err) => {
                    self.last_error = Some(err.clone());
                    self.engine_status = err;
                    self.is_loading = false;
                    self.load_started_at = None;
                }
                EngineEvent::Exited(msg) => {
                    self.engine_status = msg.clone();
                    self.is_loading = false;
                    self.load_started_at = None;
                }
            }
        }
    }

    fn update_window_title(&self, ctx: &egui::Context) {
        let title = if self.current_title.trim().is_empty() {
            "Borgor Browser".to_string()
        } else {
            format!("{} — Borgor Browser", self.current_title.trim())
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    fn navigate_to_raw(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.send_cmd(EngineCommand::OpenHome);
            return;
        }
        let normalized = if trimmed.starts_with("borgor://") {
            trimmed.to_string()
        } else {
            normalize_with_engine(trimmed, self.settings.search_engine)
        };
        self.address_input = normalized.clone();
        self.current_url = normalized.clone();
        self.address_focused = false;
        self.is_loading = true;
        self.load_started_at = Some(Instant::now());
        self.last_error = None;
        self.send_cmd(EngineCommand::Navigate(normalized));
    }

    fn toggle_dark_mode(&mut self, ctx: &egui::Context) {
        self.settings.dark_mode = !self.settings.dark_mode;
        apply_theme(ctx, self.settings.dark_mode);
        let _ = self.settings.save_to_file(&self.options.settings_file);
        self.send_cmd(EngineCommand::SetDarkMode(self.settings.dark_mode));
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.browser_fullscreen = !self.browser_fullscreen;
        if self.os_fullscreen != self.browser_fullscreen {
            self.os_fullscreen = self.browser_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.os_fullscreen));
            ctx.request_repaint();
        }
    }

    fn toggle_drawer(&mut self, tab: DrawerTab) {
        if self.drawer_tab == Some(tab) {
            self.drawer_tab = None;
        } else {
            self.drawer_tab = Some(tab);
        }
    }

    fn can_bookmark_current(&self) -> bool {
        !self.current_url.trim().is_empty()
            && self.current_url != "about:blank"
            && !is_start_page_url(&self.current_url)
    }

    fn toggle_current_bookmark(&mut self) {
        if !self.can_bookmark_current() {
            return;
        }
        if self.bookmarks.contains_url(&self.current_url) {
            self.bookmarks.remove_by_url(&self.current_url);
            self.bookmark_status = Some("Removed bookmark".to_string());
        } else {
            let title = if self.current_title.trim().is_empty() {
                self.current_url.clone()
            } else {
                self.current_title.clone()
            };
            self.bookmarks.add(title, self.current_url.clone());
            self.bookmark_status = Some("Bookmarked current page".to_string());
        }
        let path = PathBuf::from(self.bookmarks_path_input.trim());
        if let Err(err) = self.bookmarks.save_to_file(&path) {
            self.bookmark_status = Some(format!("Save error: {err}"));
        }
    }

    fn close_tab_with_history(&mut self, handle: &str) {
        if self.tabs.len() <= 1 || handle.is_empty() {
            return;
        }
        if let Some(tab) = self.tabs.iter().find(|t| t.handle == handle)
            && !tab.url.is_empty()
        {
            self.closed_tabs
                .push((tab.title.clone(), tab.url.clone()));
            if self.closed_tabs.len() > 25 {
                let overflow = self.closed_tabs.len() - 25;
                self.closed_tabs.drain(0..overflow);
            }
        }
        self.send_cmd(EngineCommand::CloseTab(handle.to_string()));
    }

    fn cycle_tab(&mut self, delta: isize) {
        if self.tabs.len() <= 1 {
            return;
        }
        let len = self.tabs.len() as isize;
        let current = self
            .tabs
            .iter()
            .position(|t| t.handle == self.active_handle)
            .unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(len) as usize;
        if let Some(tab) = self.tabs.get(next) {
            self.send_cmd(EngineCommand::SwitchTab(tab.handle.clone()));
        }
    }

    fn select_tab_index(&mut self, index: Option<usize>) {
        if self.tabs.is_empty() {
            return;
        }
        let target = match index {
            Some(i) => self.tabs.get(i),
            None => self.tabs.last(),
        };
        if let Some(tab) = target {
            self.send_cmd(EngineCommand::SwitchTab(tab.handle.clone()));
        }
    }

    fn apply_shortcut_action(&mut self, ctx: &egui::Context, action: &str) {
        match action {
            "new_tab" => self.send_cmd(EngineCommand::NewTab(None)),
            "close_tab" => {
                let handle = self.active_handle.clone();
                self.close_tab_with_history(&handle);
            }
            "reopen_tab" => {
                if let Some((_title, url)) = self.closed_tabs.pop() {
                    self.send_cmd(EngineCommand::NewTab(Some(url)));
                }
            }
            "next_tab" => self.cycle_tab(1),
            "prev_tab" => self.cycle_tab(-1),
            "tab_index_1" => self.select_tab_index(Some(0)),
            "tab_index_2" => self.select_tab_index(Some(1)),
            "tab_index_3" => self.select_tab_index(Some(2)),
            "tab_index_4" => self.select_tab_index(Some(3)),
            "tab_index_5" => self.select_tab_index(Some(4)),
            "tab_index_6" => self.select_tab_index(Some(5)),
            "tab_index_7" => self.select_tab_index(Some(6)),
            "tab_index_8" => self.select_tab_index(Some(7)),
            "tab_index_last" => self.select_tab_index(None),
            "focus_url" => {
                self.request_address_focus = true;
            }
            "reload" => {
                self.is_loading = true;
                self.load_started_at = Some(Instant::now());
                self.send_cmd(EngineCommand::Reload);
            }
            "hard_reload" => {
                self.is_loading = true;
                self.load_started_at = Some(Instant::now());
                self.send_cmd(EngineCommand::HardReload);
            }
            "stop" => {
                if self.is_loading {
                    self.send_cmd(EngineCommand::Stop);
                }
            }
            "back" => {
                if self.can_go_back {
                    self.send_cmd(EngineCommand::Back);
                }
            }
            "forward" => {
                if self.can_go_forward {
                    self.send_cmd(EngineCommand::Forward);
                }
            }
            "home" => {
                self.is_loading = true;
                self.load_started_at = Some(Instant::now());
                self.send_cmd(EngineCommand::OpenHome);
            }
            "bookmark" => self.toggle_current_bookmark(),
            "find" => {
                self.show_find = true;
                self.request_find_focus = true;
            }
            "find_next" => {
                if !self.show_find {
                    self.show_find = true;
                    self.request_find_focus = true;
                } else if !self.find_query.is_empty() {
                    self.send_cmd(EngineCommand::FindInPage {
                        query: self.find_query.clone(),
                        backwards: false,
                        case_sensitive: self.find_case_sensitive,
                    });
                }
            }
            "find_prev" => {
                if !self.show_find {
                    self.show_find = true;
                    self.request_find_focus = true;
                } else if !self.find_query.is_empty() {
                    self.send_cmd(EngineCommand::FindInPage {
                        query: self.find_query.clone(),
                        backwards: true,
                        case_sensitive: self.find_case_sensitive,
                    });
                }
            }
            "escape" => {
                if self.show_find {
                    self.show_find = false;
                    self.find_result = None;
                    self.send_cmd(EngineCommand::ClearFind);
                } else if self.drawer_tab.is_some() {
                    self.drawer_tab = None;
                } else if self.devtools_open {
                    self.devtools_open = false;
                } else if self.browser_fullscreen {
                    self.toggle_fullscreen(ctx);
                } else if self.is_loading {
                    self.send_cmd(EngineCommand::Stop);
                }
            }
            "drawer_bookmarks" => self.toggle_drawer(DrawerTab::Bookmarks),
            "drawer_history" => self.toggle_drawer(DrawerTab::History),
            "drawer_downloads" => self.toggle_drawer(DrawerTab::Downloads),
            "drawer_addons" => self.toggle_drawer(DrawerTab::Addons),
            "drawer_settings" => self.toggle_drawer(DrawerTab::Settings),
            "fullscreen" => self.toggle_fullscreen(ctx),
            "zoom_in" => {
                self.zoom_factor = (self.zoom_factor + 0.1).min(2.5);
                self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
            }
            "zoom_out" => {
                self.zoom_factor = (self.zoom_factor - 0.1).max(0.5);
                self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
            }
            "zoom_reset" => {
                self.zoom_factor = 1.0;
                self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
            }
            "toggle_devtools" => {
                self.devtools_open = !self.devtools_open;
            }
            "view_source" => {
                self.devtools_open = true;
                self.devtools_tab = DevToolsTab::Source;
            }
            "save_page" => {
                let path = self.settings.download_dir.join("borgor_saved_page.html");
                self.send_cmd(EngineCommand::SavePage(path));
            }
            "print_page" => {
                let path = self.settings.download_dir.join("borgor_printable_page.html");
                self.send_cmd(EngineCommand::PrintToFile(path));
            }
            "copy_selection" => {
                if let Some(snap) = &self.snapshot
                    && !snap.selected_text.is_empty()
                {
                    ctx.copy_text(snap.selected_text.clone());
                    self.engine_status = "Copied selected text".to_string();
                }
            }
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut actions: Vec<&'static str> = Vec::new();
        let egui_wants_kb = ctx.egui_wants_keyboard_input();
        ctx.input_mut(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.mac_cmd;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;
            let ctrl_shift = egui::Modifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            };

            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::T) {
                actions.push("new_tab");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::N) {
                actions.push("new_tab");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::W) {
                actions.push("close_tab");
            }
            if ctrl && shift && i.consume_key(ctrl_shift, Key::T) {
                actions.push("reopen_tab");
            }
            if ctrl && shift && i.consume_key(ctrl_shift, Key::Tab) {
                actions.push("prev_tab");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Tab) {
                actions.push("next_tab");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::PageUp) {
                actions.push("prev_tab");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::PageDown) {
                actions.push("next_tab");
            }
            for (key, act) in [
                (Key::Num1, "tab_index_1"),
                (Key::Num2, "tab_index_2"),
                (Key::Num3, "tab_index_3"),
                (Key::Num4, "tab_index_4"),
                (Key::Num5, "tab_index_5"),
                (Key::Num6, "tab_index_6"),
                (Key::Num7, "tab_index_7"),
                (Key::Num8, "tab_index_8"),
                (Key::Num9, "tab_index_last"),
            ] {
                if ctrl && i.consume_key(egui::Modifiers::CTRL, key) {
                    actions.push(act);
                }
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::L) {
                actions.push("focus_url");
            }
            if alt && i.consume_key(egui::Modifiers::ALT, Key::D) {
                actions.push("focus_url");
            }
            if i.consume_key(egui::Modifiers::NONE, Key::F6) {
                actions.push("focus_url");
            }
            if ctrl && shift && i.consume_key(ctrl_shift, Key::R) {
                actions.push("hard_reload");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::R) {
                actions.push("reload");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::F5) {
                actions.push("hard_reload");
            } else if i.consume_key(egui::Modifiers::NONE, Key::F5) {
                actions.push("reload");
            }
            if alt && i.consume_key(egui::Modifiers::ALT, Key::ArrowLeft) {
                actions.push("back");
            }
            if alt && i.consume_key(egui::Modifiers::ALT, Key::ArrowRight) {
                actions.push("forward");
            }
            if alt && i.consume_key(egui::Modifiers::ALT, Key::Home) {
                actions.push("home");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::D) {
                actions.push("bookmark");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::F) {
                actions.push("find");
            }
            if shift && i.consume_key(egui::Modifiers::SHIFT, Key::F3) {
                actions.push("find_prev");
            } else if i.consume_key(egui::Modifiers::NONE, Key::F3) {
                actions.push("find_next");
            }
            if ctrl && shift && i.consume_key(ctrl_shift, Key::G) {
                actions.push("find_prev");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::G) {
                actions.push("find_next");
            }
            if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                actions.push("escape");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::B) {
                actions.push("drawer_bookmarks");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::H) {
                actions.push("drawer_history");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::J) {
                actions.push("drawer_downloads");
            }
            if ctrl && shift && i.consume_key(ctrl_shift, Key::A) {
                actions.push("drawer_addons");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Comma) {
                actions.push("drawer_settings");
            }
            if i.consume_key(egui::Modifiers::NONE, Key::F11) {
                actions.push("fullscreen");
            }
            if ctrl
                && (i.consume_key(egui::Modifiers::CTRL, Key::Equals)
                    || i.consume_key(egui::Modifiers::CTRL, Key::Plus)
                    || i.consume_key(ctrl_shift, Key::Plus))
            {
                actions.push("zoom_in");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Minus) {
                actions.push("zoom_out");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num0) {
                actions.push("zoom_reset");
            }
            if i.consume_key(egui::Modifiers::NONE, Key::F12)
                || (ctrl && shift && i.consume_key(ctrl_shift, Key::I))
            {
                actions.push("toggle_devtools");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::U) {
                actions.push("view_source");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::S) {
                actions.push("save_page");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::P) {
                actions.push("print_page");
            }
            if !egui_wants_kb && ctrl && i.consume_key(egui::Modifiers::CTRL, Key::C) {
                actions.push("copy_selection");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Q) {
                actions.push("quit");
            }
        });

        for action in actions {
            self.apply_shortcut_action(ctx, action);
        }
    }

    fn render_tab_bar(&mut self, ui: &mut egui::Ui) {
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::Panel::top("tab_strip")
            .exact_size(38.0)
            .frame(
                egui::Frame::new()
                    .fill(p.tab_strip_bg)
                    .inner_margin(Margin::symmetric(10, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let (logo_rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                    ui.painter().rect_filled(logo_rect, CornerRadius::same(7), p.accent);
                    ui.painter().text(
                        logo_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "B",
                        FontId::proportional(13.5),
                        Color32::from_rgb(10, 15, 28),
                    );

                    egui::ScrollArea::horizontal()
                        .id_salt("tabs_scroll")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let tab_count = self.tabs.len();
                                let tabs_snapshot = self.tabs.clone();

                                for tab in tabs_snapshot {
                                    let is_active = tab.handle == self.active_handle;
                                    let raw_title = if is_start_page_url(&tab.url) || tab.url == "about:blank" {
                                        "New Tab"
                                    } else {
                                        &tab.title
                                    };
                                    let display_title = truncate_label(raw_title, 20);

                                    let bg = if is_active {
                                        p.active_tab_bg
                                    } else {
                                        p.inactive_tab_bg
                                    };
                                    let stroke = if is_active {
                                        Stroke::new(1.0, p.tab_active_border)
                                    } else {
                                        Stroke::NONE
                                    };

                                    egui::Frame::new()
                                        .fill(bg)
                                        .stroke(stroke)
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::symmetric(8, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let (globe_rect, _) = ui.allocate_exact_size(
                                                    vec2(13.0, 13.0),
                                                    egui::Sense::hover(),
                                                );
                                                paint_icon(
                                                    ui.painter(),
                                                    globe_rect,
                                                    Icon::Globe,
                                                    if is_active { p.accent } else { p.muted_text },
                                                );

                                                let tab_resp = ui.add(
                                                    egui::Button::new(
                                                        RichText::new(display_title).size(12.5).color(
                                                            if is_active { p.text } else { p.muted_text },
                                                        ),
                                                    )
                                                    .frame(false),
                                                );
                                                if tab_resp.clicked() {
                                                    self.send_cmd(EngineCommand::SwitchTab(
                                                        tab.handle.clone(),
                                                    ));
                                                }
                                                if tab_count > 1 {
                                                    let close_resp = icon_button(
                                                        ui,
                                                        vec2(16.0, 16.0),
                                                        Icon::Close,
                                                        true,
                                                        false,
                                                        p.accent,
                                                        p.text,
                                                        p.muted_text,
                                                        p.hover_bg,
                                                        "Close Tab (Ctrl+W)",
                                                    );
                                                    if close_resp.clicked() {
                                                        self.close_tab_with_history(&tab.handle);
                                                    }
                                                }
                                            });
                                        });
                                }

                                if icon_button(
                                    ui,
                                    vec2(26.0, 26.0),
                                    Icon::Plus,
                                    true,
                                    false,
                                    p.accent,
                                    p.text,
                                    p.muted_text,
                                    p.hover_bg,
                                    "New Tab (Ctrl+T)",
                                )
                                .clicked()
                                {
                                    self.send_cmd(EngineCommand::NewTab(None));
                                }
                            });
                        });
                });
            });
    }

    fn render_nav_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = Palette::for_mode(self.settings.dark_mode);
        let btn_size = vec2(28.0, 28.0);

        egui::Panel::top("nav_bar")
            .exact_size(44.0)
            .frame(
                egui::Frame::new()
                    .fill(p.toolbar_bg)
                    .inner_margin(Margin::symmetric(10, 7))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::Back,
                        self.can_go_back,
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Back (Alt+Left)",
                    )
                    .clicked()
                    {
                        self.send_cmd(EngineCommand::Back);
                    }

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::Forward,
                        self.can_go_forward,
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Forward (Alt+Right)",
                    )
                    .clicked()
                    {
                        self.send_cmd(EngineCommand::Forward);
                    }

                    if self.is_loading {
                        if icon_button(
                            ui,
                            btn_size,
                            Icon::Stop,
                            true,
                            false,
                            p.accent,
                            p.text,
                            p.muted_text,
                            p.hover_bg,
                            "Stop Loading",
                        )
                        .clicked()
                        {
                            self.send_cmd(EngineCommand::Stop);
                            self.is_loading = false;
                            self.load_started_at = None;
                        }
                    } else if icon_button(
                        ui,
                        btn_size,
                        Icon::Reload,
                        true,
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Reload (Ctrl+R / F5)",
                    )
                    .clicked()
                    {
                        self.is_loading = true;
                        self.load_started_at = Some(Instant::now());
                        self.send_cmd(EngineCommand::Reload);
                    }

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::Home,
                        true,
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Home / Start Page",
                    )
                    .clicked()
                    {
                        self.send_cmd(EngineCommand::OpenHome);
                    }

                    ui.add_space(4.0);

                    let right_cluster_width = 8.0 * 32.0 + 14.0;
                    let omnibox_width = (ui.available_width() - right_cluster_width).max(180.0);

                    let pill_stroke = if self.address_focused {
                        Stroke::new(1.5, p.accent)
                    } else {
                        Stroke::new(1.0, p.border)
                    };

                    let mut submitted_url: Option<String> = None;
                    let mut clear_clicked = false;
                    let mut star_clicked = false;

                    egui::Frame::new()
                        .fill(p.omnibox_bg)
                        .stroke(pill_stroke)
                        .corner_radius(CornerRadius::same(15))
                        .inner_margin(Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.set_width((omnibox_width - 20.0).max(140.0));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                let (scheme_icon, scheme_color) = if self.current_url.starts_with("https://") {
                                    (Icon::Lock, Color32::from_rgb(34, 197, 94))
                                } else if self.address_input.trim().is_empty()
                                    || is_start_page_url(&self.current_url)
                                {
                                    (Icon::Search, p.muted_text)
                                } else {
                                    (Icon::Globe, p.muted_text)
                                };

                                let (icon_rect, _) = ui.allocate_exact_size(
                                    vec2(14.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                paint_icon(ui.painter(), icon_rect, scheme_icon, scheme_color);

                                let hint = format!(
                                    "Search {} or enter web address...",
                                    self.settings.search_engine.label()
                                );
                                let inline_right_pad = if self.address_focused && !self.address_input.is_empty() {
                                    48.0
                                } else {
                                    26.0
                                };
                                let edit_width = (ui.available_width() - inline_right_pad).max(80.0);

                                let mut url_output = egui::TextEdit::singleline(&mut self.address_input)
                                    .id_salt("url_address_bar")
                                    .frame(egui::Frame::NONE)
                                    .hint_text(hint)
                                    .desired_width(edit_width)
                                    .show(ui);
                                let resp = url_output.response;

                                if self.request_address_focus {
                                    resp.request_focus();
                                    let len = self.address_input.chars().count();
                                    let range = egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(len),
                                    );
                                    url_output.state.cursor.set_char_range(Some(range));
                                    url_output.state.store(&ctx, resp.id);
                                    self.request_address_focus = false;
                                }
                                self.address_focused = resp.has_focus();

                                if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                                    let url_copy = self.current_url.clone();
                                    self.address_focused = false;
                                    self.sync_address_bar_for_url(&url_copy);
                                    resp.surrender_focus();
                                }

                                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                    submitted_url = Some(self.address_input.clone());
                                }

                                if self.address_focused
                                    && !self.address_input.is_empty()
                                    && icon_button(
                                        ui,
                                        vec2(18.0, 18.0),
                                        Icon::Close,
                                        true,
                                        false,
                                        p.accent,
                                        p.text,
                                        p.muted_text,
                                        p.hover_bg,
                                        "Clear",
                                    )
                                    .clicked()
                                {
                                    clear_clicked = true;
                                }

                                let can_bm = self.can_bookmark_current();
                                let is_bm = can_bm && self.bookmarks.contains_url(&self.current_url);
                                let star_icon = if is_bm {
                                    Icon::StarFilled
                                } else {
                                    Icon::StarOutline
                                };
                                let star_accent = Color32::from_rgb(245, 158, 11);
                                if icon_button(
                                    ui,
                                    vec2(20.0, 20.0),
                                    star_icon,
                                    can_bm,
                                    is_bm,
                                    star_accent,
                                    p.text,
                                    p.muted_text,
                                    p.hover_bg,
                                    if is_bm {
                                        "Remove bookmark (Ctrl+D)"
                                    } else {
                                        "Bookmark this page (Ctrl+D)"
                                    },
                                )
                                .clicked()
                                {
                                    star_clicked = true;
                                }
                            });
                        });

                    if clear_clicked {
                        self.address_input.clear();
                        self.request_address_focus = true;
                    }
                    if star_clicked {
                        self.toggle_current_bookmark();
                    }
                    if let Some(target) = submitted_url {
                        self.navigate_to_raw(&target);
                    }

                    ui.add_space(4.0);

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::Search,
                        true,
                        self.show_find,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Find in Page (Ctrl+F)",
                    )
                    .clicked()
                    {
                        self.show_find = !self.show_find;
                        if self.show_find {
                            self.request_find_focus = true;
                        } else {
                            self.find_result = None;
                            self.send_cmd(EngineCommand::ClearFind);
                        }
                    }

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::Bookmark,
                        true,
                        self.drawer_tab == Some(DrawerTab::Bookmarks),
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Bookmarks (Ctrl+B)",
                    )
                    .clicked()
                    {
                        self.toggle_drawer(DrawerTab::Bookmarks);
                    }

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::History,
                        true,
                        self.drawer_tab == Some(DrawerTab::History),
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "History (Ctrl+H)",
                    )
                    .clicked()
                    {
                        self.toggle_drawer(DrawerTab::History);
                    }

                    let dl_active = self
                        .downloads
                        .iter()
                        .any(|d| !d.succeeded && !d.error && !d.stopped);
                    let dl_resp = icon_button(
                        ui,
                        btn_size,
                        Icon::Download,
                        true,
                        self.drawer_tab == Some(DrawerTab::Downloads),
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Downloads (Ctrl+J)",
                    );
                    if dl_active {
                        let dot_c = dl_resp.rect.right_top() + vec2(-5.0, 5.0);
                        ui.painter().circle_filled(dot_c, 3.5, p.accent);
                    }
                    if dl_resp.clicked() {
                        self.toggle_drawer(DrawerTab::Downloads);
                    }

                    let active_addons = self.addons.iter().filter(|a| a.enabled).count();
                    let ext_resp = icon_button(
                        ui,
                        btn_size,
                        Icon::Extension,
                        true,
                        self.drawer_tab == Some(DrawerTab::Addons),
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Shields & Userscripts (Ctrl+Shift+A)",
                    );
                    if active_addons > 0 {
                        let badge_c = ext_resp.rect.right_top() + vec2(-6.0, 6.0);
                        ui.painter().circle_filled(badge_c, 6.5, p.accent);
                        ui.painter().text(
                            badge_c,
                            egui::Align2::CENTER_CENTER,
                            active_addons.to_string(),
                            FontId::proportional(9.5),
                            Color32::from_rgb(10, 15, 28),
                        );
                    }
                    if ext_resp.clicked() {
                        self.toggle_drawer(DrawerTab::Addons);
                    }

                    if icon_button(
                        ui,
                        btn_size,
                        Icon::Settings,
                        true,
                        self.drawer_tab == Some(DrawerTab::Settings),
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Browser Settings (Ctrl+,)",
                    )
                    .clicked()
                    {
                        self.toggle_drawer(DrawerTab::Settings);
                    }

                    let theme_icon = if self.settings.dark_mode {
                        Icon::Sun
                    } else {
                        Icon::Moon
                    };
                    if icon_button(
                        ui,
                        btn_size,
                        theme_icon,
                        true,
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        if self.settings.dark_mode {
                            "Switch to Light Mode"
                        } else {
                            "Switch to Dark Mode"
                        },
                    )
                    .clicked()
                    {
                        self.toggle_dark_mode(&ctx);
                    }

                    let fs_icon = if self.browser_fullscreen {
                        Icon::ExitFullscreen
                    } else {
                        Icon::Fullscreen
                    };
                    if icon_button(
                        ui,
                        btn_size,
                        fs_icon,
                        true,
                        self.browser_fullscreen,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Toggle Fullscreen (F11)",
                    )
                    .clicked()
                    {
                        self.toggle_fullscreen(&ctx);
                    }
                });
            });
    }

    fn render_progress_bar(&self, ui: &mut egui::Ui) {
        if !self.is_loading {
            return;
        }
        let p = Palette::for_mode(self.settings.dark_mode);
        let elapsed = self
            .load_started_at
            .map(|t| t.elapsed().as_secs_f32())
            .unwrap_or(0.0);
        let fraction = (1.0 - (-elapsed * 1.6).exp()).clamp(0.08, 0.92);

        egui::Panel::top("load_progress")
            .exact_size(3.0)
            .frame(egui::Frame::new().fill(p.toolbar_bg).inner_margin(0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().rect_filled(rect, 0.0, p.border);
                let mut fill_rect = rect;
                fill_rect.set_width(rect.width() * fraction);
                ui.painter().rect_filled(fill_rect, 0.0, p.accent);
            });
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }

    fn render_find_bar(&mut self, ui: &mut egui::Ui) {
        if !self.show_find {
            return;
        }
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::Panel::top("find_bar")
            .exact_size(36.0)
            .frame(
                egui::Frame::new()
                    .fill(p.toolbar_bg)
                    .inner_margin(Margin::symmetric(12, 4))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(RichText::new("Find:").size(12.0).color(p.muted_text));

                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.find_query)
                            .id_salt("find_in_page_input")
                            .hint_text("Find in page...")
                            .desired_width(240.0),
                    );
                    if self.request_find_focus {
                        resp.request_focus();
                        self.request_find_focus = false;
                    }

                    let enter_pressed =
                        resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let submit = resp.changed() || enter_pressed;
                    if submit {
                        self.send_cmd(EngineCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: false,
                            case_sensitive: self.find_case_sensitive,
                        });
                    }

                    if icon_button(
                        ui,
                        vec2(24.0, 24.0),
                        Icon::ChevronUp,
                        !self.find_query.is_empty(),
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Previous match (Shift+F3 / Ctrl+Shift+G)",
                    )
                    .clicked()
                    {
                        self.send_cmd(EngineCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: true,
                            case_sensitive: self.find_case_sensitive,
                        });
                    }

                    if icon_button(
                        ui,
                        vec2(24.0, 24.0),
                        Icon::ChevronDown,
                        !self.find_query.is_empty(),
                        false,
                        p.accent,
                        p.text,
                        p.muted_text,
                        p.hover_bg,
                        "Next match (F3 / Ctrl+G)",
                    )
                    .clicked()
                    {
                        self.send_cmd(EngineCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: false,
                            case_sensitive: self.find_case_sensitive,
                        });
                    }

                    if ui
                        .selectable_label(self.find_case_sensitive, "Aa")
                        .on_hover_text("Match case")
                        .clicked()
                    {
                        self.find_case_sensitive = !self.find_case_sensitive;
                        self.send_cmd(EngineCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: false,
                            case_sensitive: self.find_case_sensitive,
                        });
                    }

                    if let Some(res) = &self.find_result
                        && !res.query.is_empty()
                    {
                        let label = if res.total == 0 {
                            "No matches".to_string()
                        } else {
                            format!("{}/{}", res.current, res.total)
                        };
                        ui.label(RichText::new(label).size(11.5).color(p.muted_text));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_pressed = icon_button(
                            ui,
                            vec2(22.0, 22.0),
                            Icon::Close,
                            true,
                            false,
                            p.accent,
                            p.text,
                            p.muted_text,
                            p.hover_bg,
                            "Close Find Bar (Esc)",
                        )
                        .clicked()
                            || (resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)));
                        if close_pressed {
                            self.show_find = false;
                            self.find_result = None;
                            self.send_cmd(EngineCommand::ClearFind);
                        }
                    });
                });
            });
    }

    fn render_drawer(&mut self, ui: &mut egui::Ui) {
        let Some(active_tab) = self.drawer_tab else {
            return;
        };
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::Panel::right("browser_drawer")
            .resizable(true)
            .default_size(336.0)
            .min_size(280.0)
            .max_size(480.0)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar_bg)
                    .inner_margin(Margin::same(12))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (tab, icon, tip) in [
                        (DrawerTab::Bookmarks, Icon::Bookmark, "Bookmarks"),
                        (DrawerTab::History, Icon::History, "History"),
                        (DrawerTab::Downloads, Icon::Download, "Downloads"),
                        (DrawerTab::Addons, Icon::Extension, "Shields & Userscripts"),
                        (DrawerTab::Settings, Icon::Settings, "Settings"),
                    ] {
                        if icon_button(
                            ui,
                            vec2(28.0, 28.0),
                            icon,
                            true,
                            active_tab == tab,
                            p.accent,
                            p.text,
                            p.muted_text,
                            p.hover_bg,
                            tip,
                        )
                        .clicked()
                        {
                            self.drawer_tab = Some(tab);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            vec2(24.0, 24.0),
                            Icon::Close,
                            true,
                            false,
                            p.accent,
                            p.text,
                            p.muted_text,
                            p.hover_bg,
                            "Close sidebar",
                        )
                        .clicked()
                        {
                            self.drawer_tab = None;
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                match active_tab {
                    DrawerTab::Bookmarks => self.render_bookmarks_tab(ui, &p),
                    DrawerTab::History => self.render_history_tab(ui, &p),
                    DrawerTab::Downloads => self.render_downloads_tab(ui, &p),
                    DrawerTab::Addons => self.render_addons_tab(ui, &p),
                    DrawerTab::Settings => self.render_settings_tab(ui, &p),
                }
            });
    }

    fn render_bookmarks_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.heading("Bookmarks");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(self.can_bookmark_current(), egui::Button::new("+ Save Page"))
                    .clicked()
                {
                    self.toggle_current_bookmark();
                }
            });
        });

        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.bookmarks_filter)
                .hint_text("Filter bookmarks...")
                .desired_width(f32::INFINITY),
        );

        ui.horizontal(|ui| {
            if ui.small_button("JSON File...").clicked() {
                self.show_bookmark_io = !self.show_bookmark_io;
            }
            if let Some(status) = &self.bookmark_status {
                ui.label(RichText::new(status).size(11.0).color(p.muted_text));
            }
        });

        if self.show_bookmark_io {
            ui.add(
                egui::TextEdit::singleline(&mut self.bookmarks_path_input)
                    .hint_text("Path to bookmarks.json...")
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    let path = PathBuf::from(self.bookmarks_path_input.trim());
                    self.bookmark_status = match self.bookmarks.save_to_file(&path) {
                        Ok(()) => Some(format!("Saved to {}", path.display())),
                        Err(err) => Some(err.to_string()),
                    };
                }
                if ui.button("Load").clicked() {
                    let path = PathBuf::from(self.bookmarks_path_input.trim());
                    match BookmarkStore::load_from_file(&path) {
                        Ok(loaded) => {
                            let count = loaded.items.len();
                            self.bookmarks = loaded;
                            self.bookmark_status = Some(format!("Loaded {count} bookmark(s)"));
                        }
                        Err(err) => {
                            self.bookmark_status = Some(err.to_string());
                        }
                    }
                }
            });
        }

        ui.add_space(6.0);
        let filter = self.bookmarks_filter.trim().to_ascii_lowercase();
        let mut navigate_target: Option<String> = None;
        let mut open_new_tab_target: Option<String> = None;
        let mut delete_index: Option<usize> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut any_shown = false;
            for (idx, bm) in self.bookmarks.items.iter().enumerate() {
                if !filter.is_empty()
                    && !bm.title.to_ascii_lowercase().contains(&filter)
                    && !bm.url.to_ascii_lowercase().contains(&filter)
                {
                    continue;
                }
                any_shown = true;
                egui::Frame::new()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(truncate_label(&bm.title, 26)).size(12.5),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text(&bm.url)
                                .clicked()
                            {
                                navigate_target = Some(bm.url.clone());
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        vec2(20.0, 20.0),
                                        Icon::Trash,
                                        true,
                                        false,
                                        p.accent,
                                        p.text,
                                        p.muted_text,
                                        p.hover_bg,
                                        "Remove bookmark",
                                    )
                                    .clicked()
                                    {
                                        delete_index = Some(idx);
                                    }
                                    if icon_button(
                                        ui,
                                        vec2(20.0, 20.0),
                                        Icon::Plus,
                                        true,
                                        false,
                                        p.accent,
                                        p.text,
                                        p.muted_text,
                                        p.hover_bg,
                                        "Open in new tab",
                                    )
                                    .clicked()
                                    {
                                        open_new_tab_target = Some(bm.url.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }

            if !any_shown {
                render_empty_placeholder(
                    ui,
                    p,
                    Icon::Bookmark,
                    "No bookmarks yet",
                    "Click the star icon in the address bar to save your favorite pages.",
                );
            }
        });

        if let Some(url) = navigate_target {
            self.navigate_to_raw(&url);
        }
        if let Some(url) = open_new_tab_target {
            self.send_cmd(EngineCommand::NewTab(Some(url)));
        }
        if let Some(idx) = delete_index {
            self.bookmarks.remove_at(idx);
            let path = PathBuf::from(self.bookmarks_path_input.trim());
            let _ = self.bookmarks.save_to_file(&path);
        }
    }

    fn render_history_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.heading("History");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear").clicked() {
                    self.history.clear();
                    let _ = self.history.save_to_file(&self.options.history_file);
                }
            });
        });

        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.history_filter)
                .hint_text("Search browsing history...")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);

        let filter = self.history_filter.trim().to_ascii_lowercase();
        let mut navigate_target: Option<String> = None;
        let mut new_tab_target: Option<String> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut any_shown = false;
            for entry in &self.history.entries {
                if !filter.is_empty()
                    && !entry.title.to_ascii_lowercase().contains(&filter)
                    && !entry.url.to_ascii_lowercase().contains(&filter)
                {
                    continue;
                }
                any_shown = true;
                egui::Frame::new()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(truncate_label(&entry.title, 26))
                                                .size(12.5),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(&entry.url)
                                    .clicked()
                                {
                                    navigate_target = Some(entry.url.clone());
                                }
                                ui.label(
                                    RichText::new(truncate_label(&entry.url, 34))
                                        .size(10.5)
                                        .color(p.muted_text),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        vec2(20.0, 20.0),
                                        Icon::Plus,
                                        true,
                                        false,
                                        p.accent,
                                        p.text,
                                        p.muted_text,
                                        p.hover_bg,
                                        "Open in new tab",
                                    )
                                    .clicked()
                                    {
                                        new_tab_target = Some(entry.url.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }

            if !any_shown {
                render_empty_placeholder(
                    ui,
                    p,
                    Icon::History,
                    "No browsing history",
                    "Pages you visit in Borgor Browser will appear here.",
                );
            }
        });

        if let Some(url) = navigate_target {
            self.navigate_to_raw(&url);
        }
        if let Some(url) = new_tab_target {
            self.send_cmd(EngineCommand::NewTab(Some(url)));
        }
    }

    fn render_downloads_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.heading("Downloads");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear Finished").clicked() {
                    self.send_cmd(EngineCommand::ClearDownloads);
                }
            });
        });

        ui.label(
            RichText::new(format!("Saving to: {}", self.settings.download_dir.display()))
                .size(11.0)
                .color(p.muted_text),
        );
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.downloads.is_empty() {
                render_empty_placeholder(
                    ui,
                    p,
                    Icon::Download,
                    "No downloads yet",
                    "Files downloaded through borgor-net will show live progress here.",
                );
                return;
            }
            for item in &self.downloads {
                egui::Frame::new()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&item.filename).strong().size(12.5));
                        let status_line = if item.succeeded {
                            format!(
                                "Completed ({})",
                                format_bytes(item.total_bytes.max(item.current_bytes))
                            )
                        } else if item.error {
                            "Download failed".to_string()
                        } else if item.stopped {
                            "Stopped".to_string()
                        } else if item.total_bytes > 0 {
                            format!(
                                "{} / {}",
                                format_bytes(item.current_bytes),
                                format_bytes(item.total_bytes)
                            )
                        } else {
                            format!("Downloading ({})", format_bytes(item.current_bytes))
                        };
                        ui.label(RichText::new(status_line).size(11.0).color(p.muted_text));
                        if !item.succeeded && !item.error && item.total_bytes > 0 {
                            let frac =
                                (item.current_bytes as f32 / item.total_bytes as f32).clamp(0.0, 1.0);
                            ui.add(egui::ProgressBar::new(frac).desired_height(4.0));
                        }
                    });
                ui.add_space(4.0);
            }
        });
    }

    fn render_addons_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.heading("Shields & Userscripts");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Codecs").clicked() {
                    self.send_cmd(EngineCommand::NewTab(Some("borgor://codecs".to_string())));
                }
            });
        });

        ui.label(
            RichText::new("Built-in tracking shields and SpiderMonkey userscripts injected on page load.")
                .size(11.0)
                .color(p.muted_text),
        );
        ui.add_space(6.0);

        ui.add(
            egui::TextEdit::singleline(&mut self.userscript_name_input)
                .hint_text("Userscript name...")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::multiline(&mut self.userscript_code_input)
                .hint_text("console.log('Borgor userscript active');")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);
        if ui.button("Add SpiderMonkey Userscript").clicked()
            && !self.userscript_code_input.trim().is_empty()
        {
            let name = if self.userscript_name_input.trim().is_empty() {
                "Custom Userscript".to_string()
            } else {
                self.userscript_name_input.trim().to_string()
            };
            let script = self.userscript_code_input.trim().to_string();
            self.send_cmd(EngineCommand::AddUserscript { name, script });
            self.userscript_name_input.clear();
            self.userscript_code_input.clear();
            self.addon_status = Some("Added userscript (runs on next navigation/reload)".to_string());
        }

        if let Some(status) = &self.addon_status {
            ui.add_space(3.0);
            ui.label(RichText::new(status).size(11.0).color(p.accent));
        }

        ui.add_space(6.0);

        let mut toggle_action: Option<(String, bool)> = None;
        let mut remove_id: Option<String> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.addons.is_empty() {
                render_empty_placeholder(
                    ui,
                    p,
                    Icon::Extension,
                    "No scripts configured",
                    "Add a custom SpiderMonkey userscript above.",
                );
                return;
            }

            for addon in &self.addons {
                egui::Frame::new()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&addon.name).strong().size(12.5));
                            ui.label(
                                RichText::new(format!("v{}", addon.version))
                                    .size(11.0)
                                    .color(p.muted_text),
                            );
                            if addon.built_in {
                                ui.label(RichText::new("(Built-in)").size(10.5).color(p.accent));
                            }
                        });
                        if !addon.description.trim().is_empty() {
                            ui.label(
                                RichText::new(truncate_label(&addon.description, 84))
                                    .size(11.0)
                                    .color(p.muted_text),
                            );
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let mut enabled = addon.enabled;
                            if ui.checkbox(&mut enabled, "Enabled").changed() {
                                toggle_action = Some((addon.id.clone(), enabled));
                            }
                            if !addon.built_in {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_button(
                                            ui,
                                            vec2(20.0, 20.0),
                                            Icon::Trash,
                                            true,
                                            false,
                                            p.accent,
                                            p.text,
                                            p.muted_text,
                                            p.hover_bg,
                                            "Remove userscript",
                                        )
                                        .clicked()
                                        {
                                            remove_id = Some(addon.id.clone());
                                        }
                                    },
                                );
                            }
                        });
                    });
                ui.add_space(4.0);
            }
        });

        if let Some((id, enabled)) = toggle_action {
            self.send_cmd(EngineCommand::ToggleUserscript { id, enabled });
        }
        if let Some(id) = remove_id {
            self.send_cmd(EngineCommand::RemoveUserscript(id));
        }
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let ctx = ui.ctx().clone();
        ui.heading("Browser Settings");
        ui.add_space(6.0);

        let mut changed = false;

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new("Search & Startup").strong().size(12.5));
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Search engine:");
                egui::ComboBox::from_id_salt("search_engine_combo")
                    .selected_text(self.settings.search_engine.label())
                    .show_ui(ui, |ui| {
                        for engine in SearchEngine::ALL {
                            if ui
                                .selectable_value(
                                    &mut self.settings.search_engine,
                                    engine,
                                    engine.label(),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
            });

            ui.horizontal(|ui| {
                if ui
                    .radio_value(
                        &mut self.settings.startup_mode,
                        StartupMode::StartPage,
                        "Borgor Start Page",
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .radio_value(
                        &mut self.settings.startup_mode,
                        StartupMode::CustomHomepage,
                        "Custom URL",
                    )
                    .changed()
                {
                    changed = true;
                }
            });

            if self.settings.startup_mode == StartupMode::CustomHomepage {
                let hp_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.settings.custom_homepage)
                        .hint_text("https://example.com")
                        .desired_width(f32::INFINITY),
                );
                if hp_resp.lost_focus() {
                    changed = true;
                }
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("Appearance").strong().size(12.5));

            if ui
                .checkbox(&mut self.settings.dark_mode, "Dark mode (UI & web pages)")
                .changed()
            {
                apply_theme(&ctx, self.settings.dark_mode);
                changed = true;
            }

            ui.horizontal(|ui| {
                ui.label("Default zoom:");
                if ui.small_button("-").clicked() {
                    self.settings.default_zoom = (self.settings.default_zoom - 0.1).max(0.5);
                    self.zoom_factor = self.settings.default_zoom;
                    self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
                    changed = true;
                }
                ui.label(format!("{}%", (self.settings.default_zoom * 100.0).round() as i32));
                if ui.small_button("+").clicked() {
                    self.settings.default_zoom = (self.settings.default_zoom + 0.1).min(2.5);
                    self.zoom_factor = self.settings.default_zoom;
                    self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
                    changed = true;
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("Privacy & BorgorEngine").strong().size(12.5));

            if ui
                .checkbox(&mut self.settings.block_popups, "Block pop-up windows")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.settings.https_only_mode, "HTTPS-Only mode")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.settings.tracking_protection, "Tracking protection")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.settings.do_not_track, "Send Do Not Track header")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut self.settings.javascript_enabled, "Enable JavaScript (SpiderMonkey)")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut self.settings.software_render,
                    "Use CPU software renderer (restart to re-init GL)",
                )
                .changed()
            {
                changed = true;
            }

            ui.add_space(6.0);
            ui.label(RichText::new("Downloads directory:").size(11.5).color(p.muted_text));
            let dl_resp = ui.add(
                egui::TextEdit::singleline(&mut self.download_dir_input)
                    .hint_text("/home/user/Downloads")
                    .desired_width(f32::INFINITY),
            );
            if dl_resp.lost_focus() && !self.download_dir_input.trim().is_empty() {
                self.settings.download_dir = PathBuf::from(self.download_dir_input.trim());
                changed = true;
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            if ui.button("Clear History, Cookies & Cache").clicked() {
                self.history.clear();
                let _ = self.history.save_to_file(&self.options.history_file);
                self.send_cmd(EngineCommand::ClearBrowsingData);
            }
            ui.add_space(4.0);
            if ui.button("Open GStreamer Media Codecs Page").clicked() {
                self.send_cmd(EngineCommand::NewTab(Some("borgor://codecs".to_string())));
            }

            if let Some(status) = &self.settings_status {
                ui.add_space(6.0);
                ui.label(RichText::new(status).size(11.0).color(p.accent));
            }
        });

        if changed {
            self.save_settings_and_sync();
        }
    }

    fn render_devtools_panel(&mut self, ui: &mut egui::Ui) {
        if !self.devtools_open {
            return;
        }
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::Panel::bottom("devtools_panel")
            .resizable(true)
            .default_size(210.0)
            .min_size(140.0)
            .max_size(420.0)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar_bg)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("DevTools").strong().size(13.0));
                    ui.separator();
                    ui.selectable_value(&mut self.devtools_tab, DevToolsTab::Console, "Console");
                    ui.selectable_value(&mut self.devtools_tab, DevToolsTab::Dom, "DOM Inspector");
                    ui.selectable_value(&mut self.devtools_tab, DevToolsTab::Source, "Page Source");
                    if ui.small_button("borgor://codecs").clicked() {
                        self.send_cmd(EngineCommand::Navigate("borgor://codecs".to_string()));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            vec2(20.0, 20.0),
                            Icon::Close,
                            true,
                            false,
                            p.accent,
                            p.text,
                            p.muted_text,
                            p.hover_bg,
                            "Close DevTools (F12)",
                        )
                        .clicked()
                        {
                            self.devtools_open = false;
                        }
                    });
                });
                ui.separator();

                match self.devtools_tab {
                    DevToolsTab::Console => {
                        let available_h = (ui.available_height() - 32.0).max(60.0);
                        egui::ScrollArea::vertical()
                            .id_salt("devtools_console_scroll")
                            .max_height(available_h)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if self.console_logs.is_empty() {
                                    ui.label(
                                        RichText::new("SpiderMonkey console ready. Evaluate JS expressions below.")
                                            .size(11.5)
                                            .color(p.muted_text),
                                    );
                                }
                                for entry in &self.console_logs {
                                    let (tag, color) = match entry.level {
                                        ConsoleLevel::Log => ("[log]", p.text),
                                        ConsoleLevel::Info => ("[info]", p.accent),
                                        ConsoleLevel::Warn => ("[warn]", Color32::from_rgb(251, 191, 36)),
                                        ConsoleLevel::Error => ("[err]", Color32::from_rgb(248, 113, 113)),
                                    };
                                    ui.label(
                                        RichText::new(format!("{tag} {}", entry.message))
                                            .monospace()
                                            .size(11.5)
                                            .color(color),
                                    );
                                }
                            });
                        ui.horizontal(|ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.devtools_js_input)
                                    .id_salt("devtools_js_repl")
                                    .hint_text("Evaluate JS in SpiderMonkey (e.g. navigator.webdriver)...")
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width((ui.available_width() - 60.0).max(120.0)),
                            );
                            let submit = (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                                || ui.button("Run").clicked();
                            if submit && !self.devtools_js_input.trim().is_empty() {
                                let code = self.devtools_js_input.trim().to_string();
                                self.send_cmd(EngineCommand::EvalJs(code));
                                self.devtools_js_input.clear();
                                resp.request_focus();
                            }
                        });
                    }
                    DevToolsTab::Dom => {
                        egui::ScrollArea::vertical()
                            .id_salt("devtools_dom_scroll")
                            .show(ui, |ui| {
                                if let Some(snap) = &self.snapshot {
                                    for (depth, line) in &snap.dom_summary {
                                        let indent = "  ".repeat((*depth).min(12));
                                        ui.label(
                                            RichText::new(format!("{indent}{line}"))
                                                .monospace()
                                                .size(11.0)
                                                .color(p.text),
                                        );
                                    }
                                } else {
                                    ui.label(RichText::new("No DOM tree loaded yet.").color(p.muted_text));
                                }
                            });
                    }
                    DevToolsTab::Source => {
                        egui::ScrollArea::vertical()
                            .id_salt("devtools_source_scroll")
                            .show(ui, |ui| {
                                if let Some(snap) = &self.snapshot {
                                    ui.label(
                                        RichText::new(&snap.page_source)
                                            .monospace()
                                            .size(11.0)
                                            .color(p.text),
                                    );
                                } else {
                                    ui.label(RichText::new("No page source available.").color(p.muted_text));
                                }
                            });
                    }
                }
            });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui) {
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::Panel::bottom("status_bar")
            .exact_size(24.0)
            .frame(
                egui::Frame::new()
                    .fill(p.tab_strip_bg)
                    .inner_margin(Margin::symmetric(10, 4))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let render_mode = if self.webrender.is_some() {
                        "WebRender GPU"
                    } else {
                        "Software CPU"
                    };
                    ui.label(
                        RichText::new(format!("[{render_mode}] {}", self.engine_status))
                            .size(11.0)
                            .color(if self.last_error.is_some() {
                                Color32::from_rgb(248, 113, 113)
                            } else {
                                p.muted_text
                            }),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if self.devtools_open { "DevTools ▼" } else { "DevTools ▲" })
                                        .size(11.0)
                                        .color(if self.devtools_open { p.accent } else { p.muted_text }),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Toggle DevTools (F12)")
                            .clicked()
                        {
                            self.devtools_open = !self.devtools_open;
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::new(RichText::new("+").size(11.0)).frame(false))
                            .on_hover_text("Zoom in (Ctrl++)")
                            .clicked()
                        {
                            self.zoom_factor = (self.zoom_factor + 0.1).min(2.5);
                            self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
                        }
                        let zoom_pct = (self.zoom_factor * 100.0).round() as i32;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("{zoom_pct}%"))
                                        .size(11.0)
                                        .color(p.muted_text),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Reset zoom (Ctrl+0)")
                            .clicked()
                        {
                            self.zoom_factor = 1.0;
                            self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("-").size(11.0)).frame(false))
                            .on_hover_text("Zoom out (Ctrl+-)")
                            .clicked()
                        {
                            self.zoom_factor = (self.zoom_factor - 0.1).max(0.5);
                            self.send_cmd(EngineCommand::SetZoom(self.zoom_factor));
                        }

                        ui.separator();
                        ui.label(
                            RichText::new(format!("{} tab(s)", self.tabs.len().max(1)))
                                .size(11.0)
                                .color(p.muted_text),
                        );
                    });
                });
            });
    }

    fn render_viewport(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.viewport_bg).inner_margin(0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let ppp = ctx.pixels_per_point();
                let pw = (rect.width() * ppp).round().max(1.0) as u32;
                let ph = (rect.height() * ppp).round().max(1.0) as u32;

                if self.last_viewport_px != Some((pw, ph)) {
                    self.last_viewport_px = Some((pw, ph));
                    self.send_cmd(EngineCommand::Resize {
                        width: rect.width(),
                        height: rect.height(),
                    });
                }

                let Some(snap) = self.snapshot.clone() else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(24.0);
                            ui.heading("Borgor Browser · BorgorEngine");
                            ui.add_space(8.0);
                            ui.spinner();
                            ui.add_space(8.0);
                            ui.label(&self.engine_status);
                        });
                    });
                    return;
                };

                let needs_redraw =
                    self.last_rendered_gen != snap.generation || self.last_rendered_size != (pw, ph);

                if let Some(wr) = self.webrender.as_mut() {
                    wr.resize(pw, ph);
                    if needs_redraw {
                        wr.render_layout(
                            &snap.layout,
                            &snap.images,
                            &snap.svg_cache,
                            &snap.video_frames,
                            &snap.canvas_frames,
                            snap.scroll_x,
                            snap.scroll_y,
                            &snap.find_matches,
                            snap.active_find_index,
                            &snap.selection_rects,
                        );
                        self.last_rendered_gen = snap.generation;
                        self.last_rendered_size = (pw, ph);
                    }
                    wr.pump_frame();
                    let tex_id = *self
                        .wr_texture_id
                        .get_or_insert_with(|| frame.register_native_glow_texture(wr.color_texture()));
                    ui.painter().image(
                        tex_id,
                        rect,
                        Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0)),
                        Color32::WHITE,
                    );
                } else {
                    if needs_redraw || self.sw_texture.is_none() {
                        let rgba = render_to_rgba(
                            &snap.layout,
                            &snap.images,
                            &snap.svg_cache,
                            &snap.video_frames,
                            &snap.canvas_frames,
                            snap.scroll_x,
                            snap.scroll_y,
                            pw,
                            ph,
                            &snap.find_matches,
                            snap.active_find_index,
                            &snap.selection_rects,
                        );
                        let img = ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &rgba);
                        match &mut self.sw_texture {
                            Some(tex) => tex.set(img, TextureOptions::LINEAR),
                            None => {
                                self.sw_texture = Some(ctx.load_texture(
                                    "borgor_sw_viewport",
                                    img,
                                    TextureOptions::LINEAR,
                                ));
                            }
                        }
                        self.last_rendered_gen = snap.generation;
                        self.last_rendered_size = (pw, ph);
                    }
                    if let Some(tex) = &self.sw_texture {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                }

                // Interactive viewport pointer, wheel & keyboard forwarding
                let resp = ui.interact(
                    rect,
                    ui.scope_id().with("borgor_page_viewport"),
                    egui::Sense::click_and_drag(),
                );
                if snap.hover_href.is_some() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                } else if resp.dragged() {
                    ctx.set_cursor_icon(CursorIcon::Text);
                }

                if let Some(pos) = ctx.pointer_hover_pos()
                    && rect.contains(pos)
                {
                    let lx = pos.x - rect.min.x;
                    let ly = pos.y - rect.min.y;
                    let moved = self
                        .last_pointer_pos
                        .is_none_or(|(px, py)| (px - lx).abs() > 1.5 || (py - ly).abs() > 1.5);
                    if moved {
                        self.last_pointer_pos = Some((lx, ly));
                        self.send_cmd(EngineCommand::PointerMove { x: lx, y: ly });
                    }

                    let scroll = ctx.input(|i| i.smooth_scroll_delta);
                    if scroll.x.abs() > 0.1 || scroll.y.abs() > 0.1 {
                        self.send_cmd(EngineCommand::Scroll {
                            delta_x: -scroll.x,
                            delta_y: -scroll.y,
                        });
                    }
                }

                if resp.drag_started()
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    self.drag_select_start = Some((pos.x - rect.min.x, pos.y - rect.min.y));
                }
                if resp.dragged()
                    && let Some((x0, y0)) = self.drag_select_start
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    let x1 = pos.x - rect.min.x;
                    let y1 = pos.y - rect.min.y;
                    if (x1 - x0).abs() > 3.0 || (y1 - y0).abs() > 3.0 {
                        self.send_cmd(EngineCommand::SelectTextRange { x0, y0, x1, y1 });
                    }
                }
                if resp.drag_stopped() {
                    self.drag_select_start = None;
                }

                if resp.clicked() || resp.middle_clicked() {
                    self.drag_select_start = None;
                    ctx.memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                    self.address_focused = false;
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let lx = pos.x - rect.min.x;
                        let ly = pos.y - rect.min.y;
                        self.send_cmd(EngineCommand::PointerClick {
                            x: lx,
                            y: ly,
                            middle_button: resp.middle_clicked(),
                        });
                    }
                }

                if !ctx.egui_wants_keyboard_input()
                    && !self.request_address_focus
                    && !self.request_find_focus
                {
                    let mut typed = String::new();
                    let mut backspace = false;
                    let mut enter = false;
                    let mut scroll_y = 0.0f32;
                    let mut cycle_focus: Option<bool> = None;
                    ctx.input(|i| {
                        for ev in &i.events {
                            match ev {
                                egui::Event::Text(t) => typed.push_str(t),
                                egui::Event::Paste(pasted) => typed.push_str(pasted),
                                _ => {}
                            }
                        }
                        if i.key_pressed(Key::Tab) {
                            cycle_focus = Some(i.modifiers.shift);
                        }
                        if i.key_pressed(Key::Backspace) {
                            backspace = true;
                        }
                        if i.key_pressed(Key::Enter) {
                            enter = true;
                        }
                        if i.key_pressed(Key::PageDown) {
                            scroll_y += (rect.height() * 0.85).max(120.0);
                        }
                        if i.key_pressed(Key::PageUp) {
                            scroll_y -= (rect.height() * 0.85).max(120.0);
                        }
                        if i.key_pressed(Key::ArrowDown) {
                            scroll_y += 48.0;
                        }
                        if i.key_pressed(Key::ArrowUp) {
                            scroll_y -= 48.0;
                        }
                    });
                    if let Some(backwards) = cycle_focus {
                        self.send_cmd(EngineCommand::CycleFocus { backwards });
                    }
                    if !typed.is_empty() || backspace || enter {
                        self.send_cmd(EngineCommand::KeyInput {
                            text: typed,
                            backspace,
                            enter,
                        });
                    }
                    if scroll_y.abs() > 0.1 {
                        self.send_cmd(EngineCommand::Scroll {
                            delta_x: 0.0,
                            delta_y: scroll_y,
                        });
                    }
                }

                if !snap.video_frames.is_empty() {
                    let bar_rect = Rect::from_min_size(
                        Pos2::new(rect.max.x - 168.0, rect.min.y + 10.0),
                        vec2(156.0, 30.0),
                    );
                    ui.painter().rect_filled(bar_rect, CornerRadius::same(6), p.tab_strip_bg);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
                        ui.horizontal_centered(|ui| {
                            if ui.small_button("Play/Pause").clicked() {
                                self.send_cmd(EngineCommand::ToggleMediaPlay);
                            }
                            if ui.small_button("Mute").clicked() {
                                self.send_cmd(EngineCommand::ToggleMediaMute);
                            }
                        });
                    });
                }

                if let Some(href) = &snap.hover_href {
                    let pill_pos = Pos2::new(rect.min.x + 8.0, rect.max.y - 24.0);
                    let pill_rect = Rect::from_min_size(
                        pill_pos,
                        vec2(420.0_f32.min(rect.width() - 16.0), 20.0),
                    );
                    ui.painter().rect_filled(pill_rect, CornerRadius::same(4), p.tab_strip_bg);
                    ui.painter().text(
                        Pos2::new(pill_rect.min.x + 6.0, pill_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        truncate_label(href, 64),
                        FontId::proportional(11.0),
                        p.muted_text,
                    );
                }
            });
    }
}

impl eframe::App for BorgorBrowserApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_backend_events(ctx);
        if self.options.headless_check && self.headless_ready_frames >= 2 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        if !self.browser_fullscreen {
            self.render_tab_bar(ui);
            self.render_nav_bar(ui);
            self.render_progress_bar(ui);
            self.render_find_bar(ui);
            self.render_drawer(ui);
            self.render_status_bar(ui);
            self.render_devtools_panel(ui);
        }
        self.render_viewport(ui, frame);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(mut backend) = self.backend.take() {
            backend.shutdown();
        }
        if let Some(wr) = self.webrender.take() {
            if self.wr_texture_id.is_some() {
                wr.deinit_without_texture();
            } else {
                wr.deinit();
            }
        }
    }
}

struct Palette {
    tab_strip_bg: Color32,
    toolbar_bg: Color32,
    sidebar_bg: Color32,
    omnibox_bg: Color32,
    viewport_bg: Color32,
    active_tab_bg: Color32,
    inactive_tab_bg: Color32,
    tab_active_border: Color32,
    card_bg: Color32,
    hover_bg: Color32,
    border: Color32,
    text: Color32,
    muted_text: Color32,
    accent: Color32,
}

impl Palette {
    fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                tab_strip_bg: Color32::from_rgb(15, 20, 32),
                toolbar_bg: Color32::from_rgb(20, 26, 40),
                sidebar_bg: Color32::from_rgb(18, 24, 37),
                omnibox_bg: Color32::from_rgb(13, 18, 29),
                viewport_bg: Color32::from_rgb(11, 15, 25),
                active_tab_bg: Color32::from_rgb(31, 41, 63),
                inactive_tab_bg: Color32::TRANSPARENT,
                tab_active_border: Color32::from_rgb(56, 72, 104),
                card_bg: Color32::from_rgb(24, 31, 48),
                hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                border: Color32::from_rgb(39, 49, 71),
                text: Color32::from_rgb(241, 245, 249),
                muted_text: Color32::from_rgb(148, 163, 184),
                accent: Color32::from_rgb(56, 189, 248),
            }
        } else {
            Self {
                tab_strip_bg: Color32::from_rgb(229, 235, 243),
                toolbar_bg: Color32::from_rgb(248, 250, 253),
                sidebar_bg: Color32::from_rgb(243, 246, 251),
                omnibox_bg: Color32::from_rgb(236, 241, 248),
                viewport_bg: Color32::from_rgb(255, 255, 255),
                active_tab_bg: Color32::from_rgb(255, 255, 255),
                inactive_tab_bg: Color32::TRANSPARENT,
                tab_active_border: Color32::from_rgb(203, 213, 225),
                card_bg: Color32::from_rgb(255, 255, 255),
                hover_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 16),
                border: Color32::from_rgb(212, 220, 232),
                text: Color32::from_rgb(15, 23, 42),
                muted_text: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(2, 132, 199),
            }
        }
    }
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let p = Palette::for_mode(dark);
    visuals.window_fill = p.toolbar_bg;
    visuals.panel_fill = p.toolbar_bg;
    visuals.extreme_bg_color = p.omnibox_bg;
    visuals.widgets.noninteractive.bg_fill = p.toolbar_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.bg_fill = p.card_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.hovered.bg_fill = p.active_tab_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.selection.bg_fill = p.accent;
    ctx.set_visuals(visuals);
}

fn render_empty_placeholder(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    heading: &str,
    subtitle: &str,
) {
    ui.add_space(28.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
        paint_icon(ui.painter(), rect, icon, p.muted_text);
        ui.add_space(8.0);
        ui.label(RichText::new(heading).strong().size(13.5).color(p.text));
        ui.add_space(4.0);
        ui.label(RichText::new(subtitle).size(11.5).color(p.muted_text));
    });
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    let clean = text.trim();
    if clean.chars().count() <= max_chars {
        clean.to_string()
    } else {
        let mut out: String = clean.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
