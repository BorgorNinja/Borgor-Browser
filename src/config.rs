use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bookmarks::default_bookmarks_path;
use crate::settings::{
    BrowserSettings, default_history_path, default_profile_dir, default_settings_path,
};
use crate::url_util::normalize_with_engine;

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub initial_url: Option<String>,
    pub dark_mode_override: Option<bool>,
    pub embed_x11: bool,
    pub software_render_override: Option<bool>,
    pub ephemeral_profile: bool,
    pub firefox_bin: Option<PathBuf>,
    pub profile_dir: Option<PathBuf>,
    pub bookmarks_file: PathBuf,
    pub settings_file: PathBuf,
    pub history_file: PathBuf,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            initial_url: None,
            dark_mode_override: None,
            embed_x11: true,
            software_render_override: None,
            ephemeral_profile: false,
            firefox_bin: None,
            profile_dir: Some(default_profile_dir()),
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
            "--no-embed" => opts.embed_x11 = false,
            "--software-render" => opts.software_render_override = Some(true),
            "--ephemeral" => {
                opts.ephemeral_profile = true;
                opts.profile_dir = None;
            }
            "--url" => {
                let value = iter.next().ok_or("--url requires a value")?;
                raw_initial_url = Some(value);
            }
            "--firefox" => {
                let value = iter.next().ok_or("--firefox requires a path")?;
                opts.firefox_bin = Some(PathBuf::from(value));
            }
            "--profile-dir" => {
                let value = iter.next().ok_or("--profile-dir requires a path")?;
                opts.ephemeral_profile = false;
                opts.profile_dir = Some(PathBuf::from(value));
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
        "Borgor Browser (Rust + Gecko Edition)\n\
         \n\
         USAGE:\n\
           borgor-browser [OPTIONS] [URL]\n\
         \n\
         OPTIONS:\n\
           --url <URL>          Initial URL or search query (defaults to Borgor Start Page)\n\
           --dark               Start in dark mode\n\
           --light              Start in light mode\n\
           --no-embed           Run Gecko in a separate window instead of embedding via X11\n\
           --software-render    Force Gecko software WebRender (useful on headless Xvfb/VMs)\n\
           --ephemeral          Use a temporary Gecko profile instead of persistent profile\n\
           --firefox <PATH>     Explicit path to Firefox/Gecko binary\n\
           --profile-dir <PATH> Persistent Gecko profile directory\n\
           --bookmarks <PATH>   Bookmarks JSON file path\n\
           --settings <PATH>    Settings JSON file path\n\
           --history <PATH>     History JSON file path\n\
           -h, --help           Print help\n"
    );
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
}

fn is_broken_ubuntu_snap_stub(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    if bytes.starts_with(b"\x7fELF") {
        return false;
    }
    let text = String::from_utf8_lossy(&bytes);
    let calls_snap = text.contains("snap install firefox") || text.contains("/snap/bin/firefox");
    if !calls_snap {
        return false;
    }
    let snap_bin = Path::new("/snap/bin/firefox");
    let snap_cmd_ok = Command::new("snap").arg("--version").output().is_ok();
    !(snap_cmd_ok && snap_bin.exists())
}

fn scan_playwright_firefox_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut matches: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("firefox-") {
                return None;
            }
            let bin = entry.path().join("firefox").join("firefox");
            if is_executable_file(&bin) {
                Some((name, bin))
            } else {
                None
            }
        })
        .collect();
    matches.sort_by(|a, b| b.0.cmp(&a.0));
    matches.into_iter().map(|(_, p)| p).collect()
}

/// Discovers a usable Firefox/Gecko binary on the machine.
pub fn find_gecko_binary(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        if is_executable_file(path) {
            return Ok(path.to_path_buf());
        }
        return Err(format!(
            "Configured Gecko/Firefox binary does not exist or is not executable: {}",
            path.display()
        ));
    }

    for env_key in ["BORGOR_GECKO_BIN", "BORGOR_FIREFOX_BIN"] {
        if let Some(val) = std::env::var_os(env_key).filter(|v| !v.is_empty()) {
            let path = PathBuf::from(val);
            if is_executable_file(&path) {
                return Ok(path);
            }
        }
    }

    if let Some(path_env) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_env) {
            for bin_name in ["firefox-esr", "firefox"] {
                let candidate = dir.join(bin_name);
                if is_executable_file(&candidate) && !is_broken_ubuntu_snap_stub(&candidate) {
                    return Ok(candidate);
                }
            }
        }
    }

    for well_known in [
        "/opt/firefox/firefox",
        "/usr/local/firefox/firefox",
        "/usr/lib/firefox-esr/firefox-esr",
        "/usr/lib/firefox/firefox",
    ] {
        let path = Path::new(well_known);
        if is_executable_file(path) {
            return Ok(path.to_path_buf());
        }
    }

    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        let home_path = PathBuf::from(&home);
        let local_install = home_path
            .join(".local")
            .join("share")
            .join("borgor-browser")
            .join("firefox")
            .join("firefox");
        if is_executable_file(&local_install) {
            return Ok(local_install);
        }

        let user_pw = home_path.join(".cache").join("ms-playwright");
        if let Some(found) = scan_playwright_firefox_dirs(&user_pw).into_iter().next() {
            return Ok(found);
        }
    }

    if let Some(found) = scan_playwright_firefox_dirs(Path::new("/opt/ms-playwright"))
        .into_iter()
        .next()
    {
        return Ok(found);
    }

    Err(
        "Could not locate a Firefox/Gecko runtime binary. Install Firefox (or run ./scripts/install_gecko_linux.sh) or set BORGOR_GECKO_BIN."
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn parses_cli_flags_and_positional_url() {
        let opts = parse_cli_args(["borgor-browser", "--dark", "--no-embed", "example.com"])
            .unwrap()
            .unwrap();
        assert_eq!(opts.dark_mode_override, Some(true));
        assert!(!opts.embed_x11);
        assert_eq!(opts.initial_url.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn ephemeral_clears_persistent_profile() {
        let opts = parse_cli_args(["borgor-browser", "--ephemeral"])
            .unwrap()
            .unwrap();
        assert!(opts.ephemeral_profile);
        assert!(opts.profile_dir.is_none());
    }

    #[test]
    fn detects_broken_snap_stub() {
        let dir = TempDir::new().unwrap();
        let stub = dir.path().join("firefox");
        fs::write(&stub, "#!/bin/sh\necho snap install firefox\n").unwrap();
        let mut perms = fs::metadata(&stub).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&stub, perms).unwrap();
        if Command::new("snap").arg("--version").output().is_err() {
            assert!(is_broken_ubuntu_snap_stub(&stub));
        }
    }
}
