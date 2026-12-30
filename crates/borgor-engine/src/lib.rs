use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use borgor_dom::{Document, NodeId, NodeKind};
use borgor_js::{FetchCallback, JsEngineOwner, JsRuntimeOwner, JsSession, NodeLayoutMetric};
use borgor_layout::{FindMatch, LayoutDocument, LayoutEngine, LayoutRect};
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
    pub javascript_enabled: bool,
    pub block_popups: bool,
    pub download_dir: PathBuf,
    pub data_dir: Option<PathBuf>,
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
            javascript_enabled: true,
            block_popups: true,
            download_dir: std::env::temp_dir(),
            data_dir: None,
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
    pub canvas_frames: HashMap<NodeId, DecodedImage>,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub find_matches: Vec<FindMatch>,
    pub active_find_index: Option<usize>,
    pub selection_rects: Vec<LayoutRect>,
    pub selected_text: String,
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
    SelectTextRange { x0: f32, y0: f32, x1: f32, y1: f32 },
    ClearSelection,
    CycleFocus { backwards: bool },
    ToggleMediaPlay,
    ToggleMediaMute,
    SavePage(PathBuf),
    PrintToFile(PathBuf),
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
    external_css: Vec<(String, String)>,
    fetched_css_urls: HashSet<String>,
    csp_scripts: Option<Vec<String>>,
    executed_script_nodes: HashSet<NodeId>,
    fetched_scripts: HashMap<String, String>,
    images: Arc<HashMap<String, DecodedImage>>,
    image_sizes: HashMap<String, (f32, f32)>,
    failed_image_urls: HashSet<String>,
    svg_cache: Arc<HashMap<String, DecodedImage>>,
    video_frames: HashMap<NodeId, DecodedImage>,
    canvas_frames: HashMap<NodeId, DecodedImage>,
    media_players: HashMap<NodeId, MediaPlayer>,
    js: Option<JsSession>,
    layout: Option<Arc<LayoutDocument>>,
    scroll_x: f32,
    scroll_y: f32,
    find_query: String,
    find_case: bool,
    find_matches: Vec<FindMatch>,
    active_find: Option<usize>,
    selection_rects: Vec<LayoutRect>,
    selected_text: String,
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
            external_css: Vec::new(),
            fetched_css_urls: HashSet::new(),
            csp_scripts: None,
            executed_script_nodes: HashSet::new(),
            fetched_scripts: HashMap::new(),
            images: Arc::new(HashMap::new()),
            image_sizes: HashMap::new(),
            failed_image_urls: HashSet::new(),
            svg_cache: Arc::new(HashMap::new()),
            video_frames: HashMap::new(),
            canvas_frames: HashMap::new(),
            media_players: HashMap::new(),
            js: None,
            layout: None,
            scroll_x: 0.0,
            scroll_y: 0.0,
            find_query: String::new(),
            find_case: false,
            find_matches: Vec::new(),
            active_find: None,
            selection_rects: Vec::new(),
            selected_text: String::new(),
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
    loaded_font_urls: HashSet<String>,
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
        data_dir: settings.data_dir.clone(),
    };
    let net = NetworkClient::new(policy).unwrap_or_else(|_| NetworkClient::new(NetPolicy::default()).unwrap());

    let mut ctx = EngineContext {
        js_engine,
        js_runtime,
        net,
        layout_engine: LayoutEngine::new(),
        loaded_font_urls: HashSet::new(),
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
    load_url_into_tab(&mut ctx, 0, &target, true, &emit);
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
            load_url_into_tab(ctx, idx, &url, true, emit);
            emit_sync(ctx, emit, &format!("Loaded {url}"));
        }
        EngineCommand::OpenHome => {
            let home = ctx.settings.home_url.clone();
            load_url_into_tab(ctx, idx, &home, true, emit);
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
            load_url_into_tab(ctx, new_idx, &target, true, emit);
            emit_sync(ctx, emit, "Opened new tab");
        }
        EngineCommand::CloseTab(handle) => {
            if let Some(pos) = ctx.tabs.iter().position(|t| t.handle == handle) {
                if ctx.tabs.len() == 1 {
                    let home = ctx.settings.start_page_url.clone();
                    load_url_into_tab(ctx, 0, &home, true, emit);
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
                load_url_into_tab(ctx, idx, &url, false, emit);
                emit_sync(ctx, emit, &format!("Back to {url}"));
            }
        }
        EngineCommand::Forward => {
            let tab = &mut ctx.tabs[idx];
            if tab.history_idx + 1 < tab.history.len() {
                tab.history_idx += 1;
                let url = tab.history[tab.history_idx].clone();
                load_url_into_tab(ctx, idx, &url, false, emit);
                emit_sync(ctx, emit, &format!("Forward to {url}"));
            }
        }
        EngineCommand::Reload | EngineCommand::HardReload => {
            let url = ctx.tabs[idx].url.clone();
            if matches!(cmd, EngineCommand::HardReload) {
                ctx.net.clear_cache_and_reset();
            }
            load_url_into_tab(ctx, idx, &url, false, emit);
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
                    load_url_into_tab(ctx, idx, &href, true, emit);
                    emit_sync(ctx, emit, &format!("Navigated to {href}"));
                }
                return;
            }

            if let Some(nid) = hit_node {
                let mut needs_relayout = false;
                let mut submit_trigger = None;
                let mut select_cycled = false;
                {
                    let tab = &mut ctx.tabs[idx];
                    tab.focus_node = Some(nid);
                    tab.selection_rects.clear();
                    tab.selected_text.clear();
                    if let Some(ref mut js) = tab.js {
                        let st_arc = js.state();
                        if let Ok(mut st) = st_arc.lock() {
                            st.doc.focused_node = Some(nid);
                            if hit_tag.as_deref() == Some("input") {
                                let input_type = st
                                    .doc
                                    .node(nid)
                                    .as_element()
                                    .and_then(|e| e.get_attr("type"))
                                    .unwrap_or("text")
                                    .to_ascii_lowercase();
                                if input_type == "checkbox" || input_type == "radio" {
                                    st.doc.toggle_form_checked(nid);
                                } else if input_type == "submit" {
                                    submit_trigger = Some(nid);
                                }
                            } else if hit_tag.as_deref() == Some("select") {
                                let opts = st.doc.select_options(nid);
                                if !opts.is_empty() {
                                    let cur = st.doc.form_value(nid);
                                    let pos = opts.iter().position(|(v, _)| v == &cur).unwrap_or(0);
                                    let next_val = opts[(pos + 1) % opts.len()].0.clone();
                                    st.doc.set_form_value(nid, next_val);
                                    select_cycled = true;
                                }
                            } else if hit_tag.as_deref() == Some("button") {
                                let btn_type = st
                                    .doc
                                    .node(nid)
                                    .as_element()
                                    .and_then(|e| e.get_attr("type"))
                                    .unwrap_or("submit")
                                    .to_ascii_lowercase();
                                if btn_type == "submit" {
                                    submit_trigger = Some(nid);
                                }
                            }
                        }
                        js.dispatch_node_event(nid, "click");
                        if select_cycled {
                            js.dispatch_node_event(nid, "change");
                        }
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
                if let Some(trigger_nid) = submit_trigger
                    && submit_form_from_node(ctx, idx, trigger_nid, emit)
                {
                    emit_sync(ctx, emit, "Submitted form");
                    return;
                }
                if needs_relayout {
                    relayout_tab(ctx, idx);
                    emit_sync(ctx, emit, "");
                }
            } else {
                let tab = &mut ctx.tabs[idx];
                if !tab.selection_rects.is_empty() || !tab.selected_text.is_empty() {
                    tab.selection_rects.clear();
                    tab.selected_text.clear();
                    emit_sync(ctx, emit, "");
                }
            }
        }
        EngineCommand::SelectTextRange { x0, y0, x1, y1 } => {
            let tab = &mut ctx.tabs[idx];
            let zoom = tab.zoom as f32;
            let dx0 = (x0 / zoom) + tab.scroll_x;
            let dy0 = (y0 / zoom) + tab.scroll_y;
            let dx1 = (x1 / zoom) + tab.scroll_x;
            let dy1 = (y1 / zoom) + tab.scroll_y;
            if let Some(layout) = &tab.layout {
                let (txt, rects) = layout.extract_text_range(dx0, dy0, dx1, dy1);
                if txt != tab.selected_text || rects.len() != tab.selection_rects.len() {
                    tab.selected_text = txt;
                    tab.selection_rects = rects;
                    emit_sync(ctx, emit, "");
                }
            }
        }
        EngineCommand::ClearSelection => {
            let tab = &mut ctx.tabs[idx];
            if !tab.selected_text.is_empty() || !tab.selection_rects.is_empty() {
                tab.selected_text.clear();
                tab.selection_rects.clear();
                emit_sync(ctx, emit, "");
            }
        }
        EngineCommand::CycleFocus { backwards } => {
            let mut changed = false;
            {
                let tab = &mut ctx.tabs[idx];
                if let Some(ref mut js) = tab.js {
                    let st_arc = js.state();
                    if let Ok(mut st) = st_arc.lock() {
                        let nodes = st.doc.collect_focusable_nodes();
                        if !nodes.is_empty() {
                            let next = if let Some(cur) = tab.focus_node
                                && let Some(pos) = nodes.iter().position(|&id| id == cur)
                            {
                                if backwards {
                                    nodes[(pos + nodes.len() - 1) % nodes.len()]
                                } else {
                                    nodes[(pos + 1) % nodes.len()]
                                }
                            } else if backwards {
                                *nodes.last().unwrap()
                            } else {
                                nodes[0]
                            };
                            tab.focus_node = Some(next);
                            st.doc.focused_node = Some(next);
                            if let Some(layout) = &tab.layout
                                && let Some(bx) = layout.boxes.iter().find(|b| b.node_id == next)
                            {
                                let target_y = (bx.rect.y - layout.viewport_height * 0.35).max(0.0);
                                let (cx, cy) = layout.scroll_clamp(tab.scroll_x, target_y);
                                tab.scroll_x = cx;
                                tab.scroll_y = cy;
                            }
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                relayout_tab(ctx, idx);
                emit_sync(ctx, emit, "");
            }
        }
        EngineCommand::ToggleMediaPlay => {
            let tab = &mut ctx.tabs[idx];
            let mut label = String::new();
            for player in tab.media_players.values_mut() {
                if player.is_playing() {
                    player.pause();
                    label = "Media paused".to_string();
                } else {
                    player.play();
                    label = "Media playing".to_string();
                }
            }
            if !label.is_empty() {
                emit_sync(ctx, emit, &label);
            }
        }
        EngineCommand::ToggleMediaMute => {
            let tab = &mut ctx.tabs[idx];
            let mut label = String::new();
            for player in tab.media_players.values_mut() {
                let next_muted = !player.is_muted();
                player.set_muted(next_muted);
                label = if next_muted {
                    "Media muted".to_string()
                } else {
                    "Media unmuted".to_string()
                };
            }
            if !label.is_empty() {
                emit_sync(ctx, emit, &label);
            }
        }
        EngineCommand::SavePage(path) => {
            let tab = &ctx.tabs[idx];
            let content = if let Some(ref js) = tab.js
                && let Ok(st) = js.state().lock()
            {
                st.doc.outer_html(st.doc.root)
            } else {
                tab.raw_html.clone()
            };
            match fs::write(&path, content) {
                Ok(_) => emit_sync(ctx, emit, &format!("Saved page to {}", path.display())),
                Err(e) => emit(EngineEvent::Error(format!("Failed saving page: {e}"))),
            }
        }
        EngineCommand::PrintToFile(path) => {
            let tab = &ctx.tabs[idx];
            let mut printable = String::new();
            printable.push_str(&format!(
                "<!doctype html><html><head><meta charset=\"utf-8\"><title>{} - Print</title><style>body{{font-family:sans-serif;max-width:860px;margin:24px auto;line-height:1.5;color:#111}}header{{border-bottom:1px solid #ccc;margin-bottom:18px;padding-bottom:8px}}</style></head><body>\n",
                tab.title
            ));
            printable.push_str(&format!(
                "<header><h1>{}</h1><div>Source: {}</div></header>\n",
                tab.title, tab.url
            ));
            if let Some(ref layout) = tab.layout {
                for run in &layout.text_runs {
                    if !run.text.trim().is_empty() {
                        printable.push_str(&format!("<p>{}</p>\n", run.text));
                    }
                }
            }
            printable.push_str("</body></html>");
            match fs::write(&path, printable) {
                Ok(_) => emit_sync(
                    ctx,
                    emit,
                    &format!("Exported printable document to {}", path.display()),
                ),
                Err(e) => emit(EngineEvent::Error(format!("Failed printing page: {e}"))),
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
            let mut submit_node = None;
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
                                submit_node = Some(nid);
                            }
                        }
                    }
                    if changed {
                        js.dispatch_node_event(nid, "input");
                    }
                    if submit_node.is_some() {
                        js.dispatch_node_event(nid, "change");
                    }
                }
            }
            if let Some(nid) = submit_node
                && submit_form_from_node(ctx, idx, nid, emit)
            {
                emit_sync(ctx, emit, "Submitted form");
                return;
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
                let base_u = ctx.tabs[idx].url.clone();
                let resolved_nav = resolve_relative_nav_url(&base_u, &target);
                load_url_into_tab(ctx, idx, &resolved_nav, true, emit);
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
                data_dir: s.data_dir,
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
    let mut dirty_canvas = false;
    let mut dirty_video = false;
    let mut pending_nav = None;
    let mut pending_popups = Vec::new();
    let mut pending_history_url = None;
    let mut pending_scroll = None;
    let mut pending_media_cmds = Vec::new();
    let mut pending_form_submit = None;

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
                pending_popups = std::mem::take(&mut st.pending_popups);
                pending_history_url = st.pending_history_url.take();
                pending_scroll = st.pending_scroll.take();
                pending_media_cmds = std::mem::take(&mut st.pending_media_cmds);
                pending_form_submit = st.pending_form_submit.take();
                for (&cid, surf) in &mut st.canvases {
                    if surf.dirty {
                        surf.dirty = false;
                        tab.canvas_frames.insert(
                            cid,
                            DecodedImage {
                                width: surf.width,
                                height: surf.height,
                                rgba: surf.to_rgba_straight(),
                            },
                        );
                        dirty_canvas = true;
                    }
                }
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
        for (nid, op) in pending_media_cmds {
            if let Some(player) = tab.media_players.get_mut(&nid) {
                match op.as_str() {
                    "play" => player.play(),
                    "pause" => player.pause(),
                    "mute" => player.set_muted(true),
                    "unmute" => player.set_muted(false),
                    _ => {}
                }
            }
        }
        if let Some(next_url) = pending_history_url {
            let resolved_hist = resolve_relative_nav_url(&tab.url, &next_url);
            if resolved_hist != tab.url {
                tab.url = resolved_hist.clone();
                if tab.history_idx + 1 < tab.history.len() {
                    tab.history.truncate(tab.history_idx + 1);
                }
                tab.history.push(resolved_hist);
                tab.history_idx = tab.history.len().saturating_sub(1);
                dirty_dom = true;
            }
        }
        if let Some((sx, sy)) = pending_scroll {
            if let Some(layout) = &tab.layout {
                let (cx, cy) = layout.scroll_clamp(sx, sy);
                tab.scroll_x = cx;
                tab.scroll_y = cy;
            } else {
                tab.scroll_x = sx.max(0.0);
                tab.scroll_y = sy.max(0.0);
            }
            dirty_canvas = true;
        }
    }

    if !ctx.settings.block_popups {
        let base_u = ctx.tabs[idx].url.clone();
        for pop_url in pending_popups {
            let resolved_pop = resolve_relative_nav_url(&base_u, &pop_url);
            handle_command(ctx, EngineCommand::NewTab(Some(resolved_pop)), emit);
        }
    }

    if let Some(trigger_nid) = pending_form_submit
        && submit_form_from_node(ctx, idx, trigger_nid, emit)
    {
        emit_sync(ctx, emit, "Submitted form");
        return;
    }

    if let Some(target) = pending_nav {
        let base_u = ctx.tabs[idx].url.clone();
        let resolved_nav = resolve_relative_nav_url(&base_u, &target);
        if resolved_nav != base_u {
            load_url_into_tab(ctx, idx, &resolved_nav, true, emit);
            emit_sync(ctx, emit, &format!("Navigated to {resolved_nav}"));
            return;
        }
    }

    if dirty_dom {
        if ctx.settings.javascript_enabled {
            execute_pending_dom_scripts(ctx, idx);
        }
        relayout_tab(ctx, idx);
        emit_sync(ctx, emit, "");
    } else if dirty_video || dirty_canvas {
        ctx.tabs[idx].generation += 1;
        emit_sync(ctx, emit, "");
    }
}

