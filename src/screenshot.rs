use std::io::Write;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use borgor_engine::{EngineBackend, EngineEvent, EngineSettings, EngineViewportSnapshot};
use borgor_paint::{render_to_rgba, save_rgba_png};
use serde_json::json;

use crate::config::LaunchOptions;

/// Headlessly boot BorgorEngine, load the requested URL, wait until layout and
/// JS settle (or timeout expires), rasterize the viewport, save a PNG, and emit
/// a single-line JSON report to stdout.
pub fn run_headless_screenshot(options: &LaunchOptions) -> Result<(), String> {
    let out_path = options
        .screenshot_path
        .as_deref()
        .ok_or_else(|| "Missing --screenshot output path".to_string())?;
    let target_url = options
        .initial_url
        .clone()
        .unwrap_or_else(|| "borgor://newtab".to_string());
    let width = options.viewport_width;
    let height = options.viewport_height;
    let timeout = Duration::from_millis(options.screenshot_timeout_ms);
    let settle = Duration::from_millis(options.screenshot_settle_ms);
    let min_wait = Duration::from_millis(900).min(timeout);

    let settings = EngineSettings {
        dark_mode: options.dark_mode_override.unwrap_or(false),
        data_dir: None,
        ..EngineSettings::default()
    };

    let started = Instant::now();
    let backend = EngineBackend::spawn(
        settings.clone(),
        Some(target_url.clone()),
        width as f32,
        height as f32,
        Box::new(|| {}),
    );

    let mut latest_url = target_url.clone();
    let mut latest_title = String::new();
    let mut latest_loading = true;
    let mut latest_status_text = String::new();
    let mut latest_console = Vec::new();
    let mut latest_snap: Option<EngineViewportSnapshot> = None;
    let mut last_gen: u64 = 0;
    let mut last_change = started;
    let mut saw_finished_load = false;

    while started.elapsed() < timeout {
        let mut got_any = false;
        while let Some(ev) = backend.try_recv() {
            if let EngineEvent::StateSync {
                url,
                title,
                is_loading,
                snapshot,
                console_logs,
                status_text,
                ..
            } = ev
            {
                got_any = true;
                latest_url = url;
                latest_title = title;
                latest_loading = is_loading;
                latest_status_text = status_text;
                latest_console = console_logs;
                if let Some(snap) = snapshot {
                    if snap.generation != last_gen || latest_snap.is_none() {
                        last_gen = snap.generation;
                        last_change = Instant::now();
                    }
                    latest_snap = Some(snap);
                    if !is_loading {
                        saw_finished_load = true;
                    }
                }
            }
        }

        if saw_finished_load && !latest_loading {
            let status_lower = latest_status_text.to_ascii_lowercase();
            let is_hard_error = status_lower.starts_with("failed")
                || status_lower.starts_with("error")
                || latest_title.eq_ignore_ascii_case("page load error");
            if is_hard_error && last_change.elapsed() >= Duration::from_millis(350) {
                break;
            }
            if started.elapsed() >= min_wait && last_change.elapsed() >= settle {
                break;
            }
        }

        if !got_any {
            thread::sleep(Duration::from_millis(25));
        }
    }

    let elapsed_ms = started.elapsed().as_millis() as u64;

    let (status, boxes, text_runs, images_count) = if let Some(ref snap) = latest_snap {
        let rgba = render_to_rgba(
            &snap.layout,
            &snap.images,
            &snap.svg_cache,
            &snap.video_frames,
            &snap.canvas_frames,
            snap.scroll_x,
            snap.scroll_y,
            width,
            height,
            &[],
            None,
            &[],
        );
        save_rgba_png(out_path, &rgba, width, height)?;
        let st = if latest_loading && !saw_finished_load {
            "partial_timeout"
        } else if latest_status_text.to_ascii_lowercase().starts_with("failed")
            || latest_title.eq_ignore_ascii_case("page load error")
        {
            "error"
        } else {
            "ok"
        };
        (
            st,
            snap.layout.boxes.len(),
            snap.layout.text_runs.len(),
            snap.images.len(),
        )
    } else {
        render_timeout_fallback(out_path, &target_url, width, height, settings)?;
        ("timeout", 0, 0, 0)
    };

    let report = json!({
        "url": target_url,
        "final_url": latest_url,
        "title": latest_title,
        "status": status,
        "status_text": latest_status_text,
        "load_ms": elapsed_ms,
        "boxes": boxes,
        "text_runs": text_runs,
        "images": images_count,
        "generation": last_gen,
        "output": out_path.display().to_string(),
    });
    if std::env::var_os("BORGOR_DUMP_DIAG").is_some() {
        if let Some(ref snap) = latest_snap {
            eprintln!(
                "=== DIAG {} (final={} title={:?} boxes={} runs={} imgs={} gen={}) ===",
                target_url,
                latest_url,
                latest_title,
                snap.layout.boxes.len(),
                snap.layout.text_runs.len(),
                snap.images.len(),
                last_gen
            );
            eprintln!("root_bg={:?} content_size=({}, {})", snap.layout.root_bg, snap.layout.content_width, snap.layout.content_height);
            for (i, bx) in snap.layout.boxes.iter().take(25).enumerate() {
                let kdbg = format!("{:?}", bx.kind);
                let kind_short: String = kdbg.chars().take(16).collect();
                eprintln!(
                    "  box[{i}] node={:?} rect=({:.1},{:.1},{:.1}x{:.1}) bg={:?} op={:.2} z={} fixed={} clip={:?} kind={}",
                    bx.node_id, bx.rect.x, bx.rect.y, bx.rect.width, bx.rect.height,
                    bx.background, bx.opacity, bx.z_index, bx.is_fixed, bx.clip_rect,
                    kind_short
                );
            }
            for (i, r) in snap.layout.text_runs.iter().take(12).enumerate() {
                eprintln!(
                    "  run[{i}] rect=({:.1},{:.1},{:.1}x{:.1}) col={:?} clip={:?} text={:?}",
                    r.bounds.x, r.bounds.y, r.bounds.width, r.bounds.height,
                    r.color, r.clip_rect, r.text.chars().take(60).collect::<String>()
                );
            }
        }
        for (i, entry) in latest_console.iter().take(25).enumerate() {
            eprintln!("  console[{i}] {:?}: {}", entry.level, entry.message);
        }
    }

    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{report}");
    let _ = stdout.flush();
    drop(stdout);

    if status == "timeout" || status == "partial_timeout" || latest_loading {
        // Avoid hanging in EngineBackend::drop or crashing in SpiderMonkey C++ atexit
        // static destructors if the background thread is still blocked in network/JS.
        std::mem::forget(backend);
        #[cfg(unix)]
        unsafe {
            unsafe extern "C" {
                fn _exit(status: i32) -> !;
            }
            _exit(0);
        }
    } else {
        drop(backend);
    }

    Ok(())
}

