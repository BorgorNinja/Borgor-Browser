# Borgor Browser

A modern, self-contained **Rust** desktop web browser built with `eframe`/`egui` and `x11rb`, powered by an official **Mozilla Firefox Gecko** engine bundled directly inside the compiled binary.

## Screenshots

### Dark Mode vs. Light Mode

| Dark Mode | Light Mode |
|---|---|
| ![Borgor Browser Start Page in Dark Mode](docs/screenshots/01-start-page-dark.png) | ![Borgor Browser Start Page in Light Mode](docs/screenshots/02-start-page-light.png) |
| *Modern Start Page, pill omnibox, custom vector icons (Dark Mode)* | *Synchronized Light Mode Start Page & browser chrome* |

### Browsing, Settings, Add-ons & DevTools

| Find-in-Page (`Ctrl+F`) — Dark Mode | Browser Settings (`Ctrl+,`) — Light Mode |
|---|---|
| ![Wikipedia rendered with Find-in-Page in Dark Mode](docs/screenshots/03-wikipedia-find-dark.png) | ![Wikipedia Gecko article alongside Browser Settings in Light Mode](docs/screenshots/04-settings-light.png) |
| *Wikipedia rendering with live Find-in-Page match highlighting* | *Live web rendering alongside the Settings drawer in Light Mode* |

| Gecko Add-ons (`Ctrl+Shift+A`) — Dark Mode | No Automation Flags & DevTools (`F12`) — Dark Mode |
|---|---|
| ![addons.mozilla.org with Gecko Add-ons Drawer in Dark Mode](docs/screenshots/05-addons-dark.png) | ![Zero WebDriver check and Gecko DevTools Inspector in Dark Mode](docs/screenshots/06-devtools-telemetry-dark.png) |
| *AMO store and extension manager sidebar* | *`navigator.webdriver === false`, native UA, and docked Gecko Inspector* |

Screenshot notes: web pages are rendered by the bundled, unmodified Firefox runtime. Wikipedia content is available under CC BY-SA; see wikipedia.org for attribution details. Mozilla, Firefox and Gecko are trademarks of the Mozilla Foundation in the U.S. and other countries.

## Architecture

- **Rust Frontend ([`src/app.rs`](src/app.rs), [`src/icons.rs`](src/icons.rs), [`src/main.rs`](src/main.rs))**: Clean dark/light desktop browser shell with custom vector icons, rounded omnibox with placeholders, multi-tab strip, closed-tab stack, Find-in-Page bar, and collapsible side drawer (Bookmarks, History, Downloads, Gecko Add-ons, Settings).
- **Bundled Official Gecko Runtime ([`build.rs`](build.rs), [`src/bundled_gecko.rs`](src/bundled_gecko.rs))**: Embeds the verified official Mozilla Firefox release archive inside the executable at build time (`bundled-gecko` default feature) and unpacks it once on first launch into `~/.local/share/borgor-browser/runtime/` — never falling back to patched automation/Playwright browsers.
- **Zero-WebDriver AutoConfig IPC ([`src/gecko.rs`](src/gecko.rs), [`src/gecko_ipc.rs`](src/gecko_ipc.rs))**: Controls Gecko natively through Firefox Enterprise AutoConfig (`defaults/pref/autoconfig.js` + `borgor.cfg`) over a tokenized loopback WebSocket bridge without `--marionette`, keeping `navigator.webdriver === false`, Fission, CHIPS, and standard browser security fingerprints intact.
- **X11 Viewport Embedding & Input Shield ([`src/x11_embed.rs`](src/x11_embed.rs))**: Reparents the Gecko X11 window directly inside the Rust application window, keeps geometry synchronized across resizes, toolbars, and side drawers, and uses an `InputOnly` X11 focus shield so `egui` text boxes reliably receive typing even while the pointer hovers over the web viewport.

## Features

- **Real Self-Contained Gecko Engine**: Bundles official Mozilla Firefox `162.0.2` inside `borgor-browser` with static `liblzma` extraction; works out-of-the-box without pre-installed Firefox.
- **Standard Firefox Fingerprint**: Launches genuine official Firefox without Marionette/WebDriver flags (`navigator.webdriver === false`), instead of an automation-controlled browser.
- **Modern Start Page & Settings**: Dark/Light-aware Start Page ([`src/start_page.rs`](src/start_page.rs)) and persistent Settings ([`src/settings.rs`](src/settings.rs)) covering search engine selection, homepage, default zoom, pop-up blocker, HTTPS-Only mode, tracking protection, Do Not Track, JavaScript toggle, software WebRender, downloads directory, and one-click clear data.
- **Gecko Add-ons (`.xpi`)**: Install extensions from local folders/files, URLs, or `addons.mozilla.org`, toggle extensions on/off, open extension options, or uninstall add-ons from the sidebar.
- **Full Browser Keybinds**: Global keyboard shortcuts intercepted seamlessly across both the Rust UI shell and the embedded Gecko web viewport.

