use std::path::PathBuf;

use crate::bookmarks::default_bookmarks_path;
use crate::settings::{
    BrowserSettings, default_history_path, default_profile_dir, default_settings_path,
};
use crate::url_util::normalize_with_engine;

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub initial_url: Option<String>,
    pub dark_mode_override: Option<bool>,
    pub software_render_override: Option<bool>,
    pub ephemeral_profile: bool,
    pub headless_check: bool,
    pub sandbox: bool,
    pub screenshot_path: Option<PathBuf>,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub screenshot_timeout_ms: u64,
    pub screenshot_settle_ms: u64,
    pub data_dir: Option<PathBuf>,
    pub bookmarks_file: PathBuf,
    pub settings_file: PathBuf,
    pub history_file: PathBuf,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            initial_url: None,
            dark_mode_override: None,
            software_render_override: None,
            ephemeral_profile: false,
            headless_check: false,
            sandbox: false,
            screenshot_path: None,
            viewport_width: 1280,
            viewport_height: 800,
            screenshot_timeout_ms: 18_000,
            screenshot_settle_ms: 2_000,
            data_dir: Some(default_profile_dir()),
            bookmarks_file: default_bookmarks_path(),
            settings_file: default_settings_path(),
            history_file: default_history_path(),
        }
    }
}

pub fn parse_cli_args<I, S>(args: I) -> Result<Option<LaunchOptions>, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut opts = LaunchOptions::default();
    if let Ok(val) = std::env::var("BORGOR_SW_RENDER")
        && matches!(val.as_str(), "1" | "true" | "TRUE" | "yes")
    {
        opts.software_render_override = Some(true);
    }

    let mut raw_initial_url: Option<String> = None;
    let mut iter = args.into_iter().map(Into::into);
    let _bin = iter.next();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--dark" => opts.dark_mode_override = Some(true),
            "--light" => opts.dark_mode_override = Some(false),
            "--software-render" => opts.software_render_override = Some(true),
            "--headless-check" => opts.headless_check = true,
            "--sandbox-worker" => opts.sandbox = true,
            "--ephemeral" => {
                opts.ephemeral_profile = true;
                opts.data_dir = None;
            }
            "--screenshot" => {
                let value = iter.next().ok_or("--screenshot requires an output PNG path")?;
                opts.screenshot_path = Some(PathBuf::from(value));
                opts.ephemeral_profile = true;
                opts.data_dir = None;
            }
            "--width" => {
                let value = iter.next().ok_or("--width requires a pixel value")?;
                opts.viewport_width = value
                    .parse::<u32>()
                    .map_err(|_| format!("Invalid --width value: {value}"))?
                    .clamp(320, 3840);
            }
            "--height" => {
                let value = iter.next().ok_or("--height requires a pixel value")?;
                opts.viewport_height = value
                    .parse::<u32>()
                    .map_err(|_| format!("Invalid --height value: {value}"))?
                    .clamp(240, 2160);
            }
            "--timeout-ms" => {
                let value = iter.next().ok_or("--timeout-ms requires a millisecond value")?;
                opts.screenshot_timeout_ms = value
                    .parse::<u64>()
                    .map_err(|_| format!("Invalid --timeout-ms value: {value}"))?
                    .clamp(1_000, 120_000);
            }
            "--settle-ms" => {
                let value = iter.next().ok_or("--settle-ms requires a millisecond value")?;
                opts.screenshot_settle_ms = value
                    .parse::<u64>()
                    .map_err(|_| format!("Invalid --settle-ms value: {value}"))?
                    .clamp(200, 30_000);
            }
            "--url" => {
                let value = iter.next().ok_or("--url requires a value")?;
                raw_initial_url = Some(value);
            }
            "--profile-dir" | "--data-dir" => {
                let value = iter.next().ok_or("--data-dir requires a path")?;
                opts.ephemeral_profile = false;
                opts.data_dir = Some(PathBuf::from(value));
            }
            "--bookmarks" => {
                let value = iter.next().ok_or("--bookmarks requires a path")?;
                opts.bookmarks_file = PathBuf::from(value);
            }
            "--settings" => {
                let value = iter.next().ok_or("--settings requires a path")?;
                opts.settings_file = PathBuf::from(value);
            }
            "--history" => {
                let value = iter.next().ok_or("--history requires a path")?;
                opts.history_file = PathBuf::from(value);
            }
            flag if flag.starts_with('-') => {
                return Err(format!("Unknown flag: {flag}. Run with --help for usage."));
            }
            positional => {
                raw_initial_url = Some(positional.to_string());
            }
        }
    }

    if let Some(raw) = raw_initial_url {
        let settings = BrowserSettings::load_or_default(&opts.settings_file);
        opts.initial_url = Some(normalize_with_engine(&raw, settings.search_engine));
    }

    Ok(Some(opts))
}

pub fn print_usage() {
    println!(
        "Borgor Browser (Modular Rust Web Engine)\n\
         \n\
         USAGE:\n\
           borgor-browser [OPTIONS] [URL]\n\
         \n\
         OPTIONS:\n\
           --url <URL>          Initial URL or search query (defaults to Borgor Start Page)\n\
           --dark               Start in dark mode\n\
           --light              Start in light mode\n\
           --software-render    Force CPU software renderer instead of WebRender GPU\n\
           --screenshot <PATH>  Headlessly render URL and save a PNG screenshot, then exit\n\
           --width <PX>         Viewport width for --screenshot (default: 1280)\n\
           --height <PX>        Viewport height for --screenshot (default: 800)\n\
           --timeout-ms <MS>    Max load timeout for --screenshot (default: 18000)\n\
           --settle-ms <MS>     Quiet settle duration after load for --screenshot (default: 2000)\n\
           --ephemeral          Use temporary session storage\n\
           --data-dir <PATH>    Custom session/start-page directory\n\
           --bookmarks <PATH>   Bookmarks JSON file path\n\
           --settings <PATH>    Settings JSON file path\n\
           --history <PATH>     History JSON file path\n\
           --headless-check     Verify engine boot & quit cleanly\n\
           --sandbox-worker     Run isolated stdio engine worker process\n\
           -h, --help           Print help\n"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags_and_positional_url() {
        let opts = parse_cli_args(["borgor-browser", "--dark", "--software-render", "example.com"])
            .unwrap()
            .unwrap();
        assert_eq!(opts.dark_mode_override, Some(true));
        assert_eq!(opts.software_render_override, Some(true));
        assert_eq!(opts.initial_url.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn ephemeral_clears_persistent_data_dir() {
        let opts = parse_cli_args(["borgor-browser", "--ephemeral"])
            .unwrap()
            .unwrap();
        assert!(opts.ephemeral_profile);
        assert!(opts.data_dir.is_none());
    }

    #[test]
    fn parses_headless_screenshot_options() {
        let opts = parse_cli_args([
            "borgor-browser",
            "--screenshot",
            "/tmp/out.png",
            "--width",
            "1024",
            "--height",
            "640",
            "--timeout-ms",
            "12000",
            "--settle-ms",
            "1500",
            "rust-lang.org",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(opts.screenshot_path, Some(PathBuf::from("/tmp/out.png")));
        assert_eq!(opts.viewport_width, 1024);
        assert_eq!(opts.viewport_height, 640);
        assert_eq!(opts.screenshot_timeout_ms, 12_000);
        assert_eq!(opts.screenshot_settle_ms, 1_500);
        assert!(opts.ephemeral_profile);
        assert_eq!(opts.initial_url.as_deref(), Some("https://rust-lang.org"));
    }
}
