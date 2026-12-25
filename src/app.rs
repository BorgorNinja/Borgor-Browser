use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Key, Margin, RichText, Stroke, Vec2, vec2,
};
use raw_window_handle::HasWindowHandle as _;

use crate::bookmarks::BookmarkStore;
use crate::config::LaunchOptions;
use crate::gecko::{GeckoBackend, GeckoCommand, GeckoEvent, TabInfo};
use crate::history::HistoryStore;
use crate::icons::{Icon, icon_button, paint_icon};
use crate::gecko_ipc::{AddonInfo, DownloadItem, FindResult};
use crate::settings::{BrowserSettings, SearchEngine, StartupMode};
use crate::start_page::is_start_page_url;
use crate::url_util::normalize_with_engine;
use crate::x11_embed::{PixelRect, X11Embedder, extract_x11_window_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawerTab {
    Bookmarks,
    History,
    Downloads,
    Addons,
    Settings,
}

pub struct BorgorBrowserApp {
    options: LaunchOptions,
    settings: BrowserSettings,
    backend: Option<GeckoBackend>,
    embedder: Option<X11Embedder>,
    embed_error: Option<String>,

    gecko_pid: Option<u32>,
    gecko_version: String,
    start_page_url: String,
    engine_status: String,
    last_error: Option<String>,

    tabs: Vec<TabInfo>,
    closed_tabs: Vec<(String, String)>,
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

    browser_fullscreen: bool,
    dom_fullscreen: bool,
    os_fullscreen: bool,
    refocus_gecko_frames: u8,
    last_viewport_rect: Option<PixelRect>,
    drawer_tab: Option<DrawerTab>,

    // Bookmarks
    bookmarks: BookmarkStore,
    bookmarks_filter: String,
    bookmarks_path_input: String,
    bookmark_status: Option<String>,
    show_bookmark_io: bool,

    // History
    history: HistoryStore,
    history_filter: String,

    // Downloads
    downloads: Vec<DownloadItem>,

    // Add-ons
    addons: Vec<AddonInfo>,
    addon_install_input: String,
    addon_status: Option<String>,

    // Find in page
    show_find: bool,
    request_find_focus: bool,
    find_query: String,
    find_case_sensitive: bool,
    find_result: Option<FindResult>,

    // Settings feedback
    settings_status: Option<String>,
    download_dir_input: String,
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

        let embedder = if options.embed_x11 {
            match cc.window_handle() {
                Ok(handle) => match extract_x11_window_id(handle.as_raw()) {
                    Some(parent_win) => match X11Embedder::connect(parent_win) {
                        Ok(emb) => Some(emb),
                        Err(err) => {
                            eprintln!(
                                "X11 embedding unavailable, falling back to external Gecko window: {err}"
                            );
                            None
                        }
                    },
                    None => None,
                },
                Err(err) => {
                    eprintln!("Could not read window handle for X11 embedding: {err}");
                    None
                }
            }
        } else {
            None
        };

        let mut bookmarks = BookmarkStore::new();
        let mut bookmark_status = None;
        if options.bookmarks_file.exists() {
            match BookmarkStore::load_from_file(&options.bookmarks_file) {
                Ok(loaded) => {
                    bookmark_status = Some(format!("Loaded {} bookmark(s)", loaded.items.len()));
                    bookmarks = loaded;
                }
                Err(err) => {
                    bookmark_status = Some(format!("Bookmark load error: {err}"));
                }
            }
        }

        let history = HistoryStore::load_or_empty(&options.history_file);
        let initial_url = options.initial_url.clone().unwrap_or_default();
        let bookmarks_path_input = options.bookmarks_file.display().to_string();
        let download_dir_input = settings.download_dir.display().to_string();
        let default_zoom = settings.default_zoom;

        let mut app = Self {
            options,
            settings,
            backend: None,
            embedder,
            embed_error: None,
            gecko_pid: None,
            gecko_version: String::new(),
            start_page_url: String::new(),
            engine_status: "Starting Gecko engine...".to_string(),
            last_error: None,
            tabs: Vec::new(),
            closed_tabs: Vec::new(),
            active_handle: String::new(),
            current_url: initial_url.clone(),
            current_title: "Borgor Browser".to_string(),
            address_input: initial_url,
            address_focused: false,
            request_address_focus: false,
            is_loading: true,
            load_started_at: Some(Instant::now()),
            can_go_back: false,
            can_go_forward: false,
            zoom_factor: default_zoom,
            browser_fullscreen: false,
            dom_fullscreen: false,
            os_fullscreen: false,
            refocus_gecko_frames: 0,
            last_viewport_rect: None,
            drawer_tab: None,
            bookmarks,
            bookmarks_filter: String::new(),
            bookmarks_path_input,
            bookmark_status,
            show_bookmark_io: false,
            history,
            history_filter: String::new(),
            downloads: Vec::new(),
            addons: Vec::new(),
            addon_install_input: String::new(),
            addon_status: None,
            show_find: false,
            request_find_focus: false,
            find_query: String::new(),
            find_case_sensitive: false,
            find_result: None,
            settings_status: None,
            download_dir_input,
        };

        app.spawn_backend(&cc.egui_ctx);
        app
    }

    fn spawn_backend(&mut self, ctx: &egui::Context) {
        self.last_error = None;
        self.embed_error = None;
        self.gecko_pid = None;
        self.set_dom_fullscreen(ctx, false);
        self.engine_status = "Launching Mozilla Gecko...".to_string();

        if let Some(mut old) = self.backend.take() {
            old.shutdown();
        }
        if let Some(emb) = self.embedder.as_mut()
            && emb.is_attached()
        {
            emb.detach();
        }

        let wake_ctx = ctx.clone();
        let mut launch_opts = self.options.clone();
        launch_opts.embed_x11 = self.embedder.is_some();
        launch_opts.x11_parent_window = self.embedder.as_ref().map(X11Embedder::parent_window);
        launch_opts.x11_initial_rect = self
            .last_viewport_rect
            .map(|r| [r.x, r.y, r.width as i32, r.height as i32])
            .or(Some([0, 82, 1240, 714]));
        if !self.current_url.is_empty() && !is_start_page_url(&self.current_url) {
            launch_opts.initial_url = Some(self.current_url.clone());
        }
        let backend = GeckoBackend::spawn(
            launch_opts,
            self.settings.clone(),
            Box::new(move || wake_ctx.request_repaint()),
        );
        self.backend = Some(backend);
    }

    fn send_cmd(&self, cmd: GeckoCommand) {
        if let Some(backend) = &self.backend {
            backend.send(cmd);
        }
    }

    fn save_settings_and_sync(&mut self) {
        if let Err(err) = self.settings.save_to_file(&self.options.settings_file) {
            self.settings_status = Some(err);
        } else {
            self.settings_status = Some("Settings saved & applied to Gecko".to_string());
        }
        self.send_cmd(GeckoCommand::ApplySettings(self.settings.clone()));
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
            while let Ok(ev) = backend.event_rx.try_recv() {
                events.push(ev);
            }
        }

        for ev in events {
            match ev {
                GeckoEvent::Starting(msg) => {
                    self.engine_status = msg;
                }
                GeckoEvent::Ready {
                    pid,
                    version,
                    active_handle,
                    start_page_url,
                    tabs,
                } => {
                    self.gecko_pid = pid;
                    self.gecko_version = version.clone();
                    self.start_page_url = start_page_url;
                    self.active_handle = active_handle;
                    self.tabs = tabs;
                    self.engine_status = format!("Gecko {version} · Ready");
                    self.is_loading = false;
                    self.load_started_at = None;
                    if let Some(tab) = self.tabs.iter().find(|t| t.handle == self.active_handle) {
                        let url = tab.url.clone();
                        let title = tab.title.clone();
                        self.current_url = url.clone();
                        self.current_title = if is_start_page_url(&url) {
                            "New Tab".to_string()
                        } else {
                            title
                        };
                        self.sync_address_bar_for_url(&url);
                    }
                    self.update_window_title(ctx);
                }
                GeckoEvent::StateSync {
                    active_handle,
                    snapshot,
                    tabs,
                } => {
                    let tab_changed = self.active_handle != active_handle;
                    self.active_handle = active_handle;
                    self.tabs = tabs;

                    let url_changed = !snapshot.url.is_empty() && snapshot.url != self.current_url;
                    if !snapshot.url.is_empty() {
                        self.current_url = snapshot.url.clone();
                    }
                    if !snapshot.title.is_empty() {
                        self.current_title = if is_start_page_url(&self.current_url) {
                            "New Tab".to_string()
                        } else {
                            snapshot.title.clone()
                        };
                    }
                    if (url_changed || tab_changed) && !self.current_url.is_empty() {
                        let url_copy = self.current_url.clone();
                        self.sync_address_bar_for_url(&url_copy);
                    }

                    if !snapshot.is_loading
                        && self.history.record(&self.current_title, &self.current_url)
                    {
                        let _ = self.history.save_to_file(&self.options.history_file);
                    }

                    if snapshot.is_loading && !self.is_loading {
                        self.load_started_at = Some(Instant::now());
                    } else if !snapshot.is_loading {
                        self.load_started_at = None;
                    }
                    self.is_loading = snapshot.is_loading;
                    self.can_go_back = snapshot.can_go_back;
                    self.can_go_forward = snapshot.can_go_forward;
                    if !snapshot.dom_fullscreen && self.dom_fullscreen {
                        self.set_dom_fullscreen(ctx, false);
                    }

                    self.engine_status = if self.is_loading {
                        format!("Loading {}...", self.current_url)
                    } else if self.gecko_version.is_empty() {
                        "Gecko ready".to_string()
                    } else if !self.addons.is_empty() {
                        let active_count = self.addons.iter().filter(|a| a.active).count();
                        format!(
                            "Gecko {} · {} add-on(s) active",
                            self.gecko_version, active_count
                        )
                    } else {
                        format!("Gecko {}", self.gecko_version)
                    };

                    self.update_window_title(ctx);
                }
                GeckoEvent::DomFullscreen(active) => {
                    self.set_dom_fullscreen(ctx, active);
                }
                GeckoEvent::AddonsUpdated(addons) => {
                    self.addons = addons;
                }
                GeckoEvent::AddonMessage(msg) => {
                    self.addon_status = Some(msg);
                }
                GeckoEvent::DownloadsUpdated(downloads) => {
                    self.downloads = downloads;
                }
                GeckoEvent::FindUpdated(res) => {
                    self.find_result = Some(res);
                }
                GeckoEvent::DataCleared => {
                    self.settings_status =
                        Some("Cleared history, cookies, and Gecko cache".to_string());
                }
                GeckoEvent::Shortcut(action) => {
                    self.apply_shortcut_action(ctx, &action);
                }
                GeckoEvent::Error(err) => {
                    self.last_error = Some(err.clone());
                    self.engine_status = err;
                    self.is_loading = false;
                    self.load_started_at = None;
                }
                GeckoEvent::Exited(msg) => {
                    self.engine_status = msg.clone();
                    self.last_error = Some(msg);
                    self.is_loading = false;
                    self.load_started_at = None;
                    self.set_dom_fullscreen(ctx, false);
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
            self.send_cmd(GeckoCommand::OpenHome);
            return;
        }
        let normalized = normalize_with_engine(trimmed, self.settings.search_engine);
        self.address_input = normalized.clone();
        self.current_url = normalized.clone();
        self.address_focused = false;
        self.is_loading = true;
        self.load_started_at = Some(Instant::now());
        self.last_error = None;
        self.send_cmd(GeckoCommand::Navigate(normalized));
        if let Some(emb) = &self.embedder {
            emb.focus_gecko();
        }
    }

    fn toggle_dark_mode(&mut self, ctx: &egui::Context) {
        self.settings.dark_mode = !self.settings.dark_mode;
        apply_theme(ctx, self.settings.dark_mode);
        let _ = self.settings.save_to_file(&self.options.settings_file);
        self.send_cmd(GeckoCommand::SetDarkMode(self.settings.dark_mode));
    }

    fn sync_os_fullscreen(&mut self, ctx: &egui::Context) {
        let target = self.browser_fullscreen || self.dom_fullscreen;
        if self.os_fullscreen != target {
            self.os_fullscreen = target;
            self.refocus_gecko_frames = 4;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(target));
            ctx.request_repaint();
        }
    }

    fn set_dom_fullscreen(&mut self, ctx: &egui::Context, active: bool) {
        if self.dom_fullscreen == active {
            return;
        }
        self.dom_fullscreen = active;
        if active {
            if self.show_find {
                self.show_find = false;
                self.find_result = None;
                self.send_cmd(GeckoCommand::ClearFind);
            }
            self.drawer_tab = None;
            self.address_focused = false;
            self.request_address_focus = false;
            self.request_find_focus = false;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            self.refocus_gecko_frames = 4;
        }
        self.sync_os_fullscreen(ctx);
        ctx.request_repaint();
    }

    fn exit_dom_fullscreen(&mut self, ctx: &egui::Context) {
        let was_active = self.dom_fullscreen;
        self.set_dom_fullscreen(ctx, false);
        if was_active {
            self.send_cmd(GeckoCommand::ExitDomFullscreen);
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if self.dom_fullscreen {
            self.browser_fullscreen = false;
            self.exit_dom_fullscreen(ctx);
        } else {
            self.browser_fullscreen = !self.browser_fullscreen;
            self.sync_os_fullscreen(ctx);
        }
    }

    fn toggle_drawer(&mut self, tab: DrawerTab) {
        if self.drawer_tab == Some(tab) {
            self.drawer_tab = None;
        } else {
            self.drawer_tab = Some(tab);
            if tab == DrawerTab::Addons {
                self.send_cmd(GeckoCommand::RefreshAddons);
            }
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
        self.send_cmd(GeckoCommand::CloseTab(handle.to_string()));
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
            self.send_cmd(GeckoCommand::SwitchTab(tab.handle.clone()));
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
            self.send_cmd(GeckoCommand::SwitchTab(tab.handle.clone()));
        }
    }

    fn apply_shortcut_action(&mut self, ctx: &egui::Context, action: &str) {
        match action {
            "new_tab" => self.send_cmd(GeckoCommand::NewTab(None)),
            "close_tab" => {
                let handle = self.active_handle.clone();
                self.close_tab_with_history(&handle);
            }
            "reopen_tab" => {
                if let Some((_title, url)) = self.closed_tabs.pop() {
                    self.send_cmd(GeckoCommand::NewTab(Some(url)));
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
                if let Some(emb) = &self.embedder {
                    emb.focus_parent();
                }
            }
            "reload" => {
                self.is_loading = true;
                self.load_started_at = Some(Instant::now());
                self.send_cmd(GeckoCommand::Reload);
            }
            "hard_reload" => {
                self.is_loading = true;
                self.load_started_at = Some(Instant::now());
                self.send_cmd(GeckoCommand::HardReload);
            }
            "stop" => {
                if self.is_loading {
                    self.send_cmd(GeckoCommand::Stop);
                }
            }
            "back" => {
                if self.can_go_back {
                    self.send_cmd(GeckoCommand::Back);
                }
            }
            "forward" => {
                if self.can_go_forward {
                    self.send_cmd(GeckoCommand::Forward);
                }
            }
            "home" => {
                self.is_loading = true;
                self.load_started_at = Some(Instant::now());
                self.send_cmd(GeckoCommand::OpenHome);
            }
            "bookmark" => self.toggle_current_bookmark(),
            "find" => {
                self.show_find = true;
                self.request_find_focus = true;
                if let Some(emb) = &self.embedder {
                    emb.focus_parent();
                }
            }
            "find_next" => {
                if !self.show_find {
                    self.show_find = true;
                    self.request_find_focus = true;
                    if let Some(emb) = &self.embedder {
                        emb.focus_parent();
                    }
                } else if !self.find_query.is_empty() {
                    self.send_cmd(GeckoCommand::FindInPage {
                        query: self.find_query.clone(),
                        backwards: false,
                        case_sensitive: self.find_case_sensitive,
                        again: true,
                    });
                }
            }
            "find_prev" => {
                if !self.show_find {
                    self.show_find = true;
                    self.request_find_focus = true;
                    if let Some(emb) = &self.embedder {
                        emb.focus_parent();
                    }
                } else if !self.find_query.is_empty() {
                    self.send_cmd(GeckoCommand::FindInPage {
                        query: self.find_query.clone(),
                        backwards: true,
                        case_sensitive: self.find_case_sensitive,
                        again: true,
                    });
                }
            }
            "exit_dom_fullscreen" => {
                self.exit_dom_fullscreen(ctx);
            }
            "escape" => {
                if self.dom_fullscreen {
                    self.exit_dom_fullscreen(ctx);
                } else if self.show_find {
                    self.show_find = false;
                    self.find_result = None;
                    self.send_cmd(GeckoCommand::ClearFind);
                    if let Some(emb) = &self.embedder {
                        emb.focus_gecko();
                    }
                } else if self.drawer_tab.is_some() {
                    self.drawer_tab = None;
                    if let Some(emb) = &self.embedder {
                        emb.focus_gecko();
                    }
                } else if self.browser_fullscreen {
                    self.toggle_fullscreen(ctx);
                } else if self.is_loading {
                    self.send_cmd(GeckoCommand::Stop);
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
                self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
            }
            "zoom_out" => {
                self.zoom_factor = (self.zoom_factor - 0.1).max(0.5);
                self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
            }
            "zoom_reset" => {
                self.zoom_factor = 1.0;
                self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
            }
            "toggle_devtools" => self.send_cmd(GeckoCommand::ToggleDevTools),
            "view_source" => self.send_cmd(GeckoCommand::ViewSource),
            "print_page" => self.send_cmd(GeckoCommand::PrintPage),
            "save_page" => self.send_cmd(GeckoCommand::SavePage),
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut actions: Vec<&'static str> = Vec::new();
        let ctrl_shift = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;

        ctx.input_mut(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;

            if ctrl && shift && i.consume_key(ctrl_shift, Key::T) {
                actions.push("reopen_tab");
            } else if ctrl && (i.consume_key(egui::Modifiers::CTRL, Key::T) || i.consume_key(egui::Modifiers::CTRL, Key::N)) {
                actions.push("new_tab");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::W) {
                actions.push("close_tab");
            }
            if ctrl && shift && i.consume_key(ctrl_shift, Key::Tab) {
                actions.push("prev_tab");
            } else if ctrl && (i.consume_key(egui::Modifiers::CTRL, Key::Tab) || i.consume_key(egui::Modifiers::CTRL, Key::PageDown)) {
                actions.push("next_tab");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::PageUp) {
                actions.push("prev_tab");
            }

            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num1) {
                actions.push("tab_index_1");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num2) {
                actions.push("tab_index_2");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num3) {
                actions.push("tab_index_3");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num4) {
                actions.push("tab_index_4");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num5) {
                actions.push("tab_index_5");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num6) {
                actions.push("tab_index_6");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num7) {
                actions.push("tab_index_7");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num8) {
                actions.push("tab_index_8");
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num9) {
                actions.push("tab_index_last");
            }

            if (ctrl && i.consume_key(egui::Modifiers::CTRL, Key::L))
                || (alt && i.consume_key(egui::Modifiers::ALT, Key::D))
                || i.consume_key(egui::Modifiers::NONE, Key::F6)
            {
                actions.push("focus_url");
            }

            if (ctrl && shift && i.consume_key(ctrl_shift, Key::R))
                || (ctrl && i.consume_key(egui::Modifiers::CTRL, Key::F5))
                || (shift && i.consume_key(egui::Modifiers::SHIFT, Key::F5))
            {
                actions.push("hard_reload");
            } else if (ctrl && i.consume_key(egui::Modifiers::CTRL, Key::R))
                || i.consume_key(egui::Modifiers::NONE, Key::F5)
            {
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
            if (ctrl && shift && i.consume_key(ctrl_shift, Key::G))
                || (shift && i.consume_key(egui::Modifiers::SHIFT, Key::F3))
            {
                actions.push("find_prev");
            } else if (ctrl && i.consume_key(egui::Modifiers::CTRL, Key::G))
                || i.consume_key(egui::Modifiers::NONE, Key::F3)
            {
                actions.push("find_next");
            }

            if !ctrl && !alt && !shift && !self.address_focused && i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                actions.push("escape");
            }

            if (ctrl && i.consume_key(egui::Modifiers::CTRL, Key::B))
                || (ctrl && shift && i.consume_key(ctrl_shift, Key::O))
            {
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
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::P) {
                actions.push("print_page");
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::S) {
                actions.push("save_page");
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

                    // Minimal brand emblem pill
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
                                                    self.send_cmd(GeckoCommand::SwitchTab(
                                                        tab.handle.clone(),
                                                    ));
                                                    if let Some(emb) = &self.embedder {
                                                        emb.focus_gecko();
                                                    }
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
                                    self.send_cmd(GeckoCommand::NewTab(None));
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
                        self.send_cmd(GeckoCommand::Back);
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
                        self.send_cmd(GeckoCommand::Forward);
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
                            self.send_cmd(GeckoCommand::Stop);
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
                        self.send_cmd(GeckoCommand::Reload);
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
                        self.send_cmd(GeckoCommand::OpenHome);
                    }

                    ui.add_space(4.0);

                    // Modern rounded omnibox pill with inline lock/search icon, placeholder, clear & bookmark star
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
                                if (resp.clicked() || resp.gained_focus())
                                    && let Some(emb) = &self.embedder
                                {
                                    emb.focus_parent();
                                }
                                self.address_focused = resp.has_focus();

                                if resp.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                                    let url_copy = self.current_url.clone();
                                    self.address_focused = false;
                                    self.sync_address_bar_for_url(&url_copy);
                                    resp.surrender_focus();
                                    if let Some(emb) = &self.embedder {
                                        emb.focus_gecko();
                                    }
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
                            if let Some(emb) = &self.embedder {
                                emb.focus_parent();
                            }
                        } else {
                            self.send_cmd(GeckoCommand::ClearFind);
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

                    let active_addons = self.addons.iter().filter(|a| a.active).count();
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
                        "Firefox Add-ons / Extensions (Ctrl+Shift+A)",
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
                    if (resp.clicked() || resp.gained_focus())
                        && let Some(emb) = &self.embedder
                    {
                        emb.focus_parent();
                    }

                    let enter_pressed =
                        resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let submit = resp.changed() || enter_pressed;
                    if submit {
                        self.send_cmd(GeckoCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: false,
                            case_sensitive: self.find_case_sensitive,
                            again: enter_pressed && !resp.changed(),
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
                        self.send_cmd(GeckoCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: true,
                            case_sensitive: self.find_case_sensitive,
                            again: true,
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
                        self.send_cmd(GeckoCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: false,
                            case_sensitive: self.find_case_sensitive,
                            again: true,
                        });
                    }

                    if ui
                        .selectable_label(self.find_case_sensitive, "Aa")
                        .on_hover_text("Match case")
                        .clicked()
                    {
                        self.find_case_sensitive = !self.find_case_sensitive;
                        self.send_cmd(GeckoCommand::FindInPage {
                            query: self.find_query.clone(),
                            backwards: false,
                            case_sensitive: self.find_case_sensitive,
                            again: false,
                        });
                    }

                    if let Some(res) = &self.find_result
                        && !res.query.is_empty()
                    {
                        let label = if res.total_matches == 0 && !res.found {
                            "No matches".to_string()
                        } else {
                            format!("{} match(es)", res.total_matches)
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
                            self.send_cmd(GeckoCommand::ClearFind);
                            if let Some(emb) = &self.embedder {
                                emb.focus_gecko();
                            }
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
        egui::Panel::left("browser_drawer")
            .resizable(true)
            .default_size(310.0)
            .min_size(250.0)
            .max_size(460.0)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar_bg)
                    .inner_margin(Margin::same(12))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                // Header pill switcher
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (tab, icon, tip) in [
                        (DrawerTab::Bookmarks, Icon::Bookmark, "Bookmarks"),
                        (DrawerTab::History, Icon::History, "History"),
                        (DrawerTab::Downloads, Icon::Download, "Downloads"),
                        (DrawerTab::Addons, Icon::Extension, "Firefox Add-ons"),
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
                            if tab == DrawerTab::Addons {
                                self.send_cmd(GeckoCommand::RefreshAddons);
                            }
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
        let filter_resp = ui.add(
            egui::TextEdit::singleline(&mut self.bookmarks_filter)
                .hint_text("Filter bookmarks...")
                .desired_width(f32::INFINITY),
        );
        if (filter_resp.clicked() || filter_resp.gained_focus())
            && let Some(emb) = &self.embedder
        {
            emb.focus_parent();
        }

        ui.horizontal(|ui| {
            if ui.small_button("JSON File...").clicked() {
                self.show_bookmark_io = !self.show_bookmark_io;
            }
            if let Some(status) = &self.bookmark_status {
                ui.label(RichText::new(status).size(11.0).color(p.muted_text));
            }
        });

        if self.show_bookmark_io {
            let path_resp = ui.add(
                egui::TextEdit::singleline(&mut self.bookmarks_path_input)
                    .hint_text("Path to bookmarks.json...")
                    .desired_width(f32::INFINITY),
            );
            if (path_resp.clicked() || path_resp.gained_focus())
                && let Some(emb) = &self.embedder
            {
                emb.focus_parent();
            }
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
            self.send_cmd(GeckoCommand::NewTab(Some(url)));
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
        let filter_resp = ui.add(
            egui::TextEdit::singleline(&mut self.history_filter)
                .hint_text("Search browsing history...")
                .desired_width(f32::INFINITY),
        );
        if (filter_resp.clicked() || filter_resp.gained_focus())
            && let Some(emb) = &self.embedder
        {
            emb.focus_parent();
        }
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
            self.send_cmd(GeckoCommand::NewTab(Some(url)));
        }
    }

    fn render_downloads_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.heading("Downloads");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear Finished").clicked() {
                    self.send_cmd(GeckoCommand::ClearDownloads);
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
                    "Files downloaded through Gecko will show live progress here.",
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
                            format!("Completed ({})", format_bytes(item.total_bytes.max(item.current_bytes)))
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
            ui.heading("Firefox Add-ons");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Browse AMO").clicked() {
                    self.send_cmd(GeckoCommand::NewTab(Some(
                        "https://addons.mozilla.org/en-US/firefox/".to_string(),
                    )));
                }
            });
        });

        ui.label(
            RichText::new("Install signed AMO .xpi URLs or local .xpi / extension folders.")
                .size(11.0)
                .color(p.muted_text),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let input_resp = ui.add(
                egui::TextEdit::singleline(&mut self.addon_install_input)
                    .hint_text("Local .xpi path or https://...xpi URL")
                    .desired_width((ui.available_width() - 62.0).max(100.0)),
            );
            if (input_resp.clicked() || input_resp.gained_focus())
                && let Some(emb) = &self.embedder
            {
                emb.focus_parent();
            }
            let enter = input_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if (enter || ui.button("Install").clicked()) && !self.addon_install_input.trim().is_empty()
            {
                let target = self.addon_install_input.trim().to_string();
                self.addon_status = Some("Installing add-on...".to_string());
                self.send_cmd(GeckoCommand::InstallAddon(target));
            }
        });

        if let Some(status) = &self.addon_status {
            ui.add_space(3.0);
            ui.label(RichText::new(status).size(11.0).color(p.accent));
        }

        ui.add_space(6.0);

        let mut toggle_action: Option<(String, bool)> = None;
        let mut uninstall_id: Option<String> = None;
        let mut open_options: Option<String> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.addons.is_empty() {
                render_empty_placeholder(
                    ui,
                    p,
                    Icon::Extension,
                    "No Firefox add-ons installed",
                    "Click 'Browse AMO' to install extensions from addons.mozilla.org, or paste a local .xpi path above.",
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
                            if addon.temporary {
                                ui.label(
                                    RichText::new("(Session)")
                                        .size(10.5)
                                        .color(p.accent),
                                );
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
                            let mut enabled = addon.active;
                            if ui.checkbox(&mut enabled, "Enabled").changed() {
                                toggle_action = Some((addon.id.clone(), enabled));
                            }
                            if let Some(opt_url) = &addon.options_url
                                && !opt_url.is_empty()
                                && ui.small_button("Options").clicked()
                            {
                                open_options = Some(opt_url.clone());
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
                                        "Uninstall add-on",
                                    )
                                    .clicked()
                                    {
                                        uninstall_id = Some(addon.id.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
        });

        if let Some((id, enabled)) = toggle_action {
            self.send_cmd(GeckoCommand::SetAddonEnabled { id, enabled });
        }
        if let Some(id) = uninstall_id {
            self.send_cmd(GeckoCommand::UninstallAddon(id));
        }
        if let Some(url) = open_options {
            self.send_cmd(GeckoCommand::NewTab(Some(url)));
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
                if (hp_resp.clicked() || hp_resp.gained_focus())
                    && let Some(emb) = &self.embedder
                {
                    emb.focus_parent();
                }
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
                    self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
                    changed = true;
                }
                ui.label(format!("{}%", (self.settings.default_zoom * 100.0).round() as i32));
                if ui.small_button("+").clicked() {
                    self.settings.default_zoom = (self.settings.default_zoom + 0.1).min(2.5);
                    self.zoom_factor = self.settings.default_zoom;
                    self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
                    changed = true;
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("Privacy & Gecko Engine").strong().size(12.5));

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
                .checkbox(&mut self.settings.javascript_enabled, "Enable JavaScript")
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut self.settings.software_render,
                    "Force software WebRender (VM/Xvfb)",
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
            if (dl_resp.clicked() || dl_resp.gained_focus())
                && let Some(emb) = &self.embedder
            {
                emb.focus_parent();
            }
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
                self.send_cmd(GeckoCommand::ClearBrowsingData);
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
                    let embed_mode = if self.embedder.as_ref().is_some_and(X11Embedder::is_attached)
                    {
                        "X11 Embedded"
                    } else if self.options.embed_x11 {
                        "Connecting Viewport"
                    } else {
                        "External Window"
                    };
                    ui.label(
                        RichText::new(format!("[{embed_mode}] {}", self.engine_status))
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
                            .add(egui::Button::new(RichText::new("+").size(11.0)).frame(false))
                            .on_hover_text("Zoom in (Ctrl++)")
                            .clicked()
                        {
                            self.zoom_factor = (self.zoom_factor + 0.1).min(2.5);
                            self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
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
                            self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("-").size(11.0)).frame(false))
                            .on_hover_text("Zoom out (Ctrl+-)")
                            .clicked()
                        {
                            self.zoom_factor = (self.zoom_factor - 0.1).max(0.5);
                            self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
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

    fn render_viewport(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = Palette::for_mode(self.settings.dark_mode);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.viewport_bg).inner_margin(0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let ppp = ctx.pixels_per_point();
                let pixel_rect = PixelRect {
                    x: (rect.min.x * ppp).round() as i32,
                    y: (rect.min.y * ppp).round() as i32,
                    width: (rect.width() * ppp).round().max(1.0) as u32,
                    height: (rect.height() * ppp).round().max(1.0) as u32,
                };
                self.last_viewport_rect = Some(pixel_rect);

                if let (Some(emb), Some(pid)) = (self.embedder.as_mut(), self.gecko_pid) {
                    if !emb.is_attached() {
                        match emb.try_attach(pid, pixel_rect) {
                            Ok(true) => {
                                self.embed_error = None;
                                self.refocus_gecko_frames = 4;
                                let wants_kb = !self.dom_fullscreen
                                    && (ctx.egui_wants_keyboard_input()
                                        || self.request_address_focus
                                        || self.request_find_focus);
                                if !wants_kb {
                                    emb.focus_gecko();
                                }
                                ctx.request_repaint();
                            }
                            Ok(false) => {
                                ctx.request_repaint_after(Duration::from_millis(25));
                            }
                            Err(err) => {
                                self.embed_error = Some(err);
                            }
                        }
                    } else {
                        if let Err(err) = emb.sync_geometry(pixel_rect) {
                            self.embed_error = Some(err);
                        }
                        if emb.is_settling() {
                            ctx.request_repaint_after(Duration::from_millis(35));
                        }
                        let window_just_focused = ctx.input(|i| {
                            i.events
                                .iter()
                                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
                        });
                        let wants_kb = !self.dom_fullscreen
                            && (ctx.egui_wants_keyboard_input()
                                || self.request_address_focus
                                || self.request_find_focus);
                        emb.set_input_shield(wants_kb, pixel_rect);
                        if wants_kb {
                            self.refocus_gecko_frames = 0;
                            ctx.request_repaint_after(Duration::from_millis(12));
                        } else if window_just_focused || self.refocus_gecko_frames > 0 {
                            emb.focus_gecko();
                            if self.refocus_gecko_frames > 0 {
                                self.refocus_gecko_frames -= 1;
                                ctx.request_repaint_after(Duration::from_millis(30));
                            }
                        }
                    }
                }

                let is_embedded = self.embedder.as_ref().is_some_and(X11Embedder::is_attached);
                if !is_embedded {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(Vec2::new(0.0, 20.0).y);
                            ui.heading("Borgor Browser · Gecko Engine");
                            ui.add_space(8.0);
                            if let Some(err) = self.last_error.as_ref().or(self.embed_error.as_ref())
                            {
                                ui.label(
                                    RichText::new(err).color(Color32::from_rgb(248, 113, 113)),
                                );
                                ui.add_space(12.0);
                                if ui.button("Retry Gecko Launch").clicked() {
                                    self.spawn_backend(&ctx);
                                }
                            } else if self.options.embed_x11 {
                                ui.spinner();
                                ui.add_space(8.0);
                                ui.label(&self.engine_status);
                            } else {
                                ui.label("Gecko is running in external window mode (--no-embed).");
                            }
                        });
                    });
                }
            });
    }
}