fn parse_csp_script_src(csp_header: Option<&str>, doc: &Document) -> Option<Vec<String>> {
    let mut raw_policy = csp_header.map(str::to_string);
    if raw_policy.is_none() {
        for meta in doc.query_selector_simple("meta") {
            if let Some(el) = doc.node(meta).as_element()
                && el
                    .get_attr("http-equiv")
                    .is_some_and(|h| h.eq_ignore_ascii_case("content-security-policy"))
                && let Some(c) = el.get_attr("content")
            {
                raw_policy = Some(c.to_string());
                break;
            }
        }
    }
    let policy = raw_policy?;
    for directive in policy.split(';') {
        let mut parts = directive.split_ascii_whitespace();
        if let Some(name) = parts.next()
            && name.eq_ignore_ascii_case("script-src")
        {
            return Some(parts.map(str::to_string).collect());
        }
    }
    None
}

fn csp_matches_source_expr(token: &str, url_str: &str, su: &Url) -> bool {
    let clean = token.trim_matches('\'').to_ascii_lowercase();
    if clean.is_empty() || clean == "self" || clean == "none" || clean.starts_with("nonce-") {
        return false;
    }
    let scheme_tok = format!("{}:", su.scheme().to_ascii_lowercase());
    if clean == scheme_tok {
        return true;
    }
    let host = su.host_str().unwrap_or("").to_ascii_lowercase();
    if clean == host {
        return true;
    }
    if let Some(suf) = clean.strip_prefix("*.") {
        return host == suf || host.ends_with(&format!(".{suf}"));
    }
    if let Some((tok_scheme, rest)) = clean.split_once("://") {
        if !su.scheme().eq_ignore_ascii_case(tok_scheme) {
            return false;
        }
        let (tok_host_port, tok_path) = rest.split_once('/').unwrap_or((rest, ""));
        let tok_host = tok_host_port.split(':').next().unwrap_or(tok_host_port);
        let host_ok = if let Some(suf) = tok_host.strip_prefix("*.") {
            host == suf || host.ends_with(&format!(".{suf}"))
        } else {
            host == tok_host
        };
        if !host_ok {
            return false;
        }
        if !tok_path.is_empty() {
            return su
                .path()
                .to_ascii_lowercase()
                .starts_with(&format!("/{tok_path}"));
        }
        return true;
    }
    url_str.to_ascii_lowercase().starts_with(&clean)
}

