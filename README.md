# Borgor Browser (Rust + Bundled Gecko Edition)

A modern, self-contained **Rust** desktop web browser built with `eframe`/`egui` and `x11rb`, powered by an official **Mozilla Firefox Gecko** engine bundled directly inside the compiled binary.

## Architecture

- **Rust Frontend ([`src/app.rs`](src/app.rs), [`src/icons.rs`](src/icons.rs), [`src/main.rs`](src/main.rs))**: Clean dark/light desktop browser shell with custom vector icons, rounded omnibox with placeholders, multi-tab strip, closed-tab stack, Find-in-Page bar, and collapsible side drawer (Bookmarks, History, Downloads, Firefox Add-ons, Settings).
- **Bundled Official Gecko Runtime ([`build.rs`](build.rs), [`src/bundled_gecko.rs`](src/bundled_gecko.rs))**: Embeds the verified official Mozilla Firefox release archive inside the executable at build time (`bundled-gecko` default feature) and unpacks it once on first launch into `~/.local/share/borgor-browser/runtime/` — never falling back to patched automation/Playwright browsers.
- **Zero-WebDriver AutoConfig IPC ([`src/gecko.rs`](src/gecko.rs), [`src/gecko_ipc.rs`](src/gecko_ipc.rs))**: Controls Gecko natively through Firefox Enterprise AutoConfig (`defaults/pref/autoconfig.js` + `borgor.cfg`) over a tokenized loopback WebSocket bridge without `--marionette`, keeping `navigator.webdriver === false`, Fission, CHIPS, and standard browser security fingerprints intact.
- **X11 Viewport Embedding ([`src/x11_embed.rs`](src/x11_embed.rs))**: Reparents the Gecko X11 window directly inside the Rust application window and keeps geometry synchronized across resizes, toolbars, and side drawers.

## Features

- **Real Self-Contained Gecko Engine**: Bundles official Mozilla Firefox `162.0.2` inside `borgor-browser` with static `liblzma` extraction; works out-of-the-box without pre-installed Firefox.
- **Bot-Check & Turnstile Compatible**: Launches genuine official Firefox without Marionette/WebDriver flags (`navigator.webdriver === false`).
- **Modern Start Page & Settings**: Dark/Light-aware Start Page ([`src/start_page.rs`](src/start_page.rs)) and persistent Settings ([`src/settings.rs`](src/settings.rs)) covering search engine selection, homepage, default zoom, pop-up blocker, HTTPS-Only mode, tracking protection, Do Not Track, JavaScript toggle, software WebRender, downloads directory, and one-click clear data.
- **Firefox Add-ons (`.xpi`)**: Install extensions from local folders/files, URLs, or `addons.mozilla.org`, toggle extensions on/off, open extension options, or uninstall add-ons from the sidebar.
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
| `Ctrl+Shift+A` | Toggle Firefox Add-ons drawer |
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

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE) for details.
