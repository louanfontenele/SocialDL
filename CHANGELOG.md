# Changelog

All notable changes to SocialDL will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Resolve intermediary gallery URLs, accept alternative metadata layouts and native media extensions, and route contextual gallery actions to the gallery engine. Preserve the modal when queue submission fails.
- Use versioned FFmpeg build assets and compare master build sequence numbers instead of the floating latest tag; invalidate inspection cache when settings or cookies change.

- Harden direct HTTP DNS resolution and restrict redirect targets; add private/mapped IP regression checks.
- Protect concurrent duplicate submissions, compare complete download preferences, support cancellation during media inspection, and preserve video files in mixed galleries.

- Prepare 0.4.10: use the compiled main-branch userscript as the update source, refresh playback quality on adaptive video changes, expire overlay inspection cache, and fix cancellation registration races.

- Replace the persistent SocialDL text launcher with a compact icon and optional hidden mode; workspace remains accessible by menu or Alt+Shift+D.
- Reduce repeated DOM scans and pointer work; suspend automatic queue polling in hidden tabs.
- Recognize hidden gallery images, explicit Reddit carousels and nonstandard video resolutions; prefer gallery inspection for image posts and avoid reporting a single CDN image as a complete gallery.
- Show observed playback resolution on the overlay (HD, Full HD, QHD, 4K, 8K or exact native p value), without claiming it is the maximum download quality.
- Restore 8K quality presets and distinguish HD, Full HD and QHD.
- Improve dependency version parsing, numeric comparisons and cache invalidation precision.

## [0.4.9] - 2026-12-09

### Fixed
- **Overlay Floating Above Cropped X/Twitter Images & Narrow Videos**: Added `getVisibleElementRect()` to intersect media bounding boxes with `overflow: hidden|clip` crop ancestors (`[data-testid="tweetPhoto"]`, `[data-testid="videoPlayer"]`, etc.) so negative-offset cropped images and videos never place the floating pill above the visible media frame over tweet text.
- **Compact Mode on Smaller / Portrait Videos**: Updated `resolveVisualPlayerFrame()` to anchor tightly to `<video>` whenever its player container is >12% wider or taller than the video itself, tightened the top hover hit-box to `-4px`, raised the auto-compact threshold to `460×260px`, and added a persistent **Overlay Button Size** setting (`Auto`, `Always Compact`, `Always Full`).

## [0.4.8] - 2026-12-09

### Improved
- **Preserve All Original Detected Video Resolutions (`270p`, `540p`, `576p`, etc.)**: Updated `extract_quality_options` in `socialdl-engines` so authentic platform-specific resolutions detected by `yt-dlp` (such as `270p` on X/Twitter or `540p`/`576p` on TikTok and Instagram) are shown alongside standard tiers up to `2160p` (4K), deduplicated cleanly per resolution with priority for 60fps (`720p+`), embedded audio, and higher bitrate.

## [0.4.7] - 2026-12-09

### Improved
- **Instant System Tray & Dependency Version Detection**: Added a persistent disk version cache (`tool-versions-cache.json` keyed by tool name, canonical path, file size, and mtime) so tray launches and `socialdl deps` load all 5 versions in milliseconds without re-unpacking PyInstaller executables (`yt-dlp.exe` / `gallery-dl.exe`) on every startup.
- **Parallel Discovery & Parallel Update Checks**: Parallelized `DependencyManager::discover_all` via `tokio::join!`, parallelized multi-candidate version probing via `tokio::task::JoinSet`, deduplicated Windows WinGet symlinks/links via `fs::canonicalize`, parallelized all 4 upstream release feed requests (eliminating duplicate `BtbN/FFmpeg-Builds` queries for `ffmpeg`/`ffprobe`), and reused a shared `Arc<DependencyManager>` across tray jobs.

## [0.4.6] - 2026-12-09

### Fixed
- **Slow / Looping Quality Detection on X/Twitter & Other Feeds**: Fixed `VideoCornerOverlay` `useEffect` depending on the full `target` object and an unmemoized `onFetchInspection` prop (which aborted and respawned `POST /api/v1/media/inspect` on every hover/scroll re-render); added in-flight request deduplication and 5-minute TTL inspection caching in both the Userscript (`LocalBridgeClient`) and Rust Bridge (`AppState::inspect_cache` + per-URL mutex).
- **60-Second Dependency Discovery Cache & Async Non-Blocking Scan**: Cached `DependencyManager::discover_one` results for 60s (invalidated on install/update) and moved blocking WinGet/PATH directory enumeration to `tokio::task::spawn_blocking`, eliminating repeated disk scans on every inspect call.
- **False `[ERR_BRIDGE_OFFLINE]` While Bridge Is Connected**: Removed redundant 2.5s `/api/v1/health` pre-flight check when already `online_paired`, cleared stale `ERR_BRIDGE_OFFLINE` banners on reconnect, added a fast healthcheck retry (5s timeout), and separated `ERR_INSPECT_TIMEOUT` from offline errors.

