use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX_HISTORY_ENTRIES: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at_epoch: u64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn load_or_empty(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::new();
        };
        let entries = serde_json::from_str::<Vec<HistoryEntry>>(&content).unwrap_or_default();
        Self { entries }
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create history dir {}: {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(&self.entries)
            .map_err(|e| format!("failed to serialize history: {e}"))?;
        fs::write(path, json)
            .map_err(|e| format!("failed to write history {}: {e}", path.display()))
    }

    pub fn record(&mut self, title: &str, url: &str) -> bool {
        let trimmed_url = url.trim();
        if trimmed_url.is_empty()
            || trimmed_url == "about:blank"
            || trimmed_url.contains("borgor_newtab.html")
        {
            return false;
        }

        let clean_title = if title.trim().is_empty() {
            trimmed_url.to_string()
        } else {
            title.trim().to_string()
        };

        if let Some(latest) = self.entries.first_mut()
            && latest.url == trimmed_url
        {
            if clean_title != trimmed_url && latest.title != clean_title {
                latest.title = clean_title;
                return true;
            }
            return false;
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        self.entries.insert(
            0,
            HistoryEntry {
                title: clean_title,
                url: trimmed_url.to_string(),
                visited_at_epoch: now,
            },
        );
        self.entries.truncate(MAX_HISTORY_ENTRIES);
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn records_deduplicates_consecutive_and_ignores_internal_pages() {
        let mut history = HistoryStore::new();
        assert!(!history.record("Blank", "about:blank"));
        assert!(!history.record("New Tab", "file:///tmp/borgor_newtab.html"));
        assert!(history.record("Example", "https://example.com"));
        assert!(!history.record("Example", "https://example.com"));
        assert!(history.record("Example Updated", "https://example.com"));
        assert_eq!(history.entries.len(), 1);
        assert_eq!(history.entries[0].title, "Example Updated");
    }

    #[test]
    fn saves_and_loads_history() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let mut history = HistoryStore::new();
        history.record("Mozilla", "https://www.mozilla.org");
        history.save_to_file(&path).unwrap();

        let loaded = HistoryStore::load_or_empty(&path);
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(loaded.entries[0].url, "https://www.mozilla.org");
    }
}
