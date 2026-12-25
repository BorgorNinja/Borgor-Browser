use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use borgor_browser::config::find_gecko_binary;
use borgor_browser::gecko::{allocate_ephemeral_port, write_profile_files};
use borgor_browser::marionette::MarionetteClient;
use borgor_browser::settings::BrowserSettings;
use tempfile::TempDir;

fn build_test_xpi(dir: &std::path::Path) -> std::path::PathBuf {
    let ext_dir = dir.join("test_ext");
    std::fs::create_dir_all(&ext_dir).expect("ext_dir");
    std::fs::write(
        ext_dir.join("manifest.json"),
        serde_json::json!({
            "manifest_version": 2,
            "name": "Borgor Test Extension",
            "version": "1.2.3",
            "description": "Integration test extension for Gecko",
            "browser_specific_settings": {
                "gecko": {
                    "id": "borgor-test-ext@borgor.local"
                }
            },
            "content_scripts": [{
                "matches": ["http://127.0.0.1/*"],
                "js": ["content.js"],
                "run_at": "document_end"
            }]
        })
        .to_string(),
    )
    .expect("write manifest");
    std::fs::write(
        ext_dir.join("content.js"),
        "document.documentElement.setAttribute('data-borgor-ext', 'active');",
    )
    .expect("write content.js");
    ext_dir
}

#[test]
fn gecko_marionette_end_to_end_navigation_tabs_addons_find_and_settings() {
    let Ok(firefox_bin) = find_gecko_binary(None) else {
        eprintln!("Skipping Gecko integration test: Firefox/Gecko binary not found.");
        return;
    };

    // Tiny single-process HTTP server so Firefox content scripts run on http://127.0.0.1/*
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind http test server");
    let http_port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let req = String::from_utf8_lossy(&buf);
            let body = if req.contains("GET /page2") {
                "<html><head><title>Page2</title></head><body><h1>Second Page Gecko</h1><p>Find Gecko match Gecko</p></body></html>"
            } else {
                "<html><head><title>Page1</title><style>body{background:#ffffff}@media(prefers-color-scheme:dark){body{background:#111111}}</style></head><body><h1>One</h1></body></html>"
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
        }
    });

    let profile = TempDir::new().expect("tempdir");
    let ext_path = build_test_xpi(profile.path());
    let port = allocate_ephemeral_port().expect("ephemeral port");
    let settings = BrowserSettings {
        dark_mode: false,
        software_render: true,
        ..Default::default()
    };
    write_profile_files(profile.path(), port, &settings).expect("profile files");

    let mut child = Command::new(&firefox_bin)
        .arg("--headless")
        .arg("--no-remote")
        .arg("--profile")
        .arg(profile.path())
        .arg("--marionette")
        .arg("about:blank")
        .env("MOZ_REMOTE_ALLOW_SYSTEM_ACCESS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn headless firefox");

    let result = std::panic::catch_unwind(|| {
        let mut client =
            MarionetteClient::connect_with_retry(port, Duration::from_secs(20)).expect("connect");
        let session = client.new_session().expect("new_session");
        assert!(!session.session_id.is_empty());
        assert!(!session.browser_version.is_empty());

        let page1 = format!("http://127.0.0.1:{http_port}/");
        let page2 = format!("http://127.0.0.1:{http_port}/page2");

        client.navigate(&page1).expect("navigate page1");
        thread::sleep(Duration::from_millis(500));
        let snap1 = client.query_active_snapshot("init").expect("snapshot1");
        assert_eq!(snap1.title, "Page1");
        assert!(!snap1.can_go_back);

        client.navigate(&page2).expect("navigate page2");
        thread::sleep(Duration::from_millis(500));
        let snap2 = client.query_active_snapshot("init").expect("snapshot2");
        assert_eq!(snap2.title, "Page2");
        assert!(snap2.can_go_back);

        // Find in page
        let find_res = client.find_in_page("Gecko", false, false).expect("find");
        assert!(find_res.found);
        assert_eq!(find_res.total_matches, 3);
        client.clear_find().expect("clear find");

        client.back().expect("back");
        thread::sleep(Duration::from_millis(400));
        assert_eq!(client.get_title().expect("title back"), "Page1");

        client.forward().expect("forward");
        thread::sleep(Duration::from_millis(400));
        assert_eq!(client.get_title().expect("title forward"), "Page2");

        // Tabs
        let tab2 = client.new_tab(Some(&page1)).expect("new_tab");
        thread::sleep(Duration::from_millis(500));
        assert_eq!(client.get_window_handles().expect("handles").len(), 2);

        // Live settings & dark mode
        let mut updated = settings.clone();
        updated.dark_mode = true;
        updated.https_only_mode = false;
        client.apply_settings(&updated).expect("apply settings");
        thread::sleep(Duration::from_millis(250));
        let bg = client
            .execute_script(
                "return getComputedStyle(document.body).backgroundColor;",
                &[],
            )
            .expect("bg color");
        assert_eq!(bg.as_str(), Some("rgb(17, 17, 17)"));

        // Firefox add-on installation, content script verification, disable/enable, uninstall
        let msg = client
            .install_addon(&ext_path.display().to_string())
            .expect("install addon");
        assert!(msg.contains("borgor-test-ext@borgor.local"));
        let addons = client.list_user_addons().expect("list addons");
        assert_eq!(addons.len(), 1);
        assert_eq!(addons[0].name, "Borgor Test Extension");
        assert!(addons[0].active);

        client.refresh().expect("refresh for content script");
        thread::sleep(Duration::from_millis(600));
        let attr = client
            .execute_script(
                "return document.documentElement.getAttribute('data-borgor-ext');",
                &[],
            )
            .expect("content script attr");
        assert_eq!(attr.as_str(), Some("active"));

        client
            .set_addon_enabled("borgor-test-ext@borgor.local", false)
            .expect("disable addon");
        let addons_disabled = client.list_user_addons().expect("list disabled");
        assert!(!addons_disabled[0].active);

        client
            .uninstall_addon("borgor-test-ext@borgor.local")
            .expect("uninstall addon");
        assert!(client.list_user_addons().expect("after uninstall").is_empty());

        // Downloads query works cleanly
        let _downloads = client.list_downloads().expect("list downloads");

        client.switch_to_window(&tab2).expect("switch tab2");
        let remaining = client.close_window().expect("close tab2");
        assert_eq!(remaining.len(), 1);

        let _ = client.quit();
    });

    let _ = child.kill();
    let _ = child.wait();
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
}