## [0.4.5] - 2026-12-09

### Improved
- **In-Frame Video Corner Overlay & Adaptive Compact Mode**: Anchored the floating download pill cleanly inside the top-right/top-left corner of the video/media frame (never floating outside over tweet or post text above), and added an automatic compact split button (`[ icon | ▾ ]`) for smaller videos and media containers (`width < 420px` or `height < 240px`) with `useLayoutEffect` right-edge alignment.

## [0.4.4] - 2026-12-09

### Added
- **System Tray Dependencies Submenu (`yt-dlp`, `ffmpeg`, `ffprobe`, `gallery-dl`, `deno`)**: Added a dedicated `Dependencies` submenu in the native System Tray across Windows, macOS, and Linux displaying each tool's live installed version or missing/update-available status, 1-click install/update per tool (with live progress updates and SHA-256 verification), `Check for Dependency Updates`, and `Install / Update All Dependencies`.

### Fixed
- **macOS `MenuEvent` Thread-Safety (`!Send` `CheckMenuItem`)**: Removed direct `CheckMenuItem` capture from the `Send + Sync` macOS `MenuEvent::set_event_handler` closure so macOS Release/CI builds compile cleanly.

## [0.4.3] - 2026-12-08

### Added
- **YouTube-Style Real Quality Picker (2160p60 4K down to 144p)**: Curated `quality_options` in `POST /api/v1/media/inspect` and the floating hover menu, displaying only resolutions actually supported by each video (capped to `2160p`, `1440p`, `1080p`, `720p`, `480p`, `360p`, `240p`, `144p`), surfacing `60fps` only when >=48fps streams exist, falling back to exact native dimensions (`WxH`) for non-standard videos/images, and adding `--max-fps` to CLI `socialdl download`.

### Fixed
- **YouTube Resolution Cap Ignored**: Fixed `ytdlp.rs` so `max_height` and `max_fps` are strictly enforced in `-f` (supporting both landscape and vertical Shorts/Reels via `aspect_ratio`) and `res:{h}` precedes `quality` in `-S` so YouTube's internal quality rank no longer overrides the chosen resolution.
- **Windows System Tray `&` Missing & Double-Open**: Escaped `Generate && Copy Pairing Code` for Win32 menus, removed duplicate `DoubleClick` + `Click(Up)` Explorer launch, synced macOS autostart checkmark, and unified installer autostart through native Win32 Registry APIs (`set_autostart_enabled_for_exe`).
- **`gallery-dl` Pipe Deadlock & Lost Error Details**: Drained `stdout`/`stderr` concurrently during downloads so large galleries never stall on full OS pipe buffers, surfacing sanitized stderr and `ERR_PLATFORM_AUTH_REQUIRED` accurately.
- **Duplicate Prevention Across Qualities**: Allowed re-downloading the same URL when choosing a different `format_id`, `max_height`, or `max_fps`.
- **Userscript Performance & Modal Mode Switch**: Eliminated listener churn on `VideoCornerOverlay` (`posRef`) and `SocialDLApp` (`dockTopRef`), and cleared stale video `format_id` when switching to Audio mode in `InspectionModal`.
- **GitHub Actions CI & Releases**: Pinned `pnpm/action-setup@v4` to `version: 10` and replaced retired `macos-13` runner with `macos-latest`.

## [0.4.2] - 2026-12-08

### Fixed
- **Feed Image-to-Video Transition on Instagram, TikTok, and X/Twitter**: Increased DOM post-scope traversal depth to 36 levels for deeply nested React Native Web / Comet `<video>` players, evaluated `<article>` / `[data-testid="tweet"]` boundaries before stopping on multi-video carousels, disambiguated video cover/poster `<img>` elements from standalone image posts, and re-probed media under stationary cursors during feed scrolling and carousel slide clicks.

## [0.4.0] - 2026-12-08

