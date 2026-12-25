use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, FontId, Key, Margin, RichText, Stroke, Vec2};
use raw_window_handle::HasWindowHandle as _;

use crate::bookmarks::BookmarkStore;
use crate::config::LaunchOptions;
use crate::gecko::{GeckoBackend, GeckoCommand, GeckoEvent, TabInfo};
use crate::url_util::{DEFAULT_HOME, normalize_input};
use crate::x11_embed::{PixelRect, X11Embedder, extract_x11_window_id};

pub struct BorgorBrowserApp {
    options: LaunchOptions,
    backend: Option<GeckoBackend>,
    embedder: Option<X11Embedder>,
    embed_error: Option<String>,

    gecko_pid: Option<u32>,
    gecko_version: String,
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

    dark_mode: bool,
    fullscreen: bool,
    show_bookmarks: bool,
    bookmarks: BookmarkStore,
    bookmarks_path_input: String,
    bookmark_status: Option<String>,
}

impl BorgorBrowserApp {
    pub fn new(cc: &eframe::CreationContext<'_>, options: LaunchOptions) -> Self {
        apply_theme(&cc.egui_ctx, options.dark_mode);

        let embedder = if options.embed_x11 {
            match cc.window_handle() {
                Ok(handle) => match extract_x11_window_id(handle.as_raw()) {
                    Some(parent_win) => match X11Embedder::connect(parent_win) {
                        Ok(emb) => Some(emb),
                        Err(err) => {
                            eprintln!("X11 embedding unavailable, falling back to external Gecko window: {err}");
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
                    bookmark_status = Some(format!(
                        "Loaded {} bookmark(s)",
                        loaded.items.len()
                    ));
                    bookmarks = loaded;
                }
                Err(err) => {
                    bookmark_status = Some(format!("Bookmark load error: {err}"));
                }
            }
        }

        let initial_url = options.initial_url.clone();
        let bookmarks_path_input = options.bookmarks_file.display().to_string();
        let dark_mode = options.dark_mode;

        let mut app = Self {
            options,
            backend: None,
            embedder,
            embed_error: None,
            gecko_pid: None,
            gecko_version: String::new(),
            engine_status: "Launching Gecko engine...".to_string(),
            last_error: None,
            tabs: Vec::new(),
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
            zoom_factor: 1.0,
            dark_mode,
            fullscreen: false,
            show_bookmarks: false,
            bookmarks,
            bookmarks_path_input,
            bookmark_status,
        };

        app.spawn_backend(&cc.egui_ctx);
        app
    }

    fn spawn_backend(&mut self, ctx: &egui::Context) {
        self.last_error = None;
        self.embed_error = None;
        self.gecko_pid = None;
        self.engine_status = "Starting Mozilla Gecko...".to_string();

        if let Some(mut old) = self.backend.take() {
            old.shutdown();
        }
        if self.options.embed_x11
            && let Some(emb) = self.embedder.as_mut()
            && emb.is_attached()
        {
            // Recreate embedder connection on retry so attachment state resets cleanly.
            self.embedder = None;
        }

        let wake_ctx = ctx.clone();
        let mut launch_opts = self.options.clone();
        launch_opts.dark_mode = self.dark_mode;
        launch_opts.initial_url = self.current_url.clone();
        let backend = GeckoBackend::spawn(launch_opts, Box::new(move || wake_ctx.request_repaint()));
        self.backend = Some(backend);
    }

    fn send_cmd(&self, cmd: GeckoCommand) {
        if let Some(backend) = &self.backend {
            backend.send(cmd);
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
                    tabs,
                } => {
                    self.gecko_pid = pid;
                    self.gecko_version = version.clone();
                    self.active_handle = active_handle;
                    self.tabs = tabs;
                    self.engine_status = format!("Gecko {version} ready");
                    self.is_loading = false;
                    self.load_started_at = None;
                    if let Some(tab) = self.tabs.iter().find(|t| t.handle == self.active_handle) {
                        self.current_url = tab.url.clone();
                        self.current_title = tab.title.clone();
                        if !self.address_focused && !self.current_url.is_empty() {
                            self.address_input = self.current_url.clone();
                        }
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
                        self.current_url = snapshot.url;
                    }
                    if !snapshot.title.is_empty() {
                        self.current_title = snapshot.title;
                    }
                    if (!self.address_focused && (url_changed || tab_changed))
                        && !self.current_url.is_empty()
                    {
                        self.address_input = self.current_url.clone();
                    }

                    if snapshot.is_loading && !self.is_loading {
                        self.load_started_at = Some(Instant::now());
                    } else if !snapshot.is_loading {
                        self.load_started_at = None;
                    }
                    self.is_loading = snapshot.is_loading;
                    self.can_go_back = snapshot.can_go_back;
                    self.can_go_forward = snapshot.can_go_forward;

                    self.engine_status = if self.is_loading {
                        format!("Loading {}...", self.current_url)
                    } else if self.gecko_version.is_empty() {
                        "Gecko ready".to_string()
                    } else {
                        format!("Gecko {}", self.gecko_version)
                    };

                    self.update_window_title(ctx);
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
                }
            }
        }
    }