impl eframe::App for BorgorBrowserApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(emb) = self.embedder.as_mut() {
            if emb.poll_shield_click() {
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                self.address_focused = false;
                self.request_address_focus = false;
                self.request_find_focus = false;
            } else if emb.has_shield_armed() {
                ctx.request_repaint_after(Duration::from_millis(12));
            }
        }
        self.poll_backend_events(ctx);

        if let (Some(emb), Some(pid)) = (self.embedder.as_mut(), self.gecko_pid)
            && !emb.is_attached()
        {
            let fallback_rect = self.last_viewport_rect.unwrap_or(PixelRect {
                x: 0,
                y: 82,
                width: 1240,
                height: 714,
            });
            match emb.try_attach(pid, fallback_rect) {
                Ok(true) => {
                    self.embed_error = None;
                    self.refocus_gecko_frames = 4;
                    if !ctx.egui_wants_keyboard_input()
                        && !self.request_address_focus
                        && !self.request_find_focus
                    {
                        emb.focus_gecko();
                    }
                    ctx.request_repaint();
                }
                Ok(false) => {
                    ctx.request_repaint_after(Duration::from_millis(25));
                }
                Err(err) => {
                    self.embed_error = Some(err);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        if !self.dom_fullscreen {
            self.render_tab_bar(ui);
            self.render_nav_bar(ui);
            self.render_progress_bar(ui);
            self.render_find_bar(ui);
            self.render_drawer(ui);
            self.render_status_bar(ui);
        }
        self.render_viewport(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(mut backend) = self.backend.take() {
            backend.shutdown();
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
                tab_strip_bg: Color32::from_rgb(12, 16, 26),
                toolbar_bg: Color32::from_rgb(20, 26, 40),
                sidebar_bg: Color32::from_rgb(17, 22, 34),
                omnibox_bg: Color32::from_rgb(12, 17, 28),
                viewport_bg: Color32::from_rgb(12, 16, 24),
                active_tab_bg: Color32::from_rgb(26, 34, 52),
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
