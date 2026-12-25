use std::fs;
use std::path::{Path, PathBuf};

use url::Url;

use crate::settings::SearchEngine;

pub const NEWTAB_FILENAME: &str = "borgor_newtab.html";

pub fn is_start_page_url(url: &str) -> bool {
    url.ends_with(NEWTAB_FILENAME) || url == "borgor://newtab"
}

pub fn write_start_page(profile_dir: &Path, engine: SearchEngine) -> Result<String, String> {
    let file_path: PathBuf = profile_dir.join(NEWTAB_FILENAME);
    let search_base = match engine {
        SearchEngine::DuckDuckGo => "https://duckduckgo.com/?q=",
        SearchEngine::Google => "https://www.google.com/search?q=",
        SearchEngine::Brave => "https://search.brave.com/search?q=",
        SearchEngine::Startpage => "https://www.startpage.com/do/search?q=",
        SearchEngine::Bing => "https://www.bing.com/search?q=",
    };
    let engine_name = engine.label();

    let html = format!(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>New Tab</title>
  <style>
    :root {{
      --bg: #f4f7fb;
      --surface: #ffffff;
      --surface-hover: #f8fafc;
      --border: #dce4f0;
      --text: #0f172a;
      --muted: #64748b;
      --accent: #0284c7;
      --accent-soft: rgba(2, 132, 199, 0.12);
    }}
    @media (prefers-color-scheme: dark) {{
      :root {{
        --bg: #0c111b;
        --surface: #151c2c;
        --surface-hover: #1d263b;
        --border: #28344e;
        --text: #f1f5f9;
        --muted: #94a3b8;
        --accent: #38bdf8;
        --accent-soft: rgba(56, 189, 248, 0.14);
      }}
    }}
    * {{ box-sizing: border-box; }}
    body {{
      margin: 0;
      min-height: 100vh;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: radial-gradient(circle at 50% 0%, var(--accent-soft), transparent 55%), var(--bg);
      color: var(--text);
      display: flex;
      align-items: center;
      justify-content: center;
      padding: 32px 20px;
    }}
    .wrap {{
      width: 100%;
      max-width: 720px;
      text-align: center;
    }}
    .brand {{
      display: inline-flex;
      align-items: center;
      gap: 12px;
      margin-bottom: 10px;
    }}
    .logo {{
      width: 42px;
      height: 42px;
      border-radius: 12px;
      background: linear-gradient(135deg, var(--accent), #6366f1);
      color: #fff;
      font-weight: 800;
      font-size: 20px;
      display: grid;
      place-items: center;
      box-shadow: 0 8px 24px rgba(2, 132, 199, 0.28);
    }}
    h1 {{
      margin: 0;
      font-size: 30px;
      font-weight: 700;
      letter-spacing: -0.02em;
    }}
    .badge {{
      display: inline-block;
      margin-top: 6px;
      padding: 4px 12px;
      border-radius: 999px;
      background: var(--accent-soft);
      color: var(--accent);
      font-size: 12px;
      font-weight: 600;
    }}
    .search-form {{
      margin: 28px auto 34px;
      display: flex;
      align-items: center;
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 999px;
      padding: 6px 8px 6px 18px;
      box-shadow: 0 10px 30px rgba(0, 0, 0, 0.10);
      transition: border-color 0.15s ease;
    }}
    .search-form:focus-within {{
      border-color: var(--accent);
    }}
    .search-form input {{
      flex: 1;
      border: 0;
      outline: none;
      background: transparent;
      color: var(--text);
      font-size: 15px;
      padding: 8px 10px;
    }}
    .search-form input::placeholder {{
      color: var(--muted);
    }}
    .search-form button {{
      border: 0;
      border-radius: 999px;
      background: var(--accent);
      color: #0b1120;
      font-weight: 600;
      font-size: 13.5px;
      padding: 9px 18px;
      cursor: pointer;
    }}
    .grid {{
      display: grid;
      grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: 12px;
    }}
    @media (max-width: 620px) {{
      .grid {{ grid-template-columns: repeat(2, minmax(0, 1fr)); }}
    }}
    .tile {{
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 8px;
      padding: 16px 12px;
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 14px;
      text-decoration: none;
      color: var(--text);
      transition: transform 0.12s ease, border-color 0.12s ease, background 0.12s ease;
    }}
    .tile:hover {{
      transform: translateY(-2px);
      background: var(--surface-hover);
      border-color: var(--accent);
    }}
    .tile-icon {{
      width: 34px;
      height: 34px;
      border-radius: 10px;
      background: var(--accent-soft);
      color: var(--accent);
      font-weight: 700;
      font-size: 15px;
      display: grid;
      place-items: center;
    }}
    .tile-name {{
      font-size: 13px;
      font-weight: 600;
    }}
    .tile-host {{
      font-size: 11px;
      color: var(--muted);
    }}
  </style>
</head>
<body>
  <main class="wrap">
    <div class="brand">
      <div class="logo">B</div>
      <h1>Borgor Browser</h1>
    </div>
    <div><span class="badge">Mozilla Gecko Engine · Rust Frontend</span></div>

    <form class="search-form" id="searchForm">
      <input id="q" type="text" placeholder="Search {engine_name} or enter a web address..." autofocus />
      <button type="submit">Search</button>
    </form>

    <section class="grid" aria-label="Quick Shortcuts">
      <a class="tile" href="https://www.wikipedia.org/">
        <div class="tile-icon">W</div>
        <div class="tile-name">Wikipedia</div>
        <div class="tile-host">wikipedia.org</div>
      </a>
      <a class="tile" href="https://www.youtube.com/">
        <div class="tile-icon">▶</div>
        <div class="tile-name">YouTube</div>
        <div class="tile-host">youtube.com</div>
      </a>
      <a class="tile" href="https://mastodon.social/explore">
        <div class="tile-icon">M</div>
        <div class="tile-name">Mastodon</div>
        <div class="tile-host">mastodon.social</div>
      </a>
      <a class="tile" href="https://bsky.app/profile/bsky.app">
        <div class="tile-icon">B</div>
        <div class="tile-name">Bluesky</div>
        <div class="tile-host">bsky.app</div>
      </a>
      <a class="tile" href="https://news.ycombinator.com/">
        <div class="tile-icon">Y</div>
        <div class="tile-name">Hacker News</div>
        <div class="tile-host">news.ycombinator.com</div>
      </a>
      <a class="tile" href="https://www.rust-lang.org/">
        <div class="tile-icon">R</div>
        <div class="tile-name">Rust</div>
        <div class="tile-host">rust-lang.org</div>
      </a>
      <a class="tile" href="https://addons.mozilla.org/en-US/firefox/">
        <div class="tile-icon">+</div>
        <div class="tile-name">Firefox Add-ons</div>
        <div class="tile-host">addons.mozilla.org</div>
      </a>
      <a class="tile" href="https://duckduckgo.com/">
        <div class="tile-icon">D</div>
        <div class="tile-name">DuckDuckGo</div>
        <div class="tile-host">duckduckgo.com</div>
      </a>
    </section>
  </main>

  <script>
    const SEARCH_BASE = {search_base_json};
    document.getElementById("searchForm").addEventListener("submit", (e) => {{
      e.preventDefault();
      const raw = document.getElementById("q").value.trim();
      if (!raw) return;
      if (/^(https?:|file:|about:|data:)/i.test(raw)) {{
        window.location.href = raw;
        return;
      }}
      if (!/\s/.test(raw) && (raw.includes(".") || raw.startsWith("localhost"))) {{
        const scheme = (raw.startsWith("localhost") || raw.startsWith("127.0.0.1")) ? "http://" : "https://";
        window.location.href = scheme + raw;
        return;
      }}
      window.location.href = SEARCH_BASE + encodeURIComponent(raw);
    }});
  </script>
</body>
</html>
"##,
        search_base_json = serde_json::to_string(search_base).unwrap_or_else(|_| "\"https://duckduckgo.com/?q=\"".to_string())
    );

    fs::write(&file_path, html)
        .map_err(|e| format!("failed to write start page {}: {e}", file_path.display()))?;

    let url = Url::from_file_path(&file_path)
        .map_err(|_| format!("invalid path for file URL: {}", file_path.display()))?;
    Ok(url.to_string())
}
