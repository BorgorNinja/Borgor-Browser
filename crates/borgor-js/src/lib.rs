pub mod canvas2d;
pub mod idb;
pub mod websocket;

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString, c_char};
use std::path::PathBuf;
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use borgor_dom::{Document, NodeId, NodeKind};
use canvas2d::CanvasSurface;
use idb::IndexedDbStore;
use mozjs::context::{JSContext, RawJSContext};
use mozjs::gc::{Handle, RootedTraceableBox};
use mozjs::jsapi::JS::{
    AddPromiseReactionsIgnoringUnhandledRejection, ColumnNumberOneOrigin,
    CompileJsonModule1 as RawCompileJsonModule1, CompileModule1 as RawCompileModule1,
    CurrentGlobalOrNull, FinishLoadingImportedModule, FinishLoadingImportedModuleFailed,
    GetModuleRequestSpecifier, GetModuleRequestType, LoadRequestedModules, ModuleErrorBehaviour,
    ModuleType, PromiseRejectionHandlingState, SetModuleLoadHook, SetModuleMetadataHook,
    SetPromiseRejectionTrackerCallback, ThrowOnModuleEvaluationFailure,
};
use mozjs::jsapi::{
    CallArgs, Heap, JSCLASS_EMULATES_UNDEFINED, JSClass, JSObject, JSPROP_ENUMERATE,
    JS_GetFunctionObject, JS_GetScriptFilename, JS_NewFunction, OnNewGlobalHookOption, Value,
};
use mozjs::jsval::{BooleanValue, Int32Value, NullValue, ObjectValue, StringValue, UndefinedValue};
use mozjs::realm::AutoRealm;
use mozjs::rooted;
use mozjs::rust::wrappers2::{
    EncodeStringToUTF8, GetWeakMapEntry, IsPromiseObject, JS_ClearPendingException,
    JS_DefineFunction, JS_DefineProperty, JS_GetPendingException, JS_GetProperty,
    JS_NewGlobalObject, JS_NewObject, JS_NewPlainObject, JS_NewStringCopyN, JS_NewUCStringCopyN,
    JS_SetProperty, ModuleEvaluate, ModuleLink, NewWeakMapObject, SetWeakMapEntry,
};
use mozjs::rust::{
    CompileOptionsWrapper, JSEngine, JSEngineHandle, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS,
    evaluate_script, transform_str_to_source_text,
};
use url::Url;
use websocket::{WsConnection, WsEvent};

pub type FetchCallback = Arc<
    dyn Fn(
            &str,
            &str,
            &[(String, String)],
            Option<&[u8]>,
        ) -> Result<(u16, String, Vec<(String, String)>, Vec<u8>), String>
        + Send
        + Sync,
>;

#[derive(Debug, Clone, Copy, Default)]
pub struct NodeLayoutMetric {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MutationEventRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub target: usize,
    pub attribute_name: Option<String>,
    pub added_nodes: Vec<usize>,
    pub removed_nodes: Vec<usize>,
}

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

struct JobQueueGuard(*mut mozjs::glue::RustJobQueue);

impl Drop for JobQueueGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                mozjs::glue::DeleteJobQueue(self.0);
            }
        }
    }
}

unsafe extern "C" fn jq_get_host_defined_data(
    _cx: *mut mozjs::jsapi::JSContext,
    incumbent_global: mozjs::jsapi::JS::MutableHandle<*mut mozjs::jsapi::JSObject>,
    optional_host_defined_data: mozjs::jsapi::JS::MutableHandle<*mut mozjs::jsapi::JSObject>,
) -> bool {
    unsafe {
        *incumbent_global.ptr = std::ptr::null_mut();
        *optional_host_defined_data.ptr = std::ptr::null_mut();
    }
    true
}

unsafe extern "C" fn jq_get_host_defined_global(
    _cx: *mut mozjs::jsapi::JSContext,
    data: mozjs::jsapi::JS::MutableHandle<*mut mozjs::jsapi::JSObject>,
) -> bool {
    unsafe {
        *data.ptr = std::ptr::null_mut();
    }
    true
}

thread_local! {
    static CURRENT_JS_ABORT: RefCell<Option<Arc<std::sync::atomic::AtomicBool>>> =
        const { RefCell::new(None) };
}

fn is_current_js_aborted() -> bool {
    CURRENT_JS_ABORT.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Acquire))
    })
}

unsafe extern "C" fn borgor_js_interrupt_callback(_cx: *mut mozjs::jsapi::JSContext) -> bool {
    // Returning false cleanly aborts a runaway script via SpiderMonkey's uncatchable interrupt.
    !is_current_js_aborted()
}

struct WatchdogInner {
    deadline: Option<Instant>,
    shutdown: bool,
}

#[derive(Clone)]
struct JsWatchdog {
    state: Arc<(Mutex<WatchdogInner>, std::sync::Condvar)>,
    abort: Arc<std::sync::atomic::AtomicBool>,
}

struct WatchdogGuard {
    watchdog: JsWatchdog,
    prev_abort: Option<Arc<std::sync::atomic::AtomicBool>>,
}

impl JsWatchdog {
    fn spawn(ts_cx: mozjs::rust::ThreadSafeJSContext) -> (Self, std::thread::JoinHandle<()>) {
        let state = Arc::new((
            Mutex::new(WatchdogInner {
                deadline: None,
                shutdown: false,
            }),
            std::sync::Condvar::new(),
        ));
        let abort = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let st_bg = Arc::clone(&state);
        let ab_bg = Arc::clone(&abort);
        let handle = std::thread::Builder::new()
            .name("borgor-js-watchdog".to_string())
            .spawn(move || {
                let (lock, cv) = &*st_bg;
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                while !guard.shutdown {
                    if let Some(dl) = guard.deadline {
                        let now = Instant::now();
                        if now >= dl {
                            ab_bg.store(true, std::sync::atomic::Ordering::Release);
                            ts_cx.request_interrupt_callback();
                            guard.deadline = None;
                        } else {
                            let wait = dl - now;
                            let (g2, _) = match cv.wait_timeout(guard, wait) {
                                Ok(r) => r,
                                Err(p) => p.into_inner(),
                            };
                            guard = g2;
                        }
                    } else {
                        guard = match cv.wait(guard) {
                            Ok(g) => g,
                            Err(p) => p.into_inner(),
                        };
                    }
                }
            })
            .expect("spawn borgor-js-watchdog");
        (Self { state, abort }, handle)
    }

    fn arm(&self, budget: Duration) -> WatchdogGuard {
        self.abort.store(false, std::sync::atomic::Ordering::Release);
        let prev_abort =
            CURRENT_JS_ABORT.with(|slot| slot.borrow_mut().replace(Arc::clone(&self.abort)));
        let (lock, cv) = &*self.state;
        if let Ok(mut g) = lock.lock() {
            g.deadline = Some(Instant::now() + budget);
            cv.notify_one();
        }
        WatchdogGuard {
            watchdog: self.clone(),
            prev_abort,
        }
    }
}

impl Drop for WatchdogGuard {
    fn drop(&mut self) {
        let (lock, cv) = &*self.watchdog.state;
        if let Ok(mut g) = lock.lock() {
            g.deadline = None;
            cv.notify_one();
        }
        self.watchdog
            .abort
            .store(false, std::sync::atomic::Ordering::Release);
        let prev = self.prev_abort.take();
        CURRENT_JS_ABORT.with(|slot| {
            *slot.borrow_mut() = prev;
        });
    }
}

unsafe extern "C" fn jq_run_jobs(cx: *mut mozjs::jsapi::JSContext) {
    unsafe {
        let mut steps = 0usize;
        while mozjs::jsapi::JS::HasRegularMicroTasks(cx) && steps < 4096 {
            if is_current_js_aborted() {
                break;
            }
            steps += 1;
            let next = mozjs::jsapi::JS::DequeueNextRegularMicroTask(cx);
            if next.is_null() {
                break;
            }
            mozjs::rooted!(in(cx) let dequeue_job = next);
            let job_ptr = mozjs::jsapi::JS::ToMaybeWrappedJSMicroTask(&*dequeue_job);
            if job_ptr.is_null() {
                continue;
            }
            if !mozjs::jsapi::JS::HasRegularMicroTasks(cx) {
                mozjs::jsapi::JS::JobQueueIsEmpty(cx);
            }
            let global = mozjs::jsapi::JS::GetExecutionGlobalFromJSMicroTask(job_ptr);
            if global.is_null() {
                continue;
            }
            let old_realm = mozjs::jsapi::JS::EnterRealm(cx, global);
            mozjs::rooted!(in(cx) let job = job_ptr);
            if !mozjs::jsapi::JS::RunJSMicroTask(cx, job.handle().into())
                && mozjs::jsapi::JS_IsExceptionPending(cx)
            {
                mozjs::jsapi::JS_ClearPendingException(cx);
            }
            mozjs::jsapi::JS::LeaveRealm(cx, old_realm);
        }
    }
}

unsafe extern "C" fn jq_trace_non_gcthing_microtask(
    _trc: *mut mozjs::jsapi::JSTracer,
    _value_ptr: *mut mozjs::jsapi::JS::Value,
) {
}

