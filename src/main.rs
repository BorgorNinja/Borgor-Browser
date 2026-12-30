use std::process;

use borgor_browser::app::BorgorBrowserApp;
use borgor_browser::config::{parse_cli_args, print_usage};
use eframe::egui;

fn main() {
    let options = match parse_cli_args(std::env::args()) {
        Ok(Some(opts)) => opts,
        Ok(None) => {
            print_usage();
            return;
        }
        Err(err) => {
            eprintln!("Error: {err}");
            process::exit(2);
        }
    };

    if options.sandbox {
        if let Err(err) = borgor_engine::sandbox::run_sandbox_worker_stdio() {
            eprintln!("Sandbox worker error: {err}");
            process::exit(1);
        }
        return;
    }

    if options.screenshot_path.is_some() {
        match borgor_browser::screenshot::run_headless_screenshot(&options) {
            Ok(()) => process::exit(0),
            Err(err) => {
                eprintln!("Screenshot error: {err}");
                process::exit(1);
            }
        }
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Borgor Browser")
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };

    let result = eframe::run_native(
        "Borgor Browser",
        native_options,
        Box::new(move |cc| Ok(Box::new(BorgorBrowserApp::new(cc, options)))),
    );

    if let Err(err) = result {
        eprintln!("Fatal UI error: {err}");
        process::exit(1);
    }
}
