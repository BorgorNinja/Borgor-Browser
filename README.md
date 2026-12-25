# Borgor Browser (Rust + Gecko Edition)

A modern, lightweight **Rust** desktop web browser built with `eframe`/`egui` and `x11rb`, powered by the **Mozilla Gecko** engine (via Firefox Marionette and an embedded X11 viewport).

## Architecture

- **Rust Frontend ([`src/app.rs`](src/app.rs), [`src/icons.rs`](src/icons.rs), [`src/main.rs`](src/main.rs))**: Minimalist desktop browser UI with custom vector icons, rounded pill omnibox with placeholders, multi-tab strip, Find-in-Page bar, collapsible side drawer (Bookmarks, History, Downloads, Add-ons, Settings), and synchronized Dark/Light theming.
- **Gecko Engine Backend ([`src/gecko.rs`](src/gecko.rs), [`src/marionette.rs`](src/marionette.rs))**: Spawns Firefox/Gecko with an isolated profile (`userChrome.css` + `user.js`) that collapses Firefox's built-in toolbars and drives navigation, tabs, history, find-in-page, downloads, Firefox `.xpi` add-ons, and settings over Marionette TCP.
- **X11 Viewport Embedding ([`src/x11_embed.rs`](src/x11_embed.rs))**: Reparents the Gecko X11 window directly inside the Rust application window and keeps its geometry synchronized on window resizes, Find bar toggles, and side-drawer changes.

## Features

- **Real Gecko Rendering**: Full HTML5, CSS, JavaScript, HTTPS, media, and web fonts powered by Mozilla Gecko.
- **Modern Start Page & Placeholders**: Built-in Dark/Light-reactive Start Page ([`src/start_page.rs`](src/start_page.rs)) with search placeholder and quick-launch tiles; clean empty-state and input placeholders across the omnibox and side panels.
- **Firefox Add-on (`.xpi`) Support**: Install signed `.xpi` extensions from URLs or `addons.mozilla.org` (with AMO auto-confirmation), load local `.xpi`/unpacked extension folders, toggle extensions on/off, open extension options, or uninstall extensions from the Add-ons panel.
- **Browser Settings**: Configure default search engine (DuckDuckGo, Google, Brave Search, Startpage, Bing), startup/home page, Dark/Light mode, default zoom, pop-up blocking, HTTPS-Only mode, tracking protection, Do Not Track, JavaScript, software WebRender, downloads directory, and clear history/cookies/cache.
- **Find in Page, History, Downloads & Bookmarks**: Live `Ctrl+F` page search, persistent JSON browsing history, live Gecko download tracking, and JSON bookmark import/export (compatible with both modern `[{"title","url"}]` and legacy `[[url, title]]` formats).

## Prerequisites (Ubuntu / Linux)

1. **Rust toolchain** (`cargo` and `rustc`) — e.g. via [rustup](https://rustup.rs/).
2. **X11 & OpenGL runtime libraries** (`libx11-6`, `libgl1`, `libxkbcommon0`, `libxkbcommon-x11-0`).
3. **Mozilla Firefox / Gecko runtime binary**:
   - On Ubuntu 24.04+, `/usr/bin/firefox` may be a transitional Snap stub. Borgor Browser skips non-working Snap stubs automatically and checks `PATH`, `BORGOR_GECKO_BIN`, `~/.local/share/borgor-browser/firefox/firefox`, and Playwright Firefox caches (`/opt/ms-playwright`, `~/.cache/ms-playwright`).
   - Install a standalone official Mozilla Firefox/Gecko runtime locally without Snap:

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

- `--url <URL>` or positional `<URL>` – Initial URL or search query (defaults to Borgor Start Page)
- `--dark` / `--light` – Override saved Dark/Light mode
- `--no-embed` – Run Gecko in an external window instead of X11 reparenting
- `--software-render` – Enable Gecko software WebRender (`gfx.webrender.software`, also via `BORGOR_SW_RENDER=1`)
- `--ephemeral` – Use a temporary Gecko profile instead of the persistent profile
- `--firefox <PATH>` – Explicit path to Firefox/Gecko binary (also via `BORGOR_GECKO_BIN`)
- `--profile-dir <PATH>` – Custom persistent Gecko profile directory
- `--bookmarks <PATH>` / `--settings <PATH>` / `--history <PATH>` – Custom JSON storage paths

### Keyboard Shortcuts

- `Ctrl+L` – Focus and select the address bar
- `Ctrl+T` / `Ctrl+W` – Open a new tab / close the active tab
- `Ctrl+R` / `F5` – Reload the active tab
- `Alt+Left` / `Alt+Right` – Back / Forward
- `Ctrl+F` – Find in page (`Esc` to close)
- `Ctrl+D` – Bookmark / unbookmark the current page
- `Ctrl+B` – Bookmarks drawer
- `Ctrl+H` – History drawer
- `Ctrl+J` – Downloads drawer
- `Ctrl+Shift+A` – Firefox Add-ons drawer
- `Ctrl+,` – Browser Settings drawer
- `Ctrl++` / `Ctrl+-` / `Ctrl+0` – Zoom in / out / reset
- `F11` – Toggle fullscreen

## Testing

Run all unit tests and the headless Gecko integration test (navigation, history replacement, multi-tab switching, Find-in-Page, live settings, and Firefox `.xpi` add-on install/execution/toggle/uninstall):

```bash
cargo test
```

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.
