# Changelog

All notable changes to SocialDL will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-08

### Added
- **IDM / MisterDownloadManager-Inspired Draggable Video Download Pill**: Capture-phase pointer tracking, active viewport playing-video lock for vertical feeds (TikTok For You, YouTube Shorts, Instagram Reels), smart outside-above vs. control-avoiding corner placement, 6-dot drag-and-snap handle, live resolution badge (`4K`, `1080p`, `720p`), and per-video dismiss control.
- **TikTok Canvas & `xgwrapper` Feed Extraction**: Detects `opacity: 0` `<video>` elements rendered via sharpening `<canvas>` overlays in Chromium/Brave and resolves TikTok `xgwrapper-*` feed items without requiring anchor links.
- **Vertically Draggable Top-Right Launcher Dock**: Movable right-edge status pill with automatic background reconnect probing and 1-click pairing trigger that never overlaps bottom-right video player controls.

### Fixed
- **Brave + Violentmonkey / Tampermonkey Loopback Connection (`HTTP 403`)**: Allowed browser extension background worker `Origin` headers (`chrome-extension://`, `moz-extension://`, `safari-web-extension://`, `edge-extension://`), enabled dual-stack IPv6 loopback (`[::1]`), and bypassed page-context `window.fetch` SSE when `GM_xmlhttpRequest` is available so Brave Shields never blocks loopback traffic.
- **Windows `yt-dlp.exe` Detection & WinGet Discovery**: Increased subprocess version-probe timeout to 25s for Windows PyInstaller cold extraction, added `(name, path, mtime)` version caching, and added recursive WinGet `Packages` binary discovery.
- **Shadow DOM Click, Input & Stacking Context Bugs**: Replaced React Aria `FocusScope` / `usePress` wrappers with Shadow-DOM-native UI primitives (`ShadowPrimitives.tsx`) with keyboard event isolation, removed `#socialdl-root` `transform: translateZ(0)` stacking trap, adopted `CSSStyleSheet` on `document.documentElement` at `z-index: 2147483647 !important`, and reduced Userscript bundle size by 43%.

## [0.1.0] - 2026-12-08

### Added
- **Native Rust Bridge & CLI (`socialdl`)**: Single portable executable providing both the headless local loopback service (`127.0.0.1:9847`) and full administrative CLI (`serve`, `stop`, `status`, `pair`, `revoke`, `deps`, `inspect`, `download`, `config`, `doctor`, `open-dir`, `version`).
- **Security Architecture**: Loopback-only binding, DNS-rebinding `Host` guard, registered-origin strict CORS, CSRF custom-header enforcement, sliding-window rate limiting, single-use CSPRNG pairing codes (`XXXX-XXXX`), SHA-256 hashed 256-bit API tokens (`sdl_...`), SSRF IP/domain validation, typed subprocess argument builders without shell invocation, and path-traversal/reserved-name filename sanitization.
- **Smart Dependency Manager & Auto-Updater**: Automatic discovery of `yt-dlp`, `ffmpeg`, `ffprobe`, `gallery-dl`, and `deno`, official GitHub Releases update detection, 1-click SHA-256 verified portable binary installation, atomic binary updates with `.bak` rollback, and optional idle auto-update mode.
- **Cobalt / TikWM-Inspired Media & URL Inspector**: Pre-download stream inspection displaying de-tracked canonical URLs alongside resolved direct HTTPS media stream URLs, codecs, bitrates, exact vs estimated file sizes, and gallery item pickers.
- **Queue, Bulk & SQLite Persistence**: 12-state download manager with concurrency limits, pause/resume, priorities, exponential-backoff retries, startup crash recovery, duplicate download prevention, Private Mode, and Bulk multi-URL / `.txt` batch downloading.
- **HeroUI v3 + Shadow DOM Userscript (`SocialDL.user.js`)**: Zero-CDN standalone Userscript built with `pnpm`, TypeScript, React 19, Tailwind CSS v4, and `@heroui/react` v3, isolated inside Shadow DOM for Violentmonkey and Tampermonkey with contextual in-page pills, floating fallback button, light/dark/system themes, and `en-US` / `pt-BR` localization.
- **Multi-Platform Packaging & CI/CD**: GitHub Actions workflows for formatting, Clippy, RustSec audit, native Windows/Linux/macOS + Linux `musl` tests, and automated multi-architecture release packaging (`SHA256SUMS.txt`).
