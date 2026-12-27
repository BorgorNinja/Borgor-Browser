use std::collections::HashMap;
use std::fs;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use borgor_dom::{Document, NodeId, NodeKind};
use borgor_js::{JsEngineOwner, JsRuntimeOwner, JsSession};
use borgor_layout::{FindMatch, LayoutDocument, LayoutEngine};
use borgor_media::{MediaCodecSupport, MediaPlayer};
use borgor_net::{DEFAULT_USER_AGENT, DownloadItem, NetPolicy, NetworkClient};
use borgor_paint::{DecodedImage, decode_image_bytes, rasterize_svg_str};
use borgor_style::{StyleConfig, StyledDocument};
use url::Url;

pub use borgor_js::{ConsoleEntry, ConsoleLevel};
pub use borgor_net::DownloadItem as EngineDownloadItem;

#[derive(Debug, Clone)]
pub struct EngineSettings {
    pub home_url: String,
    pub dark_mode: bool,
    pub do_not_track: bool,
    pub https_only: bool,
    pub block_trackers: bool,
    pub download_dir: std::path::PathBuf,
    pub default_zoom: f64,
    pub start_page_url: String,
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            home_url: "borgor://newtab".to_string(),
            dark_mode: true,
            do_not_track: true,
            https_only: false,
            block_trackers: true,
            download_dir: std::env::temp_dir(),
            default_zoom: 1.0,
            start_page_url: "borgor://newtab".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TabInfo {
    pub handle: String,
    pub title: String,
    pub url: String,
    pub is_active: bool,
    pub is_loading: bool,
}

#[derive(Debug, Clone)]
pub struct FindResult {
    pub query: String,
    pub total: usize,
    pub current: usize,
}

#[derive(Debug, Clone)]
pub struct AddonInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub built_in: bool,
    pub script: String,
}

#[derive(Debug, Clone)]
pub struct EngineViewportSnapshot {
    pub generation: u64,
    pub layout: Arc<LayoutDocument>,
    pub images: Arc<HashMap<String, DecodedImage>>,
    pub svg_cache: Arc<HashMap<String, DecodedImage>>,
    pub video_frames: HashMap<NodeId, DecodedImage>,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub find_matches: Vec<FindMatch>,
    pub active_find_index: Option<usize>,
    pub hover_href: Option<String>,
    pub dom_summary: Vec<(usize, String)>,
    pub page_source: String,
}

#[derive(Debug, Clone)]
pub enum EngineCommand {
    Navigate(String),
    NewTab(Option<String>),
    CloseTab(String),
    SwitchTab(String),
    Back,
    Forward,
    Reload,
    HardReload,
    Stop,
    OpenHome,
    SetZoom(f64),
    SetDarkMode(bool),
    Resize { width: f32, height: f32 },
    PointerMove { x: f32, y: f32 },
    PointerClick { x: f32, y: f32, middle_button: bool },
    Scroll { delta_x: f32, delta_y: f32 },
    KeyInput { text: String, backspace: bool, enter: bool },
    FindInPage { query: String, case_sensitive: bool, backwards: bool },
    ClearFind,
    EvalJs(String),
    ApplySettings(EngineSettings),
    ClearBrowsingData,
    ClearDownloads,
    ToggleUserscript { id: String, enabled: bool },
    AddUserscript { name: String, script: String },
    RemoveUserscript(String),
    Shutdown,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum EngineEvent {
    Ready {
        engine_version: String,
        codec_summary: String,
        start_page_url: String,
    },
    StateSync {
        active_handle: String,
        url: String,
        title: String,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
        zoom_factor: f64,
        tabs: Vec<TabInfo>,
        snapshot: Option<EngineViewportSnapshot>,
        console_logs: Vec<ConsoleEntry>,
        status_text: String,
    },
    FindUpdated(Option<FindResult>),
    DownloadsUpdated(Vec<DownloadItem>),
    AddonsUpdated(Vec<AddonInfo>),
    DataCleared,
    Error(String),
    Exited(String),
}

pub struct EngineBackend {
    cmd_tx: Sender<EngineCommand>,
    evt_rx: Receiver<EngineEvent>,
    worker: Option<JoinHandle<()>>,
}

impl EngineBackend {
    pub fn spawn(
        settings: EngineSettings,
        initial_url: Option<String>,
        viewport_w: f32,
        viewport_h: f32,
        wake_cb: Box<dyn Fn() + Send>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();

        let worker = thread::Builder::new()
            .name("borgor-engine".to_string())
            .spawn(move || {
                run_engine_worker(
                    settings,
                    initial_url,
                    viewport_w.max(320.0),
                    viewport_h.max(240.0),
                    cmd_rx,
                    evt_tx,
                    wake_cb,
                );
            })
            .expect("failed spawning borgor-engine worker thread");

        Self {
            cmd_tx,
            evt_rx,
            worker: Some(worker),
        }
    }

