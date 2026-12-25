use std::fs;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use tungstenite::WebSocket;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;

use crate::settings::BrowserSettings;

pub const AUTOCONFIG_JS: &str = r#"pref("general.config.filename", "borgor.cfg");
pref("general.config.obscure_value", 0);
pref("general.config.sandbox_enabled", false);
"#;

pub const BORGOR_CFG: &str = r#"// Borgor Browser AutoConfig Bridge (keep comment on line 1!)
try {
  const { AddonManager } = ChromeUtils.importESModule("resource://gre/modules/AddonManager.sys.mjs");
  const { Downloads } = ChromeUtils.importESModule("resource://gre/modules/Downloads.sys.mjs");
  let DevToolsShim = null;
  try {
    DevToolsShim = ChromeUtils.importESModule("chrome://devtools-startup/content/DevToolsShim.sys.mjs").DevToolsShim;
  } catch (_) {}

  const env = Cc["@mozilla.org/process/environment;1"].getService(Ci.nsIEnvironment);
  const ipcPort = env.get("BORGOR_IPC_PORT");
  const ipcToken = env.get("BORGOR_IPC_TOKEN");
  const embedX11 = env.get("BORGOR_EMBED_X11") === "1";

  try {
    if (embedX11) {
      Services.prefs.setBoolPref("full-screen-api.ignore-widgets", true);
    } else {
      Services.prefs.clearUserPref("full-screen-api.ignore-widgets");
    }
  } catch (_) {}

  if (ipcPort && ipcToken) {
    let attached = false;

    function normalizeAddonUrl(input) {
      const trimmed = String(input || "").trim();
      if (!trimmed) return "";
      if (trimmed.includes("://")) {
        const amoMatch = trimmed.match(/addons\.mozilla\.org\/(?:[^/]+\/)?firefox\/addon\/([^/?#]+)/i);
        if (amoMatch && !trimmed.toLowerCase().endsWith(".xpi")) {
          const slug = amoMatch[1];
          return "https://addons.mozilla.org/firefox/downloads/latest/" + slug + "/addon-" + slug + "-latest.xpi";
        }
        return trimmed;
      }
      const cleanSlug = trimmed.replace(/^\/+|\/+$/g, "");
      return "https://addons.mozilla.org/firefox/downloads/latest/" + cleanSlug + "/addon-" + cleanSlug + "-latest.xpi";
    }

    function mapKeyShortcut(ev) {
      const ctrl = ev.ctrlKey && !ev.altKey && !ev.metaKey;
      const alt = ev.altKey && !ev.ctrlKey && !ev.metaKey;
      const plain = !ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey;
      const shiftOnly = !ev.ctrlKey && !ev.altKey && !ev.metaKey && ev.shiftKey;
      const k = (ev.key || "").toLowerCase();

      if (ctrl) {
        if (ev.shiftKey) {
          if (k === "t") return "reopen_tab";
          if (k === "r") return "hard_reload";
          if (k === "tab" || ev.code === "Tab") return "prev_tab";
          if (k === "a") return "drawer_addons";
          if (k === "i") return "toggle_devtools";
          if (k === "g") return "find_prev";
          if (k === "o") return "drawer_bookmarks";
          if (k === "+" || k === "=") return "zoom_in";
          return null;
        }
        if (k === "t" || k === "n") return "new_tab";
        if (k === "w") return "close_tab";
        if (k === "tab" || ev.code === "Tab" || ev.key === "PageDown") return "next_tab";
        if (ev.key === "PageUp") return "prev_tab";
        if (k >= "1" && k <= "8") return "tab_index_" + k;
        if (k === "9") return "tab_index_last";
        if (k === "l") return "focus_url";
        if (k === "r") return "reload";
        if (k === "f") return "find";
        if (k === "g") return "find_next";
        if (k === "d") return "bookmark";
        if (k === "b") return "drawer_bookmarks";
        if (k === "h") return "drawer_history";
        if (k === "j") return "drawer_downloads";
        if (k === ",") return "drawer_settings";
        if (k === "=" || k === "+") return "zoom_in";
        if (k === "-" || k === "_") return "zoom_out";
        if (k === "0") return "zoom_reset";
        if (k === "u") return "view_source";
        if (k === "p") return "print_page";
        if (k === "s") return "save_page";
        if (k === "q") return "quit";
        if (ev.key === "F5") return "hard_reload";
      }
      if (alt && !ev.shiftKey) {
        if (k === "d") return "focus_url";
        if (ev.key === "ArrowLeft") return "back";
        if (ev.key === "ArrowRight") return "forward";
        if (ev.key === "Home") return "home";
      }
      if (shiftOnly && ev.key === "F3") return "find_prev";
      if (shiftOnly && ev.key === "F5") return "hard_reload";
      if (plain) {
        if (ev.key === "F3") return "find_next";
        if (ev.key === "F5") return "reload";
        if (ev.key === "F6") return "focus_url";
        if (ev.key === "F11") return "fullscreen";
        if (ev.key === "F12") return "toggle_devtools";
      }
      return null;
    }

    function attachWindow(win) {
      if (attached) return;
      attached = true;

      const tabIds = new WeakMap();
      let nextTabSeq = 1;
      function tabId(tab) {
        if (!tab) return "";
        let id = tabIds.get(tab);
        if (!id) {
          id = "tab-" + nextTabSeq++;
          tabIds.set(tab, id);
        }
        return id;
      }
      function findTabById(id) {
        return Array.from(win.gBrowser.tabs).find(t => tabId(t) === id) || null;
      }

      const ws = new win.WebSocket(
        "ws://127.0.0.1:" + ipcPort + "/?token=" + encodeURIComponent(ipcToken)
      );

      function send(obj) {
        if (ws.readyState === 1) {
          ws.send(JSON.stringify(obj));
        }
      }

      function isDomFullscreen() {
        return Boolean(
          win.document?.fullscreenElement ||
          win.document?.documentElement?.hasAttribute("inDOMFullscreen")
        );
      }

      let lastDomFs = false;
      let lastDomFsExitTs = 0;
      function syncDomFullscreen() {
        const active = isDomFullscreen();
        if (active !== lastDomFs) {
          if (!active) {
            lastDomFsExitTs = win.performance?.now ? win.performance.now() : 0;
          }
          lastDomFs = active;
          send({ event: "dom_fullscreen", active });
        }
      }

      function buildState() {
        const gb = win.gBrowser;
        const sel = gb.selectedTab;
        const b = sel?.linkedBrowser;
        const tabs = Array.from(gb.tabs).map(t => ({
          handle: tabId(t),
          title: t.label || t.linkedBrowser?.contentTitle || "",
          url: t.linkedBrowser?.currentURI?.spec || "",
        }));
        return {
          active_handle: tabId(sel),
          tabs,
          snapshot: {
            handle: tabId(sel),
            url: b?.currentURI?.spec || "",
            title: sel?.label || b?.contentTitle || "",
            is_loading: Boolean(sel?.hasAttribute("busy") || b?.webProgress?.isLoadingDocument),
            can_go_back: Boolean(b?.canGoBack),
            can_go_forward: Boolean(b?.canGoForward),
            dom_fullscreen: isDomFullscreen(),
          },
        };
      }

      let stateTimer = null;
      function pushStateSoon() {
        if (stateTimer) return;
        stateTimer = win.setTimeout(() => {
          stateTimer = null;
          send({ event: "state", ...buildState() });
        }, 20);
      }
      function pushStateNow() {
        if (stateTimer) {
          win.clearTimeout(stateTimer);
          stateTimer = null;
        }
        send({ event: "state", ...buildState() });
      }

      async function collectAddons() {
        const all = await AddonManager.getAddonsByTypes(["extension"]);
        return all
          .filter(a => {
            if (!a || a.isSystem || a.hidden) return false;
            const id = String(a.id || "");
            return !id.endsWith("@search.mozilla.org") && !id.endsWith("@mozilla.org");
          })
          .map(a => ({
            id: String(a.id),
            name: String(a.name || a.id),
            version: String(a.version || ""),
            description: String(a.description || ""),
            active: Boolean(a.isActive),
            temporary: Boolean(a.temporarilyInstalled),
            options_url: a.optionsURL || null,
          }));
      }

      async function collectDownloads() {
        const list = await Downloads.getList(Downloads.ALL);
        const all = await list.getAll();
        return all.map(d => ({
          filename: d.target?.path ? String(d.target.path).split("/").pop() : String(d.source?.url || "download"),
          url: String(d.source?.url || ""),
          target_path: String(d.target?.path || ""),
          current_bytes: Number(d.currentBytes || 0),
          total_bytes: Number(d.totalBytes || 0),
          succeeded: Boolean(d.succeeded),
          error: Boolean(d.error),
          stopped: Boolean(d.stopped),
        }));
      }

      async function handleCommand(msg) {
        const cmd = msg.cmd;
        const gb = win.gBrowser;
        if (cmd === "navigate") {
          const uri = Services.io.newURI(String(msg.url));
          const flags = msg.replace
            ? Ci.nsIWebNavigation.LOAD_FLAGS_REPLACE_HISTORY
            : Ci.nsIWebNavigation.LOAD_FLAGS_NONE;
          gb.selectedBrowser.loadURI(uri, {
            triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal(),
            loadFlags: flags,
          });
          return buildState();
        }
        if (cmd === "back") {
          if (gb.canGoBack) gb.goBack();
          return buildState();
        }
        if (cmd === "forward") {
          if (gb.canGoForward) gb.goForward();
          return buildState();
        }
        if (cmd === "reload") {
          if (win.BrowserCommands?.reload) win.BrowserCommands.reload();
          else gb.reload();
          return buildState();
        }
        if (cmd === "hard_reload") {
          if (win.BrowserCommands?.reloadSkipCache) {
            win.BrowserCommands.reloadSkipCache();
          } else {
            gb.reloadWithFlags(
              Ci.nsIWebNavigation.LOAD_FLAGS_BYPASS_CACHE |
                Ci.nsIWebNavigation.LOAD_FLAGS_BYPASS_PROXY
            );
          }
          return buildState();
        }
        if (cmd === "stop") {
          if (win.BrowserCommands?.stop) win.BrowserCommands.stop();
          else gb.stop();
          return buildState();
        }
        if (cmd === "new_tab") {
          const target = msg.url ? String(msg.url) : "about:blank";
          const tab = gb.addTrustedTab(target);
          gb.selectedTab = tab;
          pushStateNow();
          return { handle: tabId(tab), ...buildState() };
        }
        if (cmd === "switch_tab") {
          const tab = findTabById(String(msg.handle || ""));
          if (!tab) throw new Error("Unknown tab handle: " + msg.handle);
          gb.selectedTab = tab;
          pushStateNow();
          return buildState();
        }
        if (cmd === "close_tab") {
          if (gb.tabs.length <= 1) return { closed: false, ...buildState() };
          const tab = findTabById(String(msg.handle || ""));
          if (!tab) return { closed: false, ...buildState() };
          const closedInfo = {
            title: tab.label || tab.linkedBrowser?.contentTitle || "",
            url: tab.linkedBrowser?.currentURI?.spec || "",
          };
          gb.removeTab(tab, { animate: false });
          pushStateNow();
          return { closed: true, closed_tab: closedInfo, ...buildState() };
        }
        if (cmd === "set_zoom") {
          win.ZoomManager.zoom = Number(msg.zoom || 1.0);
          return { zoom: win.ZoomManager.zoom };
        }
        if (cmd === "set_dark_mode") {
          Services.prefs.setIntPref(
            "layout.css.prefers-color-scheme.content-override",
            msg.dark ? 0 : 1
          );
          return { dark: Boolean(msg.dark) };
        }
        if (cmd === "apply_settings") {
          const s = msg.settings || {};
          Services.prefs.setBoolPref("dom.disable_open_during_load", Boolean(s.block_popups));
          Services.prefs.setBoolPref("dom.security.https_only_mode", Boolean(s.https_only_mode));
          Services.prefs.setBoolPref("privacy.donottrackheader.enabled", Boolean(s.do_not_track));
          Services.prefs.setBoolPref("privacy.trackingprotection.enabled", Boolean(s.tracking_protection));
          Services.prefs.setBoolPref("javascript.enabled", Boolean(s.javascript_enabled));
          if (s.download_dir) {
            Services.prefs.setIntPref("browser.download.folderList", 2);
            Services.prefs.setBoolPref("browser.download.useDownloadDir", true);
            Services.prefs.setStringPref("browser.download.dir", String(s.download_dir));
          }
          Services.prefs.setIntPref(
            "layout.css.prefers-color-scheme.content-override",
            s.dark_mode ? 0 : 1
          );
          return { applied: true };
        }
        if (cmd === "find") {
          const finder = gb.selectedBrowser.finder;
          const query = String(msg.query || "");
          if (!query) {
            finder.highlight(false);
            finder.removeSelection(false);
            return { query: "", found: false, total_matches: 0 };
          }
          const caseSensitive = Boolean(msg.case_sensitive);
          finder.caseSensitive = caseSensitive;
          return await new Promise((resolve) => {
            let findOutcome = 1;
            let totalMatches = 0;
            let settled = false;
            const done = () => {
              if (settled) return;
              settled = true;
              try { finder.removeResultListener(fl); } catch (_) {}
              resolve({
                query,
                found: findOutcome !== 1,
                total_matches: totalMatches,
              });
            };
            const fl = {
              onFindResult(res) {
                findOutcome = res.result;
              },
              onMatchesCountResult(res) {
                totalMatches = Number(res.total || 0);
                if (res.total > 0 || findOutcome === 1) {
                  win.setTimeout(done, 45);
                }
              },
              onCurrentSelection() {},
            };
            finder.addResultListener(fl);
            if (msg.again) {
              finder.findAgain(query, Boolean(msg.backwards), false, false);
            } else {
              finder.fastFind(query, false, false);
            }
            finder.highlight(true, query, false);
            finder.requestMatchesCount(query, {
              matchCase: caseSensitive,
              matchDiacritics: false,
              entireWord: false,
            });
            win.setTimeout(done, 350);
          });
        }
        if (cmd === "clear_find") {
          const finder = gb.selectedBrowser.finder;
          finder.highlight(false);
          finder.removeSelection(false);
          return { cleared: true };
        }
        if (cmd === "list_addons") {
          return { addons: await collectAddons() };
        }
        if (cmd === "install_addon") {
          const raw = String(msg.input || "").trim();
          if (!raw) throw new Error("Empty add-on path or URL");
          let message = "";
          if (!raw.includes("://") && (raw.startsWith("/") || raw.endsWith(".xpi"))) {
            const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
            f.initWithPath(raw);
            if (!f.exists()) throw new Error("Add-on path does not exist: " + raw);
            if (f.isDirectory()) {
              const addon = await AddonManager.installTemporaryAddon(f);
              message = "Installed temporary add-on: " + (addon.name || addon.id);
            } else {
              try {
                const install = await AddonManager.getInstallForFile(f, "application/x-xpinstall");
                const addon = await install.install();
                message = "Installed add-on: " + (addon?.name || addon?.id || raw);
              } catch (signedErr) {
                const addon = await AddonManager.installTemporaryAddon(f);
                message = "Installed unsigned temporary add-on: " + (addon.name || addon.id) + " (" + signedErr.message + ")";
              }
            }
          } else {
            const xpiUrl = normalizeAddonUrl(raw);
            const install = await AddonManager.getInstallForURL(xpiUrl, {
              triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal(),
            });
            const addon = await install.install();
            message = "Installed add-on: " + (addon?.name || addon?.id || xpiUrl);
          }
          return { message, addons: await collectAddons() };
        }
        if (cmd === "set_addon_enabled") {
          const addon = await AddonManager.getAddonByID(String(msg.id));
          if (!addon) throw new Error("Add-on not found: " + msg.id);
          if (msg.enabled) await addon.enable();
          else await addon.disable();
          return { addons: await collectAddons() };
        }
        if (cmd === "uninstall_addon") {
          const addon = await AddonManager.getAddonByID(String(msg.id));
          if (addon) await addon.uninstall();
          return { addons: await collectAddons() };
        }
        if (cmd === "list_downloads") {
          return { downloads: await collectDownloads() };
        }
        if (cmd === "clear_downloads") {
          const list = await Downloads.getList(Downloads.ALL);
          await list.removeFinished();
          return { downloads: await collectDownloads() };
        }
        if (cmd === "clear_data") {
          await new Promise((resolve) => {
            Services.clearData.deleteData(
              Ci.nsIClearDataService.CLEAR_ALL_CACHES |
                Ci.nsIClearDataService.CLEAR_COOKIES |
                Ci.nsIClearDataService.CLEAR_HISTORY |
                Ci.nsIClearDataService.CLEAR_DOM_STORAGES,
              () => resolve()
            );
          });
          return { cleared: true };
        }
        if (cmd === "toggle_devtools") {
          if (!DevToolsShim) throw new Error("DevTools unavailable");
          await DevToolsShim.initDevTools();
          const tab = gb.selectedTab;
          if (DevToolsShim.hasToolboxForTab(tab) && DevToolsShim._gDevTools?.closeToolboxForTab) {
            await DevToolsShim._gDevTools.closeToolboxForTab(tab);
          } else {
            await DevToolsShim.showToolboxForTab(tab);
          }
          return { devtools_open: DevToolsShim.hasToolboxForTab(tab) };
        }
        if (cmd === "view_source") {
          const current = gb.selectedBrowser?.currentURI?.spec || "";
          if (current && !current.startsWith("view-source:")) {
            const tab = gb.addTrustedTab("view-source:" + current);
            gb.selectedTab = tab;
            pushStateNow();
          }
          return buildState();
        }
        if (cmd === "print_page") {
          if (win.PrintUtils?.startPrintWindow) {
            win.PrintUtils.startPrintWindow(gb.selectedBrowser.browsingContext);
          }
          return { triggered: true };
        }
        if (cmd === "save_page") {
          if (typeof win.saveBrowser === "function") {
            win.saveBrowser(gb.selectedBrowser);
          }
          return { triggered: true };
        }
        if (cmd === "exit_dom_fullscreen") {
          if (win.FullScreen?.exitDomFullScreen) {
            win.FullScreen.exitDomFullScreen();
          }
          if (win.document?.fullscreenElement) {
            await win.document.exitFullscreen().catch(() => {});
          }
          syncDomFullscreen();
          return { dom_fullscreen: isDomFullscreen() };
        }
        if (cmd === "quit") {
          Services.startup.quit(Ci.nsIAppStartup.eForceQuit);
          return { quitting: true };
        }
        throw new Error("Unknown IPC command: " + cmd);
      }

      win.gBrowser.tabContainer.addEventListener("TabOpen", pushStateSoon);
      win.gBrowser.tabContainer.addEventListener("TabClose", pushStateSoon);
      win.gBrowser.tabContainer.addEventListener("TabSelect", pushStateNow);
      win.gBrowser.tabContainer.addEventListener("TabAttrModified", pushStateSoon);

      win.document.addEventListener(
        "fullscreenchange",
        () => win.setTimeout(syncDomFullscreen, 0),
        true
      );
      win.addEventListener(
        "MozDOMFullscreen:Entered",
        () => win.setTimeout(syncDomFullscreen, 0),
        true
      );
      win.addEventListener(
        "MozDOMFullscreen:Exited",
        () => win.setTimeout(syncDomFullscreen, 0),
        true
      );
      try {
        const fsObserver = new win.MutationObserver(syncDomFullscreen);
        fsObserver.observe(win.document.documentElement, {
          attributes: true,
          attributeFilter: ["inDOMFullscreen"],
        });
      } catch (_) {}

      win.gBrowser.addTabsProgressListener({
        onLocationChange(aBrowser, aWebProgress) {
          if (aWebProgress?.isTopLevel && aBrowser === win.gBrowser.selectedBrowser) {
            pushStateSoon();
          }
        },
        onStateChange(aBrowser, aWebProgress, aRequest, aStateFlags) {
          if (
            aWebProgress?.isTopLevel &&
            aBrowser === win.gBrowser.selectedBrowser &&
            (aStateFlags &
              (Ci.nsIWebProgressListener.STATE_START | Ci.nsIWebProgressListener.STATE_STOP))
          ) {
            pushStateNow();
          }
        },
      });

      win.addEventListener(
        "keydown",
        (ev) => {
          if (!ev.ctrlKey && !ev.altKey && !ev.metaKey && !ev.shiftKey && ev.key === "Escape") {
            const now = win.performance?.now ? win.performance.now() : 0;
            const recentlyExitedDomFs =
              lastDomFsExitTs > 0 && now >= lastDomFsExitTs && now - lastDomFsExitTs < 250;
            if (isDomFullscreen() || lastDomFs || recentlyExitedDomFs) {
              send({ event: "shortcut", action: "exit_dom_fullscreen" });
            } else {
              send({ event: "shortcut", action: "escape" });
            }
            return;
          }
          const action = mapKeyShortcut(ev);
          if (action) {
            ev.preventDefault();
            ev.stopPropagation();
            send({ event: "shortcut", action });
          }
        },
        { capture: true, mozSystemGroup: true }
      );

      win.addEventListener(
        "keypress",
        (ev) => {
          const action = mapKeyShortcut(ev);
          if (action) {
            ev.preventDefault();
            ev.stopPropagation();
          }
        },
        { capture: true, mozSystemGroup: true }
      );

      ws.onopen = () => {
        send({
          event: "ready",
          version: Services.appinfo.version || "162.0",
          ...buildState(),
        });
      };

      ws.onmessage = async (ev) => {
        let req = null;
        try {
          req = JSON.parse(ev.data);
          const data = await handleCommand(req);
          if (req.req_id != null) {
            send({ reply_to: req.req_id, ok: true, data });
          }
        } catch (err) {
          const msgText = err && err.message ? String(err.message) : String(err);
          if (req && req.req_id != null) {
            send({ reply_to: req.req_id, ok: false, error: msgText });
          } else {
            send({ event: "error", error: msgText });
          }
        }
      };
    }

    Services.obs.addObserver(
      {
        observe(subject) {
          subject.addEventListener(
            "load",
            () => {
              if (
                subject.document?.documentElement?.getAttribute("windowtype") ===
                "navigator:browser"
              ) {
                attachWindow(subject);
              }
            },
            { once: true }
          );
        },
      },
      "domwindowopened"
    );
  }
} catch (e) {
  dump("BORGOR_AUTOCONFIG_ERR: " + e + "\n");
}
"#;

pub fn sync_autoconfig_to_app_dir(app_dir: &Path) -> Result<(), String> {
    let pref_dir = app_dir.join("defaults").join("pref");
    fs::create_dir_all(&pref_dir)
        .map_err(|e| format!("failed creating {}: {e}", pref_dir.display()))?;

    write_if_changed(&pref_dir.join("autoconfig.js"), AUTOCONFIG_JS)?;
    write_if_changed(&app_dir.join("borgor.cfg"), BORGOR_CFG)?;
    Ok(())
}

fn write_if_changed(path: &Path, content: &str) -> Result<(), String> {
    if let Ok(existing) = fs::read_to_string(path)
        && existing == content
    {
        return Ok(());
    }
    fs::write(path, content).map_err(|e| format!("failed writing {}: {e}", path.display()))
}

#[derive(Debug, Error)]
pub enum GeckoIpcError {
    #[error("I/O error communicating with Gecko IPC: {0}")]
    Io(#[from] std::io::Error),
    #[error("WebSocket error communicating with Gecko IPC: {0}")]
    WebSocket(#[from] Box<tungstenite::Error>),
    #[error("invalid JSON in Gecko IPC frame: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Gecko IPC command error: {0}")]
    Remote(String),
    #[error("timed out waiting for Gecko AutoConfig WebSocket on port {0}")]
    ConnectTimeout(u16),
    #[error("Gecko IPC connection closed")]
    Closed,
}

impl From<tungstenite::Error> for GeckoIpcError {
    fn from(err: tungstenite::Error) -> Self {
        Self::WebSocket(Box::new(err))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabSnapshot {
    pub handle: String,
    pub url: String,
    pub title: String,
    pub is_loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    #[serde(default)]
    pub dom_fullscreen: bool,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindResult {
    pub query: String,
    pub found: bool,
    pub total_matches: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawTabInfo {
    pub handle: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcReadyPayload {
    pub version: String,
    pub active_handle: String,
    pub tabs: Vec<RawTabInfo>,
    pub snapshot: TabSnapshot,
}

#[derive(Debug, Clone)]
pub enum IpcPushEvent {
    State {
        active_handle: String,
        tabs: Vec<RawTabInfo>,
        snapshot: TabSnapshot,
    },
    DomFullscreen(bool),
    Shortcut(String),
    Error(String),
    Closed,
}

pub fn generate_ipc_token() -> String {
    let mut bytes = [0u8; 24];
    if let Ok(mut f) = fs::File::open("/dev/urandom")
        && f.read_exact(&mut bytes).is_ok()
    {
        return hex_encode(&bytes);
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = u128::from(std::process::id());
    format!("{nanos:032x}{pid:016x}")
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub struct GeckoIpcListener {
    listener: TcpListener,
    pub port: u16,
    pub token: String,
}

impl GeckoIpcListener {
    pub fn bind() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("failed binding Gecko IPC port: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("failed reading Gecko IPC port: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("failed configuring non-blocking IPC listener: {e}"))?;
        Ok(Self {
            listener,
            port,
            token: generate_ipc_token(),
        })
    }

    pub fn try_accept(&self) -> Result<Option<(GeckoIpcConnection, IpcReadyPayload)>, GeckoIpcError> {
        match self.listener.accept() {
            Ok((stream, _)) => {
                if let Ok(mut conn) = upgrade_authenticated_stream(stream, &self.token) {
                    let ready = conn.wait_for_ready(Duration::from_secs(10))?;
                    return Ok(Some((conn, ready)));
                }
                Ok(None)
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            Err(err) => Err(GeckoIpcError::Io(err)),
        }
    }

    pub fn accept_with_timeout(
        &self,
        timeout: Duration,
    ) -> Result<(GeckoIpcConnection, IpcReadyPayload), GeckoIpcError> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(accepted) = self.try_accept()? {
                return Ok(accepted);
            }

            if Instant::now() >= deadline {
                return Err(GeckoIpcError::ConnectTimeout(self.port));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

fn upgrade_authenticated_stream(
    stream: TcpStream,
    expected_token: &str,
) -> Result<GeckoIpcConnection, GeckoIpcError> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_nodelay(true)?;

    let expected = expected_token.to_string();
    let ws = tungstenite::accept_hdr(stream, |req: &Request, resp: Response| {
        let query = req.uri().query().unwrap_or("");
        let token_ok = query.split('&').any(|pair| {
            pair.strip_prefix("token=")
                .is_some_and(|val| val == expected)
        });
        if token_ok {
            Ok(resp)
        } else {
            let mut err = ErrorResponse::new(Some("Unauthorized IPC token".to_string()));
            *err.status_mut() = StatusCode::UNAUTHORIZED;
            Err(err)
        }
    })
    .map_err(|e| match e {
        tungstenite::HandshakeError::Failure(err) => GeckoIpcError::WebSocket(Box::new(err)),
        tungstenite::HandshakeError::Interrupted(_) => {
            GeckoIpcError::Remote("Interrupted WebSocket handshake".to_string())
        }
    })?;

    Ok(GeckoIpcConnection {
        ws,
        next_id: 1,
        pending_events: Vec::new(),
    })
}

pub struct GeckoIpcConnection {
    ws: WebSocket<TcpStream>,
    next_id: u64,
    pending_events: Vec<IpcPushEvent>,
}

impl GeckoIpcConnection {
    fn wait_for_ready(&mut self, timeout: Duration) -> Result<IpcReadyPayload, GeckoIpcError> {
        let deadline = Instant::now() + timeout;
        self.ws
            .get_mut()
            .set_read_timeout(Some(Duration::from_millis(100)))?;
        loop {
            match self.ws.read() {
                Ok(tungstenite::Message::Text(txt)) => {
                    let val: Value = serde_json::from_str(txt.as_str())?;
                    if val.get("event").and_then(Value::as_str) == Some("ready") {
                        let ready: IpcReadyPayload = serde_json::from_value(val)?;
                        self.ws.get_mut().set_nonblocking(true)?;
                        return Ok(ready);
                    }
                }
                Ok(tungstenite::Message::Close(_)) => return Err(GeckoIpcError::Closed),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    if Instant::now() >= deadline {
                        return Err(GeckoIpcError::ConnectTimeout(0));
                    }
                }
                Err(err) => return Err(err.into()),
            }
        }
    }

    pub fn poll_events(&mut self) -> Vec<IpcPushEvent> {
        let mut out = std::mem::take(&mut self.pending_events);
        loop {
            match self.ws.read() {
                Ok(tungstenite::Message::Text(txt)) => {
                    if let Ok(val) = serde_json::from_str::<Value>(txt.as_str())
                        && let Some(ev) = parse_push_event(val)
                    {
                        out.push(ev);
                    }
                }
                Ok(tungstenite::Message::Close(_))
                | Err(tungstenite::Error::ConnectionClosed)
                | Err(tungstenite::Error::AlreadyClosed) => {
                    out.push(IpcPushEvent::Closed);
                    break;
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(err) => {
                    out.push(IpcPushEvent::Error(err.to_string()));
                    break;
                }
            }
        }
        out
    }

    pub fn request(&mut self, cmd: &str, mut params: Value) -> Result<Value, GeckoIpcError> {
        let id = self.next_id;
        self.next_id += 1;
        if let Some(obj) = params.as_object_mut() {
            obj.insert("req_id".to_string(), json!(id));
            obj.insert("cmd".to_string(), json!(cmd));
        } else {
            params = json!({ "req_id": id, "cmd": cmd });
        }

        self.ws.get_mut().set_nonblocking(false)?;
        self.ws
            .get_mut()
            .set_read_timeout(Some(Duration::from_millis(120)))?;
        self.ws
            .send(tungstenite::Message::Text(params.to_string().into()))?;

        let deadline = Instant::now() + Duration::from_secs(20);
        let result = loop {
            match self.ws.read() {
                Ok(tungstenite::Message::Text(txt)) => {
                    let val: Value = serde_json::from_str(txt.as_str())?;
                    if val.get("reply_to").and_then(Value::as_u64) == Some(id) {
                        let ok = val.get("ok").and_then(Value::as_bool).unwrap_or(false);
                        if ok {
                            break Ok(val.get("data").cloned().unwrap_or(Value::Null));
                        } else {
                            let err = val
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown Gecko command error");
                            break Err(GeckoIpcError::Remote(err.to_string()));
                        }
                    } else if let Some(ev) = parse_push_event(val) {
                        self.pending_events.push(ev);
                    }
                }
                Ok(tungstenite::Message::Close(_))
                | Err(tungstenite::Error::ConnectionClosed)
                | Err(tungstenite::Error::AlreadyClosed) => {
                    break Err(GeckoIpcError::Closed);
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    if Instant::now() >= deadline {
                        break Err(GeckoIpcError::Remote(format!(
                            "Timed out waiting for Gecko response to `{cmd}`"
                        )));
                    }
                }
                Err(err) => break Err(err.into()),
            }
        };

        let _ = self.ws.get_mut().set_nonblocking(true);
        result
    }

    pub fn navigate(&mut self, url: &str, replace: bool) -> Result<(), GeckoIpcError> {
        self.request("navigate", json!({ "url": url, "replace": replace }))?;
        Ok(())
    }

    pub fn back(&mut self) -> Result<(), GeckoIpcError> {
        self.request("back", json!({}))?;
        Ok(())
    }

    pub fn forward(&mut self) -> Result<(), GeckoIpcError> {
        self.request("forward", json!({}))?;
        Ok(())
    }

    pub fn reload(&mut self, bypass_cache: bool) -> Result<(), GeckoIpcError> {
        let cmd = if bypass_cache {
            "hard_reload"
        } else {
            "reload"
        };
        self.request(cmd, json!({}))?;
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), GeckoIpcError> {
        self.request("stop", json!({}))?;
        Ok(())
    }

    pub fn new_tab(&mut self, url: Option<&str>) -> Result<String, GeckoIpcError> {
        let data = self.request("new_tab", json!({ "url": url }))?;
        Ok(data
            .get("handle")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    pub fn switch_tab(&mut self, handle: &str) -> Result<(), GeckoIpcError> {
        self.request("switch_tab", json!({ "handle": handle }))?;
        Ok(())
    }

    pub fn close_tab(&mut self, handle: &str) -> Result<Option<(String, String)>, GeckoIpcError> {
        let data = self.request("close_tab", json!({ "handle": handle }))?;
        let closed = data.get("closed").and_then(Value::as_bool).unwrap_or(false);
        if closed
            && let Some(info) = data.get("closed_tab")
        {
            let title = info
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let url = info
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if !url.is_empty() {
                return Ok(Some((title, url)));
            }
        }
        Ok(None)
    }

    pub fn set_zoom(&mut self, zoom: f64) -> Result<(), GeckoIpcError> {
        self.request("set_zoom", json!({ "zoom": zoom }))?;
        Ok(())
    }

    pub fn set_dark_mode(&mut self, dark: bool) -> Result<(), GeckoIpcError> {
        self.request("set_dark_mode", json!({ "dark": dark }))?;
        Ok(())
    }

    pub fn apply_settings(&mut self, settings: &BrowserSettings) -> Result<(), GeckoIpcError> {
        self.request(
            "apply_settings",
            json!({
                "settings": {
                    "block_popups": settings.block_popups,
                    "https_only_mode": settings.https_only_mode,
                    "do_not_track": settings.do_not_track,
                    "tracking_protection": settings.tracking_protection,
                    "javascript_enabled": settings.javascript_enabled,
                    "download_dir": settings.download_dir.to_string_lossy().into_owned(),
                    "dark_mode": settings.dark_mode,
                }
            }),
        )?;
        Ok(())
    }

    pub fn find_in_page(
        &mut self,
        query: &str,
        backwards: bool,
        case_sensitive: bool,
        again: bool,
    ) -> Result<FindResult, GeckoIpcError> {
        let data = self.request(
            "find",
            json!({
                "query": query,
                "backwards": backwards,
                "case_sensitive": case_sensitive,
                "again": again,
            }),
        )?;
        Ok(serde_json::from_value(data)?)
    }

    pub fn clear_find(&mut self) -> Result<(), GeckoIpcError> {
        self.request("clear_find", json!({}))?;
        Ok(())
    }

    pub fn list_user_addons(&mut self) -> Result<Vec<AddonInfo>, GeckoIpcError> {
        let data = self.request("list_addons", json!({}))?;
        let addons = data
            .get("addons")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        Ok(serde_json::from_value(addons)?)
    }

    pub fn install_addon(
        &mut self,
        input: &str,
    ) -> Result<(String, Vec<AddonInfo>), GeckoIpcError> {
        let data = self.request("install_addon", json!({ "input": input }))?;
        let message = data
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Add-on installed")
            .to_string();
        let addons = data
            .get("addons")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        Ok((message, serde_json::from_value(addons)?))
    }

    pub fn set_addon_enabled(
        &mut self,
        id: &str,
        enabled: bool,
    ) -> Result<Vec<AddonInfo>, GeckoIpcError> {
        let data = self.request("set_addon_enabled", json!({ "id": id, "enabled": enabled }))?;
        let addons = data
            .get("addons")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        Ok(serde_json::from_value(addons)?)
    }

    pub fn uninstall_addon(&mut self, id: &str) -> Result<Vec<AddonInfo>, GeckoIpcError> {
        let data = self.request("uninstall_addon", json!({ "id": id }))?;
        let addons = data
            .get("addons")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        Ok(serde_json::from_value(addons)?)
    }

    pub fn list_downloads(&mut self) -> Result<Vec<DownloadItem>, GeckoIpcError> {
        let data = self.request("list_downloads", json!({}))?;
        let list = data
            .get("downloads")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        Ok(serde_json::from_value(list)?)
    }

    pub fn clear_downloads(&mut self) -> Result<Vec<DownloadItem>, GeckoIpcError> {
        let data = self.request("clear_downloads", json!({}))?;
        let list = data
            .get("downloads")
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        Ok(serde_json::from_value(list)?)
    }

    pub fn clear_data(&mut self) -> Result<(), GeckoIpcError> {
        self.request("clear_data", json!({}))?;
        Ok(())
    }

    pub fn toggle_devtools(&mut self) -> Result<(), GeckoIpcError> {
        self.request("toggle_devtools", json!({}))?;
        Ok(())
    }

    pub fn view_source(&mut self) -> Result<(), GeckoIpcError> {
        self.request("view_source", json!({}))?;
        Ok(())
    }

    pub fn print_page(&mut self) -> Result<(), GeckoIpcError> {
        self.request("print_page", json!({}))?;
        Ok(())
    }

    pub fn save_page(&mut self) -> Result<(), GeckoIpcError> {
        self.request("save_page", json!({}))?;
        Ok(())
    }

    pub fn exit_dom_fullscreen(&mut self) -> Result<(), GeckoIpcError> {
        self.request("exit_dom_fullscreen", json!({}))?;
        Ok(())
    }

    pub fn quit(&mut self) -> Result<(), GeckoIpcError> {
        self.request("quit", json!({}))?;
        Ok(())
    }
}

fn parse_push_event(val: Value) -> Option<IpcPushEvent> {
    let kind = val.get("event").and_then(Value::as_str)?;
    match kind {
        "state" => {
            let active_handle = val
                .get("active_handle")
                .and_then(Value::as_str)?
                .to_string();
            let tabs: Vec<RawTabInfo> =
                serde_json::from_value(val.get("tabs").cloned()?).ok()?;
            let snapshot: TabSnapshot =
                serde_json::from_value(val.get("snapshot").cloned()?).ok()?;
            Some(IpcPushEvent::State {
                active_handle,
                tabs,
                snapshot,
            })
        }
        "dom_fullscreen" => val
            .get("active")
            .and_then(Value::as_bool)
            .map(IpcPushEvent::DomFullscreen),
        "shortcut" => val
            .get("action")
            .and_then(Value::as_str)
            .map(|a| IpcPushEvent::Shortcut(a.to_string())),
        "error" => val
            .get("error")
            .and_then(Value::as_str)
            .map(|e| IpcPushEvent::Error(e.to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn generates_unique_hex_tokens() {
        let a = generate_ipc_token();
        let b = generate_ipc_token();
        assert_eq!(a.len(), 48);
        assert_ne!(a, b);
    }

    #[test]
    fn writes_autoconfig_files_and_line1_comment() {
        let dir = TempDir::new().unwrap();
        sync_autoconfig_to_app_dir(dir.path()).unwrap();
        let auto = fs::read_to_string(dir.path().join("defaults/pref/autoconfig.js")).unwrap();
        let cfg = fs::read_to_string(dir.path().join("borgor.cfg")).unwrap();
        assert!(auto.contains("borgor.cfg"));
        assert!(auto.contains("sandbox_enabled\", false"));
        assert!(cfg.starts_with("// "));
        assert!(cfg.contains("full-screen-api.ignore-widgets"));
        assert!(cfg.contains("exit_dom_fullscreen"));
    }

    #[test]
    fn parses_dom_fullscreen_events_and_snapshot_default() {
        let enter = parse_push_event(json!({ "event": "dom_fullscreen", "active": true }));
        assert!(matches!(enter, Some(IpcPushEvent::DomFullscreen(true))));

        let exit = parse_push_event(json!({ "event": "dom_fullscreen", "active": false }));
        assert!(matches!(exit, Some(IpcPushEvent::DomFullscreen(false))));

        let snap: TabSnapshot = serde_json::from_value(json!({
            "handle": "tab-1",
            "url": "https://example.com",
            "title": "Example",
            "is_loading": false,
            "can_go_back": true,
            "can_go_forward": false
        }))
        .unwrap();
        assert!(!snap.dom_fullscreen);
    }
}
