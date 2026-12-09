<div align="center">

# SocialDL

**Universal Local-First Social Media Downloader Bridge & Browser Userscript**

[![CI](https://github.com/louanfontenele/SocialDL/actions/workflows/ci.yml/badge.svg)](https://github.com/louanfontenele/SocialDL/actions/workflows/ci.yml)
[![Release](https://github.com/louanfontenele/SocialDL/actions/workflows/release.yml/badge.svg)](https://github.com/louanfontenele/SocialDL/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-2563eb.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/Backend-Rust_Stable-ea580c.svg)](https://www.rust-lang.org/)
[![HeroUI v3](https://img.shields.io/badge/Userscript_UI-HeroUI_v3_%2B_Shadow_DOM-0ea5e9.svg)](https://heroui.com/)
[![Privacy](https://img.shields.io/badge/Telemetry-Zero-16a34a.svg)](./SECURITY.md)

Download authorized videos, audio tracks, original-resolution images, GIFs, and multi-item carousels directly from your browser using a lightweight native **Rust Bridge** paired with a **Shadow DOM Userscript** powered by `yt-dlp`, `gallery-dl`, and `FFmpeg`.

**100% Local · Zero Cloud · Zero Ads · Zero Accounts · Zero Telemetry · Portable**

[Quick Start](#-quick-start) · [Features](#-key-features) · [Supported Platforms](#-supported-platforms) · [Security](#-security-by-default) · [CLI Reference](#-cli-reference) · [Documentation](#-documentation)

</div>

---

## Why SocialDL?

Web-based media downloaders rely on third-party proxy servers, inject advertisements, throttle bitrates, break behind rate limits, and log the URLs you paste. Desktop wrappers built on Electron bundle an entire Chromium browser just to run `yt-dlp`.

**SocialDL** takes a cleaner engineering approach:

1. **Native Single-Binary Rust Bridge (`socialdl`)**: Runs headless on `127.0.0.1:9847` with zero GUI bloat, minimal RAM footprint, SQLite WAL persistence, and automatic SHA-256 verified portable tool management.
2. **In-Browser HeroUI v3 Userscript (`SocialDL.user.js`)**: Runs inside Violentmonkey or Tampermonkey, completely isolated inside a **Shadow DOM** so platform styles never clash. Injects contextual download/inspect pills directly onto social posts and includes a Cobalt-inspired quick URL bar and direct stream URL viewer.

```mermaid
flowchart LR
    Browser["Browser (Violentmonkey / Tampermonkey)\nHeroUI v3 Shadow DOM Userscript"]
    Bridge["Local Rust Bridge (127.0.0.1:9847)\nAuth · CORS/Host Guard · SQLite Queue"]
    Engines["Local Media Tools\nyt-dlp · gallery-dl · FFmpeg · FFprobe"]
    Disk["Local Filesystem\nSanitized Templates & Folders"]

    Browser <-->|Paired Bearer Token + SSE| Bridge
    Bridge -->|Typed Direct argv (No Shell)| Engines
    Engines --> Disk
```

---

## Key Features

- **Cobalt & TikWM-Inspired Stream & Original URL Inspector**:
  - View the clean, de-tracked **Canonical URL** (`utm_*`, `si`, `igsh`, `fbclid` stripped automatically).
  - Inspect every available native video/audio stream, codec (`H.264`, `HEVC`, `AV1`, `VP9`), HDR/SDR range, FPS, bitrate, and exact vs. estimated file size.
  - Copy or open **Resolved Original / Direct HTTPS Stream URLs** directly, or download and losslessly mux locally via FFmpeg.
- **Smart Dependency Manager & Auto-Updater**:
  - Reuses tools already installed on your machine (`PATH`, Winget, Scoop, Homebrew, APT, Pacman) or downloads **official standalone portable binaries** (`yt-dlp`, `FFmpeg`/`FFprobe`, `gallery-dl`, `Deno`) with **cryptographic SHA-256 verification** and atomic `.bak` rollback.
  - Alerts you inside the browser panel whenever tool updates are released and supports optional idle **Auto-Update** for SocialDL-managed tools.
- **Full 12-State Download & Queue Manager**:
  - Real-time Server-Sent Events (SSE) progress streaming with idle-zero adaptive `GM_xmlhttpRequest` fallback (0% polling when idle).
  - Configurable concurrency, pause/resume queue, priorities, exponential-backoff retries, crash recovery (`Interrupted` state), duplicate download prevention, and 1-click **Open File / Reveal in Folder**.
- **Bulk Mode & Gallery Picker**:
  - Multi-URL batch queue with `.TXT` import/export and automatic duplicate filtering.
  - Visual multi-select picker for Instagram, Reddit, X/Twitter, Pinterest, Bluesky, and Tumblr carousels/galleries.
- **Modern HeroUI v3 Interface Inside Shadow DOM**:
  - **Smart Corner Video & Media Hover Overlay**: Automatically detects `<video>` players and media cards (piercing transparent click-shield overlays on Instagram Reels, TikTok, YouTube, X, and Reddit) and displays a sleek HeroUI split-button `[ Download video | ▾ ]` in the **top-right or top-left corner** with instant presets (`Best Auto`, `1080p MP4`, `720p MP4`, `Audio Only`, `Mute Video`, and `Inspect & Original URLs`). Automatically hides in fullscreen mode.
  - Contextual in-page `DL | Inspect` pills + unobtrusive floating fallback pill + slide-over workspace drawer (`Alt+Shift+D`).
  - Automatic System, Dark, and Light themes (`prefers-reduced-motion` aware) and built-in internationalization (`en-US` default + `pt-BR`).

---

## Quick Start

### 1. Install & Run the Lightweight System Tray Bridge

Download the archive for your OS from [**GitHub Releases**](https://github.com/louanfontenele/SocialDL/releases) (or build from source with `cargo build --release -p socialdl-cli`), extract it, and install `socialdl` (`socialdl.exe` on Windows) into your OS System Tray:

```bash
# Install to your user directory, enable OS login autostart, and launch in the System Tray (~3-12 MB RAM, 0% idle CPU)
./socialdl install

# Or launch directly in System Tray mode (double-clicking socialdl.exe also starts in System Tray!)
./socialdl

# Or run in foreground terminal / headless server mode
./socialdl serve
```

Need `yt-dlp`, `ffmpeg`, `gallery-dl`, or `deno` installed automatically as verified portable binaries? Run:

```bash
./socialdl deps install all
```

*(You can also install and update every tool with one click directly from the **Tools** tab inside the browser Userscript!)*

### 2. Install the Browser Userscript

1. Install [**Violentmonkey**](https://violentmonkey.github.io/) (recommended) or [**Tampermonkey**](https://www.tampermonkey.net/) in Chrome, Brave, Firefox, Edge, LibreWolf, Vivaldi, Floorp, or Waterfox.
2. Install `SocialDL.user.js`:
   - **From Releases**: Click `SocialDL.user.js` on the [latest GitHub Release](https://github.com/louanfontenele/SocialDL/releases/latest), or
   - **Direct Raw Install (`main`)**: [Click here to open `SocialDL.user.js`](https://raw.githubusercontent.com/louanfontenele/SocialDL/main/userscript/dist/SocialDL.user.js)

### 3. Pair Once & Start Downloading

1. Open any supported platform (e.g., YouTube, X/Twitter, Instagram, Reddit, TikTok).
2. Click the compact download icon (or press `Alt+Shift+D`). The launcher can be hidden in Settings.
3. Click **Pair Bridge** and enter the 8-character one-time code shown in your `socialdl` terminal (or run `socialdl pair` anytime to generate a new code).
4. Click any contextual **DL** button on a post, or click the **Inspect** lens icon to browse codecs, gallery items, and direct stream URLs!

---

## Supported Platforms

SocialDL strictly validates URLs on both frontend and backend against 20 registered platforms and refuses to operate as an arbitrary website scraper or DRM bypass tool.

| Platform | Video | Audio | Images / Galleries | Engine Pipeline |
| :--- | :---: | :---: | :---: | :--- |
| **YouTube & YouTube Shorts** | Yes | Yes | Thumbnails | `yt-dlp` + `FFmpeg` |
| **Instagram** | Yes | Yes | Yes (Carousels) | `yt-dlp` / `gallery-dl` |
| **X / Twitter** | Yes | Yes | Yes (Multi-image & GIF) | `yt-dlp` / `gallery-dl` |
| **TikTok** | Yes | Yes | Photo Slideshows | `yt-dlp` / `gallery-dl` |
| **Reddit** | Yes | Yes | Yes (Galleries) | `yt-dlp` + `FFmpeg` / `gallery-dl` |
| **Facebook** | Yes | Yes | Yes | `yt-dlp` / `gallery-dl` |
| **Pinterest** | Yes | When available | Yes (Original res) | `gallery-dl` / `yt-dlp` |
| **Bluesky** | Yes | Yes | Yes | `yt-dlp` / `gallery-dl` |
| **Threads** | Partial | Partial | Partial | `yt-dlp` / `gallery-dl` |
| **Tumblr** | Yes | Yes | Yes | `gallery-dl` / `yt-dlp` |
| **Twitch** | VODs / Clips | Yes | Thumbnails | `yt-dlp` |
| **Vimeo & Dailymotion** | Yes | Yes | Thumbnails | `yt-dlp` |
| **SoundCloud & Bandcamp** | N/A | Yes | Cover Art | `yt-dlp` |
| **VK, Flickr, Snapchat, Bilibili** | Conditional | Conditional | Conditional | `yt-dlp` / `gallery-dl` |

See [COMPATIBILITY.md](./COMPATIBILITY.md) for detailed OS, Linux distribution, browser, and authentication notes.

---

## Security by Default

Localhost services are frequently targeted by cross-site browser attacks. SocialDL enforces defense-in-depth across every layer:

- **Loopback-Only Binding**: Refuses to bind to `0.0.0.0`, `::`, or LAN interfaces.
- **DNS Rebinding Protection**: Rejects requests whose `Host` header does not match `127.0.0.1`, `localhost`, or `[::1]` on the active port.
- **Strict CORS & CSRF Guards**: Reflects CORS headers exclusively for registered HTTPS social origins (never `*`) and requires custom client/auth headers on mutating requests.
- **Cryptographic Pairing & Hashed Storage**: 256-bit OS CSPRNG tokens (`sdl_...`) are stored only as SHA-256 hashes in SQLite and kept in isolated `GM_setValue` Userscript storage (never exposed in the page DOM, `localStorage`, or query strings).
- **Zero Shell Execution**: Subprocesses are spawned directly via `tokio::process::Command` using enum-validated arguments, `--ignore-config`, `--no-exec`, and `--` argument terminators.
- **SSRF & Path Traversal Prevention**: Blocks IP literals, private/link-local/CGNAT ranges, Windows reserved device names (`CON`, `NUL`, etc.), and symlink directory escapes.

Read the full threat model in [SECURITY.md](./SECURITY.md).

---

## CLI Reference

The single `socialdl` binary doubles as both the background bridge and a full local CLI:

```bash
socialdl                        # Start local loopback bridge on 127.0.0.1:9847
socialdl serve --port 9850      # Start bridge on a custom loopback port
socialdl --portable serve       # Run in self-contained Portable Mode (./portable-data/)
socialdl status                 # Check if the local bridge is running
socialdl stop                   # Gracefully stop the running local bridge
socialdl pair                   # Generate a 5-minute single-use pairing code
socialdl revoke all             # Revoke all paired browser tokens

socialdl deps list              # Discover installed tools & paths
socialdl deps check             # Check official GitHub releases for tool updates
socialdl deps install all       # Download & SHA-256 verify yt-dlp, ffmpeg, gallery-dl, deno
socialdl deps update all        # Atomically update outdated portable tools

socialdl inspect "<URL>"        # Inspect formats, codecs & direct stream URLs
socialdl download "<URL>"       # Download best video+audio directly from terminal
socialdl download --audio "<URL>"

socialdl config --auto-update-deps true
socialdl config --autostart true
socialdl doctor                 # Run full local diagnostics report
socialdl open-dir               # Open downloads directory in OS file manager
```

---

## Building from Source

```bash
# 1. Clone repository
git clone https://github.com/louanfontenele/SocialDL.git
cd SocialDL

# 2. Build & test native Rust Bridge + CLI
cargo test --workspace
cargo build --release -p socialdl-cli

# 3. Build & test standalone HeroUI v3 Userscript (requires Node 22+ and pnpm)
cd userscript
pnpm install
pnpm test
pnpm run build
```

---

## Documentation

- [ARCHITECTURE.md](./ARCHITECTURE.md) - Crate boundaries, data flow, Shadow DOM CSS isolation, and subprocess design.
- [SECURITY.md](./SECURITY.md) - Threat model, loopback defenses, OS limitations, and vulnerability reporting.
- [COMPATIBILITY.md](./COMPATIBILITY.md) - Windows, Linux (GNU & MUSL), macOS, browser, and platform support matrix.
- [PERFORMANCE.md](./PERFORMANCE.md) - Release binary size, startup latency, and idle RAM benchmarks.
- [docs/API.md](./docs/API.md) - Complete `/api/v1/*` REST & SSE endpoint specification.
- [ROADMAP.md](./ROADMAP.md) · [TODO.md](./TODO.md) · [CHANGELOG.md](./CHANGELOG.md) · [CONTRIBUTING.md](./CONTRIBUTING.md) · [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md)

---

## Legal Notice & License

SocialDL is designed strictly for downloading content that you own, content placed in the public domain / Creative Commons, or media you are explicitly authorized to download under applicable law and platform terms. SocialDL does not bypass DRM, paywalls, or third-party access controls.

Released under the [MIT License](./LICENSE). External runtime tools (`yt-dlp`, `gallery-dl`, `FFmpeg`, `Deno`) are governed by their respective upstream licenses documented in [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md).
