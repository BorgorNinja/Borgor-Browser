use std::fs::{self, File};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::config::{LaunchOptions, find_gecko_binary};
use crate::marionette::{AddonInfo, DownloadItem, FindResult, MarionetteClient, TabSnapshot};
use crate::settings::{BrowserSettings, StartupMode};
use crate::start_page::write_start_page;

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
    Stop,
    OpenHome,
    NewTab(Option<String>),
    SwitchTab(String),
    CloseTab(String),
    SetDarkMode(bool),
    SetZoom(f64),
    InstallAddon(String),
    SetAddonEnabled { id: String, enabled: bool },
    UninstallAddon(String),
    RefreshAddons,
    FindInPage {
        query: String,
        backwards: bool,
        case_sensitive: bool,
    },
    ClearFind,
    ApplySettings(BrowserSettings),
    ClearBrowsingData,
    ClearDownloads,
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
    AddonsUpdated(Vec<AddonInfo>),
    AddonMessage(String),
    DownloadsUpdated(Vec<DownloadItem>),
    FindUpdated(FindResult),
    DataCleared,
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
    profile_path: std::path::PathBuf,
    _temp_profile: Option<TempDir>,
}

impl GeckoProcess {
    fn spawn(
        options: &LaunchOptions,
        settings: &BrowserSettings,
        marionette_port: u16,
    ) -> Result<(Self, String), String> {
        let firefox_bin = find_gecko_binary(options.firefox_bin.as_deref())?;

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

        write_profile_files(&profile_path, marionette_port, settings)?;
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
            .arg("--marionette")
            .arg("about:blank")
            .env("MOZ_REMOTE_ALLOW_SYSTEM_ACCESS", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr_stdio);

        if options.embed_x11 {
            cmd.env("GDK_BACKEND", "x11");
            cmd.env("MOZ_ENABLE_WAYLAND", "0");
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

pub fn allocate_ephemeral_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("failed to bind ephemeral port for Marionette: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("failed to inspect local port: {e}"))?
        .port();
    Ok(port)
}

pub fn write_profile_files(
    profile_dir: &Path,
    marionette_port: u16,
    settings: &BrowserSettings,
) -> Result<(), String> {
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
user_pref("marionette.port", {marionette_port});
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
user_pref("extensions.webapi.testing", true);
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

fn sync_tabs_and_snapshot(
    client: &mut MarionetteClient,
    known_tabs: &mut Vec<TabInfo>,
) -> Option<(String, TabSnapshot)> {
    let handles = client.get_window_handles().ok()?;
    let active_handle = client.get_window_handle().ok()?;

    let chrome_tabs = client
        .with_chrome_script(
            "if (typeof gBrowser === 'undefined') return [];\
             return Array.from(gBrowser.tabs).map(t => ({\
               title: t.label || '',\
               url: (t.linkedBrowser && t.linkedBrowser.currentURI) ? t.linkedBrowser.currentURI.spec : ''\
             }));",
            &[],
        )
        .ok()
        .and_then(|v| v.as_array().cloned());

    let snapshot = client.query_active_snapshot(&active_handle).ok()?;

    let mut next_tabs = Vec::with_capacity(handles.len());
    for (idx, handle) in handles.iter().enumerate() {
        let prev = known_tabs.iter().find(|t| t.handle == *handle);
        let chrome_entry = chrome_tabs.as_ref().and_then(|arr| arr.get(idx));

        let mut title = chrome_entry
            .and_then(|e| e.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut url = chrome_entry
            .and_then(|e| e.get("url"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        if *handle == active_handle {
            if !snapshot.title.is_empty() {
                title = snapshot.title.clone();
            }
            if !snapshot.url.is_empty() {
                url = snapshot.url.clone();
            }
        } else if let Some(prev_tab) = prev {
            if title.is_empty() {
                title = prev_tab.title.clone();
            }
            if url.is_empty() {
                url = prev_tab.url.clone();
            }
        }

        if title.is_empty() {
            title = if url.is_empty() {
                "New Tab".to_string()
            } else {
                url.clone()
            };
        }

        next_tabs.push(TabInfo {
            handle: handle.clone(),
            title,
            url,
        });
    }

    *known_tabs = next_tabs;
    Some((active_handle, snapshot))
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
        GeckoEvent::Starting("Locating Gecko runtime and launching engine...".to_string()),
    );

    let port = match allocate_ephemeral_port() {
        Ok(p) => p,
        Err(err) => {
            emit(&event_tx, &*repaint_wake, GeckoEvent::Error(err));
            return;
        }
    };

    let (mut proc_guard, mut start_page_url) =
        match GeckoProcess::spawn(&options, &settings, port) {
            Ok(pair) => pair,
            Err(err) => {
                emit(&event_tx, &*repaint_wake, GeckoEvent::Error(err));
                return;
            }
        };

    let mut client = match MarionetteClient::connect_with_retry(port, Duration::from_secs(25)) {
        Ok(c) => c,
        Err(err) => {
            emit(
                &event_tx,
                &*repaint_wake,
                GeckoEvent::Error(format!("Could not connect to Gecko Marionette: {err}")),
            );
            return;
        }
    };

    let session = match client.new_session() {
        Ok(s) => s,
        Err(err) => {
            emit(
                &event_tx,
                &*repaint_wake,
                GeckoEvent::Error(format!("Gecko session initialization failed: {err}")),
            );
            return;
        }
    };

    if (settings.default_zoom - 1.0).abs() > 0.01 {
        let _ = client.set_zoom(settings.default_zoom);
    }

    let pid = session.process_id.or_else(|| Some(proc_guard.child.id()));
    let mut known_tabs: Vec<TabInfo> = Vec::new();

    let first_url = options
        .initial_url
        .clone()
        .unwrap_or_else(|| home_target(&settings, &start_page_url));

    if let Err(err) = client.navigate(&first_url) {
        emit(
            &event_tx,
            &*repaint_wake,
            GeckoEvent::Error(format!("Initial navigation failed: {err}")),
        );
    }

    let active_handle = client
        .get_window_handle()
        .unwrap_or_else(|_| "initial".to_string());
    let _ = sync_tabs_and_snapshot(&mut client, &mut known_tabs);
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
            version: session.browser_version,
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

    let mut last_poll = Instant::now();
    let mut last_secondary_poll = Instant::now();
    loop {
        if let Ok(Some(status)) = proc_guard.child.try_wait() {
            emit(
                &event_tx,
                &*repaint_wake,
                GeckoEvent::Exited(format!("Gecko process exited ({status})")),
            );
            break;
        }

        let poll_interval = Duration::from_millis(220);
        let wait_time = poll_interval.saturating_sub(last_poll.elapsed());

        match cmd_rx.recv_timeout(wait_time) {
            Ok(cmd) => {
                if !handle_command(
                    cmd,
                    &mut client,
                    &known_tabs,
                    &proc_guard.profile_path,
                    &mut start_page_url,
                    &mut settings,
                    &event_tx,
                    &*repaint_wake,
                ) {
                    break;
                }
                if let Some((active_handle, snapshot)) =
                    sync_tabs_and_snapshot(&mut client, &mut known_tabs)
                {
                    emit(
                        &event_tx,
                        &*repaint_wake,
                        GeckoEvent::StateSync {
                            active_handle,
                            snapshot,
                            tabs: known_tabs.clone(),
                        },
                    );
                }
                last_poll = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some((active_handle, snapshot)) =
                    sync_tabs_and_snapshot(&mut client, &mut known_tabs)
                {
                    emit(
                        &event_tx,
                        &*repaint_wake,
                        GeckoEvent::StateSync {
                            active_handle,
                            snapshot,
                            tabs: known_tabs.clone(),
                        },
                    );
                }
                if last_secondary_poll.elapsed() >= Duration::from_millis(1600) {
                    if let Ok(downloads) = client.list_downloads() {
                        emit(
                            &event_tx,
                            &*repaint_wake,
                            GeckoEvent::DownloadsUpdated(downloads),
                        );
                    }
                    if let Ok(addons) = client.list_user_addons() {
                        emit(
                            &event_tx,
                            &*repaint_wake,
                            GeckoEvent::AddonsUpdated(addons),
                        );
                    }
                    last_secondary_poll = Instant::now();
                }
                last_poll = Instant::now();
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = client.quit();
                break;
            }
        }
    }

    proc_guard.kill_and_wait();
}

#[allow(clippy::too_many_arguments)]
fn handle_command(
    cmd: GeckoCommand,
    client: &mut MarionetteClient,
    known_tabs: &[TabInfo],
    profile_path: &Path,
    start_page_url: &mut String,
    settings: &mut BrowserSettings,
    event_tx: &Sender<GeckoEvent>,
    repaint_wake: &dyn Fn(),
) -> bool {
    let result: Result<(), crate::marionette::MarionetteError> = match cmd {
        GeckoCommand::Navigate(url) => client.navigate(&url),
        GeckoCommand::Back => client.back(),
        GeckoCommand::Forward => client.forward(),
        GeckoCommand::Reload => client.refresh(),
        GeckoCommand::Stop => client.stop_loading(),
        GeckoCommand::OpenHome => {
            let target = home_target(settings, start_page_url);
            client.navigate(&target)
        }
        GeckoCommand::NewTab(url) => {
            let target = url.unwrap_or_else(|| start_page_url.clone());
            client.new_tab(Some(&target)).map(|_| ())
        }
        GeckoCommand::SwitchTab(handle) => client.switch_to_window(&handle),
        GeckoCommand::CloseTab(handle) => {
            if known_tabs.len() <= 1 {
                Ok(())
            } else {
                let current = client.get_window_handle().unwrap_or_default();
                if current != handle {
                    let _ = client.switch_to_window(&handle);
                }
                match client.close_window() {
                    Ok(remaining) => {
                        if !remaining.is_empty() {
                            if current != handle && remaining.contains(&current) {
                                let _ = client.switch_to_window(&current);
                            } else {
                                let _ = client.switch_to_window(&remaining[0]);
                            }
                        }
                        Ok(())
                    }
                    Err(err) => Err(err),
                }
            }
        }
        GeckoCommand::SetDarkMode(dark) => {
            settings.dark_mode = dark;
            client.set_dark_mode(dark)
        }
        GeckoCommand::SetZoom(zoom) => client.set_zoom(zoom),
        GeckoCommand::InstallAddon(input) => match client.install_addon(&input) {
            Ok(msg) => {
                emit(event_tx, repaint_wake, GeckoEvent::AddonMessage(msg));
                if let Ok(addons) = client.list_user_addons() {
                    emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
                }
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
        GeckoCommand::SetAddonEnabled { id, enabled } => {
            let res = client.set_addon_enabled(&id, enabled);
            if let Ok(addons) = client.list_user_addons() {
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
            }
            res
        }
        GeckoCommand::UninstallAddon(id) => {
            let res = client.uninstall_addon(&id);
            if let Ok(addons) = client.list_user_addons() {
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
            }
            emit(
                event_tx,
                repaint_wake,
                GeckoEvent::AddonMessage(format!("Removed add-on: {id}")),
            );
            res
        }
        GeckoCommand::RefreshAddons => {
            if let Ok(addons) = client.list_user_addons() {
                emit(event_tx, repaint_wake, GeckoEvent::AddonsUpdated(addons));
            }
            Ok(())
        }
        GeckoCommand::FindInPage {
            query,
            backwards,
            case_sensitive,
        } => match client.find_in_page(&query, backwards, case_sensitive) {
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
            let res = client.clear_browsing_data();
            emit(event_tx, repaint_wake, GeckoEvent::DataCleared);
            res
        }
        GeckoCommand::ClearDownloads => {
            let res = client.clear_finished_downloads();
            if let Ok(downloads) = client.list_downloads() {
                emit(
                    event_tx,
                    repaint_wake,
                    GeckoEvent::DownloadsUpdated(downloads),
                );
            }
            res
        }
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
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_profile_user_js_and_user_chrome() {
        let dir = TempDir::new().unwrap();
        let settings = BrowserSettings {
            dark_mode: true,
            software_render: true,
            ..Default::default()
        };
        write_profile_files(dir.path(), 29123, &settings).unwrap();

        let user_js = fs::read_to_string(dir.path().join("user.js")).unwrap();
        assert!(user_js.contains("marionette.port\", 29123"));
        assert!(user_js.contains("content-override\", 0"));
        assert!(user_js.contains("gfx.webrender.software\", true"));
        assert!(user_js.contains("pdfjs.disabled\", false"));
        assert!(user_js.contains("xpinstall.enabled\", true"));

        let css = fs::read_to_string(dir.path().join("chrome").join("userChrome.css")).unwrap();
        assert!(css.contains("#navigator-toolbox"));
        assert!(css.contains("visibility: collapse"));
    }
}
