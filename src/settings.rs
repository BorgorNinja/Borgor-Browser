use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchEngine {
    DuckDuckGo,
    Google,
    Brave,
    Startpage,
    Bing,
}

impl SearchEngine {
    pub const ALL: [SearchEngine; 5] = [
        SearchEngine::DuckDuckGo,
        SearchEngine::Google,
        SearchEngine::Brave,
        SearchEngine::Startpage,
        SearchEngine::Bing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Google => "Google",
            Self::Brave => "Brave Search",
            Self::Startpage => "Startpage",
            Self::Bing => "Bing",
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let base = match self {
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Google => "https://www.google.com/search",
            Self::Brave => "https://search.brave.com/search",
            Self::Startpage => "https://www.startpage.com/do/search",
            Self::Bing => "https://www.bing.com/search",
        };
        let mut url = Url::parse(base).expect("valid static search base");
        url.query_pairs_mut().append_pair("q", query);
        url.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupMode {
    StartPage,
    CustomHomepage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserSettings {
    pub search_engine: SearchEngine,
    pub startup_mode: StartupMode,
    pub custom_homepage: String,
    pub dark_mode: bool,
    pub default_zoom: f64,
    pub block_popups: bool,
    pub https_only_mode: bool,
    pub tracking_protection: bool,
    pub do_not_track: bool,
    pub javascript_enabled: bool,
    pub software_render: bool,
    pub download_dir: PathBuf,
}

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::DuckDuckGo,
            startup_mode: StartupMode::StartPage,
            custom_homepage: "https://duckduckgo.com".to_string(),
            dark_mode: true,
            default_zoom: 1.0,
            block_popups: true,
            https_only_mode: false,
            tracking_protection: true,
            do_not_track: true,
            javascript_enabled: true,
            software_render: false,
            download_dir: default_download_dir(),
        }
    }
}

impl BrowserSettings {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create settings dir {}: {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize settings: {e}"))?;
        fs::write(path, json)
            .map_err(|e| format!("failed to write settings {}: {e}", path.display()))
    }
}

pub fn data_root_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("borgor-browser");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("borgor-browser");
    }
    PathBuf::from(".borgor-browser")
}

pub fn default_settings_path() -> PathBuf {
    data_root_dir().join("settings.json")
}

pub fn default_profile_dir() -> PathBuf {
    data_root_dir().join("profile")
}

pub fn default_history_path() -> PathBuf {
    data_root_dir().join("history.json")
}

pub fn default_download_dir() -> PathBuf {
    if let Some(xdg_dl) = std::env::var_os("XDG_DOWNLOAD_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg_dl);
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join("Downloads");
    }
    PathBuf::from("downloads")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn generates_search_urls_for_all_engines() {
        assert_eq!(
            SearchEngine::DuckDuckGo.search_url("rust gecko"),
            "https://duckduckgo.com/?q=rust+gecko"
        );
        assert_eq!(
            SearchEngine::Google.search_url("rust"),
            "https://www.google.com/search?q=rust"
        );
        assert_eq!(
            SearchEngine::Brave.search_url("firefox"),
            "https://search.brave.com/search?q=firefox"
        );
    }

    #[test]
    fn persists_browser_settings() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let settings = BrowserSettings {
            search_engine: SearchEngine::Brave,
            https_only_mode: true,
            default_zoom: 1.25,
            ..Default::default()
        };
        settings.save_to_file(&path).unwrap();

        let loaded = BrowserSettings::load_or_default(&path);
        assert_eq!(loaded, settings);
    }
}