    fn update_window_title(&self, ctx: &egui::Context) {
        let title = if self.current_title.trim().is_empty() {
            "Borgor Browser (Gecko)".to_string()
        } else {
            format!("{} - Borgor Browser", self.current_title.trim())
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    fn navigate_from_input(&mut self) {
        let normalized = normalize_input(&self.address_input);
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
        self.dark_mode = !self.dark_mode;
        apply_theme(ctx, self.dark_mode);
        self.send_cmd(GeckoCommand::SetDarkMode(self.dark_mode));
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    fn toggle_current_bookmark(&mut self) {
        if self.current_url.trim().is_empty() || self.current_url == "about:blank" {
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

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut trigger_new_tab = false;
        let mut trigger_close_tab = false;
        let mut trigger_focus_url = false;
        let mut trigger_reload = false;
        let mut trigger_back = false;
        let mut trigger_forward = false;
        let mut trigger_bookmark = false;
        let mut trigger_toggle_bookmarks = false;
        let mut trigger_fullscreen = false;
        let mut trigger_zoom_in = false;
        let mut trigger_zoom_out = false;
        let mut trigger_zoom_reset = false;

        ctx.input_mut(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let alt = i.modifiers.alt;

            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::T) {
                trigger_new_tab = true;
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::W) {
                trigger_close_tab = true;
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::L) {
                trigger_focus_url = true;
            }
            if (ctrl && i.consume_key(egui::Modifiers::CTRL, Key::R))
                || i.consume_key(egui::Modifiers::NONE, Key::F5)
            {
                trigger_reload = true;
            }
            if alt && i.consume_key(egui::Modifiers::ALT, Key::ArrowLeft) {
                trigger_back = true;
            }
            if alt && i.consume_key(egui::Modifiers::ALT, Key::ArrowRight) {
                trigger_forward = true;
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::D) {
                trigger_bookmark = true;
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::B) {
                trigger_toggle_bookmarks = true;
            }
            if i.consume_key(egui::Modifiers::NONE, Key::F11) {
                trigger_fullscreen = true;
            }
            if ctrl && (i.consume_key(egui::Modifiers::CTRL, Key::Equals) || i.consume_key(egui::Modifiers::CTRL, Key::Plus)) {
                trigger_zoom_in = true;
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Minus) {
                trigger_zoom_out = true;
            }
            if ctrl && i.consume_key(egui::Modifiers::CTRL, Key::Num0) {
                trigger_zoom_reset = true;
            }
        });

        if trigger_new_tab {
            self.send_cmd(GeckoCommand::NewTab(Some(DEFAULT_HOME.to_string())));
        }
        if trigger_close_tab && self.tabs.len() > 1 && !self.active_handle.is_empty() {
            self.send_cmd(GeckoCommand::CloseTab(self.active_handle.clone()));
        }
        if trigger_focus_url {
            self.request_address_focus = true;
            if let Some(emb) = &self.embedder {
                emb.focus_parent();
            }
        }
        if trigger_reload {
            self.is_loading = true;
            self.load_started_at = Some(Instant::now());
            self.send_cmd(GeckoCommand::Reload);
        }
        if trigger_back && self.can_go_back {
            self.send_cmd(GeckoCommand::Back);
        }
        if trigger_forward && self.can_go_forward {
            self.send_cmd(GeckoCommand::Forward);
        }
        if trigger_bookmark {
            self.toggle_current_bookmark();
        }
        if trigger_toggle_bookmarks {
            self.show_bookmarks = !self.show_bookmarks;
        }
        if trigger_fullscreen {
            self.toggle_fullscreen(ctx);
        }
        if trigger_zoom_in {
            self.zoom_factor = (self.zoom_factor + 0.1).min(2.5);
            self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
        }
        if trigger_zoom_out {
            self.zoom_factor = (self.zoom_factor - 0.1).max(0.5);
            self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
        }
        if trigger_zoom_reset {
            self.zoom_factor = 1.0;
            self.send_cmd(GeckoCommand::SetZoom(self.zoom_factor));
        }
    }

    fn render_tab_bar(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::for_mode(self.dark_mode);
        egui::Panel::top("tab_strip")
            .exact_size(36.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.tab_strip_bg)
                    .inner_margin(Margin::symmetric(8, 4))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("BORGOR")
                            .font(FontId::proportional(12.0))
                            .strong()
                            .color(palette.accent),
                    );
                    ui.separator();

                    egui::ScrollArea::horizontal()
                        .id_salt("tabs_scroll")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let tab_count = self.tabs.len();
                                let tabs_snapshot = self.tabs.clone();
                                for tab in tabs_snapshot {
                                    let is_active = tab.handle == self.active_handle;
                                    let display_title = truncate_label(&tab.title, 22);
                                    let bg = if is_active {
                                        palette.active_tab_bg
                                    } else {
                                        palette.inactive_tab_bg
                                    };
                                    let stroke = if is_active {
                                        Stroke::new(1.0, palette.accent)
                                    } else {
                                        Stroke::new(1.0, palette.border)
                                    };

                                    egui::Frame::new()
                                        .fill(bg)
                                        .stroke(stroke)
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let tab_resp = ui.add(
                                                    egui::Button::new(
                                                        RichText::new(display_title).size(12.5).color(
                                                            if is_active {
                                                                palette.text
                                                            } else {
                                                                palette.muted_text
                                                            },
                                                        ),
                                                    )
                                                    .frame(false),
                                                );
                                                if tab_resp.clicked() {
                                                    self.send_cmd(GeckoCommand::SwitchTab(
                                                        tab.handle.clone(),
                                                    ));
                                                }
                                                if tab_count > 1 {
                                                    let close_resp = ui.add(
                                                        egui::Button::new(
                                                            RichText::new("x")
                                                                .size(11.5)
                                                                .color(palette.muted_text),
                                                        )
                                                        .frame(false),
                                                    );
                                                    if close_resp.clicked() {
                                                        self.send_cmd(GeckoCommand::CloseTab(
                                                            tab.handle.clone(),
                                                        ));
                                                    }
                                                }
                                            });
                                        });
                                }

                                if ui
                                    .button(RichText::new("+").strong())
                                    .on_hover_text("New Tab (Ctrl+T)")
                                    .clicked()
                                {
                                    self.send_cmd(GeckoCommand::NewTab(Some(
                                        DEFAULT_HOME.to_string(),
                                    )));
                                }
                            });
                        });
                });
            });
    }

    fn render_nav_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let palette = Palette::for_mode(self.dark_mode);
        egui::Panel::top("nav_bar")
            .exact_size(42.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.toolbar_bg)
                    .inner_margin(Margin::symmetric(8, 6))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.can_go_back, egui::Button::new("<"))
                        .on_hover_text("Back (Alt+Left)")
                        .clicked()
                    {
                        self.send_cmd(GeckoCommand::Back);
                    }

                    if ui
                        .add_enabled(self.can_go_forward, egui::Button::new(">"))
                        .on_hover_text("Forward (Alt+Right)")
                        .clicked()
                    {
                        self.send_cmd(GeckoCommand::Forward);
                    }

                    if self.is_loading {
                        if ui
                            .button("Stop")
                            .on_hover_text("Stop loading")
                            .clicked()
                        {
                            self.send_cmd(GeckoCommand::Stop);
                            self.is_loading = false;
                            self.load_started_at = None;
                        }
                    } else if ui
                        .button("Reload")
                        .on_hover_text("Reload page (Ctrl+R / F5)")
                        .clicked()
                    {
                        self.is_loading = true;
                        self.load_started_at = Some(Instant::now());
                        self.send_cmd(GeckoCommand::Reload);
                    }

                    if ui
                        .button("Home")
                        .on_hover_text("Go to homepage")
                        .clicked()
                    {
                        self.address_input = DEFAULT_HOME.to_string();
                        self.navigate_from_input();
                    }

                    let right_controls_reserve = 278.0;
                    let url_width = (ui.available_width() - right_controls_reserve).max(140.0);

                    let mut url_output = egui::TextEdit::singleline(&mut self.address_input)
                        .id_salt("url_address_bar")
                        .hint_text("Enter URL or search query...")
                        .desired_width(url_width)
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
                        self.address_input = self.current_url.clone();
                        resp.surrender_focus();
                        self.address_focused = false;
                        if let Some(emb) = &self.embedder {
                            emb.focus_gecko();
                        }
                    }

                    let enter_submitted =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let go_clicked = ui.button("Go").clicked();
                    if enter_submitted || go_clicked {
                        if go_clicked {
                            resp.surrender_focus();
                        }
                        self.navigate_from_input();
                    }

                    ui.separator();

                    let is_bookmarked = self.bookmarks.contains_url(&self.current_url);
                    let bm_label = if is_bookmarked { "★" } else { "☆" };
                    if ui
                        .button(bm_label)
                        .on_hover_text("Toggle bookmark for current page (Ctrl+D)")
                        .clicked()
                    {
                        self.toggle_current_bookmark();
                    }

                    if ui
                        .selectable_label(self.show_bookmarks, "Bookmarks")
                        .on_hover_text("Toggle bookmarks sidebar (Ctrl+B)")
                        .clicked()
                    {
                        self.show_bookmarks = !self.show_bookmarks;
                    }

                    let theme_label = if self.dark_mode { "Light" } else { "Dark" };
                    if ui
                        .button(theme_label)
                        .on_hover_text("Toggle Dark / Light mode")
                        .clicked()
                    {
                        self.toggle_dark_mode(&ctx);
                    }

                    let fs_label = if self.fullscreen { "Window" } else { "Full" };
                    if ui
                        .button(fs_label)
                        .on_hover_text("Toggle Fullscreen (F11)")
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
        let palette = Palette::for_mode(self.dark_mode);
        let elapsed = self
            .load_started_at
            .map(|t| t.elapsed().as_secs_f32())
            .unwrap_or(0.0);
        // Smooth asymptotic loading bar up to 92% while page loads.
        let fraction = (1.0 - (-elapsed * 1.6).exp()).clamp(0.08, 0.92);

        egui::Panel::top("load_progress")
            .exact_size(4.0)
            .frame(egui::Frame::new().fill(palette.toolbar_bg).inner_margin(0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().rect_filled(rect, 0.0, palette.border);
                let mut fill_rect = rect;
                fill_rect.set_width(rect.width() * fraction);
                ui.painter().rect_filled(fill_rect, 0.0, palette.accent);
            });
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }

    fn render_bookmarks_sidebar(&mut self, ui: &mut egui::Ui) {
        if !self.show_bookmarks {
            return;
        }
        let palette = Palette::for_mode(self.dark_mode);
        egui::Panel::left("bookmarks_sidebar")
            .resizable(true)
            .default_size(260.0)
            .min_size(200.0)
            .max_size(420.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Bookmarks");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("+ Add").clicked() {
                            self.toggle_current_bookmark();
                        }
                    });
                });
                ui.separator();

                ui.label(
                    RichText::new("Bookmarks file:")
                        .size(11.5)
                        .color(palette.muted_text),
                );
                let path_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.bookmarks_path_input)
                        .desired_width(f32::INFINITY),
                );
                if (path_resp.clicked() || path_resp.gained_focus())
                    && let Some(emb) = &self.embedder
                {
                    emb.focus_parent();
                }
                ui.horizontal(|ui| {
                    if ui.button("Save JSON").clicked() {
                        let path = PathBuf::from(self.bookmarks_path_input.trim());
                        self.bookmark_status = match self.bookmarks.save_to_file(&path) {
                            Ok(()) => Some(format!("Saved to {}", path.display())),
                            Err(err) => Some(err.to_string()),
                        };
                    }
                    if ui.button("Load JSON").clicked() {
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

                if let Some(status) = &self.bookmark_status {
                    ui.label(
                        RichText::new(status)
                            .size(11.0)
                            .color(palette.muted_text),
                    );
                }

                ui.separator();

                let mut navigate_target: Option<String> = None;
                let mut open_new_tab_target: Option<String> = None;
                let mut delete_index: Option<usize> = None;

                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.bookmarks.items.is_empty() {
                        ui.label(
                            RichText::new("No bookmarks saved yet.\nClick ☆ in the toolbar or '+ Add' to save this page.")
                                .size(12.0)
                                .color(palette.muted_text),
                        );
                    }
                    for (idx, bm) in self.bookmarks.items.iter().enumerate() {
                        egui::Frame::new()
                            .fill(palette.inactive_tab_bg)
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let label = truncate_label(&bm.title, 26);
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new(label).size(12.5))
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
                                            if ui
                                                .small_button("x")
                                                .on_hover_text("Remove bookmark")
                                                .clicked()
                                            {
                                                delete_index = Some(idx);
                                            }
                                            if ui
                                                .small_button("+")
                                                .on_hover_text("Open in new tab")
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
                });

                if let Some(url) = navigate_target {
                    self.address_input = url;
                    self.navigate_from_input();
                }
                if let Some(url) = open_new_tab_target {
                    self.send_cmd(GeckoCommand::NewTab(Some(url)));
                }
                if let Some(idx) = delete_index {
                    self.bookmarks.remove_at(idx);
                    let path = PathBuf::from(self.bookmarks_path_input.trim());
                    let _ = self.bookmarks.save_to_file(&path);
                }
            });
    }

    fn render_status_bar(&self, ui: &mut egui::Ui) {
        let palette = Palette::for_mode(self.dark_mode);
        egui::Panel::bottom("status_bar")
            .exact_size(24.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.tab_strip_bg)
                    .inner_margin(Margin::symmetric(10, 4))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let embed_mode = if self.embedder.as_ref().is_some_and(X11Embedder::is_attached) {
                        "X11 Embedded"
                    } else if self.options.embed_x11 {
                        "Connecting Viewport"
                    } else {
                        "External Window"
                    };
                    ui.label(
                        RichText::new(format!("[{embed_mode}] {}", self.engine_status))
                            .size(11.5)
                            .color(if self.last_error.is_some() {
                                Color32::from_rgb(248, 113, 113)
                            } else {
                                palette.muted_text
                            }),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let zoom_pct = (self.zoom_factor * 100.0).round() as i32;
                        ui.label(
                            RichText::new(format!(
                                "{} tab(s) · {}%",
                                self.tabs.len().max(1),
                                zoom_pct
                            ))
                            .size(11.5)
                            .color(palette.muted_text),
                        );
                    });
                });
            });
    }

    fn render_viewport(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let palette = Palette::for_mode(self.dark_mode);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.viewport_bg).inner_margin(0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let ppp = ctx.pixels_per_point();
                let pixel_rect = PixelRect {
                    x: (rect.min.x * ppp).round() as i32,
                    y: (rect.min.y * ppp).round() as i32,
                    width: (rect.width() * ppp).round().max(1.0) as u32,
                    height: (rect.height() * ppp).round().max(1.0) as u32,
                };

                if let (Some(emb), Some(pid)) = (self.embedder.as_mut(), self.gecko_pid) {
                    if !emb.is_attached() {
                        match emb.try_attach(pid, pixel_rect) {
                            Ok(true) => {
                                self.embed_error = None;
                            }
                            Ok(false) => {
                                // Window may still be mapping; request another poll shortly.
                                ctx.request_repaint_after(Duration::from_millis(80));
                            }
                            Err(err) => {
                                self.embed_error = Some(err);
                            }
                        }
                    } else if let Err(err) = emb.sync_geometry(pixel_rect) {
                        self.embed_error = Some(err);
                    }
                }

                let is_embedded = self.embedder.as_ref().is_some_and(X11Embedder::is_attached);
                if !is_embedded {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(Vec2::new(0.0, 20.0).y);
                            ui.heading("Borgor Browser · Gecko Engine");
                            ui.add_space(8.0);
                            if let Some(err) = self.last_error.as_ref().or(self.embed_error.as_ref()) {
                                ui.label(
                                    RichText::new(err)
                                        .color(Color32::from_rgb(248, 113, 113)),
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_backend_events(&ctx);
        self.handle_shortcuts(&ctx);
        self.render_tab_bar(ui);
        self.render_nav_bar(ui);
        self.render_progress_bar(ui);
        self.render_bookmarks_sidebar(ui);
        self.render_status_bar(ui);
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
    viewport_bg: Color32,
    active_tab_bg: Color32,
    inactive_tab_bg: Color32,
    border: Color32,
    text: Color32,
    muted_text: Color32,
    accent: Color32,
}

impl Palette {
    fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                tab_strip_bg: Color32::from_rgb(15, 20, 30),
                toolbar_bg: Color32::from_rgb(23, 30, 44),
                sidebar_bg: Color32::from_rgb(19, 25, 37),
                viewport_bg: Color32::from_rgb(12, 16, 24),
                active_tab_bg: Color32::from_rgb(36, 46, 66),
                inactive_tab_bg: Color32::from_rgb(25, 32, 47),
                border: Color32::from_rgb(47, 58, 82),
                text: Color32::from_rgb(241, 245, 249),
                muted_text: Color32::from_rgb(148, 163, 184),
                accent: Color32::from_rgb(56, 189, 248),
            }
        } else {
            Self {
                tab_strip_bg: Color32::from_rgb(226, 232, 240),
                toolbar_bg: Color32::from_rgb(248, 250, 252),
                sidebar_bg: Color32::from_rgb(241, 245, 249),
                viewport_bg: Color32::from_rgb(255, 255, 255),
                active_tab_bg: Color32::from_rgb(255, 255, 255),
                inactive_tab_bg: Color32::from_rgb(235, 240, 247),
                border: Color32::from_rgb(203, 213, 225),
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
    visuals.extreme_bg_color = p.viewport_bg;
    visuals.widgets.noninteractive.bg_fill = p.toolbar_bg;
    visuals.widgets.inactive.bg_fill = p.inactive_tab_bg;
    visuals.widgets.hovered.bg_fill = p.active_tab_bg;
    visuals.selection.bg_fill = p.accent;
    ctx.set_visuals(visuals);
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