#[allow(dead_code)]
fn csp_allows_script(
    script_src: Option<&[String]>,
    page_url: &str,
    src_url: Option<&str>,
) -> bool {
    csp_allows_script_with_nonce(script_src, page_url, src_url, None, false)
}

fn csp_allows_script_with_nonce(
    script_src: Option<&[String]>,
    page_url: &str,
    src_url: Option<&str>,
    nonce: Option<&str>,
    is_dynamic: bool,
) -> bool {
    let Some(tokens) = script_src else {
        return true;
    };
    if tokens.iter().any(|t| t.eq_ignore_ascii_case("'none'")) {
        return false;
    }
    if let Some(n) = nonce
        && !n.is_empty()
        && tokens.iter().any(|t| {
            let trimmed = t.trim_matches('\'');
            trimmed.strip_prefix("nonce-") == Some(n)
        })
    {
        return true;
    }
    if is_dynamic && tokens.iter().any(|t| t.eq_ignore_ascii_case("'strict-dynamic'")) {
        return src_url.is_some();
    }
    match src_url {
        None => tokens
            .iter()
            .any(|t| t.eq_ignore_ascii_case("'unsafe-inline'") || t == "*"),
        Some(url_str) => {
            if tokens.iter().any(|t| t == "*") {
                return true;
            }
            let page_u = Url::parse(page_url).ok();
            let src_u = Url::parse(url_str).ok();
            let same_origin = page_u
                .as_ref()
                .zip(src_u.as_ref())
                .is_some_and(|(a, b)| a.origin() == b.origin());
            if same_origin && tokens.iter().any(|t| t.eq_ignore_ascii_case("'self'")) {
                return true;
            }
            if let Some(ref su) = src_u {
                tokens
                    .iter()
                    .any(|t| csp_matches_source_expr(t, url_str, su))
            } else {
                false
            }
        }
    }
}

