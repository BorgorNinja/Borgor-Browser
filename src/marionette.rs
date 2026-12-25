use std::io::{BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

use crate::settings::BrowserSettings;

#[derive(Debug, Error)]
pub enum MarionetteError {
    #[error("I/O error communicating with Gecko Marionette: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON in Marionette packet: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid Marionette frame header: {0}")]
    InvalidFrame(String),
    #[error("Gecko Marionette error ({kind}): {message}")]
    Remote { kind: String, message: String },
    #[error("timed out waiting for Gecko Marionette on port {0}")]
    ConnectTimeout(u16),
    #[error("unexpected response from Marionette: {0}")]
    UnexpectedResponse(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub session_id: String,
    pub browser_version: String,
    pub process_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabSnapshot {
    pub handle: String,
    pub url: String,
    pub title: String,
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub active: bool,
    pub temporary: bool,
    pub options_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadItem {
    pub filename: String,
    pub url: String,
    pub target_path: String,
    pub current_bytes: u64,
    pub total_bytes: u64,
    pub succeeded: bool,
    pub error: bool,
    pub stopped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindResult {
    pub query: String,
    pub found: bool,
    pub total_matches: usize,
}

pub fn encode_packet(payload: &Value) -> Result<Vec<u8>, MarionetteError> {
    let body = serde_json::to_vec(payload)?;
    let mut frame = format!("{}:", body.len()).into_bytes();
    frame.extend_from_slice(&body);
    Ok(frame)
}

pub fn read_packet<R: Read>(reader: &mut R) -> Result<Value, MarionetteError> {
    let mut len_buf = Vec::with_capacity(16);
    let mut byte = [0u8; 1];
    loop {
        reader.read_exact(&mut byte)?;
        if byte[0] == b':' {
            break;
        }
        if !byte[0].is_ascii_digit() || len_buf.len() >= 12 {
            return Err(MarionetteError::InvalidFrame(
                String::from_utf8_lossy(&len_buf).into_owned(),
            ));
        }
        len_buf.push(byte[0]);
    }

    let len_str = std::str::from_utf8(&len_buf)
        .map_err(|_| MarionetteError::InvalidFrame("non-UTF-8 length".to_string()))?;
    let payload_len: usize = len_str
        .parse()
        .map_err(|_| MarionetteError::InvalidFrame(len_str.to_string()))?;

    let mut payload = vec![0u8; payload_len];
    reader.read_exact(&mut payload)?;
    let value: Value = serde_json::from_slice(&payload)?;
    Ok(value)
}

pub struct MarionetteClient {
    writer: TcpStream,
    reader: BufReader<TcpStream>,
    next_id: u64,
    pub session: Option<SessionInfo>,
}

impl MarionetteClient {
    pub fn connect_with_retry(port: u16, timeout: Duration) -> Result<Self, MarionetteError> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let deadline = Instant::now() + timeout;
        let stream = loop {
            match TcpStream::connect_timeout(&addr, Duration::from_millis(500)) {
                Ok(s) => break s,
                Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(120)),
                Err(_) => return Err(MarionetteError::ConnectTimeout(port)),
            }
        };

        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let reader_stream = stream.try_clone()?;
        let mut client = Self {
            writer: stream,
            reader: BufReader::new(reader_stream),
            next_id: 1,
            session: None,
        };

        let hello = read_packet(&mut client.reader)?;
        let proto = hello.get("marionetteProtocol").and_then(Value::as_u64);
        if proto != Some(3) {
            return Err(MarionetteError::UnexpectedResponse(hello.to_string()));
        }

        Ok(client)
    }

    pub fn send_command(&mut self, command: &str, params: Value) -> Result<Value, MarionetteError> {
        let msg_id = self.next_id;
        self.next_id += 1;

        let packet = json!([0, msg_id, command, params]);
        let wire = encode_packet(&packet)?;
        self.writer.write_all(&wire)?;
        self.writer.flush()?;

        loop {
            let resp = read_packet(&mut self.reader)?;
            let Some(arr) = resp.as_array() else {
                return Err(MarionetteError::UnexpectedResponse(resp.to_string()));
            };
            if arr.len() < 4 || arr[0].as_u64() != Some(1) {
                continue;
            }
            if arr[1].as_u64() != Some(msg_id) {
                continue;
            }

            if !arr[2].is_null() {
                let kind = arr[2]
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string();
                let message = arr[2]
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Marionette returned an error")
                    .to_string();
                return Err(MarionetteError::Remote { kind, message });
            }

            return Ok(arr[3].clone());
        }
    }

    pub fn new_session(&mut self) -> Result<SessionInfo, MarionetteError> {
        let result = self.send_command(
            "WebDriver:NewSession",
            json!({
                "capabilities": {},
                "pageLoadStrategy": "none"
            }),
        )?;

        let session_id = result
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let caps = result.get("capabilities").unwrap_or(&Value::Null);
        let browser_version = caps
            .get("browserVersion")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        let process_id = caps
            .get("moz:processID")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok());

        let info = SessionInfo {
            session_id,
            browser_version,
            process_id,
        };
        self.session = Some(info.clone());
        self.install_amo_auto_observer();
        Ok(info)
    }

    /// Auto-confirms AMO (`addons.mozilla.org`) install prompts when native Firefox toolbars are collapsed.
    fn install_amo_auto_observer(&mut self) {
        let _ = self.with_chrome_script(
            "if (globalThis.__borgorAmoObserverInstalled) return;\
             globalThis.__borgorAmoObserverInstalled = true;\
             Services.obs.addObserver({\
               observe(subject) {\
                 try {\
                   const info = subject.wrappedJSObject;\
                   const uri = info?.browser?.currentURI;\
                   if (uri && (uri.host === 'addons.mozilla.org' || uri.host.endsWith('.addons.mozilla.org'))) {\
                     for (const inst of info.installs || []) { inst.install(); }\
                   }\
                 } catch (_) {}\
               }\
             }, 'addon-install-confirmation');",
            &[],
        );
    }

    pub fn navigate(&mut self, url: &str) -> Result<(), MarionetteError> {
        let chrome_loaded = self
            .with_chrome_script(
                "if (typeof gBrowser === 'undefined' || !gBrowser.selectedBrowser) return false;\
                 const b = gBrowser.selectedBrowser;\
                 const current = b.currentURI ? b.currentURI.spec : '';\
                 const replace = current === 'about:blank' || current === '';\
                 const flags = replace ? Ci.nsIWebNavigation.LOAD_FLAGS_REPLACE_HISTORY : Ci.nsIWebNavigation.LOAD_FLAGS_NONE;\
                 const uri = Services.io.newURI(arguments[0]);\
                 b.loadURI(uri, { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal(), loadFlags: flags });\
                 return true;",
                &[json!(url)],
            )
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if !chrome_loaded {
            self.send_command("WebDriver:Navigate", json!({ "url": url }))?;
        }
        Ok(())
    }

    pub fn back(&mut self) -> Result<(), MarionetteError> {
        self.send_command("WebDriver:Back", json!({}))?;
        Ok(())
    }

    pub fn forward(&mut self) -> Result<(), MarionetteError> {
        self.send_command("WebDriver:Forward", json!({}))?;
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<(), MarionetteError> {
        self.send_command("WebDriver:Refresh", json!({}))?;
        Ok(())
    }

    pub fn stop_loading(&mut self) -> Result<(), MarionetteError> {
        let _ = self.execute_script("window.stop();", &[])?;
        Ok(())
    }

    pub fn get_current_url(&mut self) -> Result<String, MarionetteError> {
        let val = self.send_command("WebDriver:GetCurrentURL", json!({}))?;
        Ok(val
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    pub fn get_title(&mut self) -> Result<String, MarionetteError> {
        let val = self.send_command("WebDriver:GetTitle", json!({}))?;
        Ok(val
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    pub fn get_window_handle(&mut self) -> Result<String, MarionetteError> {
        let val = self.send_command("WebDriver:GetWindowHandle", json!({}))?;
        Ok(val
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    pub fn get_window_handles(&mut self) -> Result<Vec<String>, MarionetteError> {
        let val = self.send_command("WebDriver:GetWindowHandles", json!({}))?;
        let handles = val
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(handles)
    }

    pub fn new_tab(&mut self, url: Option<&str>) -> Result<String, MarionetteError> {
        let res = self.send_command(
            "WebDriver:NewWindow",
            json!({
                "type": "tab",
                "focus": true
            }),
        )?;
        let handle = res
            .get("handle")
            .and_then(Value::as_str)
            .ok_or_else(|| MarionetteError::UnexpectedResponse(res.to_string()))?
            .to_string();
        self.switch_to_window(&handle)?;
        if let Some(target_url) = url {
            self.navigate(target_url)?;
        }
        Ok(handle)
    }

    pub fn switch_to_window(&mut self, handle: &str) -> Result<(), MarionetteError> {
        self.send_command(
            "WebDriver:SwitchToWindow",
            json!({
                "handle": handle,
                "focus": true
            }),
        )?;
        Ok(())
    }

    pub fn close_window(&mut self) -> Result<Vec<String>, MarionetteError> {
        let val = self.send_command("WebDriver:CloseWindow", json!({}))?;
        let handles = val
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Ok(handles)
    }

    pub fn execute_script(
        &mut self,
        script: &str,
        args: &[Value],
    ) -> Result<Value, MarionetteError> {
        let res = self.send_command(
            "WebDriver:ExecuteScript",
            json!({
                "script": script,
                "args": args
            }),
        )?;
        Ok(res.get("value").cloned().unwrap_or(Value::Null))
    }

    pub fn execute_async_script(
        &mut self,
        script: &str,
        args: &[Value],
    ) -> Result<Value, MarionetteError> {
        let res = self.send_command(
            "WebDriver:ExecuteAsyncScript",
            json!({
                "script": script,
                "args": args
            }),
        )?;
        Ok(res.get("value").cloned().unwrap_or(Value::Null))
    }

    pub fn set_context_chrome(&mut self) -> Result<(), MarionetteError> {
        self.send_command("Marionette:SetContext", json!({ "value": "chrome" }))?;
        Ok(())
    }

    pub fn set_context_content(&mut self) -> Result<(), MarionetteError> {
        self.send_command("Marionette:SetContext", json!({ "value": "content" }))?;
        Ok(())
    }

    /// Runs a chrome-privileged script and restores content context afterwards.
    pub fn with_chrome_script(
        &mut self,
        script: &str,
        args: &[Value],
    ) -> Result<Value, MarionetteError> {
        self.set_context_chrome()?;
        let outcome = self.execute_script(script, args);
        let _ = self.set_context_content();
        outcome
    }

    /// Runs an async chrome-privileged script and restores content context afterwards.
    pub fn with_chrome_async_script(
        &mut self,
        script: &str,
        args: &[Value],
    ) -> Result<Value, MarionetteError> {
        self.set_context_chrome()?;
        let outcome = self.execute_async_script(script, args);
        let _ = self.set_context_content();
        outcome
    }

    /// Sets Gecko `layout.css.prefers-color-scheme.content-override` (0 = Dark, 1 = Light).
    pub fn set_dark_mode(&mut self, dark: bool) -> Result<(), MarionetteError> {
        let pref_val = if dark { 0 } else { 1 };
        let script =
            "Services.prefs.setIntPref('layout.css.prefers-color-scheme.content-override', arguments[0]);";
        self.with_chrome_script(script, &[json!(pref_val)])?;
        Ok(())
    }

    pub fn set_zoom(&mut self, zoom: f64) -> Result<(), MarionetteError> {
        let script = "if (typeof ZoomManager !== 'undefined' && typeof gBrowser !== 'undefined' && gBrowser.selectedBrowser) { ZoomManager.setZoomForBrowser(gBrowser.selectedBrowser, arguments[0]); }";
        self.with_chrome_script(script, &[json!(zoom)])?;
        Ok(())
    }

    pub fn apply_settings(&mut self, settings: &BrowserSettings) -> Result<(), MarionetteError> {
        let color_scheme = if settings.dark_mode { 0 } else { 1 };
        let dl_dir = settings.download_dir.to_string_lossy().into_owned();
        let script = "
            Services.prefs.setIntPref('layout.css.prefers-color-scheme.content-override', arguments[0]);
            Services.prefs.setBoolPref('dom.disable_open_during_load', arguments[1]);
            Services.prefs.setBoolPref('dom.security.https_only_mode', arguments[2]);
            Services.prefs.setBoolPref('privacy.donottrackheader.enabled', arguments[3]);
            Services.prefs.setBoolPref('privacy.trackingprotection.enabled', arguments[4]);
            Services.prefs.setBoolPref('javascript.enabled', arguments[5]);
            Services.prefs.setBoolPref('gfx.webrender.software', arguments[6]);
            Services.prefs.setIntPref('browser.download.folderList', 2);
            Services.prefs.setBoolPref('browser.download.useDownloadDir', true);
            Services.prefs.setStringPref('browser.download.dir', arguments[7]);
        ";
        self.with_chrome_script(
            script,
            &[
                json!(color_scheme),
                json!(settings.block_popups),
                json!(settings.https_only_mode),
                json!(settings.do_not_track),
                json!(settings.tracking_protection),
                json!(settings.javascript_enabled),
                json!(settings.software_render),
                json!(dl_dir),
            ],
        )?;
        Ok(())
    }

    pub fn clear_browsing_data(&mut self) -> Result<(), MarionetteError> {
        let script = "
            const resolve = arguments[arguments.length - 1];
            const flags = Ci.nsIClearDataService.CLEAR_ALL_CACHES | Ci.nsIClearDataService.CLEAR_COOKIES;
            Services.clearData.deleteData(flags, () => resolve(true));
        ";
        let _ = self.with_chrome_async_script(script, &[])?;
        Ok(())
    }

    /// Installs a Firefox `.xpi` add-on from an HTTPS/HTTP URL or a local `.xpi`/directory path.
    /// Automatically falls back to temporary installation for unsigned local add-ons.
    pub fn install_addon(&mut self, input: &str) -> Result<String, MarionetteError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(MarionetteError::UnexpectedResponse(
                "Add-on path or URL cannot be empty".to_string(),
            ));
        }

        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            let script = "
                const resolve = arguments[arguments.length - 1];
                const url = arguments[0];
                (async () => {
                    const { AddonManager } = ChromeUtils.importESModule('resource://gre/modules/AddonManager.sys.mjs');
                    const install = await AddonManager.getInstallForURL(url);
                    const addon = await install.install();
                    resolve({ ok: true, id: addon ? addon.id : '', name: addon ? addon.name : '' });
                })().catch(err => resolve({ ok: false, error: String(err) }));
            ";
            let res = self.with_chrome_async_script(script, &[json!(trimmed)])?;
            let ok = res.get("ok").and_then(Value::as_bool).unwrap_or(false);
            if !ok {
                let err_msg = res
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Add-on URL installation failed");
                return Err(MarionetteError::Remote {
                    kind: "addon install error".to_string(),
                    message: err_msg.to_string(),
                });
            }
            let id = res.get("id").and_then(Value::as_str).unwrap_or_default();
            let name = res.get("name").and_then(Value::as_str).unwrap_or(id);
            return Ok(format!("Installed add-on: {name} ({id})"));
        }

        let is_dir = std::path::Path::new(trimmed).is_dir();
        if is_dir {
            let val = self.send_command(
                "Addon:Install",
                json!({ "path": trimmed, "temporary": true }),
            )?;
            let id = val.get("value").and_then(Value::as_str).unwrap_or(trimmed);
            return Ok(format!(
                "Loaded unpacked add-on for this session: {id}"
            ));
        }

        match self.send_command(
            "Addon:Install",
            json!({ "path": trimmed, "temporary": false }),
        ) {
            Ok(val) => {
                let id = val.get("value").and_then(Value::as_str).unwrap_or(trimmed);
                Ok(format!("Installed add-on: {id}"))
            }
            Err(MarionetteError::Remote { message, .. })
                if message.contains("ERROR_SIGNEDSTATE_REQUIRED") =>
            {
                let val = self.send_command(
                    "Addon:Install",
                    json!({ "path": trimmed, "temporary": true }),
                )?;
                let id = val.get("value").and_then(Value::as_str).unwrap_or(trimmed);
                Ok(format!(
                    "Loaded unsigned local add-on for this session: {id}"
                ))
            }
            Err(err) => Err(err),
        }
    }

    pub fn list_user_addons(&mut self) -> Result<Vec<AddonInfo>, MarionetteError> {
        let script = "
            const resolve = arguments[arguments.length - 1];
            (async () => {
                const { AddonManager } = ChromeUtils.importESModule('resource://gre/modules/AddonManager.sys.mjs');
                const list = await AddonManager.getAddonsByTypes(['extension']);
                resolve(list
                    .filter(a => !a.hidden && !a.isSystem)
                    .map(a => ({
                        id: a.id || '',
                        name: a.name || a.id || '',
                        version: a.version || '',
                        description: a.description || '',
                        active: Boolean(a.isActive),
                        temporary: Boolean(a.temporarilyInstalled),
                        options_url: a.optionsURL || null
                    })));
            })().catch(() => resolve([]));
        ";
        let val = self.with_chrome_async_script(script, &[])?;
        let addons: Vec<AddonInfo> = serde_json::from_value(val).unwrap_or_default();
        Ok(addons)
    }

    pub fn set_addon_enabled(&mut self, id: &str, enabled: bool) -> Result<(), MarionetteError> {
        let script = "
            const resolve = arguments[arguments.length - 1];
            const id = arguments[0];
            const enabled = Boolean(arguments[1]);
            (async () => {
                const { AddonManager } = ChromeUtils.importESModule('resource://gre/modules/AddonManager.sys.mjs');
                const addon = await AddonManager.getAddonByID(id);
                if (!addon) { resolve(false); return; }
                if (enabled) await addon.enable(); else await addon.disable();
                resolve(true);
            })().catch(() => resolve(false));
        ";
        let _ = self.with_chrome_async_script(script, &[json!(id), json!(enabled)])?;
        Ok(())
    }

    pub fn uninstall_addon(&mut self, id: &str) -> Result<(), MarionetteError> {
        let script = "
            const resolve = arguments[arguments.length - 1];
            const id = arguments[0];
            (async () => {
                const { AddonManager } = ChromeUtils.importESModule('resource://gre/modules/AddonManager.sys.mjs');
                const addon = await AddonManager.getAddonByID(id);
                if (addon) await addon.uninstall();
                resolve(true);
            })().catch(() => resolve(false));
        ";
        let _ = self.with_chrome_async_script(script, &[json!(id)])?;
        Ok(())
    }

    pub fn list_downloads(&mut self) -> Result<Vec<DownloadItem>, MarionetteError> {
        let script = "
            const resolve = arguments[arguments.length - 1];
            (async () => {
                const { Downloads } = ChromeUtils.importESModule('resource://gre/modules/Downloads.sys.mjs');
                const list = await Downloads.getList(Downloads.ALL);
                const items = await list.getAll();
                resolve(items.map(d => {
                    const target = d.target?.path || '';
                    const parts = target.split(/[\\\\/]/);
                    const filename = parts[parts.length - 1] || d.source?.url || 'download';
                    return {
                        filename,
                        url: d.source?.url || '',
                        target_path: target,
                        current_bytes: Number(d.currentBytes || 0),
                        total_bytes: Number(d.totalBytes || 0),
                        succeeded: Boolean(d.succeeded),
                        error: Boolean(d.error),
                        stopped: Boolean(d.stopped)
                    };
                }));
            })().catch(() => resolve([]));
        ";
        let val = self.with_chrome_async_script(script, &[])?;
        let items: Vec<DownloadItem> = serde_json::from_value(val).unwrap_or_default();
        Ok(items)
    }

    pub fn clear_finished_downloads(&mut self) -> Result<(), MarionetteError> {
        let script = "
            const resolve = arguments[arguments.length - 1];
            (async () => {
                const { Downloads } = ChromeUtils.importESModule('resource://gre/modules/Downloads.sys.mjs');
                const list = await Downloads.getList(Downloads.ALL);
                await list.removeFinished();
                resolve(true);
            })().catch(() => resolve(false));
        ";
        let _ = self.with_chrome_async_script(script, &[])?;
        Ok(())
    }

    pub fn find_in_page(
        &mut self,
        query: &str,
        backwards: bool,
        case_sensitive: bool,
    ) -> Result<FindResult, MarionetteError> {
        if query.is_empty() {
            self.clear_find()?;
            return Ok(FindResult {
                query: String::new(),
                found: false,
                total_matches: 0,
            });
        }

        let content_res = self.execute_script(
            "const q = arguments[0];\
             const cs = Boolean(arguments[1]);\
             const back = Boolean(arguments[2]);\
             const found = window.find(q, cs, back, true, false, false, false);\
             const text = document.body ? (document.body.innerText || '') : '';\
             const hay = cs ? text : text.toLowerCase();\
             const needle = cs ? q : q.toLowerCase();\
             let count = 0;\
             if (needle.length > 0) {\
               let idx = 0;\
               while ((idx = hay.indexOf(needle, idx)) !== -1) { count++; idx += needle.length; }\
             }\
             return { found: Boolean(found), count };",
            &[json!(query), json!(case_sensitive), json!(backwards)],
        )?;

        let found = content_res
            .get("found")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let total_matches = content_res
            .get("count")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;

        let _ = self.with_chrome_script(
            "if (typeof gBrowser !== 'undefined' && gBrowser.selectedBrowser?.finder) {\
               gBrowser.selectedBrowser.finder.highlight(true, arguments[0], Boolean(arguments[1]));\
             }",
            &[json!(query), json!(case_sensitive)],
        );

        Ok(FindResult {
            query: query.to_string(),
            found,
            total_matches,
        })
    }

    pub fn clear_find(&mut self) -> Result<(), MarionetteError> {
        let _ = self.with_chrome_script(
            "if (typeof gBrowser !== 'undefined' && gBrowser.selectedBrowser?.finder) {\
               gBrowser.selectedBrowser.finder.highlight(false, '', false);\
               gBrowser.selectedBrowser.finder.removeSelection();\
             }",
            &[],
        );
        let _ = self.execute_script("window.getSelection()?.removeAllRanges();", &[]);
        Ok(())
    }

    pub fn query_active_snapshot(&mut self, handle: &str) -> Result<TabSnapshot, MarionetteError> {
        let chrome_state = self.with_chrome_script(
            "const b = typeof gBrowser !== 'undefined' ? gBrowser.selectedBrowser : null;\
             if (!b) return null;\
             return {\
               url: b.currentURI ? b.currentURI.spec : '',\
               title: b.contentTitle || '',\
               loading: Boolean(b.webProgress && b.webProgress.isLoadingDocument),\
               canGoBack: Boolean(b.canGoBack),\
               canGoForward: Boolean(b.canGoForward)\
             };",
            &[],
        );

        if let Ok(obj) = chrome_state
            && let Some(map) = obj.as_object()
        {
            let url = map
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let title = map
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let is_loading = map.get("loading").and_then(Value::as_bool).unwrap_or(false);
            let can_go_back = map.get("canGoBack").and_then(Value::as_bool).unwrap_or(false);
            let can_go_forward = map
                .get("canGoForward")
                .and_then(Value::as_bool)
                .unwrap_or(false);

            return Ok(TabSnapshot {
                handle: handle.to_string(),
                url,
                title,
                is_loading,
                can_go_back,
                can_go_forward,
            });
        }

        let url = self.get_current_url().unwrap_or_default();
        let title = self.get_title().unwrap_or_default();
        let ready = self
            .execute_script("return document.readyState;", &[])
            .ok()
            .and_then(|v| v.as_str().map(ToOwned::to_owned))
            .unwrap_or_else(|| "complete".to_string());
        Ok(TabSnapshot {
            handle: handle.to_string(),
            url,
            title,
            is_loading: ready == "loading",
            can_go_back: false,
            can_go_forward: false,
        })
    }

    pub fn take_screenshot(&mut self) -> Result<String, MarionetteError> {
        let val = self.send_command("WebDriver:TakeScreenshot", json!({}))?;
        Ok(val
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    pub fn quit(&mut self) -> Result<(), MarionetteError> {
        self.send_command("Marionette:Quit", json!({}))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn encodes_and_reads_marionette_frames() {
        let payload = json!([0, 7, "WebDriver:Navigate", {"url": "https://example.com"}]);
        let encoded = encode_packet(&payload).unwrap();
        let prefix = format!("{}:", serde_json::to_vec(&payload).unwrap().len());
        assert!(encoded.starts_with(prefix.as_bytes()));

        let mut cursor = Cursor::new(encoded);
        let decoded = read_packet(&mut cursor).unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn rejects_malformed_frame_header() {
        let mut cursor = Cursor::new(b"abc:{}".to_vec());
        let err = read_packet(&mut cursor).unwrap_err();
        assert!(matches!(err, MarionetteError::InvalidFrame(_)));
    }
}
