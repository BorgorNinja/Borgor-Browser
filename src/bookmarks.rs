use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BookmarkError {
    #[error("failed to read bookmarks from {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write bookmarks to {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse bookmarks JSON in {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BookmarkStore {
    pub items: Vec<Bookmark>,
}

impl BookmarkStore {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn contains_url(&self, url: &str) -> bool {
        self.items.iter().any(|b| b.url == url)
    }

    /// Adds a bookmark if `url` is not already saved.
    /// Returns `true` if inserted, `false` if already present.
    pub fn add(&mut self, title: impl Into<String>, url: impl Into<String>) -> bool {
        let url = url.into();
        if url.trim().is_empty() {
            return false;
        }
        let raw_title = title.into();
        let clean_title = if raw_title.trim().is_empty() {
            url.clone()
        } else {
            raw_title
        };

        if let Some(existing) = self.items.iter_mut().find(|b| b.url == url) {
            if existing.title == existing.url && clean_title != url {
                existing.title = clean_title;
            }
            return false;
        }

        self.items.push(Bookmark {
            title: clean_title,
            url,
        });
        true
    }

    pub fn remove_by_url(&mut self, url: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|b| b.url != url);
        self.items.len() != before
    }

    pub fn remove_at(&mut self, index: usize) -> Option<Bookmark> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), BookmarkError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|source| BookmarkError::Write {
                path: path.to_path_buf(),
                source,
            })?;
        }
        let json = serde_json::to_string_pretty(&self.items).map_err(|source| BookmarkError::Parse {
            path: path.to_path_buf(),
            source,
        })?;
        fs::write(path, json).map_err(|source| BookmarkError::Write {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Loads bookmarks from JSON, supporting both `[{"title": ..., "url": ...}]`
    /// and legacy PyQt `[[url, title]]` formats.
    pub fn load_from_file(path: &Path) -> Result<Self, BookmarkError> {
        let content = fs::read_to_string(path).map_err(|source| BookmarkError::Read {
            path: path.to_path_buf(),
            source,
        })?;

        let raw: serde_json::Value =
            serde_json::from_str(&content).map_err(|source| BookmarkError::Parse {
                path: path.to_path_buf(),
                source,
            })?;

        let entries = raw.as_array().ok_or_else(|| {
            let err = serde_json::from_str::<Vec<Bookmark>>("null").unwrap_err();
            BookmarkError::Parse {
                path: path.to_path_buf(),
                source: err,
            }
        })?;

        let mut items = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.is_object() {
                let bm: Bookmark =
                    serde_json::from_value(entry.clone()).map_err(|source| BookmarkError::Parse {
                        path: path.to_path_buf(),
                        source,
                    })?;
                items.push(bm);
            } else if entry.is_array() {
                let (url, title): (String, String) =
                    serde_json::from_value(entry.clone()).map_err(|source| BookmarkError::Parse {
                        path: path.to_path_buf(),
                        source,
                    })?;
                items.push(Bookmark {
                    title: if title.trim().is_empty() {
                        url.clone()
                    } else {
                        title
                    },
                    url,
                });
            } else {
                let bm: Bookmark =
                    serde_json::from_value(entry.clone()).map_err(|source| BookmarkError::Parse {
                        path: path.to_path_buf(),
                        source,
                    })?;
                items.push(bm);
            }
        }

        Ok(Self { items })
    }
}

pub fn default_bookmarks_path() -> PathBuf {
    let local = PathBuf::from("bookmarks.json");
    if local.exists() {
        return local;
    }

    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("borgor-browser").join("bookmarks.json");
    }

    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("borgor-browser")
            .join("bookmarks.json");
    }

    local
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn deduplicates_and_removes_bookmarks() {
        let mut store = BookmarkStore::new();
        assert!(store.add("Example", "https://example.com"));
        assert!(!store.add("Example Dup", "https://example.com"));
        assert_eq!(store.items.len(), 1);
        assert!(store.contains_url("https://example.com"));
        assert!(store.remove_by_url("https://example.com"));
        assert!(!store.contains_url("https://example.com"));
    }

    #[test]
    fn saves_and_loads_modern_and_legacy_formats() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("bookmarks.json");

        let mut store = BookmarkStore::new();
        store.add("Rust", "https://www.rust-lang.org");
        store.save_to_file(&path).unwrap();

        let loaded = BookmarkStore::load_from_file(&path).unwrap();
        assert_eq!(loaded, store);

        let legacy_path = dir.path().join("legacy.json");
        fs::write(&legacy_path, r#"[["https://mozilla.org", "Mozilla"]]"#).unwrap();
        let loaded_legacy = BookmarkStore::load_from_file(&legacy_path).unwrap();
        assert_eq!(
            loaded_legacy.items,
            vec![Bookmark {
                title: "Mozilla".to_string(),
                url: "https://mozilla.org".to_string(),
            }]
        );
    }
}