fn submit_form_from_node(
    ctx: &mut EngineContext,
    idx: usize,
    trigger_nid: NodeId,
    emit: &impl Fn(EngineEvent),
) -> bool {
    let submission = {
        let tab = &ctx.tabs[idx];
        let Some(ref js) = tab.js else {
            return false;
        };
        let st_arc = js.state();
        let Ok(st) = st_arc.lock() else {
            return false;
        };
        st.doc.serialize_form_submission(trigger_nid)
    };
    let Some((method, action_url, body)) = submission else {
        return false;
    };
    if method == "POST" {
        let headers = vec![(
            "Content-Type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        )];
        match ctx.net.request_with_options("POST", &action_url, &headers, Some(&body)) {
            Ok(res) => {
                if res.is_attachment() {
                    if ctx.net.save_resource_as_download(&res).is_ok() {
                        emit(EngineEvent::DownloadsUpdated(ctx.net.downloads()));
                    }
                    return true;
                }
                load_html_document_into_tab(
                    ctx,
                    idx,
                    res.final_url.clone(),
                    res.as_text(),
                    res.header("content-security-policy").map(str::to_string),
                    true,
                    emit,
                );
                true
            }
            Err(err) => {
                load_html_document_into_tab(
                    ctx,
                    idx,
                    action_url.clone(),
                    error_page_html(&action_url, &err.to_string()),
                    None,
                    true,
                    emit,
                );
                true
            }
        }
    } else {
        load_url_into_tab(ctx, idx, &action_url, true, emit);
        true
    }
}

fn load_url_into_tab(
    ctx: &mut EngineContext,
    idx: usize,
    raw_url: &str,
    push_history: bool,
    emit: &impl Fn(EngineEvent),
) {
    let trimmed = raw_url.trim();
    let target = if trimmed.is_empty() {
        ctx.settings.start_page_url.clone()
    } else {
        trimmed.to_string()
    };

    let (resolved_url, html, csp_header) = if target == "borgor://newtab"
        || target.ends_with("borgor_newtab.html") && !target.starts_with("http")
    {
        if let Some(file_path) = target.strip_prefix("file://")
            && let Ok(disk_html) = fs::read_to_string(file_path)
        {
            (target.clone(), disk_html, None)
        } else {
            ("borgor://newtab".to_string(), builtin_newtab_html(&ctx.codecs), None)
        }
    } else if target == "borgor://codecs" {
        ("borgor://codecs".to_string(), builtin_codecs_html(&ctx.codecs), None)
    } else if target == "about:blank" {
        (
            "about:blank".to_string(),
            "<!doctype html><html><head><title>Blank</title></head><body></body></html>"
                .to_string(),
            None,
        )
    } else if let Some(path) = target.strip_prefix("file://") {
        match fs::read_to_string(path) {
            Ok(content) => (target.clone(), content, None),
            Err(err) => (
                target.clone(),
                error_page_html(&target, &format!("Failed reading local file: {err}")),
                None,
            ),
        }
    } else {
        let parsed = Url::parse(&target).ok();
        match parsed {
            Some(u) if matches!(u.scheme(), "http" | "https" | "data") => {
                match ctx.net.fetch(u.as_str(), false) {
                    Ok(res) => {
                        if res.is_attachment() {
                            if ctx.net.save_resource_as_download(&res).is_ok() {
                                emit(EngineEvent::DownloadsUpdated(ctx.net.downloads()));
                            }
                            return;
                        }
                        let csp = res.header("content-security-policy").map(str::to_string);
                        (res.final_url.clone(), res.as_text(), csp)
                    }
                    Err(err) => (
                        u.to_string(),
                        error_page_html(u.as_str(), &err.to_string()),
                        None,
                    ),
                }
            }
            _ => (
                target.clone(),
                error_page_html(&target, "Unsupported URL scheme"),
                None,
            ),
        }
    };

    load_html_document_into_tab(ctx, idx, resolved_url, html, csp_header, push_history, emit);
}

fn resolve_relative_nav_url(base_url: &str, raw_target: &str) -> String {
    let trimmed = raw_target.trim();
    if trimmed.is_empty() {
        return base_url.to_string();
    }
    if let Ok(base) = Url::parse(base_url)
        && let Ok(joined) = base.join(trimmed)
    {
        return joined.to_string();
    }
    trimmed.to_string()
}

fn load_html_document_into_tab(
    ctx: &mut EngineContext,
    idx: usize,
    resolved_url: String,
    html: String,
    csp_header: Option<String>,
    push_history: bool,
    emit: &impl Fn(EngineEvent),
) {
    let doc = Document::parse_html(&html, &resolved_url);
    let csp_scripts = parse_csp_script_src(csp_header.as_deref(), &doc);
    let (_inline_css, link_css_urls) = doc.collect_stylesheets();
    let css_list: Vec<String> = link_css_urls.into_iter().take(40).collect();
    let mut fetched_css_urls = HashSet::new();
    let external_css = fetch_css_with_imports(&ctx.net, &css_list, &mut fetched_css_urls);

    // Fetch and decode <img> assets concurrently
    let mut images = HashMap::new();
    let mut image_sizes = HashMap::new();
    let mut failed_image_urls = HashSet::new();
    let mut net_img_urls = Vec::new();
    for img_url in doc.collect_image_urls().into_iter().take(64) {
        if let Some(p) = img_url.strip_prefix("file://") {
            if let Ok(bytes) = fs::read(p)
                && let Some(decoded) = decode_or_svg(&bytes)
            {
                image_sizes.insert(img_url.clone(), (decoded.width as f32, decoded.height as f32));
                images.insert(img_url, decoded);
            } else {
                failed_image_urls.insert(img_url);
            }
        } else {
            net_img_urls.push(img_url);
        }
    }
    for (img_url, res) in ctx.net.fetch_many(&net_img_urls) {
        if let Ok(r) = res
            && let Some(decoded) = decode_or_svg(&r.bytes)
        {
            image_sizes.insert(img_url.clone(), (decoded.width as f32, decoded.height as f32));
            images.insert(img_url, decoded);
        } else {
            failed_image_urls.insert(img_url);
        }
    }

    // Collect scripts, modulepreloads & external script map before mutating JS session
    let scripts = doc.collect_scripts();
    let module_preloads = doc.collect_module_preloads();
    let mut executed_script_nodes = HashSet::new();
    let script_nonces: HashMap<NodeId, Option<String>> = scripts
        .iter()
        .map(|sc| {
            let nonce = doc
                .node(sc.node_id)
                .as_element()
                .and_then(|e| e.get_attr("nonce"))
                .map(str::to_string);
            (sc.node_id, nonce)
        })
        .collect();
    let mut seen_scripts: HashSet<String> = HashSet::new();
    let mut script_urls: Vec<String> = Vec::new();
    for sc in &scripts {
        let Some(src) = sc.src.as_ref() else {
            continue;
        };
        let nonce = script_nonces.get(&sc.node_id).and_then(|n| n.as_deref());
        if seen_scripts.insert(src.clone())
            && csp_allows_script_with_nonce(
                csp_scripts.as_deref(),
                &resolved_url,
                Some(src),
                nonce,
                false,
            )
        {
            script_urls.push(src.clone());
            if script_urls.len() >= 256 {
                break;
            }
        }
    }
    for preload_u in module_preloads.into_iter().take(256) {
        if seen_scripts.insert(preload_u.clone())
            && csp_allows_script_with_nonce(
                csp_scripts.as_deref(),
                &resolved_url,
                Some(&preload_u),
                None,
                false,
            )
        {
            script_urls.push(preload_u);
        }
    }
    let mut fetched_scripts: HashMap<String, String> = HashMap::new();
    for (u, res) in ctx.net.fetch_many(&script_urls) {
        if let Ok(r) = res {
            fetched_scripts.insert(u, r.as_text());
        }
    }

    let media_entries: Vec<(NodeId, String, bool, bool)> = doc
        .collect_media_urls()
        .into_iter()
        .map(|(nid, u, auto)| {
            let muted = doc
                .node(nid)
                .as_element()
                .and_then(|e| e.get_attr("muted"))
                .is_some();
            (nid, u, auto, muted)
        })
        .collect();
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
    tab.canvas_frames.clear();
    tab.selection_rects.clear();
    tab.selected_text.clear();
    tab.url = resolved_url.clone();
    tab.raw_html = html;
    tab.title = initial_title;
    tab.external_css = external_css;
    tab.fetched_css_urls = fetched_css_urls;
    tab.csp_scripts = csp_scripts.clone();
    tab.executed_script_nodes.clear();
    tab.fetched_scripts = fetched_scripts.clone();
    tab.images = Arc::new(images);
    tab.image_sizes = image_sizes;
    tab.failed_image_urls = failed_image_urls;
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
    let js_load_started = Instant::now();
    let js_load_budget = Duration::from_secs(10);
    if let Some(ref rt) = ctx.js_runtime {
        let tab = &ctx.tabs[idx];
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
                let net_clone = ctx.net.clone();
                let fetch_base_url = resolved_url.clone();
                let page_origin = Url::parse(&resolved_url).ok().map(|u| u.origin());
                let fetch_cb: FetchCallback = Arc::new(move |method, req_url, headers, body| {
                    let target_u = Url::parse(&fetch_base_url)
                        .ok()
                        .and_then(|b| b.join(req_url).ok())
                        .map(|u| u.to_string())
                        .unwrap_or_else(|| req_url.to_string());
                    let mut req_headers = headers.to_vec();
                    if let Some(ref po) = page_origin
                        && let Ok(tu) = Url::parse(&target_u)
                        && matches!(tu.scheme(), "http" | "https")
                        && tu.origin() != *po
                        && !req_headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("origin"))
                    {
                        req_headers.push(("Origin".to_string(), po.ascii_serialization()));
                    }
                    let res = net_clone
                        .request_with_bytes(method, &target_u, &req_headers, body)
                        .map_err(|e| e.to_string())?;
                    if let Some(ref po) = page_origin
                        && let Ok(fu) = Url::parse(&res.final_url)
                        && matches!(fu.scheme(), "http" | "https")
                        && fu.origin() != *po
                    {
                        let acao = res.header("access-control-allow-origin").unwrap_or("");
                        let po_ascii = po.ascii_serialization();
                        if acao != "*" && acao != po_ascii {
                            return Err(format!(
                                "CORS policy blocked cross-origin fetch to {}",
                                res.final_url
                            ));
                        }
                    }
                    Ok((res.status, res.final_url, res.headers, res.bytes))
                });
                if let Ok(mut st) = session.state().lock() {
                    st.set_data_dir(ctx.settings.data_dir.clone());
                    st.fetch_cb = Some(fetch_cb);
                }

                // Progressive First Paint: lay out and emit the server-rendered HTML + CSS
                // immediately before executing heavy JS bundles, keeping is_loading = true.
                if ctx.settings.javascript_enabled
                    && !scripts.is_empty()
                    && (resolved_url.starts_with("http://") || resolved_url.starts_with("https://"))
                {
                    ctx.tabs[idx].is_loading = true;
                    ctx.tabs[idx].js = Some(session);
                    relayout_tab(ctx, idx);
                    emit_sync(ctx, emit, "Rendering...");
                    session = ctx.tabs[idx].js.take().unwrap();
                }

                if ctx.settings.javascript_enabled {
                    let net_for_mod = ctx.net.clone();
                    let mod_cache: std::cell::RefCell<HashMap<String, Option<String>>> =
                        std::cell::RefCell::new(
                            fetched_scripts
                                .iter()
                                .map(|(k, v)| (k.clone(), Some(v.clone())))
                                .collect(),
                        );
                    let mod_resolver = |dep_url: &str| -> Option<String> {
                        if let Some(cached) = mod_cache.borrow().get(dep_url) {
                            return cached.clone();
                        }
                        if !csp_allows_script_with_nonce(
                            csp_scripts.as_deref(),
                            &resolved_url,
                            Some(dep_url),
                            None,
                            true,
                        ) {
                            mod_cache.borrow_mut().insert(dep_url.to_string(), None);
                            return None;
                        }
                        let fetched = net_for_mod.fetch(dep_url, false).ok().map(|r| r.as_text());
                        mod_cache
                            .borrow_mut()
                            .insert(dep_url.to_string(), fetched.clone());
                        fetched
                    };
                    let mut deferred_scripts = Vec::new();
                    for sc in scripts {
                        if js_load_started.elapsed() >= js_load_budget {
                            break;
                        }
                        executed_script_nodes.insert(sc.node_id);
                        if sc.is_defer && sc.src.is_some() {
                            deferred_scripts.push(sc);
                            continue;
                        }
                        let nonce = script_nonces.get(&sc.node_id).and_then(|n| n.as_deref());
                        if let Some(src_url) = sc.src {
                            if csp_allows_script_with_nonce(
                                csp_scripts.as_deref(),
                                &resolved_url,
                                Some(&src_url),
                                nonce,
                                false,
                            ) && let Some(code) = fetched_scripts.get(&src_url)
                            {
                                session.set_current_script(Some(sc.node_id));
                                if sc.is_module {
                                    let _ = session.evaluate_module(code, &src_url, &mod_resolver);
                                } else {
                                    let _ = session.evaluate(code, &src_url);
                                }
                                session.set_current_script(None);
                            }
                        } else if !sc.inline_code.trim().is_empty()
                            && csp_allows_script_with_nonce(
                                csp_scripts.as_deref(),
                                &resolved_url,
                                None,
                                nonce,
                                false,
                            )
                        {
                            session.set_current_script(Some(sc.node_id));
                            if sc.is_module {
                                let _ = session.evaluate_module(
                                    &sc.inline_code,
                                    &resolved_url,
                                    &mod_resolver,
                                );
                            } else {
                                let _ = session.evaluate(&sc.inline_code, &resolved_url);
                            }
                            session.set_current_script(None);
                        }
                    }
                    for sc in deferred_scripts {
                        if js_load_started.elapsed() >= js_load_budget {
                            break;
                        }
                        let nonce = script_nonces.get(&sc.node_id).and_then(|n| n.as_deref());
                        if let Some(src_url) = sc.src
                            && csp_allows_script_with_nonce(
                                csp_scripts.as_deref(),
                                &resolved_url,
                                Some(&src_url),
                                nonce,
                                false,
                            )
                            && let Some(code) = fetched_scripts.get(&src_url)
                        {
                            session.set_current_script(Some(sc.node_id));
                            if sc.is_module {
                                let _ = session.evaluate_module(code, &src_url, &mod_resolver);
                            } else {
                                let _ = session.evaluate(code, &src_url);
                            }
                            session.set_current_script(None);
                        }
                    }
                }

                for us in &ctx.userscripts {
                    if us.enabled && !us.script.trim().is_empty() {
                        let _ = session.evaluate(&us.script, &format!("userscript://{}", us.id));
                    }
                }
                if ctx.settings.javascript_enabled && js_load_started.elapsed() < js_load_budget {
                    session.fire_document_ready();
                    session.pump_due_timers();
                }
                let tab = &mut ctx.tabs[idx];
                tab.executed_script_nodes = executed_script_nodes;
                tab.js = Some(session);
                if ctx.settings.javascript_enabled && js_load_started.elapsed() < js_load_budget {
                    execute_pending_dom_scripts(ctx, idx);
                }
            }
            Err(_) => {
                ctx.tabs[idx].js = None;
            }
        }
    }

    // Start GStreamer media pipelines for <video> / <audio>
    for (nid, media_url, autoplay, muted) in media_entries {
        if let Ok(player) = MediaPlayer::open_uri(&media_url, autoplay, muted) {
            ctx.tabs[idx].media_players.insert(nid, player);
        }
    }

    ctx.tabs[idx].is_loading = false;
    relayout_tab(ctx, idx);
}

