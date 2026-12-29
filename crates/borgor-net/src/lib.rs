use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64; rv:136.0) Gecko/20100101 Firefox/136.0";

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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FetchedResource {
    pub requested_url: String,
    pub final_url: String,
    pub status: u16,
    pub content_type: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    pub bytes: Vec<u8>,
}

impl FetchedResource {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn is_attachment(&self) -> bool {
        self.header("content-disposition")
            .is_some_and(|v| v.to_ascii_lowercase().contains("attachment"))
    }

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
    pub data_dir: Option<PathBuf>,
}

impl Default for NetPolicy {
    fn default() -> Self {
        Self {
            https_only_mode: false,
            do_not_track: true,
            tracking_protection: true,
            download_dir: PathBuf::from("downloads"),
            data_dir: None,
        }
    }
}

#[derive(Clone)]
pub struct NetworkClient {
    http: reqwest::blocking::Client,
    policy: Arc<Mutex<NetPolicy>>,
    cache: Arc<Mutex<HashMap<String, FetchedResource>>>,
    cookies: Arc<Mutex<HashMap<String, HashMap<String, String>>>>,
    downloads: Arc<Mutex<Vec<DownloadItem>>>,
    blocked_domains: Arc<HashSet<&'static str>>,
    failed_hosts: Arc<Mutex<HashMap<String, std::time::Instant>>>,
}

impl NetworkClient {
    pub fn new(policy: NetPolicy) -> Result<Self, NetError> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(DEFAULT_USER_AGENT)
            .cookie_store(true)
            .timeout(Duration::from_secs(6))
            .connect_timeout(Duration::from_secs(3))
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

