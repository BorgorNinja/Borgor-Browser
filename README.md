# Borgor Browser (Rust + Gecko Edition)

A native **Rust** desktop web browser frontend built with `eframe`/`egui` and `x11rb`, powered by the **Mozilla Gecko** engine (via Firefox Marionette and an embedded X11 viewport).

## Architecture

- **Rust Frontend ([`src/app.rs`](src/app.rs), [`src/main.rs`](src/main.rs))**: Native desktop browser chrome with tab strip, navigation controls, URL/search bar, animated loading bar, collapsible bookmarks sidebar, dark/light theme switcher, zoom controls, and keyboard shortcuts.
- **Gecko Engine Backend ([`src/gecko.rs`](src/gecko.rs), [`src/marionette.rs`](src/marionette.rs))**: Spawns an isolated Firefox/Gecko process using a dedicated profile (`userChrome.css` + `user.js`) with Firefox's native chrome collapsed, and controls navigation, tabs, history, dark mode (`prefers-color-scheme`), and zoom over Gecko's Marionette TCP protocol on a background worker thread.
- **X11 Viewport Embedding ([`src/x11_embed.rs`](src/x11_embed.rs))**: Reparents the Gecko X11 window directly inside the Rust application window and keeps its geometry synchronized on window resizes and sidebar toggles (forcing X11/XWayland when embedding is enabled).

## Features

- **Real Gecko Rendering**: Full HTML5, CSS, JavaScript, HTTPS, media, and web fonts powered by Mozilla Gecko.
- **Multi-Tab Browsing**: Open, switch, and close tabs; links opened in new tabs sync automatically to the Rust tab strip.
- **Smart Address & Search Bar**: Preserves explicit schemes (`https://`, `http://`, `about:`, `data:`, `file://`), treats domains and `localhost` targets as URLs, and falls back to DuckDuckGo search for queries.
- **History & Navigation**: Back, Forward, Reload, Stop, and Home controls without spurious initial `about:blank` history entries.
- **Bookmarks Persistence**: Star/unstar pages, browse from the collapsible left sidebar, open bookmarks in the current or a new tab, and save/load JSON files (compatible with both modern `[{"title","url"}]` and legacy `[[url, title]]` formats).
- **Synchronized Dark / Light Mode**: Toggles both the Rust UI palette and Gecko's `layout.css.prefers-color-scheme.content-override` preference live.

## Prerequisites (Ubuntu / Linux)

1. **Rust toolchain** (`cargo` and `rustc`) — e.g. via [rustup](https://rustup.rs/).
2. **X11 & OpenGL runtime libraries** (standard on Ubuntu Desktop; `libx11-6`, `libgl1`, `libxkbcommon0`, `libxkbcommon-x11-0`).
3. **Mozilla Firefox / Gecko runtime binary**:
   - Note that on Ubuntu 24.04+, `/usr/bin/firefox` may be a transitional Snap stub. Borgor Browser automatically detects and skips non-working Snap stubs and searches `PATH`, `BORGOR_GECKO_BIN`, `~/.local/share/borgor-browser/firefox/firefox`, and Playwright Firefox caches (`/opt/ms-playwright`, `~/.cache/ms-playwright`).
   - To install an official standalone Mozilla Firefox/Gecko runtime locally without Snap:

   ```bash
   ./scripts/install_gecko_linux.sh
   ```

## Build & Run

```bash
cargo build --release
cargo run --release
```

Or pass an initial URL and flags:

```bash
cargo run --release -- --dark https://example.com
```

### CLI Options

- `--url <URL>` or positional `<URL>` – Initial URL or search query
- `--dark` / `--light` – Start in dark or light mode
- `--no-embed` – Run Gecko in an external window instead of X11 reparenting
- `--software-render` – Enable Gecko software WebRender (`gfx.webrender.software`, also via `BORGOR_SW_RENDER=1`)
- `--firefox <PATH>` – Explicit path to Firefox/Gecko binary (also via `BORGOR_GECKO_BIN`)
- `--profile-dir <PATH>` – Use a persistent Gecko profile directory instead of a temporary profile
- `--bookmarks <PATH>` – Custom bookmarks JSON file path

### Keyboard Shortcuts

- `Ctrl+L` – Focus and select the address bar
- `Ctrl+T` – Open a new tab
- `Ctrl+W` – Close the active tab
- `Ctrl+R` / `F5` – Reload the active tab
- `Alt+Left` / `Alt+Right` – Back / Forward
- `Ctrl+D` – Bookmark / unbookmark the current page
- `Ctrl+B` – Toggle the bookmarks sidebar
- `Ctrl++` / `Ctrl+-` / `Ctrl+0` – Zoom in / out / reset
- `F11` – Toggle fullscreen

## Testing

Run unit tests and the headless Gecko Marionette integration test:

```bash
cargo test
```

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.