fn extract_css_import_urls(css: &str, base_url: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(base) = Url::parse(base_url) else {
        return out;
    };
    let bytes = css.as_bytes();
    let mut i = 0usize;
    while i + 7 <= bytes.len() {
        if bytes[i..i + 7].eq_ignore_ascii_case(b"@import") {
            let after = &css[i + 7..];
            let trimmed = after.trim_start();
            let raw_url = if let Some(rest) = trimmed.strip_prefix("url(").or_else(|| trimmed.strip_prefix("URL(")) {
                rest.split(')').next().map(|s| s.trim().trim_matches('"').trim_matches('\''))
            } else if let Some(rest) = trimmed.strip_prefix('"') {
                rest.split('"').next()
            } else if let Some(rest) = trimmed.strip_prefix('\'') {
                rest.split('\'').next()
            } else {
                None
            };
            if let Some(u) = raw_url
                && !u.is_empty()
                && !u.starts_with("data:")
                && let Ok(joined) = base.join(u)
            {
                out.push(joined.to_string());
            }
        }
        i += 1;
    }
    out
}

fn rewrite_css_relative_urls(css: &str, base_url: &str) -> String {
    let Ok(base) = Url::parse(base_url) else {
        return css.to_string();
    };
    let mut out = String::with_capacity(css.len());
    let mut pos = 0usize;
    let lower = css.to_ascii_lowercase();
    while let Some(rel) = lower[pos..].find("url(") {
        let start = pos + rel;
        out.push_str(&css[pos..start]);
        let after = &css[start + 4..];
        if let Some(close_rel) = after.find(')') {
            let inner = after[..close_rel].trim();
            let unquoted = inner.trim_matches('"').trim_matches('\'').trim();
            if !unquoted.is_empty()
                && !unquoted.starts_with('#')
                && !unquoted.starts_with("data:")
                && !unquoted.starts_with("blob:")
                && !unquoted.starts_with("http://")
                && !unquoted.starts_with("https://")
                && let Ok(joined) = base.join(unquoted)
            {
                out.push_str("url(\"");
                out.push_str(joined.as_str());
                out.push_str("\")");
            } else {
                out.push_str(&css[start..start + 4 + close_rel + 1]);
            }
            pos = start + 4 + close_rel + 1;
        } else {
            out.push_str(&css[start..]);
            pos = css.len();
            break;
        }
    }
    out.push_str(&css[pos..]);
    out
}