    pub fn send(&self, cmd: EngineCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<EngineEvent> {
        self.evt_rx.try_recv().ok()
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for EngineBackend {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct TabSession {
    handle: String,
    url: String,
    title: String,
    raw_html: String,
    history: Vec<String>,
    history_idx: usize,
    is_loading: bool,
    zoom: f64,
    author_css: Vec<String>,
    images: Arc<HashMap<String, DecodedImage>>,
    image_sizes: HashMap<String, (f32, f32)>,
    svg_cache: Arc<HashMap<String, DecodedImage>>,
    video_frames: HashMap<NodeId, DecodedImage>,
    media_players: HashMap<NodeId, MediaPlayer>,
    js: Option<JsSession>,
    layout: Option<Arc<LayoutDocument>>,
    scroll_x: f32,
    scroll_y: f32,
    find_query: String,
    find_case: bool,
    find_matches: Vec<FindMatch>,
    active_find: Option<usize>,
    hover_node: Option<NodeId>,
    hover_href: Option<String>,
    focus_node: Option<NodeId>,
    generation: u64,
}

impl TabSession {
    fn new(handle: String, zoom: f64) -> Self {
        Self {
            handle,
            url: "about:blank".to_string(),
            title: "New Tab".to_string(),
            raw_html: String::new(),
            history: Vec::new(),
            history_idx: 0,
            is_loading: false,
            zoom,
            author_css: Vec::new(),
            images: Arc::new(HashMap::new()),
            image_sizes: HashMap::new(),
            svg_cache: Arc::new(HashMap::new()),
            video_frames: HashMap::new(),
            media_players: HashMap::new(),
            js: None,
            layout: None,
            scroll_x: 0.0,
            scroll_y: 0.0,
            find_query: String::new(),
            find_case: false,
            find_matches: Vec::new(),
            active_find: None,
            hover_node: None,
            hover_href: None,
            focus_node: None,
            generation: 0,
        }
    }

    fn can_go_back(&self) -> bool {
        self.history_idx > 0
    }

    fn can_go_forward(&self) -> bool {
        self.history_idx + 1 < self.history.len()
    }
}

struct EngineContext {
    js_engine: Option<JsEngineOwner>,
    js_runtime: Option<JsRuntimeOwner>,
    net: NetworkClient,
    layout_engine: LayoutEngine,
    codecs: MediaCodecSupport,
    settings: EngineSettings,
    viewport_w: f32,
    viewport_h: f32,
    tabs: Vec<TabSession>,
    active_tab_idx: usize,
    next_tab_seq: usize,
    userscripts: Vec<AddonInfo>,
}

fn default_userscripts() -> Vec<AddonInfo> {
    vec![
        AddonInfo {
            id: "borgor-privacy-shield".to_string(),
            name: "Borgor Tracker & Telemetry Shield".to_string(),
            version: "0.3.0".to_string(),
            description: "Blocks common analytics/beacon endpoints in borgor-net and strips tracking query tokens.".to_string(),
            enabled: true,
            built_in: true,
            script: "// Built-in network privacy guard".to_string(),
        },
        AddonInfo {
            id: "borgor-dark-contrast".to_string(),
            name: "Adaptive Dark Contrast Helper".to_string(),
            version: "0.3.0".to_string(),
            description: "Ensures prefers-color-scheme: dark pages maintain crisp foreground readability.".to_string(),
            enabled: false,
            built_in: true,
            script: r#"if (matchMedia("(prefers-color-scheme: dark)").matches && document.body) { document.body.setAttribute("data-borgor-dark", "1"); }"#.to_string(),
        },
    ]
}

fn run_engine_worker(
    settings: EngineSettings,
    initial_url: Option<String>,
    viewport_w: f32,
    viewport_h: f32,
    cmd_rx: Receiver<EngineCommand>,
    evt_tx: Sender<EngineEvent>,
    wake_cb: Box<dyn Fn() + Send>,
) {
    let emit = |evt: EngineEvent| {
        let _ = evt_tx.send(evt);
        wake_cb();
    };

    let js_engine = match JsEngineOwner::init() {
        Ok(e) => Some(e),
        Err(err) => {
            emit(EngineEvent::Error(err));
            None
        }
    };
    let js_runtime = js_engine
        .as_ref()
        .map(|e| JsRuntimeOwner::new(e.handle()));
    let codecs = MediaCodecSupport::probe();
    let policy = NetPolicy {
        https_only_mode: settings.https_only,
        do_not_track: settings.do_not_track,
        tracking_protection: settings.block_trackers,
        download_dir: settings.download_dir.clone(),
    };
    let net = NetworkClient::new(policy).unwrap_or_else(|_| NetworkClient::new(NetPolicy::default()).unwrap());

    let mut ctx = EngineContext {
        js_engine,
        js_runtime,
        net,
        layout_engine: LayoutEngine::new(),
        codecs: codecs.clone(),
        settings: settings.clone(),
        viewport_w,
        viewport_h,
        tabs: vec![TabSession::new("tab-1".to_string(), settings.default_zoom)],
        active_tab_idx: 0,
        next_tab_seq: 2,
        userscripts: default_userscripts(),
    };

    emit(EngineEvent::Ready {
        engine_version: "BorgorEngine 0.3 (Stylo+Taffy+Parley+WebRender+SpiderMonkey+GStreamer)".to_string(),
        codec_summary: codecs.summary(),
        start_page_url: settings.start_page_url.clone(),
    });
    emit(EngineEvent::AddonsUpdated(ctx.userscripts.clone()));

    let target = initial_url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| settings.home_url.clone());
    load_url_into_tab(&mut ctx, 0, &target, true);
    emit_sync(&ctx, &emit, "Ready");

    let mut last_tick = Instant::now();
    loop {
        match cmd_rx.recv_timeout(Duration::from_millis(16)) {
            Ok(EngineCommand::Shutdown) => {
                ctx.tabs.clear();
                drop(ctx.js_runtime.take());
                drop(ctx.js_engine.take());
                emit(EngineEvent::Exited("BorgorEngine stopped".to_string()));
                break;
            }
            Ok(cmd) => {
                handle_command(&mut ctx, cmd, &emit);
                while let Ok(next_cmd) = cmd_rx.try_recv() {
                    if matches!(next_cmd, EngineCommand::Shutdown) {
                        ctx.tabs.clear();
                        drop(ctx.js_runtime.take());
                        drop(ctx.js_engine.take());
                        emit(EngineEvent::Exited("BorgorEngine stopped".to_string()));
                        return;
                    }
                    handle_command(&mut ctx, next_cmd, &emit);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                ctx.tabs.clear();
                drop(ctx.js_runtime.take());
                drop(ctx.js_engine.take());
                break;
            }
        }

        if last_tick.elapsed() >= Duration::from_millis(16) {
            last_tick = Instant::now();
            pump_active_tab(&mut ctx, &emit);
        }
    }
}

fn handle_command(
    ctx: &mut EngineContext,
    cmd: EngineCommand,
    emit: &impl Fn(EngineEvent),
) {
    let idx = ctx.active_tab_idx.min(ctx.tabs.len().saturating_sub(1));
    match cmd {
        EngineCommand::Navigate(url) => {
            load_url_into_tab(ctx, idx, &url, true);
            emit_sync(ctx, emit, &format!("Loaded {url}"));
        }
        EngineCommand::OpenHome => {
            let home = ctx.settings.home_url.clone();
            load_url_into_tab(ctx, idx, &home, true);
            emit_sync(ctx, emit, "Loaded Home");
        }
        EngineCommand::NewTab(opt_url) => {
            let handle = format!("tab-{}", ctx.next_tab_seq);
            ctx.next_tab_seq += 1;
            ctx.tabs.push(TabSession::new(handle, ctx.settings.default_zoom));
            let new_idx = ctx.tabs.len() - 1;
            ctx.active_tab_idx = new_idx;
            let target = opt_url
                .filter(|u| !u.trim().is_empty())
                .unwrap_or_else(|| ctx.settings.start_page_url.clone());
            load_url_into_tab(ctx, new_idx, &target, true);
            emit_sync(ctx, emit, "Opened new tab");
        }
        EngineCommand::CloseTab(handle) => {
            if let Some(pos) = ctx.tabs.iter().position(|t| t.handle == handle) {
                if ctx.tabs.len() == 1 {
                    let home = ctx.settings.start_page_url.clone();
                    load_url_into_tab(ctx, 0, &home, true);
                } else {
                    ctx.tabs.remove(pos);
                    if ctx.active_tab_idx >= ctx.tabs.len() {
                        ctx.active_tab_idx = ctx.tabs.len() - 1;
                    }
                }
                emit_sync(ctx, emit, "Closed tab");
            }
        }
        EngineCommand::SwitchTab(handle) => {
            if let Some(pos) = ctx.tabs.iter().position(|t| t.handle == handle) {
                ctx.active_tab_idx = pos;
                relayout_tab(ctx, pos);
                emit_sync(ctx, emit, "Switched tab");
            }
        }
        EngineCommand::Back => {
            let tab = &mut ctx.tabs[idx];
            if tab.history_idx > 0 {
                tab.history_idx -= 1;
                let url = tab.history[tab.history_idx].clone();
                load_url_into_tab(ctx, idx, &url, false);
                emit_sync(ctx, emit, &format!("Back to {url}"));
            }
        }
        EngineCommand::Forward => {
            let tab = &mut ctx.tabs[idx];
            if tab.history_idx + 1 < tab.history.len() {
                tab.history_idx += 1;
                let url = tab.history[tab.history_idx].clone();
                load_url_into_tab(ctx, idx, &url, false);
                emit_sync(ctx, emit, &format!("Forward to {url}"));
            }
        }
        EngineCommand::Reload | EngineCommand::HardReload => {
            let url = ctx.tabs[idx].url.clone();
            if matches!(cmd, EngineCommand::HardReload) {
                ctx.net.clear_cache_and_reset();
            }
            load_url_into_tab(ctx, idx, &url, false);
            emit_sync(ctx, emit, "Reloaded");
        }
        EngineCommand::Stop => {
            ctx.tabs[idx].is_loading = false;
            emit_sync(ctx, emit, "Stopped");
        }
        EngineCommand::SetZoom(z) => {
            ctx.tabs[idx].zoom = z.clamp(0.4, 3.0);
            relayout_tab(ctx, idx);
            emit_sync(ctx, emit, &format!("Zoom {:.0}%", ctx.tabs[idx].zoom * 100.0));
        }
        EngineCommand::SetDarkMode(dark) => {
            ctx.settings.dark_mode = dark;
            relayout_tab(ctx, idx);
            emit_sync(ctx, emit, if dark { "Dark theme" } else { "Light theme" });
        }
        EngineCommand::Resize { width, height } => {
            let nw = width.max(200.0);
            let nh = height.max(150.0);
            if (ctx.viewport_w - nw).abs() > 1.0 || (ctx.viewport_h - nh).abs() > 1.0 {
                ctx.viewport_w = nw;
                ctx.viewport_h = nh;
                relayout_tab(ctx, idx);
                emit_sync(ctx, emit, "");
            }
        }
        EngineCommand::PointerMove { x, y } => {
            let tab = &mut ctx.tabs[idx];
            let zoom = tab.zoom as f32;
            let doc_x = (x / zoom) + tab.scroll_x;
            let doc_y = (y / zoom) + tab.scroll_y;
            let (new_hover, new_href) = if let Some(layout) = &tab.layout {
                if let Some(hit) = layout.hit_test(doc_x, doc_y) {
                    (Some(hit.node_id), hit.href.clone())
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };
            if new_hover != tab.hover_node || new_href != tab.hover_href {
                tab.hover_node = new_hover;
                tab.hover_href = new_href;
                emit_sync(ctx, emit, "");
            }
        }
        EngineCommand::PointerClick { x, y, middle_button } => {
            let (hit_node, hit_href, hit_tag) = {
                let tab = &ctx.tabs[idx];
                let zoom = tab.zoom as f32;
                let doc_x = (x / zoom) + tab.scroll_x;
                let doc_y = (y / zoom) + tab.scroll_y;
                if let Some(layout) = &tab.layout
                    && let Some(hit) = layout.hit_test(doc_x, doc_y)
                {
                    (Some(hit.node_id), hit.href.clone(), hit.interactive_tag.clone())
                } else {
                    (None, None, None)
                }
            };

            if let Some(href) = hit_href {
                if middle_button {
                    handle_command(ctx, EngineCommand::NewTab(Some(href)), emit);
                } else {
                    load_url_into_tab(ctx, idx, &href, true);
                    emit_sync(ctx, emit, &format!("Navigated to {href}"));
                }
                return;
            }

            if let Some(nid) = hit_node {
                let mut needs_relayout = false;
                {
                    let tab = &mut ctx.tabs[idx];
                    tab.focus_node = Some(nid);
                    if let Some(ref mut js) = tab.js {
                        let st_arc = js.state();
                        if let Ok(mut st) = st_arc.lock() {
                            st.doc.focused_node = Some(nid);
                            if hit_tag.as_deref() == Some("input") {
                                let is_toggle = st
                                    .doc
                                    .node(nid)
                                    .as_element()
                                    .and_then(|e| e.get_attr("type"))
                                    .is_some_and(|t| t == "checkbox" || t == "radio");
                                if is_toggle {
                                    st.doc.toggle_form_checked(nid);
                                }
                            }
                        }
                        js.dispatch_node_event(nid, "click");
                        needs_relayout = true;
                    }
                    if let Some(player) = tab.media_players.get_mut(&nid) {
                        if player.is_playing() {
                            player.pause();
                        } else {
                            player.play();
                        }
                    }
                }
                if needs_relayout {
                    relayout_tab(ctx, idx);
                    emit_sync(ctx, emit, "");
                }
            }
        }
        EngineCommand::Scroll { delta_x, delta_y } => {
            let tab = &mut ctx.tabs[idx];
            let next_x = tab.scroll_x + delta_x;
            let next_y = tab.scroll_y + delta_y;
            if let Some(layout) = &tab.layout {
                let (cx, cy) = layout.scroll_clamp(next_x, next_y);
                if (cx - tab.scroll_x).abs() > 0.1 || (cy - tab.scroll_y).abs() > 0.1 {
                    tab.scroll_x = cx;
                    tab.scroll_y = cy;
                    emit_sync(ctx, emit, "");
                }
            }
        }
        EngineCommand::KeyInput { text, backspace, enter } => {
            let mut submit_form = false;
            let mut changed = false;
            {
                let tab = &mut ctx.tabs[idx];
                if let (Some(nid), Some(js)) = (tab.focus_node, tab.js.as_mut()) {
                    let st_arc = js.state();
                    if let Ok(mut st) = st_arc.lock() {
                        let is_text_input = st
                            .doc
                            .node(nid)
                            .as_element()
                            .is_some_and(|e| e.tag_name == "input" || e.tag_name == "textarea");
                        if is_text_input {
                            let mut cur = st.doc.form_value(nid);
                            if backspace {
                                cur.pop();
                                changed = true;
                            }
                            if !text.is_empty() {
                                cur.push_str(&text);
                                changed = true;
                            }
                            if changed {
                                st.doc.set_form_value(nid, cur);
                            }
                            if enter {
                                submit_form = true;
                            }
                        }
                    }
                    if changed {
                        js.dispatch_node_event(nid, "input");
                    }
                    if submit_form {
                        js.dispatch_node_event(nid, "change");
                    }
                }
            }
            if changed {
                relayout_tab(ctx, idx);
                emit_sync(ctx, emit, "");
            }
        }
        EngineCommand::FindInPage { query, case_sensitive, backwards } => {
            let tab = &mut ctx.tabs[idx];
            let q_trimmed = query.trim().to_string();
            let same_query = tab.find_query == q_trimmed && tab.find_case == case_sensitive;
            if !same_query {
                tab.find_query = q_trimmed.clone();
                tab.find_case = case_sensitive;
                tab.find_matches = if let Some(layout) = &tab.layout {
                    if case_sensitive {
                        layout
                            .find_text_matches(&q_trimmed)
                            .into_iter()
                            .filter(|m| m.snippet.contains(&q_trimmed))
                            .collect()
                    } else {
                        layout.find_text_matches(&q_trimmed)
                    }
                } else {
                    Vec::new()
                };
                tab.active_find = if tab.find_matches.is_empty() {
                    None
                } else {
                    Some(0)
                };
            } else if !tab.find_matches.is_empty() {
                let total = tab.find_matches.len();
                let cur = tab.active_find.unwrap_or(0);
                let next = if backwards {
                    (cur + total - 1) % total
                } else {
                    (cur + 1) % total
                };
                tab.active_find = Some(next);
            }
            if let Some(ai) = tab.active_find
                && let Some(m) = tab.find_matches.get(ai)
                && let Some(layout) = &tab.layout
            {
                let target_y = (m.rect.y - layout.viewport_height * 0.35).max(0.0);
                let (cx, cy) = layout.scroll_clamp(tab.scroll_x, target_y);
                tab.scroll_x = cx;
                tab.scroll_y = cy;
            }
            let res = if tab.find_query.is_empty() {
                None
            } else {
                Some(FindResult {
                    query: tab.find_query.clone(),
                    total: tab.find_matches.len(),
                    current: tab.active_find.map(|i| i + 1).unwrap_or(0),
                })
            };
            emit(EngineEvent::FindUpdated(res));
            emit_sync(ctx, emit, "");
        }
        EngineCommand::ClearFind => {
            let tab = &mut ctx.tabs[idx];
            tab.find_query.clear();
            tab.find_matches.clear();
            tab.active_find = None;
            emit(EngineEvent::FindUpdated(None));
            emit_sync(ctx, emit, "");
        }
        EngineCommand::EvalJs(code) => {
            let mut nav = None;
            if let Some(ref mut js) = ctx.tabs[idx].js {
                let _ = js.evaluate(&code, "devtools://console");
                if let Ok(mut st) = js.state().lock() {
                    nav = st.pending_navigation.take();
                }
            }
            if let Some(target) = nav {
                load_url_into_tab(ctx, idx, &target, true);
            } else {
                relayout_tab(ctx, idx);
            }
            emit_sync(ctx, emit, "Evaluated JS in SpiderMonkey");
        }
        EngineCommand::ApplySettings(s) => {
            let theme_changed = ctx.settings.dark_mode != s.dark_mode;
            ctx.settings = s.clone();
            ctx.net.update_policy(NetPolicy {
                https_only_mode: s.https_only,
                do_not_track: s.do_not_track,
                tracking_protection: s.block_trackers,
                download_dir: s.download_dir,
            });
            if theme_changed {
                relayout_tab(ctx, idx);
            }
            emit_sync(ctx, emit, "Updated engine settings");
        }
        EngineCommand::ClearBrowsingData => {
            ctx.net.clear_cache_and_reset();
            emit(EngineEvent::DataCleared);
        }
        EngineCommand::ClearDownloads => {
            ctx.net.clear_finished_downloads();
            emit(EngineEvent::DownloadsUpdated(ctx.net.downloads()));
        }
        EngineCommand::ToggleUserscript { id, enabled } => {
            if let Some(u) = ctx.userscripts.iter_mut().find(|u| u.id == id) {
                u.enabled = enabled;
            }
            emit(EngineEvent::AddonsUpdated(ctx.userscripts.clone()));
        }
        EngineCommand::AddUserscript { name, script } => {
            let id = format!("user-{}", ctx.userscripts.len() + 1);
            ctx.userscripts.push(AddonInfo {
                id,
                name,
                version: "1.0.0".to_string(),
                description: "Custom SpiderMonkey userscript".to_string(),
                enabled: true,
                built_in: false,
                script,
            });
            emit(EngineEvent::AddonsUpdated(ctx.userscripts.clone()));
        }
        EngineCommand::RemoveUserscript(id) => {
            ctx.userscripts.retain(|u| u.id != id || u.built_in);
            emit(EngineEvent::AddonsUpdated(ctx.userscripts.clone()));
        }
        EngineCommand::Shutdown => {}
    }
}

fn pump_active_tab(ctx: &mut EngineContext, emit: &impl Fn(EngineEvent)) {
    let idx = ctx.active_tab_idx.min(ctx.tabs.len().saturating_sub(1));
    let mut dirty_dom = false;
    let mut dirty_video = false;
    let mut pending_nav = None;

    {
        let tab = &mut ctx.tabs[idx];
        if let Some(ref mut js) = tab.js {
            js.pump_due_timers();
            if let Ok(mut st) = js.state().lock() {
                if st.dom_dirty {
                    st.dom_dirty = false;
                    dirty_dom = true;
                }
                pending_nav = st.pending_navigation.take();
            }
        }
        for (&node_id, player) in &mut tab.media_players {
            if let Some(frame) = player.poll_events() {
                tab.video_frames.insert(
                    node_id,
                    DecodedImage {
                        width: frame.width,
                        height: frame.height,
                        rgba: frame.rgba,
                    },
                );
                dirty_video = true;
            }
        }
    }

    if let Some(target) = pending_nav {
        load_url_into_tab(ctx, idx, &target, true);
        emit_sync(ctx, emit, &format!("Navigated to {target}"));
        return;
    }

    if dirty_dom {
        relayout_tab(ctx, idx);
        emit_sync(ctx, emit, "");
    } else if dirty_video {
        ctx.tabs[idx].generation += 1;
        emit_sync(ctx, emit, "");
    }
}

fn load_url_into_tab(ctx: &mut EngineContext, idx: usize, raw_url: &str, push_history: bool) {
    let trimmed = raw_url.trim();
    let target = if trimmed.is_empty() {
        ctx.settings.start_page_url.clone()
    } else {
        trimmed.to_string()
    };

    let (resolved_url, html) = if target == "borgor://newtab"
        || target.ends_with("borgor_newtab.html") && !target.starts_with("http")
    {
        if let Some(file_path) = target.strip_prefix("file://")
            && let Ok(disk_html) = fs::read_to_string(file_path)
        {
            (target.clone(), disk_html)
        } else {
            ("borgor://newtab".to_string(), builtin_newtab_html(&ctx.codecs))
        }
    } else if target == "borgor://codecs" {
        ("borgor://codecs".to_string(), builtin_codecs_html(&ctx.codecs))
    } else if target == "about:blank" {
        ("about:blank".to_string(), "<!doctype html><html><head><title>Blank</title></head><body></body></html>".to_string())
    } else if let Some(path) = target.strip_prefix("file://") {
        match fs::read_to_string(path) {
            Ok(content) => (target.clone(), content),
            Err(err) => (
                target.clone(),
                error_page_html(&target, &format!("Failed reading local file: {err}")),
            ),
        }
    } else {
        let parsed = Url::parse(&target).ok();
        match parsed {
            Some(u) if matches!(u.scheme(), "http" | "https" | "data") => {
                match ctx.net.fetch(u.as_str(), false) {
                    Ok(res) => (res.final_url.clone(), res.as_text()),
                    Err(err) => (
                        u.to_string(),
                        error_page_html(u.as_str(), &err.to_string()),
                    ),
                }
            }
            _ => (
                target.clone(),
                error_page_html(&target, "Unsupported URL scheme"),
            ),
        }
    };

    let doc = Document::parse_html(&html, &resolved_url);
    let (inline_css, link_css_urls) = doc.collect_stylesheets();
    let mut author_css = inline_css;
    for css_url in link_css_urls.into_iter().take(12) {
        if let Ok(res) = ctx.net.fetch(&css_url, false) {
            author_css.push(res.as_text());
        }
    }

    // Fetch and decode <img> assets
    let mut images = HashMap::new();
    let mut image_sizes = HashMap::new();
    for img_url in doc.collect_image_urls().into_iter().take(32) {
        let bytes_opt = if let Some(p) = img_url.strip_prefix("file://") {
            fs::read(p).ok()
        } else {
            ctx.net.fetch(&img_url, false).ok().map(|r| r.bytes)
        };
        if let Some(bytes) = bytes_opt
            && let Some(decoded) = decode_image_bytes(&bytes)
        {
            image_sizes.insert(img_url.clone(), (decoded.width as f32, decoded.height as f32));
            images.insert(img_url, decoded);
        }
    }

    // Collect scripts before mutating JS session
    let scripts = doc.collect_scripts();
    let media_entries = doc.collect_media_urls();
    let initial_title = {
        let t = doc.title();
        if t.is_empty() {
            resolved_url.clone()
        } else {
            t
        }
    };

    let tab = &mut ctx.tabs[idx];
    tab.js = None;
    tab.media_players.clear();
    tab.video_frames.clear();
    tab.url = resolved_url.clone();
    tab.raw_html = html;
    tab.title = initial_title;
    tab.author_css = author_css;
    tab.images = Arc::new(images);
    tab.image_sizes = image_sizes;
    tab.svg_cache = Arc::new(HashMap::new());
    tab.scroll_x = 0.0;
    tab.scroll_y = 0.0;
    tab.find_query.clear();
    tab.find_matches.clear();
    tab.active_find = None;
    tab.focus_node = None;
    tab.hover_node = None;
    tab.hover_href = None;

    if push_history
        && tab.history.get(tab.history_idx).map(String::as_str) != Some(resolved_url.as_str())
    {
        if tab.history_idx + 1 < tab.history.len() {
            tab.history.truncate(tab.history_idx + 1);
        }
        tab.history.push(resolved_url.clone());
        tab.history_idx = tab.history.len().saturating_sub(1);
    }

    // Initialize SpiderMonkey session & run scripts
    if let Some(ref rt) = ctx.js_runtime {
        let vw = (ctx.viewport_w / tab.zoom as f32).max(200.0);
        let vh = (ctx.viewport_h / tab.zoom as f32).max(150.0);
        match JsSession::new(
            rt,
            doc,
            ctx.settings.dark_mode,
            vw,
            vh,
            DEFAULT_USER_AGENT,
        ) {
            Ok(mut session) => {
                for sc in scripts {
                    if let Some(src_url) = sc.src {
                        if let Ok(res) = ctx.net.fetch(&src_url, false) {
                            let _ = session.evaluate(&res.as_text(), &src_url);
                        }
                    } else if !sc.inline_code.trim().is_empty() {
                        let _ = session.evaluate(&sc.inline_code, &resolved_url);
                    }
                }
                for us in &ctx.userscripts {
                    if us.enabled && !us.script.trim().is_empty() {
                        let _ = session.evaluate(&us.script, &format!("userscript://{}", us.id));
                    }
                }
                session.fire_document_ready();
                session.pump_due_timers();
                tab.js = Some(session);
            }
            Err(_) => {
                tab.js = None;
            }
        }
    }

    // Start GStreamer media pipelines for <video> / <audio>
    for (nid, media_url, autoplay) in media_entries {
        if let Ok(player) = MediaPlayer::open_uri(&media_url, autoplay, false) {
            tab.media_players.insert(nid, player);
        }
    }

    relayout_tab(ctx, idx);
}

fn relayout_tab(ctx: &mut EngineContext, idx: usize) {
    let tab = &mut ctx.tabs[idx];
    let zoom = tab.zoom as f32;
    let vw = (ctx.viewport_w / zoom).max(200.0);
    let vh = (ctx.viewport_h / zoom).max(150.0);

    let (doc_snapshot, title_now) = if let Some(ref js) = tab.js {
        js.update_viewport(vw, vh, ctx.settings.dark_mode);
        let arc = js.state();
        let guard = arc.lock().unwrap();
        let t = guard.doc.title();
        (guard.doc.clone(), t)
    } else {
        (Document::parse_html(&tab.raw_html, &tab.url), tab.title.clone())
    };
    if !title_now.is_empty() {
        tab.title = title_now;
    }

    let css_refs: Vec<&str> = tab.author_css.iter().map(String::as_str).collect();
    let style_cfg = StyleConfig {
        viewport_width: vw,
        viewport_height: vh,
        device_pixel_ratio: 1.0,
        dark_mode: ctx.settings.dark_mode,
        active_node: None,
        hover_node: tab.hover_node,
        focus_node: tab.focus_node,
    };
    let styled = StyledDocument::compute(&doc_snapshot, &css_refs, &style_cfg);
    let layout = Arc::new(ctx.layout_engine.compute_layout(
        &doc_snapshot,
        &styled,
        &tab.image_sizes,
        vw,
        vh,
    ));

    // Pre-rasterize inline <svg> elements once per relayout
    let mut svgs = HashMap::new();
    for bx in &layout.boxes {
        if let borgor_layout::LayoutBoxKind::Svg { source } = &bx.kind
            && !svgs.contains_key(source)
            && let Some(decoded) = rasterize_svg_str(
                source,
                Some(bx.rect.width.round().max(1.0) as u32),
                Some(bx.rect.height.round().max(1.0) as u32),
            )
        {
            svgs.insert(source.clone(), decoded);
        }
    }
    tab.svg_cache = Arc::new(svgs);
    tab.layout = Some(layout);
    tab.generation += 1;
}

fn emit_sync(ctx: &EngineContext, emit: &impl Fn(EngineEvent), status: &str) {
    let idx = ctx.active_tab_idx.min(ctx.tabs.len().saturating_sub(1));
    let tab = &ctx.tabs[idx];
    let tabs = ctx
        .tabs
        .iter()
        .enumerate()
        .map(|(i, t)| TabInfo {
            handle: t.handle.clone(),
            title: t.title.clone(),
            url: t.url.clone(),
            is_active: i == idx,
            is_loading: t.is_loading,
        })
        .collect();

    let (console_logs, dom_summary) = if let Some(ref js) = tab.js {
        let arc = js.state();
        let guard = arc.lock().unwrap();
        (guard.console_logs.clone(), summarize_dom(&guard.doc))
    } else {
        (Vec::new(), Vec::new())
    };

    let snapshot = tab.layout.as_ref().map(|layout| EngineViewportSnapshot {
        generation: tab.generation,
        layout: layout.clone(),
        images: tab.images.clone(),
        svg_cache: tab.svg_cache.clone(),
        video_frames: tab.video_frames.clone(),
        scroll_x: tab.scroll_x,
        scroll_y: tab.scroll_y,
        find_matches: tab.find_matches.clone(),
        active_find_index: tab.active_find,
        hover_href: tab.hover_href.clone(),
        dom_summary,
        page_source: tab.raw_html.clone(),
    });

    emit(EngineEvent::StateSync {
        active_handle: tab.handle.clone(),
        url: tab.url.clone(),
        title: tab.title.clone(),
        is_loading: tab.is_loading,
        can_go_back: tab.can_go_back(),
        can_go_forward: tab.can_go_forward(),
        zoom_factor: tab.zoom,
        tabs,
        snapshot,
        console_logs,
        status_text: status.to_string(),
    });
}

fn summarize_dom(doc: &Document) -> Vec<(usize, String)> {
    let mut rows = Vec::new();
    fn visit(doc: &Document, nid: NodeId, depth: usize, out: &mut Vec<(usize, String)>) {
        if out.len() >= 180 {
            return;
        }
        match &doc.node(nid).kind {
            NodeKind::Element(el) => {
                let mut label = format!("<{}", el.tag_name);
                if let Some(id) = &el.id_attr {
                    label.push_str(&format!(" id=\"{id}\""));
                }
                if !el.classes.is_empty() {
                    label.push_str(&format!(" class=\"{}\"", el.classes.join(" ")));
                }
                label.push('>');
                out.push((depth, label));
            }
            NodeKind::Text(t) => {
                let trimmed = t.trim();
                if !trimmed.is_empty() {
                    let preview: String = trimmed.chars().take(64).collect();
                    out.push((depth, format!("\"{preview}\"")));
                }
            }
            _ => {}
        }
        for &cid in &doc.node(nid).children {
            visit(doc, cid, depth + 1, out);
        }
    }
    visit(doc, doc.root, 0, &mut rows);
    rows
}

fn builtin_newtab_html(codecs: &MediaCodecSupport) -> String {
    format!(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <title>New Tab · BorgorEngine</title>
  <style>
    body {{
      font-family: sans-serif;
      padding: 40px 32px;
      margin: 0;
    }}
    .hero {{
      max-width: 780px;
      margin: 0 auto;
      padding: 28px;
      border-radius: 14px;
      border: 1px solid #334155;
      background-color: #1a2232;
    }}
    h1 {{ margin-top: 0; font-size: 28px; color: #38bdf8; }}
    .sub {{ color: #94a3b8; margin-bottom: 20px; }}
    .grid {{ display: flex; flex-direction: row; gap: 14px; margin-top: 18px; }}
    .card {{
      flex: 1;
      padding: 14px;
      border-radius: 10px;
      border: 1px solid #334155;
      background-color: #0f172a;
    }}
    .card h3 {{ margin: 0 0 8px 0; font-size: 16px; color: #f8fafc; }}
    .pill {{ font-size: 13px; color: #cbd5e1; }}
    .links {{ margin-top: 18px; display: flex; gap: 16px; }}
  </style>
</head>
<body>
  <div class="hero">
    <h1>Borgor Browser · Native Rust Engine</h1>
    <p class="sub">Zero-Gecko custom browser stack: html5ever + Stylo + Taffy + Parley + WebRender + SpiderMonkey + GStreamer.</p>
    <div class="grid">
      <div class="card">
        <h3>DOM &amp; Layout</h3>
        <p class="pill">HTML5 TreeSink, Stylo CSS Cascade, Flexbox/Grid via Taffy, Unicode shaping via Parley.</p>
      </div>
      <div class="card">
        <h3>GPU &amp; Scripting</h3>
        <p class="pill">WebRender display lists + SpiderMonkey JS engine (navigator.webdriver = false).</p>
      </div>
      <div class="card">
        <h3>Media Codecs</h3>
        <p class="pill">{codecs}</p>
      </div>
    </div>
    <div class="links">
      <a href="https://example.com">Example.com</a>
      <a href="https://en.wikipedia.org">Wikipedia</a>
      <a href="borgor://codecs">Inspect Media Codecs</a>
    </div>
    <p id="js-check" class="sub" style="margin-top:16px;">Initializing JS runtime...</p>
  </div>
  <script>
    console.log("BorgorEngine New Tab JS active, webdriver=" + navigator.webdriver);
    var el = document.getElementById("js-check");
    if (el) {{ el.textContent = "SpiderMonkey Ready · navigator.webdriver === " + navigator.webdriver; }}
  </script>
</body>
</html>"##,
        codecs = codecs.summary()
    )
}

fn builtin_codecs_html(codecs: &MediaCodecSupport) -> String {
    format!(
        r##"<!doctype html>
<html>
<head><title>Borgor Media Codecs</title></head>
<body style="padding: 32px; font-family: sans-serif;">
  <h1>GStreamer Media Codec Capabilities</h1>
  <p>Live registry probe on this system:</p>
  <pre style="padding: 16px; border-radius: 8px;">{}</pre>
  <p><a href="borgor://newtab">Back to New Tab</a></p>
</body>
</html>"##,
        codecs.summary()
    )
}

fn error_page_html(url: &str, message: &str) -> String {
    format!(
        r##"<!doctype html>
<html>
<head><title>Page Load Error</title></head>
<body style="padding: 40px; font-family: sans-serif;">
  <h1>Unable to Load Page</h1>
  <p>URL: <code>{url}</code></p>
  <p style="color: #f87171;">{message}</p>
  <p><a href="borgor://newtab">Return to New Tab</a></p>
</body>
</html>"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boots_engine_renders_newtab_and_evaluates_js() {
        let mut backend = EngineBackend::spawn(
            EngineSettings::default(),
            Some("borgor://newtab".to_string()),
            1024.0,
            720.0,
            Box::new(|| {}),
        );

        let mut got_sync = None;
        for _ in 0..80 {
            while let Some(evt) = backend.try_recv() {
                if let EngineEvent::StateSync {
                    url,
                    title,
                    snapshot: Some(snap),
                    console_logs,
                    ..
                } = evt
                    && url == "borgor://newtab"
                    && !snap.layout.text_runs.is_empty()
                {
                    got_sync = Some((url, title, snap, console_logs));
                }
            }
            if got_sync.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }

        let (url, _title, snap, logs) = got_sync.expect("received StateSync for borgor://newtab");
        assert_eq!(url, "borgor://newtab");
        assert!(!snap.layout.boxes.is_empty());
        assert!(logs.iter().any(|l| l.message.contains("webdriver=false")));

        backend.send(EngineCommand::Navigate("borgor://codecs".to_string()));
        let mut got_codecs = false;
        for _ in 0..60 {
            while let Some(evt) = backend.try_recv() {
                if let EngineEvent::StateSync { url, snapshot: Some(snap), .. } = evt
                    && url == "borgor://codecs"
                    && !snap.layout.find_text_matches("H.264").is_empty()
                {
                    got_codecs = true;
                }
            }
            if got_codecs {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(got_codecs);

        backend.shutdown();
    }
}