## Install Pre-Built Releases (Linux x86_64)

Download the installer for your Linux distribution from [GitHub Releases](https://github.com/BorgorNinja/Borgor-Browser/releases):

- **Debian / Ubuntu / Linux Mint / Pop!_OS**:
  ```bash
  sudo apt install ./borgor-browser_*_amd64.deb
  ```
- **Fedora / RHEL / AlmaLinux / Rocky / openSUSE**:
  ```bash
  sudo dnf install ./borgor-browser-*.x86_64.rpm
  ```
- **Universal AppImage (Any Linux distro)**:
  ```bash
  chmod +x Borgor_Browser-*-x86_64.AppImage
  ./Borgor_Browser-*-x86_64.AppImage
  ```
- **Arch Linux / EndeavourOS / Manjaro**:
  ```bash
  sudo pacman -U ./borgor-browser-*-x86_64.pkg.tar.zst
  ```
- **Portable Tarball (Any Linux distro)**:
  ```bash
  tar -xzf borgor-browser-*-linux-x86_64.tar.gz
  cd borgor-browser-*-linux-x86_64
  ./install.sh          # installs to ~/.local/bin (or pass --system for /usr/local/bin)
  ```

## Build from Source

Requires Rust (`cargo` / `rustc`), `curl`, X11/OpenGL runtime libraries (`libgtk-3-0`, `libdbus-glib-1-2`, `libasound2`, `libx11-6`, `libgl1`, `libxkbcommon0`, `libnss3`). `build.rs` automatically downloads, SHA256-verifies, and bundles the official Firefox archive into `target/gecko-cache/` (or pass `BORGOR_GECKO_ARCHIVE=/path/to/firefox.tar.xz`).

```bash
cargo build --release
cargo run --release
```

### CLI Options

- `--url <URL>` or positional `<URL>` – Initial URL or search query (defaults to Borgor Start Page)
- `--dark` / `--light` – Override saved Dark/Light mode
- `--no-embed` – Run Gecko in an external window instead of X11 reparenting
- `--software-render` – Enable Gecko software WebRender (`gfx.webrender.software`, also via `BORGOR_SW_RENDER=1`)
- `--ephemeral` – Use a temporary Gecko profile instead of the persistent profile
- `--firefox <PATH>` – Optional override binary path (also via `BORGOR_GECKO_BIN`)
- `--profile-dir <PATH>` – Custom persistent Gecko profile directory
- `--bookmarks <PATH>` / `--settings <PATH>` / `--history <PATH>` – Custom JSON storage paths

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
| `Ctrl+Shift+R` / `Ctrl+F5` / `Shift+F5` | Hard reload (bypass cache) |
| `Alt+Left` / `Alt+Right` | Navigate Back / Forward |
| `Alt+Home` | Go to Home / Start Page |
| `Ctrl+F` | Find in page |
| `F3` / `Ctrl+G` | Next search match |
| `Shift+F3` / `Ctrl+Shift+G` | Previous search match |
| `Esc` | Close Find bar, close drawer, exit fullscreen, or stop loading |
| `Ctrl+D` | Bookmark / unbookmark active page |
| `Ctrl+B` / `Ctrl+Shift+O` | Toggle Bookmarks drawer |
| `Ctrl+H` | Toggle History drawer |
| `Ctrl+J` | Toggle Downloads drawer |
| `Ctrl+Shift+A` | Toggle Gecko Add-ons drawer |
| `Ctrl+,` | Toggle Settings drawer |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom in / out / reset |
| `F11` | Toggle fullscreen |
| `F12` / `Ctrl+Shift+I` | Toggle Gecko Developer Tools |
| `Ctrl+U` | View page source in new tab |
| `Ctrl+P` | Print active page |
| `Ctrl+S` | Save active page |
| `Ctrl+Q` | Quit Borgor Browser |

## Testing

```bash
cargo clippy --all-targets -- -D warnings
xvfb-run -a cargo test
```

## Disclaimers

- **No Affiliation or Endorsement**: Borgor Browser is an independent open-source project and is **not affiliated with, endorsed by, or sponsored by the Mozilla Foundation, Mozilla Corporation, or the Firefox project**. Mozilla® and Firefox® are registered trademarks of the Mozilla Foundation. Third-party search providers and quick-launch sites shown on the Start Page or in Settings remain the trademarks of their respective owners. Firefox is a trademark of the Mozilla Foundation in the U.S. and other countries. Mozilla trademarks are used descriptively only, to refer truthfully to the bundled unmodified Firefox runtime; no Mozilla permission or endorsement is claimed. Anyone redistributing pre-built binaries should review Mozilla's Firefox distribution policy at mozilla.org/en-US/foundation/trademarks/distribution-policy/.
- **Separate Licensing of the Bundled Runtime**: Borgor Browser's original Rust codebase, build script, and packaging scripts in this repository are licensed under the **MIT License** ([LICENSE](LICENSE)). Pre-built binaries compiled with the default `bundled-gecko` feature download and embed an unmodified official **Mozilla Firefox / Gecko** release (`162.0.2`), which is governed by the **Mozilla Public License 2.0 (MPL-2.0)** and the accompanying third-party open-source notices distributed inside the extracted runtime directory (`~/.local/share/borgor-browser/runtime/`). Redistribution of bundled binaries must comply with both the MIT License and Mozilla's MPL-2.0 terms. The bundled Firefox binary itself is not modified; it is configured at runtime through Firefox's official Enterprise AutoConfig mechanism.
- **Website Compatibility**: Borgor Browser launches an official Mozilla Firefox binary without `--marionette` or `navigator.webdriver` automation flags; however, individual website behavior, CAPTCHA/challenge outcomes, and anti-abuse checks depend on external site policies, network/IP reputation, and system environment, and are outside this project's control.
- **Software Warranty & Add-ons**: This software is provided **"as is"** without warranty of any kind. Firefox extensions (`.xpi`) installed by the user run with permissions managed by Gecko's Add-on Manager; review extensions carefully before installing them.

## Attribution & Credits

Borgor Browser is made possible by the following open-source engines, libraries, and tools:

### Rendering Engine & Compression Runtime
- **[Mozilla Firefox & Gecko (`162.0.2`)](https://www.mozilla.org/firefox/)** — Web rendering engine, SpiderMonkey JavaScript runtime, DevTools, and WebExtensions runtime (`MPL-2.0`).
- **[XZ Utils / `liblzma`](https://tukaani.org/xz/)** — Decompression runtime statically linked for unpacking the bundled `.tar.xz` Firefox distribution (`0BSD`).

### Rust Crates
| Crate | Version | Purpose | License |
|---|---|---|---|
| [`egui`](https://github.com/emilk/egui) / [`eframe`](https://github.com/emilk/egui/tree/main/crates/eframe) | `0.38.1` | Immediate-mode Rust UI shell & X11/OpenGL app framework | `MIT OR Apache-2.0` |
| [`x11rb`](https://github.com/psychon/x11rb) | `0.14.0` | X11 window reparenting, geometry sync, and input focus shield | `MIT OR Apache-2.0` |
| [`tungstenite`](https://github.com/snapview/tungstenite-rs) | `0.30.0` | Token-authenticated loopback WebSocket AutoConfig IPC | `MIT OR Apache-2.0` |
| [`liblzma`](https://github.com/portable-network-archive/liblzma-rs) | `0.4.9` | Rust bindings to statically linked XZ decompression | `MIT OR Apache-2.0` |
| [`tar`](https://github.com/composefs/tar-rs) | `0.4.47` | Extracting the bundled Gecko archive at runtime | `MIT OR Apache-2.0` |
| [`serde`](https://github.com/serde-rs/serde) / [`serde_json`](https://github.com/serde-rs/json) | `1.0.230` / `1.0.157` | IPC protocol, settings, bookmarks, and history JSON persistence | `MIT OR Apache-2.0` |
| [`url`](https://github.com/servo/rust-url) | `2.5.9` | WHATWG-compliant URL parsing and omnibox normalization | `MIT OR Apache-2.0` |
| [`raw-window-handle`](https://github.com/rust-windowing/raw-window-handle) | `0.6.2` | Native X11 window handle extraction | `MIT OR Apache-2.0 OR Zlib` |
| [`tempfile`](https://github.com/Stebalien/tempfile) | `3.27.0` | Isolated ephemeral Gecko profile directories | `MIT OR Apache-2.0` |
| [`thiserror`](https://github.com/dtolnay/thiserror) | `2.0.24` | Structured IPC and runtime error types | `MIT OR Apache-2.0` |

### Linux Packaging & Desktop Ecosystem
- **[AppImage (`appimagetool`)](https://appimage.org/)** (`MIT`), **Debian `dpkg-deb`**, **RPM (`rpmbuild`)**, **Arch Linux `PKGBUILD` / `zstd`**, and **Freedesktop / XDG Desktop Entry** specifications.
- **X.Org / Xvfb**, **GTK 3**, **Mesa / OpenGL**, and **NSS** runtime libraries on Linux desktop distributions.

## License

This project's Rust source code and packaging scripts are licensed under the MIT License — see [LICENSE](LICENSE) for details. Bundled official Mozilla Firefox components remain governed by the **Mozilla Public License 2.0 (MPL-2.0)**.