fn fetch_css_with_imports(
    net: &NetworkClient,
    urls: &[String],
    fetched: &mut HashSet<String>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut pending: Vec<(String, u8)> = urls
        .iter()
        .filter(|u| fetched.insert((*u).clone()))
        .map(|u| (u.clone(), 0))
        .collect();
    let mut depth = 0u8;
    while !pending.is_empty() && depth <= 2 && out.len() < 48 {
        let batch: Vec<String> = pending.iter().map(|(u, _)| u.clone()).take(32).collect();
        pending.clear();
        let results = net.fetch_many(&batch);
        let mut next_imports = Vec::new();
        for (req_url, res) in results {
            if let Ok(r) = res {
                let raw = r.as_text();
                let imports = extract_css_import_urls(&raw, &r.final_url);
                for imp in imports {
                    if fetched.insert(imp.clone()) {
                        next_imports.push((imp, depth + 1));
                    }
                }
                let rewritten = rewrite_css_relative_urls(&raw, &r.final_url);
                out.push((req_url, rewritten));
            }
        }
        depth += 1;
        pending = next_imports;
    }
    out
}

fn execute_pending_dom_scripts(ctx: &mut EngineContext, idx: usize) {
    for _wave in 0..4 {
        let (pending_scripts, csp_scripts, page_url, nonces) = {
            let tab = &mut ctx.tabs[idx];
            let Some(ref js) = tab.js else {
                return;
            };
            let state_arc = js.state();
            let Ok(st) = state_arc.lock() else {
                return;
            };
            let all_scripts = st.doc.collect_scripts();
            let mut pending = Vec::new();
            let mut nonce_map = HashMap::new();
            for sc in all_scripts {
                if tab.executed_script_nodes.insert(sc.node_id) {
                    let nonce = st
                        .doc
                        .node(sc.node_id)
                        .as_element()
                        .and_then(|e| e.get_attr("nonce"))
                        .map(str::to_string);
                    nonce_map.insert(sc.node_id, nonce);
                    pending.push(sc);
                }
            }
            (pending, tab.csp_scripts.clone(), tab.url.clone(), nonce_map)
        };
        if pending_scripts.is_empty() {
            break;
        }
        let to_fetch: Vec<String> = pending_scripts
            .iter()
            .filter_map(|sc| {
                let u = sc.src.as_ref()?;
                if ctx.tabs[idx].fetched_scripts.contains_key(u) {
                    return None;
                }
                let nonce = nonces.get(&sc.node_id).and_then(|n| n.as_deref());
                csp_allows_script_with_nonce(csp_scripts.as_deref(), &page_url, Some(u), nonce, true)
                    .then(|| u.clone())
            })
            .take(32)
            .collect();
        if !to_fetch.is_empty() {
            for (u, res) in ctx.net.fetch_many(&to_fetch) {
                if let Ok(r) = res {
                    ctx.tabs[idx].fetched_scripts.insert(u, r.as_text());
                }
            }
        }
        let tab = &mut ctx.tabs[idx];
        let Some(ref mut js) = tab.js else {
            return;
        };
        let net_for_mod = ctx.net.clone();
        let fetched_clone = tab.fetched_scripts.clone();
        let mod_resolver = |dep_url: &str| -> Option<String> {
            if !csp_allows_script_with_nonce(
                csp_scripts.as_deref(),
                &page_url,
                Some(dep_url),
                None,
                true,
            ) {
                return None;
            }
            if let Some(cached) = fetched_clone.get(dep_url) {
                return Some(cached.clone());
            }
            net_for_mod.fetch(dep_url, false).ok().map(|r| r.as_text())
        };
        for sc in pending_scripts {
            let nonce = nonces.get(&sc.node_id).and_then(|n| n.as_deref());
            if let Some(src_url) = sc.src {
                let loaded_ok = if csp_allows_script_with_nonce(
                    csp_scripts.as_deref(),
                    &page_url,
                    Some(&src_url),
                    nonce,
                    true,
                ) && let Some(code) = tab.fetched_scripts.get(&src_url)
                {
                    js.set_current_script(Some(sc.node_id));
                    let res = if sc.is_module {
                        js.evaluate_module(code, &src_url, &mod_resolver)
                    } else {
                        js.evaluate(code, &src_url)
                    };
                    js.set_current_script(None);
                    res.is_ok()
                } else {
                    false
                };
                js.dispatch_node_event(sc.node_id, if loaded_ok { "load" } else { "error" });
            } else if !sc.inline_code.trim().is_empty()
                && csp_allows_script_with_nonce(csp_scripts.as_deref(), &page_url, None, nonce, true)
            {
                js.set_current_script(Some(sc.node_id));
                if sc.is_module {
                    let _ = js.evaluate_module(&sc.inline_code, &page_url, &mod_resolver);
                } else {
                    let _ = js.evaluate(&sc.inline_code, &page_url);
                }
                js.set_current_script(None);
            }
        }
        js.pump_due_timers();
    }
}

