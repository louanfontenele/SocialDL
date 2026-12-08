# Roadmap

## Milestone v0.1.0 - Complete Local Core, Bridge, Auto-Updater & HeroUI v3 Userscript (Implemented)

- [x] **Rust Multi-Crate Workspace**: `socialdl-core`, `socialdl-engines`, `socialdl-server`, `socialdl-cli`.
- [x] **Hardened Loopback API v1**: Loopback-only bind, DNS-rebinding `Host` guard, strict registered-origin CORS, CSRF custom-header check, sliding-window rate limiting, 1-time CSPRNG pairing codes, and SHA-256 hashed 256-bit bearer tokens.
- [x] **Smart Dependency Manager & Auto-Updater**: 5-tier binary discovery, official GitHub Releases version checking, SHA-256 checksum-verified portable installer, atomic swap with `.bak` rollback, and optional idle auto-updates for managed tools (`yt-dlp`, `ffmpeg`/`ffprobe`, `gallery-dl`, `deno`).
- [x] **Multi-Engine Pipeline**: Structured `yt-dlp` JSON inspection + machine-readable progress parsing, `gallery-dl` multi-item carousel support, `FFmpeg` lossless remux/audio/image conversion, `FFprobe` container verification, and restricted `DirectHttpEngine`.
- [x] **Cobalt / TikWM-Inspired Direct Stream URL Transparency**: De-tracked canonical URL display and per-stream original HTTPS media URL inspection with copy/open controls.
- [x] **Persistent Queue & History**: 12-state task lifecycle, SQLite WAL persistence, startup crash recovery (`Interrupted` state), duplicate prevention, Bulk mode (`.txt` import/export), and Private Mode.
- [x] **HeroUI v3 + Shadow DOM Userscript**: Compiled standalone `SocialDL.user.js` for Violentmonkey and Tampermonkey with contextual DOM adapters, floating fallback pill, light/dark/system themes, and `en-US` / `pt-BR` i18n.
- [x] **CI/CD & Multi-Platform Packaging**: Native Windows/Linux/macOS tests, Linux static `musl` builds, ARM64 + macOS Universal binary release workflows, `SHA256SUMS.txt`, and RustSec supply-chain audit.

## Milestone v0.2.0 - Optional System Tray & Extended Platform Adapters (Planned)

- [ ] Optional Cargo feature flag (`--features tray`) for native Windows system tray, macOS menu bar, and Linux `StatusNotifierItem` without adding mandatory GUI dependencies to the headless default binary.
- [ ] Expanded localization dictionaries (`es-ES`, `fr-FR`, `de-DE`, `it-IT`, `pt-PT`, `ja-JP`, `zh-CN`).
- [ ] Optional OS code-signing and macOS notarization pipeline once Apple Developer / Authenticode certificates are provisioned in GitHub Actions secrets.
- [ ] Homebrew Formula (`brew install socialdl`) and Winget manifest publication after `v0.1.0` public tag validation.

## Known Technical Constraints

- **Browser Mixed-Content & Private Network Access**: Modern browsers increasingly restrict raw page `fetch()` calls from HTTPS sites to `http://127.0.0.1`. SocialDL mitigates this by routing API requests through the Userscript manager's privileged `GM_xmlhttpRequest` channel (`@connect 127.0.0.1`) with automatic idle-zero adaptive polling fallback whenever `EventSource`/`fetch` streaming is blocked by browser shields.
- **Standalone `gallery-dl` Availability on macOS / Linux ARM64**: Upstream `gallery-dl` publishes standalone single-file binaries for Windows (`gallery-dl.exe`) and Linux x86_64 (`gallery-dl.bin`). On macOS and Linux ARM64, SocialDL detects existing Homebrew/pipx installations and provides exact 1-line package manager guidance rather than downloading incompatible architectures.
