use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use borgor_engine::{EngineBackend, EngineCommand, EngineEvent, EngineSettings, EngineViewportSnapshot};
use borgor_paint::render_to_rgba;

fn spawn_local_test_server() -> (String, Arc<AtomicBool>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local HTTP test server");
    listener.set_nonblocking(true).expect("set_nonblocking");
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = Arc::clone(&stop);

    let handle = thread::spawn(move || {
        while !stop_clone.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => handle_conn(&mut stream),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    (format!("http://127.0.0.1:{port}"), stop, handle)
}

fn handle_conn(stream: &mut TcpStream) {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("/");

    let body = match path {
        "/second" => {
            "<!doctype html><html><head><title>Second Page</title></head>\
             <body style='background:#f8fafc;color:#0f172a;padding:24px;'>\
             <h1>Second</h1><p>Borgor Match Alpha Borgor Match Beta</p></body></html>"
        }
        _ => {
            "<!doctype html><html><head><title>Init</title>\
             <style>body{background:#111827;color:#f8fafc;padding:24px;}h1{color:#38bdf8;}</style>\
             </head><body>\
             <h1 id='h'>Borgor Rust Engine</h1>\
             <svg width='64' height='32' viewBox='0 0 64 32'><rect width='64' height='32' fill='#0284c7'/></svg>\
             <script>\
               document.title = 'WD=' + navigator.webdriver + '|UA=' + navigator.userAgent;\
               var p = document.createElement('p');\
               p.id = 'dyn';\
               p.textContent = 'SpiderMonkey DOM Active';\
               document.body.appendChild(p);\
               console.info('integration-ok');\
             </script>\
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

fn wait_for_sync(
    backend: &EngineBackend,
    predicate: impl Fn(&str, &str, &EngineViewportSnapshot) -> bool,
    timeout: Duration,
) -> (String, String, EngineViewportSnapshot) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        while let Some(ev) = backend.try_recv() {
            if let EngineEvent::StateSync {
                url,
                title,
                snapshot: Some(snap),
                ..
            } = ev
                && predicate(&url, &title, &snap)
            {
                return (url, title, snap);
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("Timed out waiting for BorgorEngine StateSync predicate");
}

#[test]
fn engine_end_to_end_http_js_find_zoom_codecs_and_rgba() {
    let (base_url, stop, server_thread) = spawn_local_test_server();

    let mut backend = EngineBackend::spawn(
        EngineSettings::default(),
        Some("borgor://newtab".to_string()),
        1024.0,
        720.0,
        Box::new(|| {}),
    );

    let (_url, _title, newtab_snap) = wait_for_sync(
        &backend,
        |url, _t, snap| url == "borgor://newtab" && !snap.layout.boxes.is_empty(),
        Duration::from_secs(10),
    );
    assert!(!newtab_snap.dom_summary.is_empty());

    // Navigate to local HTTP page verifying inline SVG + SpiderMonkey DOM + navigator.webdriver === false
    backend.send(EngineCommand::Navigate(base_url.clone()));
    let (_url, title, page_snap) = wait_for_sync(
        &backend,
        |url, title, snap| {
            url.starts_with(&base_url)
                && title.starts_with("WD=false|UA=")
                && !snap.svg_cache.is_empty()
        },
        Duration::from_secs(10),
    );
    assert!(title.contains("BorgorEngine"), "unexpected UA title: {title}");
    assert!(
        page_snap
            .dom_summary
            .iter()
            .any(|(_, s)| s.contains("id=\"dyn\"")),
        "missing JS-inserted #dyn element"
    );

    // Render CPU RGBA buffer and verify non-uniform pixels
    let rgba = render_to_rgba(
        &page_snap.layout,
        &page_snap.images,
        &page_snap.svg_cache,
        &page_snap.video_frames,
        page_snap.scroll_x,
        page_snap.scroll_y,
        640,
        400,
        &page_snap.find_matches,
        page_snap.active_find_index,
    );
    assert_eq!(rgba.len(), 640 * 400 * 4);
    let first_px = &rgba[0..4];
    assert!(rgba.as_chunks::<4>().0.iter().any(|px| px != first_px));

    // Navigate to /second and test FindInPage + Zoom
    backend.send(EngineCommand::Navigate(format!("{base_url}/second")));
    let _ = wait_for_sync(
        &backend,
        |url, title, _| url.ends_with("/second") && title == "Second Page",
        Duration::from_secs(10),
    );

    backend.send(EngineCommand::FindInPage {
        query: "Match".to_string(),
        case_sensitive: true,
        backwards: false,
    });
    let mut found_total = 0usize;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        while let Some(ev) = backend.try_recv() {
            if let EngineEvent::FindUpdated(Some(res)) = ev
                && res.query == "Match"
            {
                found_total = res.total;
            }
        }
        if found_total >= 2 {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(found_total >= 2, "expected >= 2 Find matches, got {found_total}");

    backend.send(EngineCommand::SetZoom(1.25));
    let mut zoomed = false;
    let zoom_deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < zoom_deadline {
        while let Some(ev) = backend.try_recv() {
            if let EngineEvent::StateSync { zoom_factor, .. } = ev
                && (zoom_factor - 1.25).abs() < 0.01
            {
                zoomed = true;
            }
        }
        if zoomed {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(zoomed, "zoom factor update did not arrive");

    // Check borgor://codecs
    backend.send(EngineCommand::Navigate("borgor://codecs".to_string()));
    let (_url, _t, codecs_snap) = wait_for_sync(
        &backend,
        |url, _t, snap| url == "borgor://codecs" && !snap.layout.find_text_matches("H.264").is_empty(),
        Duration::from_secs(10),
    );
    assert!(!codecs_snap.layout.find_text_matches("Opus").is_empty());

    backend.shutdown();
    stop.store(true, Ordering::Relaxed);
    let _ = server_thread.join();
}