### Added
- **Hover Image & Photo Carousel Downloader**: Detects post images and multi-photo carousels on X/Twitter, Instagram, TikTok Photo Mode (`/photo/`), Pinterest, Reddit, Facebook, Bluesky, Threads, Tumblr, and Flickr (piercing transparent click-shields while filtering out avatars and navigation icons), upgrades CDN URLs to original resolution (`name=orig` / max `srcset`), offers 1-click `Original`, `Download entire gallery`, `PNG`, `JPG`, and `WebP` conversion, and adds a verified social CDN direct HTTPS fallback when unauthenticated extractors require login.
- **Granular History & Failed Queue Cleanup**: Added single-item deletion (`DELETE /api/v1/history/{id}`) plus `Open` / `Folder` shortcuts on individual History records, single-item removal (`DELETE /api/v1/downloads/{id}`) on finished/failed Queue tasks, and a 1-click `Clear Failed` (`POST /api/v1/downloads/clear-failed`) button in the Queue header.

### Fixed
- **YouTube UI Scaling (`html { font-size: 10px }`) & Theater Mode Anchoring**: Converted all Shadow DOM `rem` units to `16px`-anchored `px` values with `:host { font-size: 16px !important }` so sites overriding root `<html>` `font-size` never shrink SocialDL's floating button, dock, modals, or drawer, and anchored YouTube Theater Mode overlays directly to the active `<video>` frame instead of wide black letterbox margins.

## [0.3.1] - 2026-12-08

### Fixed
- **Windows Terminal Popup Flash & Focus Refresh Loop**: Replaced `reg.exe` subprocess calls in `is_autostart_enabled()` and `set_autostart_enabled()` with native in-process Win32 `advapi32.dll` Registry APIs (`RegOpenKeyExW`, `RegQueryValueExW`, `RegSetValueExW`, `RegDeleteValueW`), enforced `CREATE_NO_WINDOW` across all remaining Windows subprocess helpers, and decoupled diagnostics & `window.focus` refresh listeners once paired.
- **Authenticated Loopback Rate-Limiter False Positives (`ERR_RATE_LIMITED`)**: Exempted `/api/v1/health` and authenticated read-only `GET` status polls from consuming sliding-window rate-limit tokens and increased the general loopback rate limit to `600 req/min` while preserving strict `6 req/min` pairing brute-force protection.

## [0.3.0] - 2026-12-08

### Added
- **Lightweight Cross-Platform System Tray & 1-Command Installer (`socialdl install` / `socialdl tray`)**: Ultra-low-memory native System Tray integration on Windows (`tray-icon` Win32 zero-CPU `GetMessageW` loop with console detachment), macOS (`tray-icon` AppKit `NSStatusItem` accessory menu bar app), and Linux (`ksni` pure-Rust D-Bus `StatusNotifierItem`, static `musl`-compatible with zero GTK/C dependencies), complete with 1-click pairing code clipboard generation, Downloads folder shortcut, and OS login autostart toggle.
- **TikTok No-Watermark Master Stream Selection**: Explicitly prioritizes clean `play_addr` (`bytevc1` / `h264`) non-watermarked streams (`[format_id!*=download][format_note!*=watermark]` + `-S quality,res,fps,hdr,br`), extracts `@author` handles on TikTok feed cards, skips misleading `gallery-dl` fallbacks on `/video/` URLs, and preserves actionable `ERR_PLATFORM_AUTH_REQUIRED` messages on audience-restricted posts.
- **1-Click Netscape `cookies.txt` Import (`POST /api/v1/settings/cookies`)**: Cross-platform `cookies.txt` file importer in the Userscript Settings tab (with `0600` Unix permissions on Linux/macOS) for age-restricted TikTok, Instagram, and X posts in Brave/Chrome on Windows where live browser cookie DBs are locked.
- **Always-Best Default Quality Badge & Sorting**: Displays `Best` / `Melhor` as the active default on the floating video download pill (never showing low-resolution adaptive preview buffer sizes) and sorts vertical (`1080x1920`) and horizontal (`1920x1080` / `4K`) streams accurately using `min(width, height)`.

### Fixed
- **Cross-Platform Foreground File & Folder Opening**: Replaced `explorer.exe /select,...` CLI invocation on Windows (which broke on filenames containing commas/emojis or inherited `SW_HIDE`) with native Win32 `SHOpenFolderAndSelectItems` COM + `ShellExecuteW(..., SW_SHOWNORMAL)` + `AllowSetForegroundWindow`; added FreeDesktop `org.freedesktop.FileManager1.ShowItems` file highlighting on Linux (with `xdg-open` / `gio open` fallback) and `/usr/bin/open -R` on macOS.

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
