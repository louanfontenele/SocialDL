# Changelog

All notable changes to SocialDL will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-08

### Added
- **Native Rust Bridge & CLI (`socialdl`)**: Single portable executable providing both the headless local loopback service (`127.0.0.1:9847`) and full administrative CLI (`serve`, `stop`, `status`, `pair`, `revoke`, `deps`, `inspect`, `download`, `config`, `doctor`, `open-dir`, `version`).
- **Security Architecture**: Loopback-only binding, DNS-rebinding `Host` guard, registered-origin strict CORS, CSRF custom-header enforcement, sliding-window rate limiting, single-use CSPRNG pairing codes (`XXXX-XXXX`), SHA-256 hashed 256-bit API tokens (`sdl_...`), SSRF IP/domain validation, typed subprocess argument builders without shell invocation, and path-traversal/reserved-name filename sanitization.
- **Smart Dependency Manager & Auto-Updater**: Automatic discovery of `yt-dlp`, `ffmpeg`, `ffprobe`, `gallery-dl`, and `deno`, official GitHub Releases update detection, 1-click SHA-256 verified portable binary installation, atomic binary updates with `.bak` rollback, and optional idle auto-update mode.
- **Cobalt / TikWM-Inspired Media & URL Inspector**: Pre-download stream inspection displaying de-tracked canonical URLs alongside resolved direct HTTPS media stream URLs, codecs, bitrates, exact vs estimated file sizes, and gallery item pickers.
- **Queue, Bulk & SQLite Persistence**: 12-state download manager with concurrency limits, pause/resume, priorities, exponential-backoff retries, startup crash recovery, duplicate download prevention, Private Mode, and Bulk multi-URL / `.txt` batch downloading.
- **HeroUI v3 + Shadow DOM Userscript (`SocialDL.user.js`)**: Zero-CDN standalone Userscript built with `pnpm`, TypeScript, React 19, Tailwind CSS v4, and `@heroui/react` v3, isolated inside Shadow DOM for Violentmonkey and Tampermonkey with contextual in-page pills, floating fallback button, light/dark/system themes, and `en-US` / `pt-BR` localization.
- **Multi-Platform Packaging & CI/CD**: GitHub Actions workflows for formatting, Clippy, RustSec audit, native Windows/Linux/macOS + Linux `musl` tests, and automated multi-architecture release packaging (`SHA256SUMS.txt`).
