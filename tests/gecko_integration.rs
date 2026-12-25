use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use borgor_browser::config::find_gecko_binary;
use borgor_browser::gecko::write_profile_files;
use borgor_browser::gecko_ipc::{GeckoIpcConnection, GeckoIpcListener, IpcPushEvent};
use borgor_browser::settings::BrowserSettings;
use tempfile::TempDir;

struct ProcessGuard(Child);

impl Drop for ProcessGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn_local_test_server() -> (String, Arc<AtomicBool>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind HTTP test server");
    listener.set_nonblocking(true).expect("set_nonblocking");
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop);

    let handle = thread::spawn(move || {
        while !stop_clone.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => handle_http_conn(&mut stream),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    (format!("http://127.0.0.1:{port}"), stop, handle)
}

fn handle_http_conn(stream: &mut TcpStream) {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");

    let body = match path {
        "/second" => {
            "<!doctype html><html><head><title>Second Page</title></head>\
             <body><h1>Second</h1><p>Borgor Match Alpha Borgor Match Beta</p></body></html>"
        }
        _ => {
            "<!doctype html><html><head><title>Init</title></head>\
             <body><h1 id='h'>Borgor Home</h1>\
             <script>document.title = 'WD=' + navigator.webdriver + '|UA=' + navigator.userAgent;</script>\
             </body></html>"
        }
    };

    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
}

fn wait_for_state_title(
    conn: &mut GeckoIpcConnection,
    predicate: impl Fn(&str, &str) -> bool,
    timeout: Duration,
) -> (String, String) {
    let deadline = Instant::now() + timeout;
    let mut last_url = String::new();
    let mut last_title = String::new();
    while Instant::now() < deadline {
        for ev in conn.poll_events() {
            if let IpcPushEvent::State { snapshot, .. } = ev {
                last_url = snapshot.url;
                last_title = snapshot.title;
                if predicate(&last_url, &last_title) {
                    return (last_url, last_title);
                }
            }
        }
        thread::sleep(Duration::from_millis(25));
    }
    panic!("Timed out waiting for Gecko state predicate; last url={last_url:?} title={last_title:?}");
}

#[test]
fn bundled_gecko_autoconfig_zero_webdriver_tabs_addons_find_devtools_and_settings() {
    if std::env::var("DISPLAY")
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        eprintln!("Skipping Gecko X11 integration test because DISPLAY is unset");
        return;
    }

    let firefox_bin = find_gecko_binary(None).expect("bundled Gecko binary must extract");
    let bin_str = firefox_bin.to_string_lossy();
    assert!(
        bin_str.contains("borgor-browser") && !bin_str.contains("ms-playwright"),
        "expected bundled Gecko binary under borgor-browser data dir, got {bin_str}"
    );

    let (base_url, stop_http, http_thread) = spawn_local_test_server();
    let profile_dir = TempDir::new().expect("temp profile dir");
    let ext_dir = TempDir::new().expect("temp ext dir");

    fs::write(
        ext_dir.path().join("manifest.json"),
        r#"{
  "manifest_version": 2,
  "name": "Borgor Test Marker",
  "version": "1.0.0",
  "description": "Integration test extension",
  "browser_specific_settings": {
    "gecko": {
      "id": "borgor-test-ext@example.org"
    }
  },
  "content_scripts": [
    {
      "matches": ["http://127.0.0.1/*"],
      "js": ["content.js"],
      "run_at": "document_idle"
    }
  ]
}"#,
    )
    .unwrap();

    fs::write(
        ext_dir.path().join("content.js"),
        r#"document.title = document.title + "|EXT_OK";"#,
    )
    .unwrap();

    let settings = BrowserSettings {
        dark_mode: true,
        software_render: true,
        ..Default::default()
    };
    write_profile_files(profile_dir.path(), &settings).expect("write profile files");

    let listener = GeckoIpcListener::bind().expect("bind AutoConfig IPC");
    let mut cmd = Command::new(&firefox_bin);
    cmd.arg("--no-remote")
        .arg("--profile")
        .arg(profile_dir.path())
        .arg("about:blank")
        .env("BORGOR_IPC_PORT", listener.port.to_string())
        .env("BORGOR_IPC_TOKEN", &listener.token)
        .env("GDK_BACKEND", "x11")
        .env("MOZ_ENABLE_WAYLAND", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let _child = ProcessGuard(cmd.spawn().expect("spawn bundled Firefox"));
    let (mut client, ready) = listener
        .accept_with_timeout(Duration::from_secs(25))
        .expect("accept WebSocket IPC handshake");

    assert!(
        ready.version.starts_with("162."),
        "expected bundled Firefox 162.x, got {}",
        ready.version
    );

    // 1. Verify navigator.webdriver === false and authentic Firefox 162 UA
    client.navigate(&format!("{base_url}/"), true).unwrap();
    let (_url, title) = wait_for_state_title(
        &mut client,
        |url, t| url == format!("{base_url}/") && t.contains("UA="),
        Duration::from_secs(10),
    );
    assert!(
        title.contains("WD=false"),
        "expected navigator.webdriver === false, got title={title:?}"
    );
    assert!(
        title.contains("Firefox/162."),
        "expected authentic Firefox/162. UA, got title={title:?}"
    );

    // 2. Test new tab, navigation, Find-in-page, switch, close returning URL
    let first_tab = ready.active_handle.clone();
    let second_tab = client.new_tab(Some(&format!("{base_url}/second"))).unwrap();
    let (_u2, _t2) = wait_for_state_title(
        &mut client,
        |url, t| url == format!("{base_url}/second") && t == "Second Page",
        Duration::from_secs(10),
    );

    let find = client.find_in_page("Borgor", false, false, false).unwrap();
    assert!(find.found, "expected Find-in-Page to match 'Borgor'");
    assert!(
        find.total_matches >= 2,
        "expected at least 2 matches for 'Borgor', got {:?}",
        find
    );
    client.clear_find().unwrap();

    client.switch_tab(&first_tab).unwrap();
    let closed = client.close_tab(&second_tab).unwrap();
    assert!(
        closed
            .as_ref()
            .is_some_and(|(_, u)| u == &format!("{base_url}/second")),
        "expected closed tab info for Ctrl+Shift+T stack, got {closed:?}"
    );

    // 3. Install unsigned local extension, verify content script executes, toggle & uninstall
    let (install_msg, addons) = client
        .install_addon(&ext_dir.path().to_string_lossy())
        .expect("install temporary addon");
    assert!(
        !install_msg.is_empty(),
        "expected install message for add-on"
    );
    assert!(
        addons
            .iter()
            .any(|a| a.id == "borgor-test-ext@example.org" && a.active),
        "expected active test extension in {addons:?}"
    );

    client.reload(true).unwrap();
    let (_u3, ext_title) = wait_for_state_title(
        &mut client,
        |_url, t| t.contains("EXT_OK"),
        Duration::from_secs(10),
    );
    assert!(ext_title.contains("EXT_OK"));

    let disabled = client
        .set_addon_enabled("borgor-test-ext@example.org", false)
        .unwrap();
    assert!(
        disabled
            .iter()
            .any(|a| a.id == "borgor-test-ext@example.org" && !a.active)
    );
    let after_remove = client
        .uninstall_addon("borgor-test-ext@example.org")
        .unwrap();
    assert!(
        !after_remove
            .iter()
            .any(|a| a.id == "borgor-test-ext@example.org")
    );

    // 4. Test Zoom, Settings, DevTools toggle, DOM fullscreen exit IPC, Clear Data, Clean Quit
    client.set_zoom(1.2).unwrap();
    client.set_zoom(1.0).unwrap();
    client.apply_settings(&settings).unwrap();
    client.toggle_devtools().unwrap();
    client.toggle_devtools().unwrap();
    client.exit_dom_fullscreen().unwrap();
    client.clear_data().unwrap();
    let _ = client.quit();

    stop_http.store(true, Ordering::Relaxed);
    let _ = http_thread.join();
}
