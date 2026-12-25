use url::Url;

pub const DEFAULT_HOME: &str = "https://www.google.com";

const ALLOWED_DIRECT_SCHEMES: &[&str] = &["http://", "https://", "file://", "about:", "data:", "view-source:"];

/// Normalize user input from the address bar or CLI into a navigable URL.
///
/// - Preserves explicit schemes (`http://`, `https://`, `file://`, `about:`, `data:`, `view-source:`).
/// - Uses `http://` for bare `localhost`, `127.0.0.1`, or `[::1]` targets.
/// - Prepends `https://` for bare hostnames/domains (e.g. `example.com/path` or `localhost:8080`).
/// - Falls back to a DuckDuckGo web search for free-text queries.
pub fn normalize_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return DEFAULT_HOME.to_string();
    }

    let lower = trimmed.to_ascii_lowercase();
    if ALLOWED_DIRECT_SCHEMES.iter().any(|scheme| lower.starts_with(scheme)) {
        return trimmed.to_string();
    }

    let looks_like_local = lower == "localhost"
        || lower.starts_with("localhost:")
        || lower.starts_with("localhost/")
        || lower.starts_with("127.0.0.1")
        || lower.starts_with("[::1]");

    if looks_like_local {
        let candidate = format!("http://{trimmed}");
        if Url::parse(&candidate).is_ok() {
            return candidate;
        }
    }

    let has_whitespace = trimmed.chars().any(char::is_whitespace);
    if !has_whitespace {
        let host_part = trimmed.split('/').next().unwrap_or(trimmed);
        let looks_like_domain = host_part.contains('.') && !host_part.starts_with('.') && !host_part.ends_with('.');
        let looks_like_host_port = host_part
            .rsplit_once(':')
            .is_some_and(|(host, port)| !host.is_empty() && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()));

        if looks_like_domain || looks_like_host_port {
            let candidate = format!("https://{trimmed}");
            if Url::parse(&candidate).is_ok() {
                return candidate;
            }
        }
    }

    let mut search_url = Url::parse("https://duckduckgo.com/").expect("valid static search URL");
    search_url.query_pairs_mut().append_pair("q", trimmed);
    search_url.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_explicit_schemes() {
        assert_eq!(normalize_input("https://example.org/test"), "https://example.org/test");
        assert_eq!(normalize_input("http://localhost:3000"), "http://localhost:3000");
        assert_eq!(normalize_input("about:blank"), "about:blank");
        assert_eq!(
            normalize_input("data:text/html,<h1>Hi</h1>"),
            "data:text/html,<h1>Hi</h1>"
        );
    }

    #[test]
    fn prepends_scheme_for_domains_and_local_hosts() {
        assert_eq!(normalize_input("example.com"), "https://example.com");
        assert_eq!(normalize_input("docs.rs/eframe"), "https://docs.rs/eframe");
        assert_eq!(normalize_input("localhost:8080/app"), "http://localhost:8080/app");
        assert_eq!(normalize_input("127.0.0.1:9000"), "http://127.0.0.1:9000");
    }

    #[test]
    fn turns_search_phrases_into_search_url() {
        assert_eq!(
            normalize_input("rust gecko engine"),
            "https://duckduckgo.com/?q=rust+gecko+engine"
        );
        assert_eq!(normalize_input("rust"), "https://duckduckgo.com/?q=rust");
    }

    #[test]
    fn empty_input_returns_default_home() {
        assert_eq!(normalize_input("   "), DEFAULT_HOME);
    }
}