fn render_timeout_fallback(
    out_path: &Path,
    target_url: &str,
    width: u32,
    height: u32,
    settings: EngineSettings,
) -> Result<(), String> {
    let escaped_url = target_url
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let html = format!(
        "<!doctype html><html><head><meta charset='utf-8'><title>Timed Out</title>\
         <style>body{{margin:0;background:#f8fafc;color:#0f172a;font-family:sans-serif;\
         display:flex;align-items:center;justify-content:center;min-height:100vh;}}\
         .card{{max-width:640px;background:#ffffff;border:1px solid #cbd5e1;border-radius:16px;\
         padding:36px 40px;}}\
         h1{{margin:0 0 12px 0;font-size:26px;color:#0f172a;}}\
         p{{margin:0 0 10px 0;font-size:15px;line-height:1.5;color:#475569;}}\
         code{{background:#f1f5f9;padding:3px 8px;border-radius:6px;color:#1e293b;}}</style>\
         </head><body><div class='card'>\
         <h1>Request Timed Out</h1>\
         <p>Borgor Browser did not receive a complete initial response before the capture timeout.</p>\
         <p><code>{escaped_url}</code></p></div></body></html>"
    );
    let encoded_html = url::form_urlencoded::byte_serialize(html.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    let data_url = format!("data:text/html;charset=utf-8,{encoded_html}");
    let fallback = EngineBackend::spawn(
        settings,
        Some(data_url),
        width as f32,
        height as f32,
        Box::new(|| {}),
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        while let Some(ev) = fallback.try_recv() {
            if let EngineEvent::StateSync {
                snapshot: Some(snap),
                ..
            } = ev
                && !snap.layout.boxes.is_empty()
            {
                let rgba = render_to_rgba(
                    &snap.layout,
                    &snap.images,
                    &snap.svg_cache,
                    &snap.video_frames,
                    &snap.canvas_frames,
                    0.0,
                    0.0,
                    width,
                    height,
                    &[],
                    None,
                    &[],
                );
                let res = save_rgba_png(out_path, &rgba, width, height);
                std::mem::forget(fallback);
                return res;
            }
        }
        thread::sleep(Duration::from_millis(15));
    }
    std::mem::forget(fallback);
    let blank = vec![248u8; (width * height * 4) as usize];
    save_rgba_png(out_path, &blank, width, height)
}
