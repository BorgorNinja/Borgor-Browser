use std::process::{Command, Stdio};
use std::time::Duration;

use borgor_browser::config::find_gecko_binary;
use borgor_browser::gecko::{allocate_ephemeral_port, write_profile_files};
use borgor_browser::marionette::MarionetteClient;
use tempfile::TempDir;

#[test]
fn gecko_marionette_end_to_end_navigation_tabs_and_dark_mode() {
    let Ok(firefox_bin) = find_gecko_binary(None) else {
        eprintln!("Skipping Gecko integration test: Firefox/Gecko binary not found.");
        return;
    };

    let profile = TempDir::new().expect("tempdir");
    let port = allocate_ephemeral_port().expect("ephemeral port");
    write_profile_files(profile.path(), port, false, true).expect("profile files");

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

        let page1 = "data:text/html;charset=utf-8,<title>Page1</title><style>body{background:%23ffffff}@media(prefers-color-scheme:dark){body{background:%23111111}}</style><h1>One</h1>";
        client.navigate(page1).expect("navigate page1");
        std::thread::sleep(Duration::from_millis(400));

        let snap1 = client.query_active_snapshot("init").expect("snapshot1");
        assert_eq!(snap1.title, "Page1");
        assert!(!snap1.can_go_back);

        let page2 = "data:text/html;charset=utf-8,<title>Page2</title><h1>Two</h1>";
        client.navigate(page2).expect("navigate page2");
        std::thread::sleep(Duration::from_millis(400));

        let snap2 = client.query_active_snapshot("init").expect("snapshot2");
        assert_eq!(snap2.title, "Page2");
        assert!(snap2.can_go_back);

        client.back().expect("back");
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(client.get_title().expect("title back"), "Page1");

        client.forward().expect("forward");
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(client.get_title().expect("title forward"), "Page2");

        // Open a second tab and switch between them
        let tab2 = client.new_tab(Some(page1)).expect("new_tab");
        std::thread::sleep(Duration::from_millis(400));
        let handles = client.get_window_handles().expect("handles");
        assert_eq!(handles.len(), 2);

        client.set_dark_mode(true).expect("set dark mode");
        std::thread::sleep(Duration::from_millis(200));
        let bg = client
            .execute_script("return getComputedStyle(document.body).backgroundColor;", &[])
            .expect("bg color");
        assert_eq!(bg.as_str(), Some("rgb(17, 17, 17)"));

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
