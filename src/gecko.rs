use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::config::{LaunchOptions, find_gecko_binary};
use crate::gecko_ipc::{
    AddonInfo, DownloadItem, FindResult, GeckoIpcConnection, GeckoIpcError, GeckoIpcListener,
    IpcPushEvent, RawTabInfo, TabSnapshot, sync_autoconfig_to_app_dir,
};
use crate::settings::{BrowserSettings, StartupMode, data_root_dir};
use crate::start_page::write_start_page;

#[cfg(target_os = "linux")]
const X11_PREEMBED_SHIM_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/libborgor_x11_shim.so"));

#[cfg(target_os = "linux")]
fn write_x11_preembed_shim_in(dir: &Path, filename: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    if fs::create_dir_all(dir).is_err() {
        return None;
    }
    let target = dir.join(filename);
    if let Ok(meta) = fs::metadata(&target)
        && meta.is_file()
        && meta.len() == X11_PREEMBED_SHIM_BYTES.len() as u64
    {
        return Some(target);
    }

    let tmp = dir.join(format!(".{filename}.{}.tmp", std::process::id()));
    if fs::write(&tmp, X11_PREEMBED_SHIM_BYTES).is_err() {
        let _ = fs::remove_file(&tmp);
        return None;
    }
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    if fs::rename(&tmp, &target).is_ok() || target.is_file() {
        let _ = fs::remove_file(&tmp);
        return Some(target);
    }
    let _ = fs::remove_file(&tmp);
    None
}

