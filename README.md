# Borgor Browser (Rust Engine Edition — `feat/rust-browser-engine`)

A native **Rust** desktop web browser built with `eframe`/`egui` and powered by **BorgorEngine** — a modular in-process Rust browser engine replacing Gecko on this branch (`main` remains the `v0.2.1` bundled Gecko release).

## Screenshots

### Dark Mode vs. Light Mode

| Dark Mode (WebRender GPU Start Page) | Light Mode & Browser Settings (`Ctrl+,`) |
|---|---|
| ![Borgor Browser Start Page in Dark Mode](docs/screenshots/01-start-page-dark.png) | ![Borgor Browser Start Page and Settings in Light Mode](docs/screenshots/02-light-settings.png) |
| *WebRender GPU-rendered Start Page, omnibox pill, vector chrome (Dark Mode)* | *Synchronized Light Mode Start Page and Settings sidebar* |

### SpiderMonkey DevTools, Flexbox/SVG Rendering & GStreamer Media Codecs

| Showcase Page, Find Bar & `F12` DevTools Console | `borgor://codecs` & Shields / Userscripts (`Ctrl+Shift+A`) |
|---|---|
| ![BorgorEngine Flexbox, SVG, navigator.webdriver=false and DevTools Console](docs/screenshots/03-devtools-showcase-dark.png) | ![GStreamer Media Codecs page and Shields & Userscripts Drawer](docs/screenshots/04-codecs-userscripts-dark.png) |
| *Stylo + Taffy Flexbox + resvg SVG + `navigator.webdriver === false` in SpiderMonkey DevTools* | *Live GStreamer codec probe (`borgor://codecs`) alongside Shields & Userscripts* |

## Modular Engine Architecture (`crates/`)

| Crate | Role | Core Technology |
|---|---|---|
| [`crates/borgor-net`](crates/borgor-net) | Networking, cookies, redirects, `data:` URLs, tracking protection, HTTPS-Only & downloads | `reqwest`, `rustls`, `cookie_store`, `encoding_rs` |
| [`crates/borgor-dom`](crates/borgor-dom) | HTML5 DOM tree builder, CSS selector matching, live DOM mutation & script/asset collection | `html5ever`, `markup5ever` |
| [`crates/borgor-style`](crates/borgor-style) | Full CSS cascade, computed styles, inline styles, UA sheet, and Taffy mapping | Servo `stylo`, `stylo_taffy`, `selectors` |
| [`crates/borgor-layout`](crates/borgor-layout) | Block/Flex/Grid box layout, shaped multi-span text wrapping, hit testing & Find-in-Page rects | `taffy`, `parley` |
| [`crates/borgor-paint`](crates/borgor-paint) | Offscreen GPU GL WebRender compositor, glyph rasterization, SVG & image decoding, CPU RGBA fallback | `webrender`, `resvg`, `image`, `tiny-skia` |
| [`crates/borgor-js`](crates/borgor-js) | Per-tab SpiderMonkey realms on shared runtime with DOM, `console`, timers, `localStorage`, and `navigator.webdriver === false` | `mozjs` (Mozilla SpiderMonkey `153`) |
| [`crates/borgor-media`](crates/borgor-media) | Audio/video decoding & live GStreamer registry capability probing (`H.264`, `H.265`, `VP8`, `VP9`, `AV1`, `AAC`, `Opus`, `MP3`, `MP4`, `WebM`, `HLS`, `DASH`) | `gstreamer`, `gstreamer-app`, `gstreamer-video` |
| [`crates/borgor-engine`](crates/borgor-engine) | Multi-tab engine worker managing history, zoom, events, userscripts & viewport snapshots | Orchestrates all 7 engine crates |

## Scope & Compatibility Notes

- **In-Process Rust Pipeline**: Eliminates Gecko/Firefox subprocesses, Marionette, and X11 window reparenting; works natively on both X11 and Wayland (`eframe`/`winit`) with an automatic `--software-render` (`tiny-skia`) CPU fallback.
- **Media Codecs**: Probes and decodes common formats via system or side-by-side (`gst-plugins/`) GStreamer 1.x plugins (`gstreamer1.0-libav`, `plugins-base`, `plugins-good`, `plugins-bad`, `plugins-ugly`). Proprietary Widevine DRM / EME is outside scope.
- **Web Platform Maturity**: Designed around real standards crates (`html5ever`, `stylo`, `taffy`, `parley`, `webrender`, `mozjs`, `gstreamer`); complex modern SPAs relying on unimplemented Web APIs (Canvas 2D/WebGL, IndexedDB, Service Workers, WebRTC) will not yet match full multi-decade browser parity.