pub struct JsRuntimeOwner {
    runtime: Rc<RefCell<Runtime>>,
    _job_queue: JobQueueGuard,
    watchdog: JsWatchdog,
    watchdog_thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for JsRuntimeOwner {
    fn drop(&mut self) {
        let (lock, cv) = &*self.watchdog.state;
        if let Ok(mut g) = lock.lock() {
            g.deadline = None;
            g.shutdown = true;
            cv.notify_one();
        }
        if let Some(h) = self.watchdog_thread.take() {
            let _ = h.join();
        }
    }
}

impl JsRuntimeOwner {
    pub fn new(engine_handle: JSEngineHandle) -> Self {
        let runtime = Runtime::new(engine_handle);
        let traps = mozjs::glue::JobQueueTraps {
            getHostDefinedData: Some(jq_get_host_defined_data),
            getHostDefinedGlobal: Some(jq_get_host_defined_global),
            runJobs: Some(jq_run_jobs),
            traceNonGCThingMicroTask: Some(jq_trace_non_gcthing_microtask),
        };
        let job_queue = unsafe {
            let queue = mozjs::glue::CreateJobQueue(&traps);
            mozjs::rust::wrappers2::SetJobQueue(
                runtime.cx_no_gc(),
                queue.cast::<mozjs::jsapi::JS::JobQueue>(),
            );
            mozjs::rust::wrappers2::JS_AddInterruptCallback(
                runtime.cx_no_gc(),
                Some(borgor_js_interrupt_callback),
            );
            SetModuleLoadHook(runtime.rt(), Some(borgor_module_load_hook));
            SetModuleMetadataHook(runtime.rt(), Some(borgor_module_metadata_hook));
            SetPromiseRejectionTrackerCallback(
                runtime.cx_no_gc().raw_cx_no_gc(),
                Some(borgor_rejection_tracker),
                ptr::null_mut(),
            );
            queue
        };
        let (watchdog, watchdog_thread) = JsWatchdog::spawn(runtime.thread_safe_js_context());
        Self {
            runtime: Rc::new(RefCell::new(runtime)),
            _job_queue: JobQueueGuard(job_queue),
            watchdog,
            watchdog_thread: Some(watchdog_thread),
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

pub struct JsSharedState {
    pub doc: Document,
    pub console_logs: Vec<ConsoleEntry>,
    pub timers: Vec<ScheduledTimer>,
    pub next_timer_id: u32,
    pub pending_navigation: Option<String>,
    pub pending_popups: Vec<String>,
    pub pending_history_url: Option<String>,
    pub pending_scroll: Option<(f32, f32)>,
    pub pending_media_cmds: Vec<(NodeId, String)>,
    pub pending_form_submit: Option<NodeId>,
    pub local_storage: HashMap<String, String>,
    pub session_storage: HashMap<String, String>,
    pub dark_mode: bool,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub layout_metrics: HashMap<NodeId, NodeLayoutMetric>,
    pub canvases: HashMap<NodeId, CanvasSurface>,
    pub idb: IndexedDbStore,
    pub websockets: HashMap<u32, WsConnection>,
    pub ws_events: Arc<Mutex<VecDeque<WsEvent>>>,
    pub next_ws_id: u32,
    pub mutation_queue: Vec<MutationEventRecord>,
    pub layout_metrics_changed: bool,
    pub fetch_cb: Option<FetchCallback>,
    pub import_map: HashMap<String, String>,
    pub dom_dirty: bool,
}

impl std::fmt::Debug for JsSharedState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JsSharedState")
            .field("url", &self.doc.base_url)
            .field("dom_dirty", &self.dom_dirty)
            .finish()
    }
}

impl JsSharedState {
    pub fn new(doc: Document, dark_mode: bool, viewport_width: f32, viewport_height: f32) -> Self {
        let mut import_map = HashMap::new();
        for raw_json in doc.collect_import_maps() {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_json)
                && let Some(imports) = val.get("imports").and_then(|v| v.as_object())
            {
                for (k, v) in imports {
                    if let Some(target) = v.as_str() {
                        import_map.insert(k.clone(), target.to_string());
                    }
                }
            }
        }
        Self {
            doc,
            console_logs: Vec::new(),
            timers: Vec::new(),
            next_timer_id: 1,
            pending_navigation: None,
            pending_popups: Vec::new(),
            pending_history_url: None,
            pending_scroll: None,
            pending_media_cmds: Vec::new(),
            pending_form_submit: None,
            local_storage: HashMap::new(),
            session_storage: HashMap::new(),
            dark_mode,
            viewport_width,
            viewport_height,
            scroll_x: 0.0,
            scroll_y: 0.0,
            layout_metrics: HashMap::new(),
            canvases: HashMap::new(),
            idb: IndexedDbStore::new(None),
            websockets: HashMap::new(),
            ws_events: Arc::new(Mutex::new(VecDeque::new())),
            next_ws_id: 1,
            mutation_queue: Vec::new(),
            layout_metrics_changed: false,
            fetch_cb: None,
            import_map,
            dom_dirty: false,
        }
    }

    pub fn set_data_dir(&mut self, dir: Option<PathBuf>) {
        self.idb.set_data_dir(dir);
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
    watchdog: JsWatchdog,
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
            watchdog: rt.watchdog.clone(),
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
                (c"__borgor_open_popup", Some(native_open_popup), 1),
                (c"__borgor_history_url", Some(native_history_url), 1),
                (c"__borgor_scroll_to", Some(native_scroll_to), 2),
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
                (c"__borgor_query_within", Some(native_query_within), 2),
                (c"__borgor_matches", Some(native_matches), 2),
                (c"__borgor_get_text", Some(native_get_text), 1),
                (c"__borgor_set_text", Some(native_set_text), 2),
                (c"__borgor_set_html", Some(native_set_html), 2),
                (c"__borgor_get_inner_html", Some(native_get_inner_html), 1),
                (c"__borgor_get_outer_html", Some(native_get_outer_html), 1),
                (c"__borgor_get_attr", Some(native_get_attr), 2),
                (c"__borgor_set_attr", Some(native_set_attr), 3),
                (c"__borgor_remove_attr", Some(native_remove_attr), 2),
                (c"__borgor_list_attrs", Some(native_list_attrs), 1),
                (c"__borgor_get_form_value", Some(native_get_form_value), 1),
                (c"__borgor_set_form_value", Some(native_set_form_value), 2),
                (c"__borgor_create_element", Some(native_create_element), 1),
                (c"__borgor_create_text", Some(native_create_text), 1),
                (c"__borgor_append_child", Some(native_append_child), 2),
                (c"__borgor_insert_before", Some(native_insert_before), 3),
                (c"__borgor_clone_node", Some(native_clone_node), 2),
                (c"__borgor_remove_child", Some(native_remove_child), 2),
                (c"__borgor_remove_self", Some(native_remove_self), 1),
                (c"__borgor_parent_node", Some(native_parent_node), 1),
                (c"__borgor_children", Some(native_children), 1),
                (c"__borgor_sibling", Some(native_sibling), 2),
                (c"__borgor_node_info", Some(native_node_info), 1),
                (c"__borgor_ancestor_chain", Some(native_ancestor_chain), 1),
                (c"__borgor_layout_rect", Some(native_layout_rect), 1),
                (c"__borgor_http_request", Some(native_http_request), 4),
                (c"__borgor_canvas_op", Some(native_canvas_op), 4),
                (c"__borgor_idb_op", Some(native_idb_op), 2),
                (c"__borgor_ws_connect", Some(native_ws_connect), 1),
                (c"__borgor_ws_send", Some(native_ws_send), 2),
                (c"__borgor_ws_close", Some(native_ws_close), 3),
                (c"__borgor_media_cmd", Some(native_media_cmd), 2),
                (c"__borgor_submit_form", Some(native_submit_form), 1),
                (c"__borgor_create_html_all", Some(native_create_html_all), 0),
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

        let cfg = serde_json::json!({
            "ua": self.user_agent,
            "protocol": protocol,
            "host_with_port": host_with_port,
            "host": host,
            "port": port,
            "pathname": parsed.path(),
            "search": parsed.query().map(|q| format!("?{q}")).unwrap_or_default(),
            "hash": parsed.fragment().map(|f| format!("#{f}")).unwrap_or_default(),
            "origin": origin,
        });
        let init_script = format!(
            "globalThis.__BORGOR_CFG = {};\n{}",
            cfg,
            include_str!("bootstrap.js")
        );
        self.evaluate(&init_script, "borgor://bootstrap.js")
            .map(|_| ())
    }

    pub fn evaluate(&mut self, source: &str, filename: &str) -> Result<String, String> {
        let res = self.evaluate_raw(source, filename);
        if res.is_ok() {
            {
                let _guard = ActiveStateGuard::enter(self.shared.clone());
                let _wd = self.watchdog.arm(Duration::from_millis(2500));
                let mut rt_ref = self.runtime.borrow_mut();
                unsafe {
                    mozjs::rust::wrappers2::RunJobs(rt_ref.cx());
                }
            }
            let _ = self.evaluate_raw(
                "if (globalThis.__borgor_drain_microtasks) globalThis.__borgor_drain_microtasks();",
                "borgor://microtask.js",
            );
        }
        self.flush_observers();
        {
            let _guard = ActiveStateGuard::enter(self.shared.clone());
            let _wd = self.watchdog.arm(Duration::from_millis(2500));
            let mut rt_ref = self.runtime.borrow_mut();
            unsafe {
                mozjs::rust::wrappers2::RunJobs(rt_ref.cx());
            }
        }
        let _ = self.evaluate_raw(
            "if (globalThis.__borgor_drain_microtasks) globalThis.__borgor_drain_microtasks();",
            "borgor://microtask2.js",
        );
        res
    }