        let loaded_cookies = policy
            .data_dir
            .as_ref()
            .and_then(|d| fs::read_to_string(d.join("cookies.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        Ok(Self {
            http,
            policy: Arc::new(Mutex::new(policy)),
            cache: Arc::new(Mutex::new(HashMap::new())),
            cookies: Arc::new(Mutex::new(loaded_cookies)),
            downloads: Arc::new(Mutex::new(Vec::new())),
            blocked_domains: Arc::new(blocked),
            failed_hosts: Arc::new(Mutex::new(HashMap::new())),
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
        if let Ok(mut ck) = self.cookies.lock() {
            ck.clear();
        }
        if let Some(dir) = self.policy.lock().ok().and_then(|p| p.data_dir.clone()) {
            let _ = fs::remove_dir_all(dir.join("http_cache"));
            let _ = fs::remove_file(dir.join("cookies.json"));
        }
        if let Ok(mut dls) = self.downloads.lock() {
            dls.clear();
        }
        if let Ok(mut fh) = self.failed_hosts.lock() {
            fh.clear();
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
        if !bypass_cache {
            if let Ok(cache) = self.cache.lock()
                && let Some(hit) = cache.get(raw_url)
            {
                return Ok(hit.clone());
            }
            if let Some(hit) = self.load_disk_cache(raw_url) {
                if let Ok(mut cache) = self.cache.lock() {
                    cache.insert(raw_url.to_string(), hit.clone());
                }
                return Ok(hit);
            }
        }

        let res = self.fetch_uncached(raw_url)?;
        if res.status < 400 && res.bytes.len() <= 8 * 1024 * 1024 {
            if let Ok(mut cache) = self.cache.lock() {
                if cache.len() > 256 {
                    cache.clear();
                }
                cache.insert(raw_url.to_string(), res.clone());
            }
            self.save_disk_cache(raw_url, &res);
        }
        Ok(res)
    }

    pub fn fetch_many(&self, urls: &[String]) -> Vec<(String, Result<FetchedResource, NetError>)> {
        if urls.len() <= 1 {
            return urls
                .iter()
                .map(|u| (u.clone(), self.fetch(u, false)))
                .collect();
        }
        let mut results = Vec::with_capacity(urls.len());
        for chunk in urls.chunks(8) {
            std::thread::scope(|s| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|u| {
                        let url_owned = u.clone();
                        let handle = s.spawn(move || self.fetch(&url_owned, false));
                        (u.clone(), handle)
                    })
                    .collect();
                for (u, h) in handles {
                    let res = h.join().unwrap_or_else(|_| {
                        Err(NetError::Http {
                            url: u.clone(),
                            message: "Worker thread panicked".to_string(),
                        })
                    });
                    results.push((u, res));
                }
            });
        }
        results
    }

    pub fn download_file(&self, url: &str) -> Result<DownloadItem, NetError> {
        let fetched = self.fetch_uncached(url)?;
        self.save_resource_as_download(&fetched)
    }

    pub fn save_resource_as_download(
        &self,
        fetched: &FetchedResource,
    ) -> Result<DownloadItem, NetError> {
        let dl_dir = self
            .policy
            .lock()
            .map(|p| p.download_dir.clone())
            .unwrap_or_else(|_| PathBuf::from("downloads"));
        fs::create_dir_all(&dl_dir).map_err(|e| NetError::Io {
            path: dl_dir.display().to_string(),
            source: e,
        })?;

        let cd_filename = fetched.header("content-disposition").and_then(|cd| {
            cd.split(';')
                .find_map(|p| p.trim().strip_prefix("filename="))
                .map(|s| s.trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty())
        });
        let parsed = Url::parse(&fetched.final_url).ok();
        let filename = cd_filename
            .or_else(|| {
                parsed
                    .as_ref()
                    .and_then(|u| u.path_segments())
                    .and_then(|mut s| s.rfind(|seg| !seg.is_empty()))
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "download.bin".to_string());
        let target = dl_dir.join(&filename);
        let len = fetched.bytes.len() as u64;
        fs::write(&target, &fetched.bytes).map_err(|e| NetError::Io {
            path: target.display().to_string(),
            source: e,
        })?;

        let item = DownloadItem {
            filename,
            url: fetched.final_url.clone(),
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
        self.request_with_options("GET", raw_url, &[], None)
    }

    pub fn request_with_options(
        &self,
        method: &str,
        raw_url: &str,
        custom_headers: &[(String, String)],
        body: Option<&str>,
    ) -> Result<FetchedResource, NetError> {
        self.request_with_bytes(method, raw_url, custom_headers, body.map(str::as_bytes))
    }

    pub fn request_with_bytes(
        &self,
        method: &str,
        raw_url: &str,
        custom_headers: &[(String, String)],
        body: Option<&[u8]>,
    ) -> Result<FetchedResource, NetError> {
        if raw_url.starts_with("data:") {
            return parse_data_url(raw_url);
        }
        if raw_url == "about:blank" {
            return Ok(FetchedResource {
                requested_url: raw_url.to_string(),
                final_url: raw_url.to_string(),
                status: 200,
                content_type: "text/html; charset=utf-8".to_string(),
                headers: Vec::new(),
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
                headers: Vec::new(),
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

        let req_method = reqwest::Method::from_bytes(method.trim().as_bytes())
            .unwrap_or(reqwest::Method::GET);
        let is_default_get = req_method == reqwest::Method::GET
            && !custom_headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("origin") || k.eq_ignore_ascii_case("sec-fetch-mode"));
        let mut req = self.http.request(req_method, parsed.as_str());
        if !custom_headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("accept"))
        {
            req = req.header(
                reqwest::header::ACCEPT,
                "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/png,image/svg+xml,*/*;q=0.8",
            );
        }
        if !custom_headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("accept-language"))
        {
            req = req.header(reqwest::header::ACCEPT_LANGUAGE, "en-US,en;q=0.9");
        }
        if is_default_get {
            req = req
                .header("Sec-Fetch-Dest", "document")
                .header("Sec-Fetch-Mode", "navigate")
                .header("Sec-Fetch-Site", "none")
                .header("Sec-Fetch-User", "?1");
        }
        if policy.do_not_track {
            req = req.header("DNT", "1");
        }
        if let Some(host) = parsed.host_str()
            && let Ok(jar) = self.cookies.lock()
        {
            let lower_host = host.to_ascii_lowercase();
            let mut merged: HashMap<&str, &str> = HashMap::new();
            // Collect parent domains first, then more specific host overrides
            let mut suffixes = Vec::new();
            let mut cursor = lower_host.as_str();
            loop {
                suffixes.push(cursor);
                match cursor.split_once('.') {
                    Some((_, rest)) if rest.contains('.') => cursor = rest,
                    _ => break,
                }
            }
            for dom in suffixes.into_iter().rev() {
                if let Some(map) = jar.get(dom) {
                    for (k, v) in map {
                        merged.insert(k.as_str(), v.as_str());
                    }
                }
            }
            if !merged.is_empty() {
                let cookie_hdr = merged
                    .into_iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                req = req.header(reqwest::header::COOKIE, cookie_hdr);
            }
        }
        for (k, v) in custom_headers {
            req = req.header(k.as_str(), v.as_str());
        }
        if let Some(b) = body {
            if !custom_headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            {
                req = req.header(
                    reqwest::header::CONTENT_TYPE,
                    "text/plain;charset=UTF-8",
                );
            }
            req = req.body(b.to_vec());
        }

        if let Some(host) = parsed.host_str() {
            let lower_host = host.to_ascii_lowercase();
            if let Ok(mut fh) = self.failed_hosts.lock()
                && let Some(&ts) = fh.get(&lower_host)
            {
                if ts.elapsed() < Duration::from_secs(30) {
                    return Err(NetError::Http {
                        url: parsed.to_string(),
                        message: "host recently timed out or unreachable".to_string(),
                    });
                }
                fh.remove(&lower_host);
            }
        }

        let resp = req.send().map_err(|e| {
            if (e.is_timeout() || e.is_connect() || (e.is_request() && e.status().is_none()))
                && let Some(host) = parsed.host_str()
                && let Ok(mut fh) = self.failed_hosts.lock()
            {
                fh.insert(host.to_ascii_lowercase(), std::time::Instant::now());
            }
            NetError::Http {
                url: parsed.to_string(),
                message: e.to_string(),
            }
        })?;

        let status = resp.status().as_u16();
        let final_url = resp.url().to_string();
        let resp_headers: Vec<(String, String)> = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
            .collect();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();

        // Persist any Set-Cookie headers (honoring Domain= attribute for subdomains)
        if let Ok(final_parsed) = Url::parse(&final_url)
            && let Some(host) = final_parsed.host_str()
        {
            let lower_host = host.to_ascii_lowercase();
            let mut updated = false;
            if let Ok(mut jar) = self.cookies.lock() {
                for (k, v) in &resp_headers {
                    if !k.eq_ignore_ascii_case("set-cookie") {
                        continue;
                    }
                    let mut parts = v.split(';');
                    let Some(kv) = parts.next() else { continue };
                    let Some((cname, cval)) = kv.split_once('=') else {
                        continue;
                    };
                    let mut target_domain = lower_host.clone();
                    for attr in parts {
                        if let Some((ak, av)) = attr.trim().split_once('=')
                            && ak.trim().eq_ignore_ascii_case("domain")
                        {
                            let d = av.trim().trim_start_matches('.').to_ascii_lowercase();
                            if !d.is_empty()
                                && (lower_host == d || lower_host.ends_with(&format!(".{d}")))
                            {
                                target_domain = d;
                            }
                        }
                    }
                    jar.entry(target_domain)
                        .or_default()
                        .insert(cname.trim().to_string(), cval.trim().to_string());
                    updated = true;
                }
                if updated && let Some(ref dir) = policy.data_dir {
                    let _ = fs::create_dir_all(dir);
                    if let Ok(s) = serde_json::to_string(&*jar) {
                        let _ = fs::write(dir.join("cookies.json"), s);
                    }
                }
            }
        }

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
            headers: resp_headers,
            bytes,
        })
    }

    fn disk_cache_path(&self, raw_url: &str) -> Option<PathBuf> {
        let dir = self
            .policy
            .lock()
            .ok()?
            .data_dir
            .as_ref()?
            .join("http_cache");
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        raw_url.hash(&mut h);
        Some(dir.join(format!("{:016x}.json", h.finish())))
    }

    fn load_disk_cache(&self, raw_url: &str) -> Option<FetchedResource> {
        let path = self.disk_cache_path(raw_url)?;
        let raw = fs::read_to_string(path).ok()?;
        let res: FetchedResource = serde_json::from_str(&raw).ok()?;
        if res.requested_url == raw_url {
            Some(res)
        } else {
            None
        }
    }

    fn save_disk_cache(&self, raw_url: &str, res: &FetchedResource) {
        if let Some(path) = self.disk_cache_path(raw_url)
            && let Some(parent) = path.parent()
        {
            let _ = fs::create_dir_all(parent);
            if let Ok(s) = serde_json::to_string(res) {
                let _ = fs::write(path, s);
            }
        }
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
        headers: Vec::new(),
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
    fn resolves_relative_links_blocks_trackers_and_fetches_concurrently() {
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

        let batch = client.fetch_many(&[
            "data:text/plain,One".to_string(),
            "data:text/plain,Two".to_string(),
            "data:text/plain,Three".to_string(),
        ]);
        assert_eq!(batch.len(), 3);
        assert_eq!(batch[0].1.as_ref().unwrap().as_text(), "One");
        assert_eq!(batch[2].1.as_ref().unwrap().as_text(), "Three");

        let dl = FetchedResource {
            requested_url: "https://example.com/file.zip".into(),
            final_url: "https://example.com/file.zip".into(),
            status: 200,
            content_type: "application/zip".into(),
            headers: vec![("content-disposition".into(), "attachment; filename=\"test.zip\"".into())],
            bytes: vec![1, 2, 3],
        };
        assert!(dl.is_attachment());
    }
}
