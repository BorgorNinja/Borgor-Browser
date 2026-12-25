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

    if options.embed_x11 {
        // Force winit/eframe onto X11 (or XWayland on Wayland desktops) so X11 reparenting works.
        unsafe {
            std::env::set_var("WINIT_UNIX_BACKEND", "x11");
        }
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Borgor Browser (Gecko)")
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