    fn evaluate_raw(&mut self, source: &str, filename: &str) -> Result<String, String> {
        let _guard = ActiveStateGuard::enter(self.shared.clone());
        let _wd = self.watchdog.arm(Duration::from_millis(4500));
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
                    let base = js_value_to_string(cx, exc.handle());
                    if exc.get().is_object() {
                        rooted!(&in(cx) let obj = exc.get().to_object());
                        rooted!(&in(cx) let mut stack_val = UndefinedValue());
                        if JS_GetProperty(cx, obj.handle(), c"stack".as_ptr(), stack_val.handle_mut())
                            && !stack_val.get().is_undefined()
                            && !stack_val.get().is_null()
                        {
                            let st = js_value_to_string(cx, stack_val.handle());
                            if st.trim().is_empty() { base } else { format!("{base}\n{st}") }
                        } else {
                            base
                        }
                    } else {
                        base
                    }
                } else if is_current_js_aborted() {
                    format!("Script execution timed out in {filename}")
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

    fn flush_observers(&mut self) {
        let (mutations, metrics_changed) = if let Ok(mut st) = self.shared.lock() {
            let muts = std::mem::take(&mut st.mutation_queue);
            let mc = std::mem::take(&mut st.layout_metrics_changed);
            (muts, mc)
        } else {
            return;
        };
        if !mutations.is_empty()
            && let Ok(json) = serde_json::to_string(&mutations)
        {
            let code = format!(
                "if (globalThis.__borgor_flush_mutations) globalThis.__borgor_flush_mutations({json});"
            );
            let _ = self.evaluate_raw(&code, "borgor://mutation.js");
        }
        if metrics_changed {
            let _ = self.evaluate_raw(
                "if (globalThis.__borgor_flush_resize_observers) globalThis.__borgor_flush_resize_observers(); if (globalThis.__borgor_flush_intersection_observers) globalThis.__borgor_flush_intersection_observers();",
                "borgor://resize.js",
            );
        }
    }

    /// Evaluate ES `<script type="module">` natively via SpiderMonkey's ES module loader, import maps, and `import.meta.url`.
    pub fn evaluate_module(
        &mut self,
        source: &str,
        module_url: &str,
        resolver: &dyn Fn(&str) -> Option<String>,
    ) -> Result<String, String> {
        let _guard = ActiveStateGuard::enter(self.shared.clone());
        let _mod_guard = ModuleResolverGuard::enter(resolver);
        MOD_LOAD_STACK.with(|s| s.borrow_mut().push((false, None)));

        let eval_res = {
            let _wd = self.watchdog.arm(Duration::from_millis(4500));
            let mut rt_ref = self.runtime.borrow_mut();
            let cx = rt_ref.cx();
            let cname = CString::new(module_url).unwrap_or_else(|_| c"module.js".to_owned());

            unsafe {
                let mut realm = AutoRealm::new_from_handle(cx, self.global.handle());
                let (global_handle, cx) = realm.global_and_reborrow();

                rooted!(&in(cx) let mut mod_obj = RawCompileModule1(
                    cx.raw_cx(),
                    CompileOptionsWrapper::new(cx, cname, 1).ptr,
                    &mut transform_str_to_source_text(source),
                ));
                if mod_obj.get().is_null() {
                    let msg = take_pending_exception(cx);
                    Err(msg)
                } else {
                    let cache_obj = get_or_init_mod_cache(cx, global_handle);
                    rooted!(&in(cx) let cache_root = cache_obj);
                    if let Ok(ckey) = CString::new(module_url) {
                        rooted!(&in(cx) let mval = ObjectValue(mod_obj.get()));
                        let _ = JS_SetProperty(cx, cache_root.handle(), ckey.as_ptr(), mval.handle());
                    }
                    register_module_url(cx, global_handle, mod_obj.handle(), module_url);

                    rooted!(&in(cx) let undef = UndefinedValue());
                    let load_started = LoadRequestedModules(
                        cx.raw_cx(),
                        mod_obj.handle().into(),
                        undef.handle().into(),
                        Some(mod_load_resolved_cb),
                        Some(mod_load_rejected_cb),
                    );
                    if !load_started {
                        Err(take_pending_exception(cx))
                    } else {
                        mozjs::rust::wrappers2::RunJobs(cx);
                        let (done, rej_msg) = MOD_LOAD_STACK
                            .with(|s| s.borrow_mut().pop().unwrap_or((false, None)));
                        if let Some(err) = rej_msg {
                            Err(err)
                        } else if !done {
                            Err(format!("Timed out loading module dependencies for {module_url}"))
                        } else if !ModuleLink(cx, mod_obj.handle()) {
                            Err(take_pending_exception(cx))
                        } else {
                            rooted!(&in(cx) let mut rval = UndefinedValue());
                            if !ModuleEvaluate(cx, mod_obj.handle(), rval.handle_mut()) {
                                if is_current_js_aborted() {
                                    Err(format!("Module execution timed out in {module_url}"))
                                } else {
                                    Err(take_pending_exception(cx))
                                }
                            } else {
                                mozjs::rust::wrappers2::RunJobs(cx);
                                if rval.get().is_object() {
                                    rooted!(&in(cx) let eval_prom = rval.get().to_object());
                                    if !ThrowOnModuleEvaluationFailure(
                                        cx.raw_cx(),
                                        eval_prom.handle().into(),
                                        ModuleErrorBehaviour::ThrowModuleErrorsSync,
                                    ) {
                                        Err(take_pending_exception(cx))
                                    } else {
                                        Ok(String::new())
                                    }
                                } else {
                                    Ok(js_value_to_string(cx, rval.handle()))
                                }
                            }
                        }
                    }
                }
            }
        };

        if let Err(ref err_msg) = eval_res {
            if let Ok(mut st) = self.shared.lock() {
                st.console_logs.push(ConsoleEntry {
                    level: ConsoleLevel::Error,
                    message: err_msg.clone(),
                });
            }
        } else {
            self.flush_observers();
            let _wd = self.watchdog.arm(Duration::from_millis(2500));
            let mut rt_ref = self.runtime.borrow_mut();
            unsafe {
                mozjs::rust::wrappers2::RunJobs(rt_ref.cx());
            }
        }
        eval_res
    }

    pub fn set_current_script(&mut self, node_id: Option<NodeId>) {
        let code = match node_id {
            Some(id) => format!(
                "if (globalThis.__borgor_set_current_script) globalThis.__borgor_set_current_script({});",
                id.0
            ),
            None => "if (globalThis.__borgor_set_current_script) globalThis.__borgor_set_current_script(null);".to_string(),
        };
        let _ = self.evaluate_raw(&code, "borgor://current_script.js");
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
        let ws_drained: Vec<WsEvent> = if let Ok(st) = self.shared.lock()
            && let Ok(mut q) = st.ws_events.lock()
        {
            q.drain(..).collect()
        } else {
            Vec::new()
        };
        let ws_count = ws_drained.len();
        for ev in ws_drained {
            let code = match ev {
                WsEvent::Open { id } => {
                    format!("if (globalThis.__borgor_ws_dispatch) globalThis.__borgor_ws_dispatch({id}, 'open', '', 0);")
                }
                WsEvent::Message { id, text } => {
                    format!("if (globalThis.__borgor_ws_dispatch) globalThis.__borgor_ws_dispatch({id}, 'message', {}, 0);", js_quote(&text))
                }
                WsEvent::Error { id, message } => {
                    format!("if (globalThis.__borgor_ws_dispatch) globalThis.__borgor_ws_dispatch({id}, 'error', {}, 0);", js_quote(&message))
                }
                WsEvent::Close { id, code, reason } => {
                    format!("if (globalThis.__borgor_ws_dispatch) globalThis.__borgor_ws_dispatch({id}, 'close', {}, {code});", js_quote(&reason))
                }
            };
            let _ = self.evaluate(&code, "borgor://ws.js");
        }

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
        let count = due_codes.len() + ws_count;
        for code in due_codes {
            let _ = self.evaluate(&code, "borgor://timer.js");
        }
        count
    }
}

type ModuleResolverFn<'a> = dyn Fn(&str) -> Option<String> + 'a;

thread_local! {
    static ACTIVE_MOD_RESOLVER: RefCell<Option<*const ModuleResolverFn<'static>>> = const { RefCell::new(None) };
    static MOD_LOAD_STACK: RefCell<Vec<(bool, Option<String>)>> = const { RefCell::new(Vec::new()) };
}

struct ModuleResolverGuard;

impl ModuleResolverGuard {
    fn enter<'a>(resolver: &'a ModuleResolverFn<'a>) -> Self {
        let ptr: *const ModuleResolverFn<'a> = resolver as *const ModuleResolverFn<'a>;
        // Transmute lifetime for the duration of the synchronous evaluate_module frame.
        let static_ptr: *const ModuleResolverFn<'static> = unsafe { std::mem::transmute(ptr) };
        ACTIVE_MOD_RESOLVER.with(|slot| {
            *slot.borrow_mut() = Some(static_ptr);
        });
        Self
    }
}

impl Drop for ModuleResolverGuard {
    fn drop(&mut self) {
        ACTIVE_MOD_RESOLVER.with(|slot| {
            *slot.borrow_mut() = None;
        });
    }
}

fn resolve_module_source(resolved_url: &str) -> Option<String> {
    let from_resolver = ACTIVE_MOD_RESOLVER.with(|slot| {
        let ptr = (*slot.borrow())?;
        unsafe { (&*ptr)(resolved_url) }
    });
    if from_resolver.is_some() {
        return from_resolver;
    }
    let fetch_cb = with_active_state(|st| st.fetch_cb.clone()).flatten()?;
    fetch_cb("GET", resolved_url, &[], None)
        .ok()
        .map(|(_, _, _, body)| String::from_utf8_lossy(&body).into_owned())
}

fn resolve_specifier_with_import_map(
    spec: &str,
    referrer_url: &str,
    page_url: &str,
    import_map: &HashMap<String, String>,
) -> String {
    let page_base = Url::parse(page_url).ok();
    if let Some(mapped) = import_map.get(spec) {
        return page_base
            .as_ref()
            .and_then(|b| b.join(mapped).ok())
            .map(|u| u.to_string())
            .unwrap_or_else(|| mapped.clone());
    }
    let mut best_prefix: Option<(&str, &str)> = None;
    for (k, v) in import_map {
        if k.ends_with('/')
            && spec.starts_with(k.as_str())
            && best_prefix.is_none_or(|(bk, _)| k.len() > bk.len())
        {
            best_prefix = Some((k.as_str(), v.as_str()));
        }
    }
    if let Some((prefix, target)) = best_prefix {
        let joined_raw = format!("{}{}", target, &spec[prefix.len()..]);
        return page_base
            .as_ref()
            .and_then(|b| b.join(&joined_raw).ok())
            .map(|u| u.to_string())
            .unwrap_or(joined_raw);
    }
    Url::parse(referrer_url)
        .or_else(|_| Url::parse(page_url))
        .ok()
        .and_then(|b| b.join(spec).ok())
        .map(|u| u.to_string())
        .unwrap_or_else(|| spec.to_string())
}

unsafe fn take_pending_exception(cx: &mut JSContext) -> String {
    unsafe {
        rooted!(&in(cx) let mut exc = UndefinedValue());
        if JS_GetPendingException(cx, exc.handle_mut()) {
            JS_ClearPendingException(cx);
            let base = js_value_to_string(cx, exc.handle());
            if exc.get().is_object() {
                rooted!(&in(cx) let obj = exc.get().to_object());
                rooted!(&in(cx) let mut stack_val = UndefinedValue());
                if JS_GetProperty(cx, obj.handle(), c"stack".as_ptr(), stack_val.handle_mut())
                    && !stack_val.get().is_undefined()
                    && !stack_val.get().is_null()
                {
                    let st = js_value_to_string(cx, stack_val.handle());
                    if st.trim().is_empty() { base } else { format!("{base}\n{st}") }
                } else {
                    base
                }
            } else {
                base
            }
        } else {
            "Uncaught JavaScript module error".to_string()
        }
    }
}

unsafe fn js_string_to_rust(cx: &mut JSContext, s: *mut mozjs::jsapi::JSString) -> String {
    if s.is_null() {
        return String::new();
    }
    thread_local! {
        static MOD_TMP_STR: RefCell<String> = const { RefCell::new(String::new()) };
    }
    unsafe extern "C" fn cap(msg: *const c_char) {
        if msg.is_null() {
            return;
        }
        let val = unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned();
        MOD_TMP_STR.with(|slot| *slot.borrow_mut() = val);
    }
    unsafe {
        rooted!(&in(cx) let rooted_s = s);
        EncodeStringToUTF8(cx, rooted_s.handle(), cap);
    }
    let mut out = String::new();
    MOD_TMP_STR.with(|slot| std::mem::swap(&mut out, &mut *slot.borrow_mut()));
    out
}

unsafe fn get_or_init_mod_cache(
    cx: &mut JSContext,
    global: Handle<'_, *mut JSObject>,
) -> *mut JSObject {
    unsafe {
        rooted!(&in(cx) let mut cache_val = UndefinedValue());
        if JS_GetProperty(
            cx,
            global,
            c"__borgor_mod_cache".as_ptr(),
            cache_val.handle_mut(),
        ) && cache_val.get().is_object()
        {
            return cache_val.get().to_object();
        }
        let obj = JS_NewPlainObject(cx);
        rooted!(&in(cx) let obj_val = ObjectValue(obj));
        let _ = JS_SetProperty(cx, global, c"__borgor_mod_cache".as_ptr(), obj_val.handle());
        obj
    }
}

unsafe fn get_or_init_mod_url_map(
    cx: &mut JSContext,
    global: Handle<'_, *mut JSObject>,
) -> *mut JSObject {
    unsafe {
        rooted!(&in(cx) let mut map_val = UndefinedValue());
        if JS_GetProperty(
            cx,
            global,
            c"__borgor_mod_url_map".as_ptr(),
            map_val.handle_mut(),
        ) && map_val.get().is_object()
        {
            return map_val.get().to_object();
        }
        let obj = NewWeakMapObject(cx);
        rooted!(&in(cx) let obj_val = ObjectValue(obj));
        let _ = JS_SetProperty(
            cx,
            global,
            c"__borgor_mod_url_map".as_ptr(),
            obj_val.handle(),
        );
        obj
    }
}

unsafe fn register_module_url(
    cx: &mut JSContext,
    global: Handle<'_, *mut JSObject>,
    mod_obj: Handle<'_, *mut JSObject>,
    url: &str,
) {
    unsafe {
        let map_obj = get_or_init_mod_url_map(cx, global);
        rooted!(&in(cx) let map_root = map_obj);
        let jstr = new_js_string(cx, url);
        rooted!(&in(cx) let key_val = ObjectValue(mod_obj.get()));
        rooted!(&in(cx) let url_val = StringValue(&*jstr));
        let _ = SetWeakMapEntry(cx, map_root.handle(), key_val.handle(), url_val.handle());
    }
}

unsafe extern "C" fn mod_load_resolved_cb(
    _cx: *mut RawJSContext,
    _host_defined: mozjs::jsapi::JS::Handle<Value>,
) -> bool {
    MOD_LOAD_STACK.with(|s| {
        if let Some(top) = s.borrow_mut().last_mut() {
            top.0 = true;
        }
    });
    true
}

unsafe extern "C" fn mod_load_rejected_cb(
    raw_cx: *mut RawJSContext,
    _host_defined: mozjs::jsapi::JS::Handle<Value>,
    error: mozjs::jsapi::JS::Handle<Value>,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let msg = unsafe { js_value_to_string(&mut cx, Handle::from_raw(error)) };
    MOD_LOAD_STACK.with(|s| {
        if let Some(top) = s.borrow_mut().last_mut() {
            *top = (true, Some(msg));
        }
    });
    true
}

unsafe extern "C" fn borgor_module_load_hook(
    raw_cx: *mut RawJSContext,
    referrer: mozjs::jsapi::JS::Handle<*mut mozjs::jsapi::JSScript>,
    module_request: mozjs::jsapi::JS::Handle<*mut JSObject>,
    _host_defined: mozjs::jsapi::JS::Handle<Value>,
    payload: mozjs::jsapi::JS::Handle<Value>,
    _line: u32,
    _col: ColumnNumberOneOrigin,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let referrer_url = unsafe {
        if !referrer.get().is_null() {
            let p = JS_GetScriptFilename(referrer.get());
            if !p.is_null() {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    };
    let spec_ptr = unsafe { GetModuleRequestSpecifier(raw_cx, module_request) };
    let spec = unsafe { js_string_to_rust(&mut cx, spec_ptr) };
    let resolved_url = with_active_state(|st| {
        resolve_specifier_with_import_map(&spec, &referrer_url, &st.doc.base_url, &st.import_map)
    })
    .unwrap_or_else(|| spec.clone());

    let global_ptr = unsafe { CurrentGlobalOrNull(raw_cx) };
    if global_ptr.is_null() {
        return false;
    }
    unsafe {
        let is_dynamic_import = if payload.get().is_object() {
            rooted!(&in(&cx) let p_obj = payload.get().to_object());
            IsPromiseObject(p_obj.handle())
        } else {
            false
        };

        rooted!(&in(&cx) let glob_root = global_ptr);
        let cache_obj = get_or_init_mod_cache(&mut cx, glob_root.handle());
        rooted!(&in(&cx) let cache_root = cache_obj);
        if let Ok(ckey) = CString::new(resolved_url.as_str()) {
            rooted!(&in(&cx) let mut cached_val = UndefinedValue());
            if JS_GetProperty(
                &mut cx,
                cache_root.handle(),
                ckey.as_ptr(),
                cached_val.handle_mut(),
            ) && cached_val.get().is_object()
            {
                rooted!(&in(&cx) let cached_mod = cached_val.get().to_object());
                return FinishLoadingImportedModule(
                    raw_cx,
                    referrer,
                    module_request,
                    payload,
                    cached_mod.handle().into(),
                    true,
                );
            }
        }

        let Some(dep_src) = resolve_module_source(&resolved_url) else {
            let msg = format!("Failed loading module '{spec}' ({resolved_url})");
            let jstr = new_js_string(&mut cx, &msg);
            rooted!(&in(&cx) let err_val = StringValue(&*jstr));
            return FinishLoadingImportedModuleFailed(raw_cx, payload, err_val.handle().into());
        };

        let cname = CString::new(resolved_url.as_str()).unwrap_or_else(|_| c"module.js".to_owned());
        let mod_type = GetModuleRequestType(raw_cx, module_request);
        let compiled = if mod_type == ModuleType::JSON {
            RawCompileJsonModule1(
                raw_cx,
                CompileOptionsWrapper::new(&cx, cname, 1).ptr,
                &mut transform_str_to_source_text(&dep_src),
            )
        } else {
            RawCompileModule1(
                raw_cx,
                CompileOptionsWrapper::new(&cx, cname, 1).ptr,
                &mut transform_str_to_source_text(&dep_src),
            )
        };

        if compiled.is_null() {
            let msg = take_pending_exception(&mut cx);
            let jstr = new_js_string(&mut cx, &msg);
            rooted!(&in(&cx) let err_val = StringValue(&*jstr));
            return FinishLoadingImportedModuleFailed(raw_cx, payload, err_val.handle().into());
        }

        rooted!(&in(&cx) let dep_mod = compiled);
        if let Ok(ckey) = CString::new(resolved_url.as_str()) {
            rooted!(&in(&cx) let mval = ObjectValue(dep_mod.get()));
            let _ = JS_SetProperty(&mut cx, cache_root.handle(), ckey.as_ptr(), mval.handle());
        }
        register_module_url(&mut cx, glob_root.handle(), dep_mod.handle(), &resolved_url);

        if is_dynamic_import {
            MOD_LOAD_STACK.with(|s| s.borrow_mut().push((false, None)));
            rooted!(&in(&cx) let undef = UndefinedValue());
            let started = LoadRequestedModules(
                raw_cx,
                dep_mod.handle().into(),
                undef.handle().into(),
                Some(mod_load_resolved_cb),
                Some(mod_load_rejected_cb),
            );
            if !started {
                let _ = MOD_LOAD_STACK.with(|s| s.borrow_mut().pop());
                let msg = take_pending_exception(&mut cx);
                let jstr = new_js_string(&mut cx, &msg);
                rooted!(&in(&cx) let err_val = StringValue(&*jstr));
                return FinishLoadingImportedModuleFailed(raw_cx, payload, err_val.handle().into());
            }
            let (_, rej_msg) = MOD_LOAD_STACK
                .with(|s| s.borrow_mut().pop().unwrap_or((false, None)));
            if let Some(msg) = rej_msg {
                let jstr = new_js_string(&mut cx, &msg);
                rooted!(&in(&cx) let err_val = StringValue(&*jstr));
                return FinishLoadingImportedModuleFailed(raw_cx, payload, err_val.handle().into());
            }
        }

        FinishLoadingImportedModule(
            raw_cx,
            referrer,
            module_request,
            payload,
            dep_mod.handle().into(),
            true,
        )
    }
}

unsafe extern "C" fn borgor_module_metadata_hook(
    raw_cx: *mut RawJSContext,
    module_record: mozjs::jsapi::JS::Handle<*mut JSObject>,
    meta_object: mozjs::jsapi::JS::Handle<*mut JSObject>,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let global_ptr = unsafe { CurrentGlobalOrNull(raw_cx) };
    unsafe {
        let mut resolved = String::new();
        if !global_ptr.is_null() && !module_record.get().is_null() {
            rooted!(&in(&cx) let glob_root = global_ptr);
            let map_obj = get_or_init_mod_url_map(&mut cx, glob_root.handle());
            rooted!(&in(&cx) let map_root = map_obj);
            rooted!(&in(&cx) let mod_val = ObjectValue(module_record.get()));
            rooted!(&in(&cx) let mut url_val = UndefinedValue());
            if GetWeakMapEntry(
                &cx,
                map_root.handle(),
                mod_val.handle(),
                url_val.handle_mut(),
            ) && url_val.get().is_string()
            {
                resolved = js_value_to_string(&mut cx, url_val.handle());
            }
        }
        if resolved.is_empty() {
            resolved = with_active_state(|st| st.doc.base_url.clone()).unwrap_or_default();
        }
        let jstr = new_js_string(&mut cx, &resolved);
        rooted!(&in(&cx) let url_val = StringValue(&*jstr));
        rooted!(&in(&cx) let meta_root = meta_object.get());
        JS_DefineProperty(
            &mut cx,
            meta_root.handle(),
            c"url".as_ptr(),
            url_val.handle(),
            JSPROP_ENUMERATE as u32,
        )
    }
}

unsafe extern "C" fn log_unhandled_rejection_cb(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let msg = if args.argc_ > 0 {
        let h = unsafe { Handle::from_raw(args.get(0)) };
        let base = unsafe { js_value_to_string(&mut cx, h) };
        if h.get().is_object() {
            rooted!(&in(&cx) let obj = h.get().to_object());
            rooted!(&in(&cx) let mut stack_val = UndefinedValue());
            let mut stack_str = String::new();
            unsafe {
                if JS_GetProperty(
                    &mut cx,
                    obj.handle(),
                    c"stack".as_ptr(),
                    stack_val.handle_mut(),
                )
                    && !stack_val.get().is_undefined()
                    && !stack_val.get().is_null()
                {
                    stack_str = js_value_to_string(&mut cx, stack_val.handle());
                }
            }
            if stack_str.trim().is_empty() {
                base
            } else {
                format!("{base}\n{stack_str}")
            }
        } else {
            base
        }
    } else {
        "(empty rejection)".to_string()
    };
    with_active_state(|st| {
        st.console_logs.push(ConsoleEntry {
            level: ConsoleLevel::Warn,
            message: format!("Unhandled promise rejection: {msg}"),
        });
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn borgor_rejection_tracker(
    raw_cx: *mut RawJSContext,
    _muted_errors: bool,
    promise: mozjs::jsapi::JS::HandleObject,
    state: PromiseRejectionHandlingState,
    _data: *mut std::ffi::c_void,
) {
    if state == PromiseRejectionHandlingState::Unhandled {
        let Some(nn) = NonNull::new(raw_cx) else {
            return;
        };
        let mut logged_reaction = false;
        if !promise.get().is_null() {
            let cx = unsafe { JSContext::from_ptr(nn) };
            let _ar = if unsafe { CurrentGlobalOrNull(raw_cx) }.is_null() {
                None
            } else {
                Some(())
            };
            if _ar.is_some() {
                unsafe {
                    rooted!(&in(&cx) let prom_root = promise.get());
                    let fun = JS_NewFunction(
                        raw_cx,
                        Some(log_unhandled_rejection_cb),
                        1,
                        0,
                        c"borgorLogRejection".as_ptr(),
                    );
                    if !fun.is_null() {
                        rooted!(&in(&cx) let fun_obj = JS_GetFunctionObject(fun));
                        rooted!(&in(&cx) let null_obj = ptr::null_mut::<JSObject>());
                        if AddPromiseReactionsIgnoringUnhandledRejection(
                            raw_cx,
                            prom_root.handle().into(),
                            null_obj.handle().into(),
                            fun_obj.handle().into(),
                        ) {
                            logged_reaction = true;
                        }
                        JS_ClearPendingException(&cx);
                    }
                }
            } else if let Some(prom_nn) = NonNull::new(promise.get()) {
                // Enter the promise object's realm when no active global is set.
                let mut cx2 = unsafe { JSContext::from_ptr(nn) };
                let mut ar = AutoRealm::new(&mut cx2, prom_nn);
                unsafe {
                    let raw2 = ar.raw_cx();
                    let fun = JS_NewFunction(
                        raw2,
                        Some(log_unhandled_rejection_cb),
                        1,
                        0,
                        c"borgorLogRejection".as_ptr(),
                    );
                    if !fun.is_null() {
                        rooted!(&in(&ar) let fun_obj = JS_GetFunctionObject(fun));
                        rooted!(&in(&ar) let null_obj = ptr::null_mut::<JSObject>());
                        rooted!(&in(&ar) let p2 = promise.get());
                        if AddPromiseReactionsIgnoringUnhandledRejection(
                            raw2,
                            p2.handle().into(),
                            null_obj.handle().into(),
                            fun_obj.handle().into(),
                        ) {
                            logged_reaction = true;
                        }
                        JS_ClearPendingException(&ar);
                    }
                }
            }
        }
        if !logged_reaction {
            with_active_state(|st| {
                st.console_logs.push(ConsoleEntry {
                    level: ConsoleLevel::Warn,
                    message: "Unhandled promise rejection".to_string(),
                });
            });
        }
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
    if js.is_null() {
        unsafe {
            if mozjs::jsapi::JS_IsExceptionPending(cx.raw_cx()) {
                JS_ClearPendingException(cx);
            }
        }
        return String::new();
    }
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

unsafe fn new_js_string(cx: &mut JSContext, s: &str) -> *mut mozjs::jsapi::JSString {
    if s.is_ascii() {
        unsafe { JS_NewStringCopyN(cx, s.as_ptr() as *const c_char, s.len()) }
    } else {
        let utf16: Vec<u16> = s.encode_utf16().collect();
        unsafe { JS_NewUCStringCopyN(cx, utf16.as_ptr(), utf16.len()) }
    }
}

unsafe fn set_return_str(cx: &mut JSContext, args: &CallArgs, s: &str) {
    let jstr = unsafe { new_js_string(cx, s) };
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

unsafe extern "C" fn native_query_within(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let scope_id = unsafe { arg_i32(&args, 0) };
    let sel = unsafe { arg_string(&mut cx, &args, 1) };
    let joined = if scope_id >= 0 {
        with_active_state(|st| {
            st.doc
                .query_selector_within(NodeId(scope_id as usize), &sel)
                .into_iter()
                .map(|id| id.0.to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &joined) };
    true
}

unsafe extern "C" fn native_matches(raw_cx: *mut RawJSContext, argc: u32, vp: *mut Value) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let sel = unsafe { arg_string(&mut cx, &args, 1) };
    let ok = if id >= 0 {
        with_active_state(|st| st.doc.matches_selector(NodeId(id as usize), &sel)).unwrap_or(false)
    } else {
        false
    };
    args.rval().set(BooleanValue(ok));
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
            st.mutation_queue.push(MutationEventRecord {
                kind: "characterData".to_string(),
                target: id as usize,
                attribute_name: None,
                added_nodes: Vec::new(),
                removed_nodes: Vec::new(),
            });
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
            st.mutation_queue.push(MutationEventRecord {
                kind: "childList".to_string(),
                target: id as usize,
                attribute_name: None,
                added_nodes: Vec::new(),
                removed_nodes: Vec::new(),
            });
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_get_inner_html(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let html = if id >= 0 {
        with_active_state(|st| st.doc.inner_html(NodeId(id as usize))).unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &html) };
    true
}

unsafe extern "C" fn native_get_outer_html(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let html = if id >= 0 {
        with_active_state(|st| st.doc.outer_html(NodeId(id as usize))).unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &html) };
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
            let nid = NodeId(id as usize);
            let unchanged = st
                .doc
                .node(nid)
                .as_element()
                .and_then(|el| el.get_attr(&name))
                .is_some_and(|old| old == val);
            if unchanged {
                return;
            }
            st.doc.set_attr(nid, &name, &val);
            st.dom_dirty = true;
            if st.mutation_queue.len() < 512 {
                st.mutation_queue.push(MutationEventRecord {
                    kind: "attributes".to_string(),
                    target: id as usize,
                    attribute_name: Some(name),
                    added_nodes: Vec::new(),
                    removed_nodes: Vec::new(),
                });
            }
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
                if st.mutation_queue.len() < 512 {
                    st.mutation_queue.push(MutationEventRecord {
                        kind: "attributes".to_string(),
                        target: id as usize,
                        attribute_name: Some(name),
                        added_nodes: Vec::new(),
                        removed_nodes: Vec::new(),
                    });
                }
            }
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_list_attrs(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let json = if id >= 0 {
        with_active_state(|st| {
            let pairs: Vec<(String, String)> = st
                .doc
                .node(NodeId(id as usize))
                .as_element()
                .map(|e| {
                    e.attrs
                        .iter()
                        .map(|a| (a.name.clone(), a.value.clone()))
                        .collect()
                })
                .unwrap_or_default();
            serde_json::to_string(&pairs).unwrap_or_else(|_| "[]".to_string())
        })
        .unwrap_or_else(|| "[]".to_string())
    } else {
        "[]".to_string()
    };
    unsafe { set_return_str(&mut cx, &args, &json) };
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
            st.mutation_queue.push(MutationEventRecord {
                kind: "childList".to_string(),
                target: parent as usize,
                attribute_name: None,
                added_nodes: vec![child as usize],
                removed_nodes: Vec::new(),
            });
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_insert_before(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let parent = unsafe { arg_i32(&args, 0) };
    let new_child = unsafe { arg_i32(&args, 1) };
    let ref_child = unsafe { arg_i32(&args, 2) };
    if parent >= 0 && new_child >= 0 {
        let rc = if ref_child >= 0 {
            Some(NodeId(ref_child as usize))
        } else {
            None
        };
        with_active_state(|st| {
            st.doc
                .insert_before(NodeId(parent as usize), NodeId(new_child as usize), rc);
            st.dom_dirty = true;
            st.mutation_queue.push(MutationEventRecord {
                kind: "childList".to_string(),
                target: parent as usize,
                attribute_name: None,
                added_nodes: vec![new_child as usize],
                removed_nodes: Vec::new(),
            });
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_clone_node(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let deep = if args.argc_ >= 2 {
        let v = *args.get(1);
        v.is_boolean() && v.to_boolean()
    } else {
        false
    };
    let cloned = if id >= 0 {
        with_active_state(|st| st.doc.clone_node(NodeId(id as usize), deep).0 as i32)
            .unwrap_or(-1)
    } else {
        -1
    };
    args.rval().set(Int32Value(cloned));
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
            st.mutation_queue.push(MutationEventRecord {
                kind: "childList".to_string(),
                target: parent as usize,
                attribute_name: None,
                added_nodes: Vec::new(),
                removed_nodes: vec![child as usize],
            });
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
                st.mutation_queue.push(MutationEventRecord {
                    kind: "childList".to_string(),
                    target: pid.0,
                    attribute_name: None,
                    added_nodes: Vec::new(),
                    removed_nodes: vec![nid.0],
                });
            }
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_parent_node(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let pid = if id >= 0 {
        with_active_state(|st| st.doc.find_parent(NodeId(id as usize)).map(|p| p.0 as i32))
            .flatten()
            .unwrap_or(-1)
    } else {
        -1
    };
    args.rval().set(Int32Value(pid));
    true
}

unsafe extern "C" fn native_children(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let joined = if id >= 0 {
        with_active_state(|st| {
            st.doc
                .node(NodeId(id as usize))
                .children
                .iter()
                .map(|c| c.0.to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &joined) };
    true
}

unsafe extern "C" fn native_sibling(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let dir = unsafe { arg_i32(&args, 1) };
    let sid = if id >= 0 {
        with_active_state(|st| {
            let nid = NodeId(id as usize);
            if dir < 0 {
                st.doc.prev_sibling(nid)
            } else {
                st.doc.next_sibling(nid)
            }
            .map(|n| n.0 as i32)
        })
        .flatten()
        .unwrap_or(-1)
    } else {
        -1
    };
    args.rval().set(Int32Value(sid));
    true
}

unsafe extern "C" fn native_node_info(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let json = if id >= 0 {
        with_active_state(|st| {
            match &st.doc.node(NodeId(id as usize)).kind {
                NodeKind::Element(el) => serde_json::json!({
                    "nodeType": 1,
                    "nodeName": el.tag_name.to_ascii_uppercase(),
                    "tagName": el.tag_name.to_ascii_uppercase(),
                }),
                NodeKind::Text(_) => serde_json::json!({
                    "nodeType": 3,
                    "nodeName": "#text",
                    "tagName": "",
                }),
                NodeKind::Comment(_) => serde_json::json!({
                    "nodeType": 8,
                    "nodeName": "#comment",
                    "tagName": "",
                }),
                NodeKind::Document => serde_json::json!({
                    "nodeType": 9,
                    "nodeName": "#document",
                    "tagName": "",
                }),
                NodeKind::Doctype { .. } => serde_json::json!({
                    "nodeType": 10,
                    "nodeName": "html",
                    "tagName": "",
                }),
            }
            .to_string()
        })
        .unwrap_or_else(|| r#"{"nodeType":1,"nodeName":"","tagName":""}"#.to_string())
    } else {
        r#"{"nodeType":1,"nodeName":"","tagName":""}"#.to_string()
    };
    unsafe { set_return_str(&mut cx, &args, &json) };
    true
}

unsafe extern "C" fn native_ancestor_chain(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let joined = if id >= 0 {
        with_active_state(|st| {
            st.doc
                .ancestor_chain(NodeId(id as usize))
                .into_iter()
                .map(|n| n.0.to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
    } else {
        String::new()
    };
    unsafe { set_return_str(&mut cx, &args, &joined) };
    true
}

unsafe extern "C" fn native_layout_rect(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let json = if id >= 0 {
        with_active_state(|st| {
            let m = st
                .layout_metrics
                .get(&NodeId(id as usize))
                .copied()
                .unwrap_or_default();
            let rx = m.x - st.scroll_x;
            let ry = m.y - st.scroll_y;
            serde_json::json!({
                "x": rx,
                "y": ry,
                "left": rx,
                "top": ry,
                "right": rx + m.width,
                "bottom": ry + m.height,
                "width": m.width,
                "height": m.height,
            })
            .to_string()
        })
        .unwrap_or_else(|| r#"{"x":0,"y":0,"left":0,"top":0,"right":0,"bottom":0,"width":0,"height":0}"#.to_string())
    } else {
        r#"{"x":0,"y":0,"left":0,"top":0,"right":0,"bottom":0,"width":0,"height":0}"#.to_string()
    };
    unsafe { set_return_str(&mut cx, &args, &json) };
    true
}

unsafe extern "C" fn native_open_popup(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let target = unsafe { arg_string(&mut cx, &args, 0) };
    with_active_state(|st| {
        st.pending_popups.push(target);
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_history_url(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let url = unsafe { arg_string(&mut cx, &args, 0) };
    with_active_state(|st| {
        st.doc.base_url = url.clone();
        st.pending_history_url = Some(url);
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_scroll_to(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let x = unsafe { arg_i32(&args, 0) }.max(0) as f32;
    let y = unsafe { arg_i32(&args, 1) }.max(0) as f32;
    with_active_state(|st| {
        st.pending_scroll = Some((x, y));
    });
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_http_request(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let method = unsafe { arg_string(&mut cx, &args, 0) };
    let raw_url = unsafe { arg_string(&mut cx, &args, 1) };
    let hdr_json = unsafe { arg_string(&mut cx, &args, 2) };
    let body_bytes: Option<Vec<u8>> = if args.argc_ >= 4 && !(*args.get(3)).is_null_or_undefined() {
        let raw_body = unsafe { arg_string(&mut cx, &args, 3) };
        if let Some(b64) = raw_body.strip_prefix("__BORGOR_B64__:") {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD
                .decode(b64)
                .ok()
                .or_else(|| Some(raw_body.into_bytes()))
        } else {
            Some(raw_body.into_bytes())
        }
    } else {
        None
    };

    let (cb_opt, base_url) = with_active_state(|st| (st.fetch_cb.clone(), st.doc.effective_base_url()))
        .unwrap_or((None, "about:blank".to_string()));
    let resolved_url = Url::parse(&base_url)
        .ok()
        .and_then(|b| b.join(raw_url.trim()).ok())
        .map(|u| u.to_string())
        .unwrap_or(raw_url);
    let headers: Vec<(String, String)> =
        serde_json::from_str(&hdr_json).unwrap_or_default();

    let out = if let Some(cb) = cb_opt {
        match cb(&method, &resolved_url, &headers, body_bytes.as_deref()) {
            Ok((status, final_url, resp_headers, body)) => {
                let ct = resp_headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
                    .map(|(_, v)| v.to_ascii_lowercase())
                    .unwrap_or_default();
                let is_binary_ct = ct.contains("wasm")
                    || ct.contains("octet-stream")
                    || ct.contains("protobuf")
                    || ct.starts_with("image/")
                    || ct.starts_with("audio/")
                    || ct.starts_with("video/");
                if !is_binary_ct && let Ok(text) = std::str::from_utf8(&body) {
                    serde_json::json!({
                        "ok_net": true,
                        "status": status,
                        "statusText": if status < 400 { "OK" } else { "Error" },
                        "url": final_url,
                        "headers": resp_headers,
                        "body": text,
                    })
                    .to_string()
                } else {
                    use base64::Engine as _;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&body);
                    serde_json::json!({
                        "ok_net": true,
                        "status": status,
                        "statusText": if status < 400 { "OK" } else { "Error" },
                        "url": final_url,
                        "headers": resp_headers,
                        "body_b64": b64,
                    })
                    .to_string()
                }
            }
            Err(err) => serde_json::json!({
                "ok_net": false,
                "error": err,
            })
            .to_string(),
        }
    } else {
        serde_json::json!({
            "ok_net": false,
            "error": "No fetch handler registered",
        })
        .to_string()
    };
    unsafe { set_return_str(&mut cx, &args, &out) };
    true
}

unsafe extern "C" fn native_canvas_op(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let op_json = unsafe { arg_string(&mut cx, &args, 1) };
    let cw = unsafe { arg_i32(&args, 2) };
    let ch = unsafe { arg_i32(&args, 3) };

    let res_str = if id >= 0 {
        with_active_state(|st| {
            let nid = NodeId(id as usize);
            let w = if cw > 0 { cw as u32 } else { 300 };
            let h = if ch > 0 { ch as u32 } else { 150 };
            let surf = st
                .canvases
                .entry(nid)
                .or_insert_with(|| CanvasSurface::new(w, h));
            if cw > 0 && ch > 0 && (op_json.contains("\"init\"") || op_json.contains("\"resize\"")) {
                surf.resize(w, h);
            }
            let out = surf.apply_op(&op_json);
            if surf.dirty {
                st.dom_dirty = true;
            }
            out
        })
        .flatten()
        .unwrap_or_default()
    } else {
        String::new()
    };
    if res_str.is_empty() {
        args.rval().set(NullValue());
    } else {
        unsafe { set_return_str(&mut cx, &args, &res_str) };
    }
    true
}

unsafe extern "C" fn native_idb_op(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let _origin_arg = unsafe { arg_string(&mut cx, &args, 0) };
    let op_json = unsafe { arg_string(&mut cx, &args, 1) };
    let res = with_active_state(|st| {
        let origin = Url::parse(&st.doc.base_url)
            .map(|u| u.origin().ascii_serialization())
            .unwrap_or_else(|_| "null".to_string());
        st.idb.execute_op(&origin, &op_json)
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.to_string());
    unsafe { set_return_str(&mut cx, &args, &res) };
    true
}

unsafe extern "C" fn native_ws_connect(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let url = unsafe { arg_string(&mut cx, &args, 0) };
    let res = with_active_state(|st| {
        let id = st.next_ws_id;
        st.next_ws_id += 1;
        match WsConnection::connect(id, &url, st.ws_events.clone()) {
            Ok(conn) => {
                st.websockets.insert(id, conn);
                serde_json::json!({ "ok": true, "id": id }).to_string()
            }
            Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
        }
    })
    .unwrap_or_else(|| r#"{"ok":false}"#.to_string());
    unsafe { set_return_str(&mut cx, &args, &res) };
    true
}

unsafe extern "C" fn native_ws_send(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let data = unsafe { arg_string(&mut cx, &args, 1) };
    let ok = if id > 0 {
        with_active_state(|st| {
            st.websockets
                .get(&(id as u32))
                .is_some_and(|w| w.send_text(&data).is_ok())
        })
        .unwrap_or(false)
    } else {
        false
    };
    args.rval().set(BooleanValue(ok));
    true
}

unsafe extern "C" fn native_ws_close(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let code = unsafe { arg_i32(&args, 1) }.max(1000) as u16;
    let reason = unsafe { arg_string(&mut cx, &args, 2) };
    if id > 0 {
        with_active_state(|st| {
            if let Some(mut w) = st.websockets.remove(&(id as u32)) {
                w.close(code, &reason);
            }
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_media_cmd(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    let cmd = unsafe { arg_string(&mut cx, &args, 1) };
    if id >= 0 {
        with_active_state(|st| {
            st.pending_media_cmds.push((NodeId(id as usize), cmd));
        });
    }
    args.rval().set(UndefinedValue());
    true
}

unsafe extern "C" fn native_submit_form(
    _raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let id = unsafe { arg_i32(&args, 0) };
    if id >= 0 {
        with_active_state(|st| {
            st.pending_form_submit = Some(NodeId(id as usize));
        });
    }
    args.rval().set(UndefinedValue());
    true
}

struct SyncJSClass(JSClass);
unsafe impl Sync for SyncJSClass {}

static HTML_ALL_CLASS: SyncJSClass = SyncJSClass(JSClass {
    name: c"HTMLAllCollection".as_ptr(),
    flags: JSCLASS_EMULATES_UNDEFINED,
    cOps: ptr::null(),
    spec: ptr::null(),
    ext: ptr::null(),
    oOps: ptr::null(),
});

unsafe extern "C" fn native_create_html_all(
    raw_cx: *mut RawJSContext,
    argc: u32,
    vp: *mut Value,
) -> bool {
    let mut cx = unsafe { JSContext::from_ptr(NonNull::new(raw_cx).unwrap()) };
    let args = unsafe { CallArgs::from_vp(vp, argc) };
    let obj = unsafe { JS_NewObject(&mut cx, &HTML_ALL_CLASS.0) };
    if obj.is_null() {
        args.rval().set(UndefinedValue());
    } else {
        args.rval().set(ObjectValue(obj));
    }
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
    fn executes_js_web_apis_promises_canvas_idb_and_modules() {
        let html = r#"<!doctype html>
        <html>
          <head><title>Initial</title></head>
          <body>
            <div id="wrap">
              <div id="msg" data-role="banner">Before</div>
              <button id="btn">Tap</button>
            </div>
            <canvas id="cv" width="64" height="32"></canvas>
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

        js.state().lock().unwrap().fetch_cb = Some(Arc::new(|method, url, _hdrs, _body| {
            Ok((
                200,
                url.to_string(),
                vec![("content-type".to_string(), "application/json".to_string())],
                format!(r#"{{"method":"{method}","ok":true}}"#).into_bytes(),
            ))
        }));

        let wd = js.evaluate("String(navigator.webdriver)", "test.js").unwrap();
        assert_eq!(wd, "false");

        js.evaluate(
            r##"
            console.log("hello from spidermonkey");
            localStorage.setItem("theme", "dark");
            document.title = "Updated Title";
            var msg = document.getElementById("msg");
            msg.textContent = "After JS";
            msg.classList.add("active");
            if (msg.dataset.role !== "banner") throw new Error("dataset failed");
            msg.dataset.state = "ready";

            // Capture + Bubble propagation
            var order = [];
            document.getElementById("wrap").addEventListener("click", function() { order.push("wrap-cap"); }, true);
            document.getElementById("btn").addEventListener("click", function() { order.push("btn"); });
            document.getElementById("wrap").addEventListener("click", function() { order.push("wrap-bub"); });
            document.getElementById("btn").click();
            if (order.join(",") !== "wrap-cap,btn,wrap-bub") throw new Error("bad phases: " + order.join(","));

            // Canvas 2D
            var ctx = document.getElementById("cv").getContext("2d");
            ctx.fillStyle = "#ff0000";
            ctx.fillRect(0, 0, 20, 20);
            ctx.fillStyle = "#ffffff";
            ctx.fillText("OK", 2, 16);

            // URL + History
            var u = new URL("https://example.com/path?a=1#h");
            if (u.searchParams.get("a") !== "1") throw new Error("URLSearchParams failed");
            history.pushState({ page: 2 }, "", "/spa/step2");

            // Promises & fetch() & MutationObserver
            globalThis.__asyncDone = false;
            globalThis.__mutationsSeen = 0;
            var mo = new MutationObserver(function(recs) { globalThis.__mutationsSeen += recs.length; });
            mo.observe(msg);
            msg.setAttribute("data-timer", "pending");

            fetch("/api/info").then(function(r) { return r.json(); }).then(function(d) {
                if (d.method === "GET" && d.ok) globalThis.__asyncDone = true;
            });

            // IndexedDB
            globalThis.__idbVal = "";
            var req = indexedDB.open("mydb", 1);
            req.onupgradeneeded = function(e) {
                e.target.result.createObjectStore("kv");
            };
            req.onsuccess = function(e) {
                var store = e.target.result.transaction(["kv"]).objectStore("kv");
                store.put({ hello: "world" }, "k1").onsuccess = function() {
                    store.get("k1").onsuccess = function(ge) {
                        globalThis.__idbVal = ge.target.result.hello;
                    };
                };
            };
            "##,
            "app.js",
        )
        .unwrap();

        // Pump microtasks & async callbacks
        for _ in 0..4 {
            let _ = js.evaluate("void 0", "pump.js");
            js.pump_due_timers();
        }

        // ES Module test (import.meta.url + relative import + importmap + re-export)
        let mod_doc = Document::parse_html(
            r#"<html><head><script type="importmap">{"imports":{"@pkg/":"https://cdn.example.com/pkg/"}}</script></head><body><div id="host"></div></body></html>"#,
            "https://example.com/app/index.html",
        );
        let mut js_mod = JsSession::new(&rt, mod_doc, false, 800.0, 600.0, "BorgorTest/1.0").unwrap();
        js_mod
            .evaluate_module(
                r#"
                import { greet } from "./lib.js";
                import { helper } from "@pkg/util.js";
                export const metaUrl = import.meta.url;
                globalThis.__modOut = greet("Borgor") + "|" + helper() + "|" + metaUrl;
                "#,
                "https://example.com/app/main.js",
                &|u| match u {
                    "https://example.com/app/lib.js" => {
                        Some(r#"export function greet(name) { return "Hi " + name; }"#.to_string())
                    }
                    "https://cdn.example.com/pkg/util.js" => {
                        Some(r#"export function helper() { return "UtilOK"; }"#.to_string())
                    }
                    _ => None,
                },
            )
            .unwrap();
        assert_eq!(
            js_mod.evaluate("globalThis.__modOut", "mcheck.js").unwrap(),
            "Hi Borgor|UtilOK|https://example.com/app/main.js"
        );
        assert_eq!(
            js_mod
                .evaluate(
                    r#"
                    const h = document.getElementById("host");
                    const sr = h.attachShadow({ mode: "open" });
                    const img = new Image(64, 32);
                    performance.mark("a");
                    performance.measure("m", "a");
                    const ev = document.createEvent("Event");
                    ev.initEvent("custom-ok", true, true);
                    (sr instanceof ShadowRoot) + ":" + (img.width === 64) + ":" + (performance.timing.responseStart > 0) + ":" + ev.type
                    "#,
                    "webapi_check.js"
                )
                .unwrap(),
            "true:true:true:custom-ok"
        );
        drop(js_mod);

        js.evaluate_module(
            r#"
            import { greet } from "./lib.js";
            globalThis.__modOut = greet("Borgor");
            "#,
            "https://example.com/main.js",
            &|u| {
                if u == "https://example.com/lib.js" {
                    Some(r#"export function greet(name) { return "Hi " + name; }"#.to_string())
                } else {
                    None
                }
            },
        )
        .unwrap();

        js.evaluate(
            r#"
            globalThis.__asyncAwaitVal = 0;
            (async function() {
                const x = await Promise.resolve(7);
                globalThis.__asyncAwaitVal = x * 6;
            })();
            "#,
            "async_test.js",
        )
        .unwrap();

        assert_eq!(js.evaluate("String(globalThis.__asyncDone)", "c1.js").unwrap(), "true");
        assert_eq!(js.evaluate("String(globalThis.__asyncAwaitVal)", "c1b.js").unwrap(), "42");
        assert_eq!(js.evaluate("globalThis.__idbVal", "c2.js").unwrap(), "world");
        assert_eq!(js.evaluate("globalThis.__modOut", "c3.js").unwrap(), "Hi Borgor");
        assert!(
            js.evaluate("String(globalThis.__mutationsSeen)", "c4.js")
                .unwrap()
                .parse::<i32>()
                .unwrap()
                >= 1
        );

        assert_eq!(
            js.evaluate(
                r#"
                const allChecks = [
                    typeof document.all === "undefined",
                    Boolean(document.all) === false,
                    document.all == undefined,
                    document.all == null,
                    document.all !== undefined,
                    document.all !== null
                ].every(Boolean);

                const frag = new DocumentFragment();
                const fragChecks = frag.nodeType === 11 && frag.ownerDocument === document && typeof frag.ownerDocument.createElement === "function";

                const st = document.createElement("style");
                st.textContent = ".card { color: red; } @media (min-width: 600px) { .card { color: blue; } }";
                document.head.appendChild(st);
                const cssChecks = st.sheet && st.sheet.cssRules.length === 2
                    && st.sheet.cssRules[0].selectorText === ".card"
                    && st.sheet.cssRules[0].style.color === "red"
                    && st.sheet.cssRules[1].type === 4
                    && st.sheet.cssRules[1].cssRules[0].selectorText === ".card";

                const sel = document.createElement("select");
                const o1 = new Option("English", "en", true, true);
                const o2 = new Option("Japanese", "ja", false, false);
                sel.appendChild(o1);
                sel.appendChild(o2);
                const selectChecks = sel.options.length === 2 && sel.selectedIndex === 0 && sel.value === "en" && o1.selected === true && o2.selected === false;

                [allChecks, fragChecks, cssChecks, selectChecks].join(":")
                "#,
                "compat_checks.js",
            )
            .unwrap(),
            "true:true:true:true"
        );

        assert_eq!(
            js.evaluate(
                r##"
                const a = document.createElement("meta");
                a.setAttribute("name", "description");
                a.setAttribute("content", "hello");
                const b = document.createElement("meta");
                b.setAttribute("name", "description");
                b.setAttribute("content", "hello");
                const c = document.createElement("meta");
                c.setAttribute("name", "description");
                c.setAttribute("content", "different");
                const eqOk = a.isEqualNode(b) === true && a.isEqualNode(c) === false && a.isSameNode(a) === true && a.isSameNode(b) === false;

                const txt = document.createTextNode("hi");
                const matchesOk = txt.matches(".foo") === false;

                const listOk = typeof document.querySelectorAll("div").item === "function"
                    && typeof document.getElementsByTagName("body").item === "function"
                    && typeof document.body.childNodes.item === "function"
                    && typeof document.children.item === "function"
                    && document.getElementsByTagName("body").item(0) === document.body;

                const cssSupOk = CSS.supports("display", "flex") === true
                    && CSS.supports("display", "grid") === true
                    && CSS.supports("position", "sticky") === true
                    && CSS.supports("--brand", "#fff") === true
                    && CSS.supports("(display: grid) and (gap: 1rem)") === true
                    && CSS.supports("not (display: bogus-xyz)") === true
                    && CSS.supports("display", "bogus-xyz") === false
                    && CSS.supports("bogus-prop", "1") === false;

                const workerOk = typeof Worker === "function" && typeof SharedWorker === "function"
                    && typeof WebAssembly.instantiateStreaming === "function"
                    && typeof WebAssembly.compileStreaming === "function";

                const attrNode = a.getAttributeNode("content");
                a.removeAttributeNode(attrNode);
                const attrOk = attrNode !== null && attrNode.value === "hello" && a.getAttribute("content") === null;

                const rect = new DOMRect(10, 20, 100, 50);
                const geomSwOk = rect.right === 110 && rect.bottom === 70
                    && typeof postMessage === "function"
                    && typeof FileList === "function"
                    && typeof ServiceWorkerRegistration === "function"
                    && typeof navigator.serviceWorker === "object";

                [eqOk, matchesOk, listOk, cssSupOk, workerOk, attrOk, geomSwOk].join(":")
                "##,
                "web_compat_2.js",
            )
            .unwrap(),
            "true:true:true:true:true:true:true"
        );

        // Regression test for wix.com SIGSEGV: returning a Symbol or throwing toString()
        // must never dereference a null JSString* inside js_value_to_string.
        let sym_res = js.evaluate("Symbol('safe')", "sym_safe.js").unwrap();
        assert!(sym_res.is_empty());
        let throw_to_str = js
            .evaluate("({ toString() { throw new Error('boom'); } })", "throw_tostr.js")
            .unwrap();
        assert!(throw_to_str.is_empty());

        {
            let state = js.state();
            let guard = state.lock().unwrap();
            assert_eq!(guard.doc.title(), "Updated Title");
            let cv_id = guard.doc.get_element_by_id("cv").unwrap();
            let surf = guard.canvases.get(&cv_id).expect("canvas surface created");
            let rgba = surf.to_rgba_straight();
            assert!(rgba[0] > 200 && rgba[1] < 20 && rgba[3] == 255);
            assert_eq!(guard.pending_history_url.as_deref(), Some("https://example.com/spa/step2"));
        }
        drop(js);
        drop(rt);
        drop(engine);
    }
}