fn decode_or_svg(bytes: &[u8]) -> Option<DecodedImage> {
    if let Some(decoded) = decode_image_bytes(bytes) {
        return Some(decoded);
    }
    if let Ok(text) = std::str::from_utf8(bytes)
        && text.contains("<svg")
    {
        return rasterize_svg_str(text, None, None);
    }
    None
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

    let (dynamic_inline_css, link_css_urls) = doc_snapshot.collect_stylesheets();
    let missing_css: Vec<String> = link_css_urls
        .into_iter()
        .filter(|u| !tab.fetched_css_urls.contains(u))
        .take(16)
        .collect();
    if !missing_css.is_empty() {
        let fetched = fetch_css_with_imports(&ctx.net, &missing_css, &mut tab.fetched_css_urls);
        tab.external_css.extend(fetched);
    }

    // Fetch any newly injected <img> elements (deduplicated so repeated avatars don't starve later modal images)
    let mut seen_img_urls: HashSet<String> = HashSet::new();
    let missing_imgs: Vec<String> = doc_snapshot
        .collect_image_urls()
        .into_iter()
        .filter(|u| {
            !tab.images.contains_key(u)
                && !tab.failed_image_urls.contains(u)
                && seen_img_urls.insert(u.clone())
        })
        .take(96)
        .collect();
    if !missing_imgs.is_empty() {
        let mut net_imgs = Vec::new();
        let img_map = Arc::make_mut(&mut tab.images);
        for u in missing_imgs {
            if let Some(p) = u.strip_prefix("file://") {
                if let Ok(bytes) = fs::read(p)
                    && let Some(decoded) = decode_or_svg(&bytes)
                {
                    tab.image_sizes
                        .insert(u.clone(), (decoded.width as f32, decoded.height as f32));
                    img_map.insert(u, decoded);
                } else {
                    tab.failed_image_urls.insert(u);
                }
            } else {
                net_imgs.push(u);
            }
        }
        if !net_imgs.is_empty() {
            for (u, res) in ctx.net.fetch_many(&net_imgs) {
                if let Ok(r) = res
                    && let Some(decoded) = decode_or_svg(&r.bytes)
                {
                    tab.image_sizes
                        .insert(u.clone(), (decoded.width as f32, decoded.height as f32));
                    img_map.insert(u, decoded);
                } else {
                    tab.failed_image_urls.insert(u);
                }
            }
        }
    }

    let css_refs: Vec<&str> = tab
        .external_css
        .iter()
        .map(|(_, css)| css.as_str())
        .chain(dynamic_inline_css.iter().map(String::as_str))
        .collect();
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

    let mut seen_font_urls: HashSet<String> = HashSet::new();
    let mut missing_font_specs: HashMap<String, borgor_fonts::WebFontDescriptor> = HashMap::new();
    let mut missing_fonts: Vec<String> = Vec::new();
    for ff in &styled.font_faces {
        if missing_fonts.len() >= 24 {
            break;
        }
        if ctx.loaded_font_urls.contains(&ff.url) || !seen_font_urls.insert(ff.url.clone()) {
            continue;
        }
        missing_font_specs.insert(
            ff.url.clone(),
            borgor_fonts::WebFontDescriptor {
                family: Some(ff.family.clone()),
                weight: ff.weight,
                italic: ff.italic,
            },
        );
        missing_fonts.push(ff.url.clone());
    }
    if !missing_fonts.is_empty() {
        for (u, res) in ctx.net.fetch_many(&missing_fonts) {
            let desc = missing_font_specs.remove(&u);
            ctx.loaded_font_urls.insert(u);
            if let Ok(r) = res
                && !r.bytes.is_empty()
            {
                ctx.layout_engine
                    .register_webfont_bytes(&r.bytes, desc.as_ref());
            }
        }
    }

    let layout = Arc::new(ctx.layout_engine.compute_layout(
        &doc_snapshot,
        &styled,
        &tab.image_sizes,
        vw,
        vh,
    ));

    // Fetch CSS background-image URLs discovered during layout
    let missing_bg_imgs: Vec<String> = layout
        .boxes
        .iter()
        .filter_map(|bx| bx.background_image_url.as_ref())
        .filter(|u| !tab.images.contains_key(*u) && !tab.failed_image_urls.contains(*u))
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .take(64)
        .collect();
    if !missing_bg_imgs.is_empty() {
        let img_map = Arc::make_mut(&mut tab.images);
        for (u, res) in ctx.net.fetch_many(&missing_bg_imgs) {
            if let Ok(r) = res
                && let Some(decoded) = decode_or_svg(&r.bytes)
            {
                tab.image_sizes
                    .insert(u.clone(), (decoded.width as f32, decoded.height as f32));
                img_map.insert(u, decoded);
            } else {
                tab.failed_image_urls.insert(u);
            }
        }
    }

    // Sync canvas pixels and bounding client rects back to JS state
    if let Some(ref js) = tab.js
        && let Ok(mut st) = js.state().lock()
    {
        st.layout_metrics.clear();
        for (&nid, rect) in &layout.node_rects {
            st.layout_metrics.insert(
                nid,
                NodeLayoutMetric {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                },
            );
        }
        st.layout_metrics_changed = true;
        for (&cid, surf) in &mut st.canvases {
            if surf.dirty || !tab.canvas_frames.contains_key(&cid) {
                surf.dirty = false;
                tab.canvas_frames.insert(
                    cid,
                    DecodedImage {
                        width: surf.width,
                        height: surf.height,
                        rgba: surf.to_rgba_straight(),
                    },
                );
            }
        }
    }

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
        canvas_frames: tab.canvas_frames.clone(),
        scroll_x: tab.scroll_x,
        scroll_y: tab.scroll_y,
        find_matches: tab.find_matches.clone(),
        active_find_index: tab.active_find,
        selection_rects: tab.selection_rects.clone(),
        selected_text: tab.selected_text.clone(),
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
  <pre style="padding: 16px; border-radius: 8px; white-space: pre-wrap;">{}</pre>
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

pub mod sandbox {
    use super::*;

    /// Runs an isolated content-process worker reading JSON commands on stdin
    /// and emitting JSON layout/DOM/title snapshots to stdout (`--sandbox-worker`).
    pub fn run_sandbox_worker_stdio() -> Result<(), String> {
        let js_engine = JsEngineOwner::init().ok();
        let js_runtime = js_engine.as_ref().map(|e| JsRuntimeOwner::new(e.handle()));
        let mut layout_engine = LayoutEngine::new();
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();

        for line_res in stdin.lock().lines() {
            let line = line_res.map_err(|e| format!("sandbox stdin read failed: {e}"))?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "quit" || trimmed == "exit" {
                break;
            }
            let req: serde_json::Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(e) => {
                    let _ = writeln!(stdout, "{}", serde_json::json!({ "ok": false, "error": e.to_string() }));
                    let _ = stdout.flush();
                    continue;
                }
            };
            let html = req
                .get("html")
                .and_then(|v| v.as_str())
                .unwrap_or("<!doctype html><html><body></body></html>");
            let base_url = req
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("about:blank");

            let mut doc = Document::parse_html(html, base_url);
            if let Some(ref rt) = js_runtime
                && let Ok(mut session) = JsSession::new(rt, doc.clone(), true, 1024.0, 720.0, DEFAULT_USER_AGENT)
            {
                for sc in doc.collect_scripts() {
                    if sc.src.is_none() && !sc.inline_code.trim().is_empty() {
                        let _ = session.evaluate(&sc.inline_code, base_url);
                    }
                }
                session.fire_document_ready();
                session.pump_due_timers();
                if let Ok(st) = session.state().lock() {
                    doc = st.doc.clone();
                }
            }
            let (inline_css, _) = doc.collect_stylesheets();
            let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
            let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
            let layout = layout_engine.compute_layout(&doc, &styled, &HashMap::new(), 1024.0, 720.0);
            let resp = serde_json::json!({
                "ok": true,
                "title": doc.title(),
                "boxes": layout.boxes.len(),
                "text_runs": layout.text_runs.len(),
                "content_height": layout.content_height,
            });
            let _ = writeln!(stdout, "{resp}");
            let _ = stdout.flush();
        }
        drop(js_runtime);
        drop(js_engine);
        Ok(())
    }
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

        // Exercise SelectTextRange and CycleFocus
        backend.send(EngineCommand::SelectTextRange {
            x0: 0.0,
            y0: 0.0,
            x1: 900.0,
            y1: 400.0,
        });
        let mut got_sel = false;
        for _ in 0..40 {
            while let Some(evt) = backend.try_recv() {
                if let EngineEvent::StateSync { snapshot: Some(snap), .. } = evt
                    && !snap.selected_text.is_empty()
                {
                    got_sel = true;
                }
            }
            if got_sel {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(got_sel);

        backend.shutdown();
    }

    #[test]
    fn enforces_csp_script_src_rules() {
        let html = r#"<html><head><meta http-equiv="Content-Security-Policy" content="script-src 'self' https://cdn.example.com"></head><body></body></html>"#;
        let doc = Document::parse_html(html, "https://app.example.com/index.html");
        let parsed = parse_csp_script_src(None, &doc);
        let tokens = parsed.as_deref();
        assert!(!csp_allows_script(tokens, "https://app.example.com/index.html", None));
        assert!(csp_allows_script(
            tokens,
            "https://app.example.com/index.html",
            Some("https://app.example.com/app.js"),
        ));
        assert!(csp_allows_script(
            tokens,
            "https://app.example.com/index.html",
            Some("https://cdn.example.com/lib.js"),
        ));
        assert!(!csp_allows_script(
            tokens,
            "https://app.example.com/index.html",
            Some("https://evil.example.net/x.js"),
        ));

        let yt_csp = parse_csp_script_src(
            Some("script-src 'nonce-AbCd123' 'strict-dynamic' https://*.youtube.com *.gstatic.com"),
            &doc,
        );
        let yt_tok = yt_csp.as_deref();
        assert!(csp_allows_script_with_nonce(
            yt_tok,
            "https://www.youtube.com/",
            Some("https://www.youtube.com/s/desktop.js"),
            None,
            false,
        ));
        assert!(csp_allows_script_with_nonce(
            yt_tok,
            "https://www.youtube.com/",
            Some("https://www.gstatic.com/cv/js/sender.js"),
            None,
            false,
        ));
        assert!(csp_allows_script_with_nonce(
            yt_tok,
            "https://www.youtube.com/",
            None,
            Some("AbCd123"),
            false,
        ));
        assert!(!csp_allows_script_with_nonce(
            yt_tok,
            "https://www.youtube.com/",
            None,
            Some("WrongNonce"),
            false,
        ));

        let imports = extract_css_import_urls(
            "@import url(\"../fonts/inter.css\"); @import 'theme.css';",
            "https://cdn.example.com/styles/app.css",
        );
        assert_eq!(
            imports,
            vec![
                "https://cdn.example.com/fonts/inter.css".to_string(),
                "https://cdn.example.com/styles/theme.css".to_string(),
            ]
        );
        let rewritten = rewrite_css_relative_urls(
            "background: url(../img/hero.png); mask: url('data:image/svg+xml;utf8,<svg/>');",
            "https://cdn.example.com/styles/app.css",
        );
        assert!(rewritten.contains("url(\"https://cdn.example.com/img/hero.png\")"));
        assert!(rewritten.contains("data:image/svg+xml"));
    }
}