#[cfg(target_os = "linux")]
fn ensure_x11_preembed_shim(profile_path: &Path) -> Option<PathBuf> {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in X11_PREEMBED_SHIM_BYTES {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let filename = format!("libborgor_x11_shim_{hash:016x}.so");

    let candidate_dirs = [
        data_root_dir().join("runtime"),
        profile_path.to_path_buf(),
        std::env::temp_dir(),
    ];

    for dir in candidate_dirs {
        if let Some(target) = write_x11_preembed_shim_in(&dir, &filename) {
            return Some(target);
        }
    }

    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabInfo {
    pub handle: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub enum GeckoCommand {
    Navigate(String),
    Back,
    Forward,
    Reload,
    HardReload,
    Stop,
    OpenHome,
    NewTab(Option<String>),
    SwitchTab(String),
    CloseTab(String),
    SetDarkMode(bool),
    SetZoom(f64),
    InstallAddon(String),
    SetAddonEnabled {
        id: String,
        enabled: bool,
    },
    UninstallAddon(String),
    RefreshAddons,
    FindInPage {
        query: String,
        backwards: bool,
        case_sensitive: bool,
        again: bool,
    },
    ClearFind,
    ApplySettings(BrowserSettings),
    ClearBrowsingData,
    ClearDownloads,
    ToggleDevTools,
    ViewSource,
    PrintPage,
    SavePage,
    ExitDomFullscreen,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum GeckoEvent {
    Starting(String),
    Ready {
        pid: Option<u32>,
        version: String,
        active_handle: String,
        start_page_url: String,
        tabs: Vec<TabInfo>,
    },
    StateSync {
        active_handle: String,
        snapshot: TabSnapshot,
        tabs: Vec<TabInfo>,
    },
    DomFullscreen(bool),
    AddonsUpdated(Vec<AddonInfo>),
    AddonMessage(String),
    DownloadsUpdated(Vec<DownloadItem>),
    FindUpdated(FindResult),
    DataCleared,
    Shortcut(String),
    Error(String),
    Exited(String),
}

pub struct GeckoBackend {
    cmd_tx: Sender<GeckoCommand>,
    pub event_rx: Receiver<GeckoEvent>,
    worker_handle: Option<JoinHandle<()>>,
}

impl GeckoBackend {
    pub fn spawn(
        options: LaunchOptions,
        settings: BrowserSettings,
        repaint_wake: Box<dyn Fn() + Send>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();

        let worker_handle = thread::Builder::new()
            .name("gecko-worker".to_string())
            .spawn(move || {
                run_worker(options, settings, cmd_rx, event_tx, repaint_wake);
            })
            .expect("failed to spawn gecko-worker thread");

        Self {
            cmd_tx,
            event_rx,
            worker_handle: Some(worker_handle),
        }
    }

    pub fn send(&self, cmd: GeckoCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(GeckoCommand::Shutdown);
        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for GeckoBackend {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct GeckoProcess {
    child: Child,
    profile_path: PathBuf,
    _temp_profile: Option<TempDir>,
}

impl GeckoProcess {
    fn spawn(
        options: &LaunchOptions,
        settings: &BrowserSettings,
        ipc_port: u16,
        ipc_token: &str,
    ) -> Result<(Self, String), String> {
        let firefox_bin = find_gecko_binary(options.firefox_bin.as_deref())?;
        if let Some(app_dir) = firefox_bin.parent() {
            let _ = sync_autoconfig_to_app_dir(app_dir);
        }

        let (profile_path, temp_profile) = match &options.profile_dir {
            Some(dir) if !options.ephemeral_profile => {
                fs::create_dir_all(dir)
                    .map_err(|e| format!("failed to create profile dir {}: {e}", dir.display()))?;
                (dir.clone(), None)
            }
            _ => {
                let tmp = tempfile::Builder::new()
                    .prefix("borgor-gecko-")
                    .tempdir()
                    .map_err(|e| format!("failed to create temporary Gecko profile: {e}"))?;
                (tmp.path().to_path_buf(), Some(tmp))
            }
        };

        write_profile_files(&profile_path, settings)?;
        let start_page_url = write_start_page(&profile_path, settings.search_engine)?;

        let log_path = profile_path.join("gecko.stderr.log");
        let stderr_stdio = match File::create(&log_path) {
            Ok(file) => Stdio::from(file),
            Err(_) => Stdio::null(),
        };

        let mut cmd = Command::new(&firefox_bin);
        cmd.arg("--no-remote")
            .arg("--profile")
            .arg(&profile_path)
            .arg("about:blank")
            .env("BORGOR_IPC_PORT", ipc_port.to_string())
            .env("BORGOR_IPC_TOKEN", ipc_token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr_stdio);

        if options.embed_x11 {
            cmd.env("GDK_BACKEND", "x11");
            cmd.env("MOZ_ENABLE_WAYLAND", "0");
            cmd.env("BORGOR_EMBED_X11", "1");
            if std::env::var_os("MOZ_USE_XINPUT2").is_none() {
                cmd.env("MOZ_USE_XINPUT2", "1");
            }
            #[cfg(target_os = "linux")]
            if let Some(parent_xid) = options.x11_parent_window
                && let Some(shim_path) = ensure_x11_preembed_shim(&profile_path)
            {
                let ld_preload = match std::env::var("LD_PRELOAD") {
                    Ok(existing) if !existing.trim().is_empty() => {
                        format!("{}:{existing}", shim_path.display())
                    }
                    _ => shim_path.display().to_string(),
                };
                cmd.env("LD_PRELOAD", ld_preload);
                cmd.env("BORGOR_PARENT_XID", format!("0x{parent_xid:x}"));
                if let Some([ix, iy, iw, ih]) = options.x11_initial_rect {
                    cmd.env("BORGOR_INIT_X", ix.to_string());
                    cmd.env("BORGOR_INIT_Y", iy.to_string());
                    cmd.env("BORGOR_INIT_W", iw.max(100).to_string());
                    cmd.env("BORGOR_INIT_H", ih.max(100).to_string());
                }
            }
        } else {
            cmd.env("BORGOR_EMBED_X11", "0");
        }

        let child = cmd.spawn().map_err(|e| {
            format!(
                "failed to launch Gecko binary {}: {e}",
                firefox_bin.display()
            )
        })?;

        Ok((
            Self {
                child,
                profile_path,
                _temp_profile: temp_profile,
            },
            start_page_url,
        ))
    }

    fn kill_and_wait(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for GeckoProcess {
    fn drop(&mut self) {
        self.kill_and_wait();
    }
}

pub fn write_profile_files(profile_dir: &Path, settings: &BrowserSettings) -> Result<(), String> {
    let chrome_dir = profile_dir.join("chrome");
    fs::create_dir_all(&chrome_dir)
        .map_err(|e| format!("failed to create {}: {e}", chrome_dir.display()))?;

    let user_chrome_css = r#"
#navigator-toolbox,
#TabsToolbar,
#nav-bar,
#PersonalToolbar,
#titlebar,
#toolbar-menubar,
#notifications-box {
  visibility: collapse !important;
  min-height: 0 !important;
  height: 0 !important;
  border: 0 !important;
}

#browser,
#appcontent,
#tabbrowser-tabbox,
.browserContainer {
  border: 0 !important;
  margin: 0 !important;
  padding: 0 !important;
}
"#;
    fs::write(chrome_dir.join("userChrome.css"), user_chrome_css)
        .map_err(|e| format!("failed to write userChrome.css: {e}"))?;

    let color_scheme_override = if settings.dark_mode { 0 } else { 1 };
    let sw_render_line = if settings.software_render {
        "user_pref(\"gfx.webrender.software\", true);\n"
    } else {
        ""
    };
    let dl_dir_json =
        serde_json::to_string(&settings.download_dir.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "\"/tmp\"".to_string());

    let user_js = format!(
        r#"user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);
user_pref("browser.tabs.inTitlebar", 0);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.homepage", "about:blank");
user_pref("browser.startup.page", 0);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("termsofuse.bypassNotification", true);
user_pref("browser.preonboarding.enabled", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("browser.tabs.warnOnCloseOtherTabs", false);
user_pref("browser.link.open_newwindow", 3);
user_pref("browser.link.open_newwindow.restriction", 0);
user_pref("pdfjs.disabled", false);
user_pref("xpinstall.enabled", true);
user_pref("dom.disable_open_during_load", {block_popups});
user_pref("dom.security.https_only_mode", {https_only});
user_pref("privacy.donottrackheader.enabled", {dnt});
user_pref("privacy.trackingprotection.enabled", {tp});
user_pref("javascript.enabled", {js_enabled});
user_pref("browser.download.folderList", 2);
user_pref("browser.download.useDownloadDir", true);
user_pref("browser.download.dir", {dl_dir_json});
user_pref("layout.css.prefers-color-scheme.content-override", {color_scheme_override});
{sw_render_line}"#,
        block_popups = settings.block_popups,
        https_only = settings.https_only_mode,
        dnt = settings.do_not_track,
        tp = settings.tracking_protection,
        js_enabled = settings.javascript_enabled,
    );

    fs::write(profile_dir.join("user.js"), user_js)
        .map_err(|e| format!("failed to write user.js: {e}"))?;
    Ok(())
}

fn emit(tx: &Sender<GeckoEvent>, wake: &dyn Fn(), event: GeckoEvent) {
    let _ = tx.send(event);
    wake();
}

fn normalize_tabs(raw: Vec<RawTabInfo>, active_handle: &str, snapshot: &TabSnapshot) -> Vec<TabInfo> {
    raw.into_iter()
        .map(|t| {
            let mut title = t.title;
            let mut url = t.url;
            if t.handle == active_handle {
                if !snapshot.title.is_empty() {
                    title = snapshot.title.clone();
                }
                if !snapshot.url.is_empty() {
                    url = snapshot.url.clone();
                }
            }
            if title.is_empty() {
                title = if url.is_empty() {
                    "New Tab".to_string()
                } else {
                    url.clone()
                };
            }
            TabInfo {
                handle: t.handle,
                title,
                url,
            }
        })
        .collect()
}

fn home_target(settings: &BrowserSettings, start_page_url: &str) -> String {
    match settings.startup_mode {
        StartupMode::StartPage => start_page_url.to_string(),
        StartupMode::CustomHomepage => {
            let trimmed = settings.custom_homepage.trim();
            if trimmed.is_empty() {
                start_page_url.to_string()
            } else {
                trimmed.to_string()
            }
        }
    }
}

fn stderr_tail(profile_dir: &Path) -> String {
    let path = profile_dir.join("gecko.stderr.log");
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = trimmed.lines().rev().take(6).collect();
    let ordered: Vec<&str> = lines.into_iter().rev().collect();
    format!(" ({})", ordered.join(" | "))
}

fn run_worker(
    options: LaunchOptions,
    mut settings: BrowserSettings,
    cmd_rx: Receiver<GeckoCommand>,
    event_tx: Sender<GeckoEvent>,
    repaint_wake: Box<dyn Fn() + Send>,
) {
    emit(
        &event_tx,
        &*repaint_wake,
        GeckoEvent::Starting("Preparing bundled Mozilla Gecko engine...".to_string()),
    );

    let listener = match GeckoIpcListener::bind() {
        Ok(l) => l,
        Err(err) => {
            emit(&event_tx, &*repaint_wake, GeckoEvent::Error(err));
            return;
        }
    };

    let (mut proc_guard, mut start_page_url) =
        match GeckoProcess::spawn(&options, &settings, listener.port, &listener.token) {
            Ok(pair) => pair,
            Err(err) => {
                emit(&event_tx, &*repaint_wake, GeckoEvent::Error(err));
                return;
            }
        };

    emit(
        &event_tx,
        &*repaint_wake,
        GeckoEvent::Starting("Connecting to Gecko AutoConfig bridge...".to_string()),
    );

    let deadline = Instant::now() + Duration::from_secs(30);
    let (mut client, ready) = loop {
        match listener.try_accept() {
            Ok(Some(accepted)) => break accepted,
            Ok(None) => {}
            Err(err) => {
                emit(
                    &event_tx,
                    &*repaint_wake,
                    GeckoEvent::Error(format!(
                        "Could not connect to Gecko AutoConfig bridge: {err}{}",
                        stderr_tail(&proc_guard.profile_path)
                    )),
                );
                return;
            }
        }

        if let Ok(Some(status)) = proc_guard.child.try_wait() {
            emit(
                &event_tx,
                &*repaint_wake,
                GeckoEvent::Exited(format!(
                    "Gecko exited during startup ({status}){}",
                    stderr_tail(&proc_guard.profile_path)
                )),
            );
            return;
        }

        while let Ok(cmd) = cmd_rx.try_recv() {
            if matches!(cmd, GeckoCommand::Shutdown) {
                proc_guard.kill_and_wait();
                return;
            }
        }

        if Instant::now() >= deadline {
            emit(
                &event_tx,
                &*repaint_wake,
                GeckoEvent::Error(format!(
                    "Timed out waiting for Gecko AutoConfig bridge on port {}{}",
                    listener.port,
                    stderr_tail(&proc_guard.profile_path)
                )),
            );
            return;
        }

        thread::sleep(Duration::from_millis(25));
    };

    if (settings.default_zoom - 1.0).abs() > 0.01 {
        let _ = client.set_zoom(settings.default_zoom);
    }

    let first_url = options
        .initial_url
        .clone()
        .unwrap_or_else(|| home_target(&settings, &start_page_url));

    if let Err(err) = client.navigate(&first_url, true) {
        emit(
            &event_tx,
            &*repaint_wake,
            GeckoEvent::Error(format!("Initial navigation failed: {err}")),
        );
    }

    let pid = Some(proc_guard.child.id());
    let active_handle = ready.active_handle.clone();
    let mut known_tabs = normalize_tabs(ready.tabs, &active_handle, &ready.snapshot);
    if known_tabs.is_empty() {
        known_tabs.push(TabInfo {
            handle: active_handle.clone(),
            title: "New Tab".to_string(),
            url: first_url,
        });
    }

    emit(
        &event_tx,
        &*repaint_wake,
        GeckoEvent::Ready {
            pid,
            version: ready.version,
            active_handle,
            start_page_url: start_page_url.clone(),
            tabs: known_tabs.clone(),
        },
    );

    if let Ok(addons) = client.list_user_addons() {
        emit(
            &event_tx,
            &*repaint_wake,
            GeckoEvent::AddonsUpdated(addons),
        );
    }
    if let Ok(downloads) = client.list_downloads() {
        emit(
            &event_tx,
            &*repaint_wake,
            GeckoEvent::DownloadsUpdated(downloads),
        );
    }

    let mut last_periodic_check = Instant::now();
    loop {
        if !drain_ipc_events(
            &mut client,
            &mut known_tabs,
            &event_tx,
            &*repaint_wake,
            &proc_guard.profile_path,
        ) {
            break;
        }

        match cmd_rx.recv_timeout(Duration::from_millis(12)) {
            Ok(cmd) => {
                if !handle_command(
                    cmd,
                    &mut client,
                    &mut known_tabs,
                    &proc_guard.profile_path,
                    &mut start_page_url,
                    &mut settings,
                    &event_tx,
                    &*repaint_wake,
                ) {
                    break;
                }
                while let Ok(extra_cmd) = cmd_rx.try_recv() {
                    if !handle_command(
                        extra_cmd,
                        &mut client,
                        &mut known_tabs,
                        &proc_guard.profile_path,
                        &mut start_page_url,
                        &mut settings,
                        &event_tx,
                        &*repaint_wake,
                    ) {
                        proc_guard.kill_and_wait();
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                let _ = client.quit();
                break;
            }
        }

        if last_periodic_check.elapsed() >= Duration::from_millis(1500) {
            if let Ok(Some(status)) = proc_guard.child.try_wait() {
                emit(
                    &event_tx,
                    &*repaint_wake,
                    GeckoEvent::Exited(format!("Gecko exited ({status})")),
                );
                break;
            }
            if let Ok(downloads) = client.list_downloads() {
                emit(
                    &event_tx,
                    &*repaint_wake,
                    GeckoEvent::DownloadsUpdated(downloads),
                );
            }
            last_periodic_check = Instant::now();
        }
    }

    proc_guard.kill_and_wait();
}

fn drain_ipc_events(
    client: &mut GeckoIpcConnection,
    known_tabs: &mut Vec<TabInfo>,
    event_tx: &Sender<GeckoEvent>,
    repaint_wake: &dyn Fn(),
    profile_path: &Path,
) -> bool {
    for ev in client.poll_events() {
        match ev {
            IpcPushEvent::State {
                active_handle,
                tabs,
                snapshot,
            } => {
                let normalized = normalize_tabs(tabs, &active_handle, &snapshot);
                *known_tabs = normalized.clone();
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::StateSync {
                        active_handle,
                        snapshot,
                        tabs: normalized,
                    },
                );
            }
            IpcPushEvent::DomFullscreen(active) => {
                emit(event_tx, repaint_wake, GeckoEvent::DomFullscreen(active));
            }
            IpcPushEvent::Shortcut(action) => {
                emit(event_tx, repaint_wake, GeckoEvent::Shortcut(action));
            }
            IpcPushEvent::Error(err) => {
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::Error(format!("Gecko error: {err}")),
                );
            }
            IpcPushEvent::Closed => {
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::Exited(format!(
                        "Gecko IPC disconnected{}",
                        stderr_tail(profile_path)
                    )),
                );
                return false;
            }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn handle_command(
    cmd: GeckoCommand,
    client: &mut GeckoIpcConnection,
    known_tabs: &mut Vec<TabInfo>,
    profile_path: &Path,
    start_page_url: &mut String,
    settings: &mut BrowserSettings,
    event_tx: &Sender<GeckoEvent>,
    repaint_wake: &dyn Fn(),
) -> bool {
    let result: Result<(), GeckoIpcError> = match cmd {
        GeckoCommand::Navigate(url) => client.navigate(&url, false),
        GeckoCommand::Back => client.back(),
        GeckoCommand::Forward => client.forward(),
        GeckoCommand::Reload => client.reload(false),
        GeckoCommand::HardReload => client.reload(true),
        GeckoCommand::Stop => client.stop(),
        GeckoCommand::OpenHome => {
            let target = home_target(settings, start_page_url);
            client.navigate(&target, false)
        }
        GeckoCommand::NewTab(url) => {
            let target = url.unwrap_or_else(|| start_page_url.clone());
            client.new_tab(Some(&target)).map(|_| ())
        }
        GeckoCommand::SwitchTab(handle) => client.switch_tab(&handle),
        GeckoCommand::CloseTab(handle) => {
            if known_tabs.len() <= 1 {
                Ok(())
            } else {
                client.close_tab(&handle).map(|_| ())
            }
        }
        GeckoCommand::SetDarkMode(dark) => {
            settings.dark_mode = dark;
            client.set_dark_mode(dark)
        }
        GeckoCommand::SetZoom(zoom) => client.set_zoom(zoom),
        GeckoCommand::InstallAddon(input) => match client.install_addon(&input) {
            Ok((msg, addons)) => {
                emit(event_tx, repaint_wake, GeckoEvent::AddonMessage(msg));
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
                Ok(())
            }
            Err(err) => {
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::AddonMessage(format!("Install failed: {err}")),
                );
                Ok(())
            }
        },
        GeckoCommand::SetAddonEnabled { id, enabled } => match client.set_addon_enabled(&id, enabled)
        {
            Ok(addons) => {
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
                Ok(())
            }
            Err(err) => Err(err),
        },
        GeckoCommand::UninstallAddon(id) => match client.uninstall_addon(&id) {
            Ok(addons) => {
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::AddonMessage(format!("Removed add-on: {id}")),
                );
                Ok(())
            }
            Err(err) => Err(err),
        },
        GeckoCommand::RefreshAddons => match client.list_user_addons() {
            Ok(addons) => {
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
                Ok(())
            }
            Err(err) => Err(err),
        },
        GeckoCommand::FindInPage {
            query,
            backwards,
            case_sensitive,
            again,
        } => match client.find_in_page(&query, backwards, case_sensitive, again) {
            Ok(res) => {
                emit(event_tx, repaint_wake, GeckoEvent::FindUpdated(res));
                Ok(())
            }
            Err(err) => Err(err),
        },
        GeckoCommand::ClearFind => client.clear_find(),
        GeckoCommand::ApplySettings(new_settings) => {
            if new_settings.search_engine != settings.search_engine
                && let Ok(updated_start) =
                    write_start_page(profile_path, new_settings.search_engine)
            {
                *start_page_url = updated_start;
            }
            *settings = new_settings;
            client.apply_settings(settings)
        }
        GeckoCommand::ClearBrowsingData => {
            let res = client.clear_data();
            emit(event_tx, repaint_wake, GeckoEvent::DataCleared);
            res
        }
        GeckoCommand::ClearDownloads => match client.clear_downloads() {
            Ok(downloads) => {
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::DownloadsUpdated(downloads),
                );
                Ok(())
            }
            Err(err) => Err(err),
        },
        GeckoCommand::ToggleDevTools => client.toggle_devtools(),
        GeckoCommand::ViewSource => client.view_source(),
        GeckoCommand::PrintPage => client.print_page(),
        GeckoCommand::SavePage => client.save_page(),
        GeckoCommand::ExitDomFullscreen => client.exit_dom_fullscreen(),
        GeckoCommand::Shutdown => {
            let _ = client.quit();
            return false;
        }
    };

    if let Err(err) = result {
        emit(
            event_tx,
            repaint_wake,
            GeckoEvent::Error(format!("Gecko command error: {err}")),
        );
    }

    drain_ipc_events(client, known_tabs, event_tx, repaint_wake, profile_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_profile_user_js_and_user_chrome_without_marionette() {
        let dir = TempDir::new().unwrap();
        let settings = BrowserSettings {
            dark_mode: true,
            software_render: true,
            ..Default::default()
        };
        write_profile_files(dir.path(), &settings).unwrap();

        let user_js = fs::read_to_string(dir.path().join("user.js")).unwrap();
        assert!(!user_js.contains("marionette"));
        assert!(!user_js.contains("extensions.webapi.testing"));
        assert!(user_js.contains("content-override\", 0"));
        assert!(user_js.contains("gfx.webrender.software\", true"));
        assert!(user_js.contains("pdfjs.disabled\", false"));
        assert!(user_js.contains("xpinstall.enabled\", true"));

        let css = fs::read_to_string(dir.path().join("chrome").join("userChrome.css")).unwrap();
        assert!(css.contains("#navigator-toolbox"));
        assert!(css.contains("visibility: collapse"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn embedded_x11_preembed_shim_is_valid_elf_and_executable() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new().unwrap();
        let path = write_x11_preembed_shim_in(dir.path(), "shim.so").unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"\x7fELF"));
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_ne!(mode & 0o111, 0);

        let path2 = write_x11_preembed_shim_in(dir.path(), "shim.so").unwrap();
        assert_eq!(path, path2);
    }
}
