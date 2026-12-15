# NukeTV

A fast, powerful, cross-platform IPTV player — a fork of [open-tv (FredTV)](#credits--attribution).

---

## Credits / Attribution

> **NukeTV is a fork of [open-tv](https://github.com/Fredolx/open-tv) (also known as "FredTV" / "Fred TV").**

This project is derived from, and would not exist without, the original work by:

- **Original author:** Frédéric Lachapelle ([`Fredolx`](https://github.com/Fredolx))
- **Original project:** [open-tv](https://github.com/Fredolx/open-tv)
- **Original license:** [GNU General Public License v2.0 (GPL-2.0)](LICENSE)

The original author develops and maintains open-tv solo, for free. If this software is useful to you, please consider supporting the upstream project:

- [GitHub Sponsors](https://github.com/sponsors/Fredolx)
- [PayPal](https://paypal.me/fredolx)

This fork preserves the original attribution and license. Under the terms of the GPL-2.0, this project is also licensed under the [GNU General Public License v2.0](LICENSE); any modifications made in this fork remain free and open source, and must continue to preserve these notices. See the [License](#license) section for details.

> **Donations:** NukeTV does not collect donations. Any Donate link or prompt in the app points to the **upstream open-tv author (Fredolx)** — GitHub Sponsors, PayPal, and the upstream donation discussion. Please support the original project.

---

## What's different in NukeTV

NukeTV tracks upstream open-tv v1.9.1 and adds the following fork-specific changes:

- **Source re-ordering and visibility**
  - Reorder sources by **drag-and-drop** in **Settings → Sources**.
  - Each source has a **global visibility toggle** (`is_visible`), so hidden sources are excluded from the home channel/group views.
  - Backend support: `order_index` and `is_visible` columns on `sources`, plus the `reorder_sources` and `set_source_visibility` Tauri commands.
- **"Sources" filter in the home channel filter bar** — a visibility filter dropdown to show channels from all visible sources or a specific source.
- **New dark "nuclear" theme and icon** — dark UI with a nuclear-orange palette defined by `:root` variables in [`src/styles.css`](src/styles.css), plus a new app icon ([`src/assets/nuke-iptv.png`](src/assets/nuke-iptv.png), [`src-tauri/nuke-iptv.png`](src-tauri/nuke-iptv.png)).
- **NukeTV branding** — window title, product name, loading text, default User-Agent, and donation prompts now show NukeTV while keeping the upstream fork credit. Technical identifiers (Rust crate `open_tv`, `package.json` name, Angular project name, Flatpak metadata) are intentionally unchanged.
- **Changed app identifier** — the Tauri identifier is now `dev.nuketv.app` instead of `dev.fredol.open-tv`, giving NukeTV its own app/bundle identity and Tauri/webview data directory separate from FredTV. (The SQLite database, settings, logs, and temp/cache paths still use the legacy `open-tv` directories for compatibility.)
- **Windows playback fix** — reliable `mpv`/`ffmpeg`/`yt-dlp` discovery on Windows: an explicit `mpv_path` setting, `OPEN_TV_<BIN>_PATH` environment overrides, system `PATH`, the executable directory plus `deps/` and `bin/` subfolders, and common Windows install locations (WinGet, Program Files, Chocolatey, legacy `C:\open-tv-deps`). Missing binaries now produce an actionable error naming the binary and locations checked.
- **Android build support** — `reqwest` now uses `rustls-tls` (no OpenSSL dependency), and desktop-only dependencies/commands are target-gated so the app compiles for Android.

---

## About

NukeTV is a fast and lightweight IPTV client that lets you import, organize, and watch streaming content from a variety of sources. It is built for speed and a "10-foot" interface, so it works equally well with a mouse and keyboard or a TV remote.

You can pull channels from **M3U playlists** (local files or remote URLs) and **Xtream Codes** subscriptions, then combine them into multiple named sources. Live TV, movies (VOD), and series are all supported, with an electronic program guide (EPG), favorites, history, and custom channels you can share with others.

The app is a hybrid desktop/mobile application: an **Angular** frontend wrapped in **Tauri v2**, with a **Rust** backend that handles playlist parsing, database storage, playback, recording, downloads, and re-streaming.

---

## Features

- **Multiple IPTV sources** — import from M3U files, M3U URLs, or Xtream Codes; keep several sources enabled and switch between them.
- **Live TV, movies, and series** — full support for livestreams, video-on-demand (VOD), and series organized into seasons and episodes.
- **Electronic Program Guide (EPG)** — browse program listings and receive desktop notifications when a program starts.
- **Record while watching** — save live streams with configurable recording location.
- **Favorites** — mark channels as favorites for quick access.
- **Custom channels, groups, and sources** — create your own entries and organize them into custom groups.
- **Share & import custom content** — export custom channels (`.otv`), groups (`.otvg`), and playlists (`.otvp`), and import them on other devices.
- **Re-stream to other devices** — stream a channel over your local network (HLS via `ffmpeg`) to watch on a phone, TV, or another computer.
- **Downloads** — download VOD and catch-up content with a built-in download manager (including abort).
- **Hide channels & groups** — hide unwanted content; apply **bulk actions** (hide/unhide, favorite/unfavorite) directly from the search bar.
- **History** — recent viewing history with the ability to remove entries or clear it entirely.
- **Instant search** — fast, indexed search across your entire channel library.
- **Hardware decoding & GPU rendering** — optional `mpv` hardware decoding and `gpu-next` output for recent GPUs.
- **Stream caching** — optional caching to smooth out unreliable streams.
- **Keyboard & TV-remote navigation** — full keyboard navigation, hotkeys, and remote-friendly controls.
- **System tray icon** — on Windows and macOS (optional).
- **Single-instance** — prevents duplicate app instances on desktop.
- **Low resource usage** — lightweight by design, with SQLite-backed storage for speed.

---

## Tech Stack

| Layer | Technology |
| ----- | ---------- |
| Frontend | [Angular 17](https://angular.dev) (TypeScript), Angular Material, ng-bootstrap |
| Desktop/Mobile shell | [Tauri v2](https://tauri.app) |
| Backend | [Rust](https://www.rust-lang.org) (Tauri commands) |
| Storage | SQLite via `rusqlite` (bundled) + `r2d2` connection pooling + `rusqlite_migration` |
| Playback | `mpv` (spawned as a subprocess), `yt-dlp`, `ffmpeg` |
| Re-streaming | `ffmpeg` (HLS segmentation) + `warp` (embedded HTTP file server) |
| Networking | `reqwest` + `tokio` (async) |
| Notifications | `tauri-plugin-notification` |
| Other plugins | `tauri-plugin-dialog`, `tauri-plugin-shell`, `tauri-plugin-clipboard-manager`, `tauri-plugin-single-instance` |

The project is structured as:

- [`src/`](src) — Angular frontend application.
- [`src-tauri/`](src-tauri) — Tauri + Rust backend (playlist parsing, database, playback, re-streaming).
- [`flatpak/`](flatpak) — Flatpak packaging metadata and desktop entry.
- [`Dockerfile`](Dockerfile) — containerized build/runtime image.

---

## Supported Platforms

Tauri v2 provides a single codebase across desktop and mobile targets:

- **Windows** — `.msi` installer (WiX) with `mpv`, `ffmpeg`, and `yt-dlp` bundled. Also available on the Microsoft Store.
- **Linux** — `.deb` and `.rpm` packages (depending on `mpv`, `ffmpeg`, `yt-dlp`), **Flatpak** (published on Flathub as `dev.fredol.open-tv`), and an **AUR** package (`open-tv-bin`).
- **macOS** — signed build targeting `universal-apple-darwin` (Intel + Apple Silicon), with tray-icon support.
- **Android** — mobile entry point via Tauri's mobile runtime; published on Google Play (`dev.fredol.open_tv`).
- **iOS** — mobile entry point with iOS app icons; available on the App Store.

> **Note:** `mpv`, `ffmpeg`, and `yt-dlp` are bundled with the Windows and Flatpak builds. On Linux (deb/rpm), macOS, and other native installs, they must be installed separately (see [Prerequisites](#prerequisites)).

---

## Getting Started / Development

### Prerequisites

- **Node.js** (recent LTS; the Docker image uses Node 22) with `npm` (or `pnpm`, which is the declared package manager in [`package.json`](package.json)).
- **Rust** (a recent stable toolchain; the manifest in [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml) targets a current `rust-version`).
- **Tauri Linux system dependencies** — when building on Linux, the standard WebKitGTK/Gtk dev libraries are required (e.g. `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`, `build-essential`).
- **`mpv`**, **`ffmpeg`**, and **`yt-dlp`** — required at runtime on Linux/macOS (skip for Windows and Flatpak builds, which bundle these).
- **Windows build tools** — Microsoft C++ Build Tools (MSVC) and WebView2 (included with Windows 11); WiX is used for the `.msi` installer and NSIS for the `.exe` installer (Tauri downloads these tools automatically when needed).
- **Android build tools** — Android Studio with the Android SDK and NDK, JDK 17+, and the Rust Android targets:
  ```bash
  rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
  ```
  No OpenSSL/Perl setup is required for Android because `reqwest` uses `rustls-tls`.

### Install dependencies

Using `npm` (the build scripts in [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) and [`Dockerfile`](Dockerfile) use `npm`):

```bash
npm install
```

Using `pnpm` (declared in [`package.json`](package.json)):

```bash
pnpm install
```

### Run in development mode

```bash
npm run tauri dev
```

This launches the Angular dev server (`ng serve` on `http://localhost:4200`, per [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json)) and opens the Tauri window.

To run the frontend alone (for UI work in a browser):

```bash
npm run start        # ng serve
```

### Run tests

```bash
npm run test         # ng test (Karma + Jasmine)
```

---

## Building / Packaging

### Desktop build (Tauri)

The `build` script in [`package.json`](package.json) maps to `tauri build`:

```bash
npm run build
# equivalent to:
npm run tauri build
```

This compiles the Angular production bundle and packages platform installers per the bundle configuration in [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json):

- **Linux:** `.deb` and `.rpm` (with `mpv`, `ffmpeg`, `yt-dlp` as dependencies).
- **Windows:** `.msi` via WiX, bundling `mpv`, `ffmpeg`, and `yt-dlp` (see [`src-tauri/windows/fragments/deps.wxs`](src-tauri/windows/fragments/deps.wxs)), and an NSIS `.exe` installer (`"targets": "all"` builds both).
- **macOS:** `universal-apple-darwin` (see the `buildMac` script in [`package.json`](package.json)).

#### Windows installer (EXE / NSIS + MSI)

On Windows, from the repository root:

```bash
npm install
npm run build
```

To build only the NSIS `.exe` installer:

```bash
npx tauri build --bundles nsis
```

Output artifacts are written under `src-tauri/target/release/bundle/` (`nsis/*.exe` and `msi/*.msi`). At runtime on Windows, `mpv`, `ffmpeg`, and `yt-dlp` are resolved from the bundled dependencies, the `mpv_path` setting (Settings → MPV executable path), the `OPEN_TV_<BIN>_PATH` environment variables, system `PATH`, the executable directory/`deps`/`bin`, or common install locations (WinGet, Program Files, Chocolatey, `C:\open-tv-deps`).

### Android build

The Android project is generated under `src-tauri/gen/android`. After installing the prerequisites above, initialize (only needed once, or after changing the app identifier) and build:

```bash
npx tauri android init
npx tauri android build
```

The build produces an APK (and AAB for release) under `src-tauri/gen/android/app/build/outputs/`. The app identifier is `dev.nuketv.app`.

### Flatpak

The Flatpak metadata and desktop entry live in [`flatpak/`](flatpak):

- [`flatpak/dev.fredol.open-tv.metainfo.xml`](flatpak/dev.fredol.open-tv.metainfo.xml)
- [`flatpak/open_tv.desktop`](flatpak/open_tv.desktop)

The app is published on Flathub as `dev.fredol.open-tv`. The Flatpak build uses `mpv` as its base runtime, keeping playback dependencies up to date.

### Docker

The project includes a [`Dockerfile`](Dockerfile) that builds a `.deb` package in a builder stage and installs it (with `mpv`, `ffmpeg`, and `yt-dlp`) into a runtime image:

```bash
docker build -t nuketv .
```

Run it with GPU/display passthrough (NVIDIA example):

```bash
docker run --rm -it \
  --net=host \
  --env="DISPLAY" \
  --volume="/tmp/.X11-unix:/tmp/.X11-unix:rw" \
  --volume="$HOME/.Xauthority:/root/.Xauthority:rw" \
  --volume="$HOME/.local/share/open-tv:/root/.local/share/open-tv" \
  --gpus all \
  nuketv
```

> Native installs (Releases or Flatpak) are the recommended way to run the app on Linux; Docker is provided as an alternative.

---

## License

This project is licensed under the **GNU General Public License v2.0 (GPL-2.0)**. See the full text in [`LICENSE`](LICENSE).

As a fork of the original [open-tv](https://github.com/Fredolx/open-tv) project (also GPL-2.0), this fork is distributed under the same terms. You are free to use, modify, and redistribute this software, provided you preserve the original copyright notices and license, and distribute any modifications under the GPL-2.0 as well.

This software is provided **without warranty**, as described in the license.

---

## Roadmap / Planned Changes

Fork-specific modifications are documented in the [What's different in NukeTV](#whats-different-in-nuketv) section above.

> Status: this fork tracks the upstream open-tv codebase (v1.9.1) and adds NukeTV branding, the source ordering/visibility features, the Sources filter, a new theme/icon, Windows `mpv` resolution fixes, and Android build support. Future changes will be listed here as they are developed.
