use std::fs::{self, File};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::config::{LaunchOptions, find_gecko_binary};
use crate::marionette::{MarionetteClient, TabSnapshot};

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
    NewTab(Option<String>),
    SwitchTab(String),
    CloseTab(String),
    SetDarkMode(bool),
    SetZoom(f64),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum GeckoEvent {
    Starting(String),
    Ready {
        pid: Option<u32>,
        version: String,
        active_handle: String,
        tabs: Vec<TabInfo>,
    },
    StateSync {
        active_handle: String,
        snapshot: TabSnapshot,
        tabs: Vec<TabInfo>,
    },
    Error(String),
    Exited(String),
}

pub struct GeckoBackend {
    cmd_tx: Sender<GeckoCommand>,
    pub event_rx: Receiver<GeckoEvent>,
    worker_handle: Option<JoinHandle<()>>,
}

impl GeckoBackend {
    pub fn spawn(options: LaunchOptions, repaint_wake: Box<dyn Fn() + Send>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();

        let worker_handle = thread::Builder::new()
            .name("gecko-worker".to_string())
            .spawn(move || {
                run_worker(options, cmd_rx, event_tx, repaint_wake);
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
    _temp_profile: Option<TempDir>,
}

impl GeckoProcess {
    fn spawn(options: &LaunchOptions, marionette_port: u16) -> Result<Self, String> {
        let firefox_bin = find_gecko_binary(options.firefox_bin.as_deref())?;

        let (profile_path, temp_profile) = match &options.profile_dir {
            Some(dir) => {
                fs::create_dir_all(dir)
                    .map_err(|e| format!("failed to create profile dir {}: {e}", dir.display()))?;
                (dir.clone(), None)
            }
            None => {
                let tmp = tempfile::Builder::new()
                    .prefix("borgor-gecko-")
                    .tempdir()
                    .map_err(|e| format!("failed to create temporary Gecko profile: {e}"))?;
                (tmp.path().to_path_buf(), Some(tmp))
            }
        };

        write_profile_files(
            &profile_path,
            marionette_port,
            options.dark_mode,
            options.software_render,
        )?;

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
            // Ensure Gecko uses X11/XWayland so XReparentWindow works even on Wayland desktops.
            cmd.env("GDK_BACKEND", "x11");
            cmd.env("MOZ_ENABLE_WAYLAND", "0");
        }

        let child = cmd.spawn().map_err(|e| {
            format!(
                "failed to launch Gecko binary {}: {e}",
                firefox_bin.display()
            )
        })?;

        Ok(Self {
            child,
            _temp_profile: temp_profile,
        })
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
    dark_mode: bool,
    software_render: bool,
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

    let color_scheme_override = if dark_mode { 0 } else { 1 };
    let sw_render_line = if software_render {
        "user_pref(\"gfx.webrender.software\", true);\n"
    } else {
        ""
    };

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
user_pref("layout.css.prefers-color-scheme.content-override", {color_scheme_override});
{sw_render_line}"#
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

    // Read all tab labels/URIs in one chrome JS call so background tabs stay up to date.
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

fn run_worker(
    options: LaunchOptions,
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

    let mut proc_guard = match GeckoProcess::spawn(&options, port) {
        Ok(proc_guard) => proc_guard,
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

    let pid = session.process_id.or_else(|| Some(proc_guard.child.id()));
    let mut known_tabs: Vec<TabInfo> = Vec::new();

    if let Err(err) = client.navigate(&options.initial_url) {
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
            title: options.initial_url.clone(),
            url: options.initial_url.clone(),
        });
    }

    emit(
        &event_tx,
        &*repaint_wake,
        GeckoEvent::Ready {
            pid,
            version: session.browser_version,
            active_handle,
            tabs: known_tabs.clone(),
        },
    );

    let mut last_poll = Instant::now();
    loop {
        if let Ok(Some(status)) = proc_guard.child.try_wait() {
            emit(
                &event_tx,
                &*repaint_wake,
                GeckoEvent::Exited(format!("Gecko process exited ({status})")),
            );
            break;
        }

        let poll_interval = Duration::from_millis(200);
        let wait_time = poll_interval.saturating_sub(last_poll.elapsed());

        match cmd_rx.recv_timeout(wait_time) {
            Ok(cmd) => {
                if !handle_command(cmd, &mut client, &known_tabs, &event_tx, &*repaint_wake) {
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

fn handle_command(
    cmd: GeckoCommand,
    client: &mut MarionetteClient,
    known_tabs: &[TabInfo],
    event_tx: &Sender<GeckoEvent>,
    repaint_wake: &dyn Fn(),
) -> bool {
    let result: Result<(), crate::marionette::MarionetteError> = match cmd {
        GeckoCommand::Navigate(url) => client.navigate(&url),
        GeckoCommand::Back => client.back(),
        GeckoCommand::Forward => client.forward(),
        GeckoCommand::Reload => client.refresh(),
        GeckoCommand::Stop => client.stop_loading(),
        GeckoCommand::NewTab(url) => {
            let target = url.as_deref();
            client.new_tab(target).map(|_| ())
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
        GeckoCommand::SetDarkMode(dark) => client.set_dark_mode(dark),
        GeckoCommand::SetZoom(zoom) => client.set_zoom(zoom),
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
        write_profile_files(dir.path(), 29123, true, true).unwrap();

        let user_js = fs::read_to_string(dir.path().join("user.js")).unwrap();
        assert!(user_js.contains("marionette.port\", 29123"));
        assert!(user_js.contains("content-override\", 0"));
        assert!(user_js.contains("gfx.webrender.software\", true"));
        assert!(user_js.contains("pdfjs.disabled\", false"));

        let css = fs::read_to_string(dir.path().join("chrome").join("userChrome.css")).unwrap();
        assert!(css.contains("#navigator-toolbox"));
        assert!(css.contains("visibility: collapse"));
    }
}