## Build from Source

Requires Rust (`cargo` / `rustc`), `clang` / `libclang-dev`, `pkg-config`, X11/Wayland/OpenGL/FreeType development headers, and GStreamer 1.x libraries + plugins:

```bash
# Ubuntu / Debian build dependencies
sudo apt-get install -y \
  clang libclang-dev pkg-config \
  libx11-dev libxcb1-dev libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev libegl1-mesa-dev libfreetype-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav

cargo build --release --bin borgor-browser
cargo run --release --bin borgor-browser
```

### CLI Options

- `--url <URL>` or positional `<URL>` – Initial URL, `borgor://codecs`, or search query
- `--dark` / `--light` – Override saved Dark/Light mode
- `--software-render` – Use CPU `tiny-skia` rasterizer instead of GPU WebRender (`BORGOR_SW_RENDER=1`)
- `--ephemeral` – Use temporary session storage
- `--data-dir <PATH>` – Custom session/start-page directory
- `--bookmarks <PATH>` / `--settings <PATH>` / `--history <PATH>` – Custom JSON storage paths
- `--headless-check` – Boot engine and exit cleanly for smoke checks

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+T` / `Ctrl+N` | Open a new tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+Shift+T` | Reopen last closed tab |
| `Ctrl+Tab` / `Ctrl+PageDown` | Next tab |
| `Ctrl+Shift+Tab` / `Ctrl+PageUp` | Previous tab |
| `Ctrl+1` .. `Ctrl+8`, `Ctrl+9` | Switch to tab 1–8, or last tab |
| `Ctrl+L` / `F6` / `Alt+D` | Focus and select address bar |
| `Ctrl+R` / `F5` | Reload tab |
| `Ctrl+Shift+R` / `Ctrl+F5` | Hard reload (bypass cache) |
| `Alt+Left` / `Alt+Right` | Navigate Back / Forward |
| `Alt+Home` | Go to Home / Start Page |
| `Ctrl+F` | Find in page |
| `F3` / `Ctrl+G` | Next search match |
| `Shift+F3` / `Ctrl+Shift+G` | Previous search match |
| `Esc` | Close Find bar, drawer, DevTools, fullscreen, or stop loading |
| `Ctrl+D` | Bookmark / unbookmark active page |
| `Ctrl+B` | Toggle Bookmarks drawer |
| `Ctrl+H` | Toggle History drawer |
| `Ctrl+J` | Toggle Downloads drawer |
| `Ctrl+Shift+A` | Toggle Shields & Userscripts drawer |
| `Ctrl+,` | Toggle Settings drawer |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset |
| `F11` | Toggle fullscreen |
| `F12` / `Ctrl+Shift+I` | Toggle DevTools (`Console`, `DOM Inspector`, `Page Source`) |
| `Ctrl+U` | Open Page Source in DevTools |
| `Ctrl+Q` | Quit Borgor Browser |

## Testing & Linting

```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Disclaimers & Attribution

- **Independent Project**: Borgor Browser is an independent open-source project licensed under the **MIT License** ([LICENSE](LICENSE)) and is **not affiliated with or endorsed by Mozilla, Servo, Google, or the GStreamer project**.
- **Open-Source Engine Crates & Libraries**:
  - **Servo Crates** (`html5ever`, `markup5ever`, `stylo`, `stylo_taffy`, `webrender`) — `MPL-2.0`
  - **Mozilla SpiderMonkey (`mozjs` / `mozjs_sys`)** — `MPL-2.0`
  - **Linebender / Dioxus Layout & Vector Crates** (`taffy`, `parley`, `fontique`, `resvg`, `tiny-skia`) — `MIT OR Apache-2.0`
  - **GStreamer (`gstreamer`, `gstreamer-video`, `gstreamer-app`)** — `LGPL-2.1-or-later` (plugins carry their respective licenses)
  - **`egui` / `eframe`** — `MIT OR Apache-2.0`
  - **`reqwest` / `rustls` / `serde` / `url`** — `MIT OR Apache-2.0`
