use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) BorgorEngine/0.3 (Rust; WebRender; SpiderMonkey)";

#[derive(Debug, Error)]
pub enum NetError {
    #[error("invalid URL `{0}`: {1}")]
    InvalidUrl(String, String),
    #[error("request blocked by tracking protection: {0}")]
    BlockedTracker(String),
    #[error("HTTPS-Only mode blocked insecure HTTP URL: {0}")]
    HttpsOnlyBlocked(String),
    #[error("HTTP request failed for {url}: {message}")]
    Http { url: String, message: String },
    #[error("I/O error reading {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("malformed data URL: {0}")]
    MalformedDataUrl(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadItem {
    pub filename: String,
    pub url: String,
    pub target_path: String,
    pub current_bytes: u64,
    pub total_bytes: u64,
    pub succeeded: bool,
    pub error: bool,
    pub stopped: bool,
}

#[derive(Debug, Clone)]
pub struct FetchedResource {
    pub requested_url: String,
    pub final_url: String,
    pub status: u16,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

impl FetchedResource {
    pub fn as_text(&self) -> String {
        let charset_label = self
            .content_type
            .split(';')
            .skip(1)
            .find_map(|part| {
                let (k, v) = part.trim().split_once('=')?;
                if k.trim().eq_ignore_ascii_case("charset") {
                    Some(v.trim().trim_matches('"'))
                } else {
                    None
                }
            });

        if let Some(label) = charset_label
            && let Some(enc) = encoding_rs::Encoding::for_label(label.as_bytes())
        {
            let (cow, _, _) = enc.decode(&self.bytes);
            return cow.into_owned();
        }

        if let Some((enc, bom_len)) = encoding_rs::Encoding::for_bom(&self.bytes) {
            let (cow, _, _) = enc.decode(&self.bytes[bom_len..]);
            return cow.into_owned();
        }

        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

#[derive(Debug, Clone)]
pub struct NetPolicy {
    pub https_only_mode: bool,
    pub do_not_track: bool,
    pub tracking_protection: bool,
    pub download_dir: PathBuf,
}

impl Default for NetPolicy {
    fn default() -> Self {
        Self {
            https_only_mode: false,
            do_not_track: true,
            tracking_protection: true,
            download_dir: PathBuf::from("downloads"),
        }
    }
}

#[derive(Clone)]
pub struct NetworkClient {
    http: reqwest::blocking::Client,
    policy: Arc<Mutex<NetPolicy>>,
    cache: Arc<Mutex<HashMap<String, FetchedResource>>>,
    downloads: Arc<Mutex<Vec<DownloadItem>>>,
    blocked_domains: Arc<HashSet<&'static str>>,
}

impl NetworkClient {
    pub fn new(policy: NetPolicy) -> Result<Self, NetError> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(DEFAULT_USER_AGENT)
            .cookie_store(true)
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|e| NetError::Http {
                url: "client".to_string(),
                message: e.to_string(),
            })?;

        let blocked: HashSet<&'static str> = [
            "doubleclick.net",
            "google-analytics.com",
            "googletagmanager.com",
            "googlesyndication.com",
            "connect.facebook.net",
            "scorecardresearch.com",
            "adservice.google.com",
        ]
        .into_iter()
        .collect();

        Ok(Self {
            http,
            policy: Arc::new(Mutex::new(policy)),
            cache: Arc::new(Mutex::new(HashMap::new())),
            downloads: Arc::new(Mutex::new(Vec::new())),
            blocked_domains: Arc::new(blocked),
        })
    }

    pub fn update_policy(&self, new_policy: NetPolicy) {
        if let Ok(mut guard) = self.policy.lock() {
            *guard = new_policy;
        }
    }

    pub fn clear_cache_and_reset(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.clear();
        }
        if let Ok(mut dls) = self.downloads.lock() {
            dls.clear();
        }
    }

    pub fn downloads(&self) -> Vec<DownloadItem> {
        self.downloads
            .lock()
            .map(|d| d.clone())
            .unwrap_or_default()
    }

    pub fn clear_finished_downloads(&self) -> Vec<DownloadItem> {
        if let Ok(mut dls) = self.downloads.lock() {
            dls.retain(|d| !d.succeeded && !d.error && !d.stopped);
            return dls.clone();
        }
        Vec::new()
    }

    pub fn resolve_url(base_url: &str, raw_ref: &str) -> Option<String> {
        let trimmed = raw_ref.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        if let Ok(abs) = Url::parse(trimmed) {
            return Some(abs.to_string());
        }
        let base = Url::parse(base_url).ok()?;
        base.join(trimmed).ok().map(|u| u.to_string())
    }

    pub fn fetch(&self, raw_url: &str, bypass_cache: bool) -> Result<FetchedResource, NetError> {
        if !bypass_cache
            && let Ok(cache) = self.cache.lock()
            && let Some(hit) = cache.get(raw_url)
        {
            return Ok(hit.clone());
        }

        let res = self.fetch_uncached(raw_url)?;
        if res.status < 400
            && res.bytes.len() <= 8 * 1024 * 1024
            && let Ok(mut cache) = self.cache.lock()
        {
            if cache.len() > 256 {
                cache.clear();
            }
            cache.insert(raw_url.to_string(), res.clone());
        }
        Ok(res)
    }

    pub fn download_file(&self, url: &str) -> Result<DownloadItem, NetError> {
        let dl_dir = self
            .policy
            .lock()
            .map(|p| p.download_dir.clone())
            .unwrap_or_else(|_| PathBuf::from("downloads"));
        fs::create_dir_all(&dl_dir).map_err(|e| NetError::Io {
            path: dl_dir.display().to_string(),
            source: e,
        })?;

        let fetched = self.fetch_uncached(url)?;
        let parsed = Url::parse(&fetched.final_url).ok();
        let filename = parsed
            .as_ref()
            .and_then(|u| u.path_segments())
            .and_then(|mut s| s.rfind(|seg| !seg.is_empty()))
            .filter(|name| !name.is_empty())
            .unwrap_or("download.bin")
            .to_string();
        let target = dl_dir.join(&filename);
        let len = fetched.bytes.len() as u64;
        fs::write(&target, &fetched.bytes).map_err(|e| NetError::Io {
            path: target.display().to_string(),
            source: e,
        })?;

        let item = DownloadItem {
            filename,
            url: fetched.final_url,
            target_path: target.display().to_string(),
            current_bytes: len,
            total_bytes: len,
            succeeded: true,
            error: false,
            stopped: false,
        };
        if let Ok(mut list) = self.downloads.lock() {
            list.push(item.clone());
        }
        Ok(item)
    }

    fn fetch_uncached(&self, raw_url: &str) -> Result<FetchedResource, NetError> {
        if raw_url.starts_with("data:") {
            return parse_data_url(raw_url);
        }
        if raw_url == "about:blank" {
            return Ok(FetchedResource {
                requested_url: raw_url.to_string(),
                final_url: raw_url.to_string(),
                status: 200,
                content_type: "text/html; charset=utf-8".to_string(),
                bytes: b"<!doctype html><html><head><title>Blank</title></head><body></body></html>"
                    .to_vec(),
            });
        }

        let mut parsed = Url::parse(raw_url)
            .map_err(|e| NetError::InvalidUrl(raw_url.to_string(), e.to_string()))?;

        if parsed.scheme() == "file" {
            let path = parsed
                .to_file_path()
                .map_err(|_| NetError::InvalidUrl(raw_url.to_string(), "bad file path".into()))?;
            let bytes = fs::read(&path).map_err(|e| NetError::Io {
                path: path.display().to_string(),
                source: e,
            })?;
            return Ok(FetchedResource {
                requested_url: raw_url.to_string(),
                final_url: parsed.to_string(),
                status: 200,
                content_type: guess_mime_from_path(&path).to_string(),
                bytes,
            });
        }

        let policy = self
            .policy
            .lock()
            .map(|p| p.clone())
            .unwrap_or_default();

        if policy.tracking_protection
            && let Some(host) = parsed.host_str()
            && self.is_tracker_host(host)
        {
            return Err(NetError::BlockedTracker(host.to_string()));
        }

        if policy.https_only_mode
            && parsed.scheme() == "http"
            && !is_loopback_host(parsed.host_str())
        {
            let _ = parsed.set_scheme("https");
        }

        let mut req = self.http.get(parsed.as_str()).header(
            reqwest::header::ACCEPT,
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/png,image/svg+xml,*/*;q=0.8",
        );
        if policy.do_not_track {
            req = req.header("DNT", "1");
        }

        let resp = req.send().map_err(|e| NetError::Http {
            url: parsed.to_string(),
            message: e.to_string(),
        })?;

        let status = resp.status().as_u16();
        let final_url = resp.url().to_string();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();

        let bytes = resp
            .bytes()
            .map_err(|e| NetError::Http {
                url: final_url.clone(),
                message: e.to_string(),
            })?
            .to_vec();

        Ok(FetchedResource {
            requested_url: raw_url.to_string(),
            final_url,
            status,
            content_type,
            bytes,
        })
    }

    fn is_tracker_host(&self, host: &str) -> bool {
        let lower = host.to_ascii_lowercase();
        self.blocked_domains
            .iter()
            .any(|domain| lower == *domain || lower.ends_with(&format!(".{domain}")))
    }
}

fn is_loopback_host(host: Option<&str>) -> bool {
    matches!(host, Some("localhost" | "127.0.0.1" | "::1" | "[::1]"))
}

fn guess_mime_from_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        _ => "application/octet-stream",
    }
}

pub fn parse_data_url(raw_url: &str) -> Result<FetchedResource, NetError> {
    let rest = raw_url
        .strip_prefix("data:")
        .ok_or_else(|| NetError::MalformedDataUrl(raw_url.to_string()))?;
    let (meta, payload) = rest
        .split_once(',')
        .ok_or_else(|| NetError::MalformedDataUrl("missing comma".to_string()))?;

    let mut is_base64 = false;
    let mut mime_parts = Vec::new();
    for seg in meta.split(';').filter(|s| !s.is_empty()) {
        if seg.eq_ignore_ascii_case("base64") {
            is_base64 = true;
        } else {
            mime_parts.push(seg);
        }
    }
    let content_type = if mime_parts.is_empty() {
        "text/plain; charset=utf-8".to_string()
    } else {
        mime_parts.join(";")
    };

    let bytes = if is_base64 {
        decode_base64(payload)?
    } else {
        percent_decode(payload)
    };

    Ok(FetchedResource {
        requested_url: raw_url.to_string(),
        final_url: raw_url.to_string(),
        status: 200,
        content_type,
        bytes,
    })
}

fn percent_decode(input: &str) -> Vec<u8> {
    let raw = input.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%'
            && i + 2 < raw.len()
            && let Ok(hex) = std::str::from_utf8(&raw[i + 1..i + 3])
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(raw[i]);
        i += 1;
    }
    out
}

fn decode_base64(input: &str) -> Result<Vec<u8>, NetError> {
    let mut buf = Vec::with_capacity(input.len() * 3 / 4);
    let mut quad = [0u8; 4];
    let mut qlen = 0usize;

    for &b in input.as_bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            quad[qlen] = 255;
            qlen += 1;
        } else {
            let val = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' | b'-' => 62,
                b'/' | b'_' => 63,
                _ => {
                    return Err(NetError::MalformedDataUrl(format!(
                        "invalid base64 byte: {}",
                        b as char
                    )));
                }
            };
            quad[qlen] = val;
            qlen += 1;
        }
        if qlen == 4 {
            let a = quad[0];
            let b_val = quad[1];
            buf.push((a << 2) | (b_val >> 4));
            if quad[2] != 255 {
                let c = quad[2];
                buf.push((b_val << 4) | (c >> 2));
                if quad[3] != 255 {
                    let d = quad[3];
                    buf.push((c << 6) | d);
                }
            }
            qlen = 0;
        }
    }

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_percent_and_base64_data_urls() {
        let plain = parse_data_url("data:text/html,<h1>Hi%20Borgor</h1>").unwrap();
        assert_eq!(plain.as_text(), "<h1>Hi Borgor</h1>");
        assert_eq!(plain.content_type, "text/html");

        let b64 = parse_data_url("data:text/plain;base64,SGVsbG8gUnVzdA==").unwrap();
        assert_eq!(b64.as_text(), "Hello Rust");
    }

    #[test]
    fn resolves_relative_links_and_blocks_trackers() {
        assert_eq!(
            NetworkClient::resolve_url("https://example.com/docs/page.html", "../app.css")
                .as_deref(),
            Some("https://example.com/app.css")
        );
        let client = NetworkClient::new(NetPolicy::default()).unwrap();
        let err = client
            .fetch("https://www.google-analytics.com/collect", true)
            .unwrap_err();
        assert!(matches!(err, NetError::BlockedTracker(_)));
    }
}
