# Architecture

SocialDL follows a strictly local, zero-cloud, multi-layered architecture separating untrusted social media web pages from local OS process execution.

```mermaid
flowchart LR
    Page["Social Media DOM\n(YouTube, X, Instagram, Reddit...)"]
    US["Userscript (Shadow DOM + HeroUI v3)\nGM_xmlhttpRequest + GM Private Storage"]
    MW["Security Middleware\nLoopback + Host + CORS + CSRF + Rate Limit + Bearer Auth"]
    QM["Queue & History Manager\n12 States · Concurrency · Crash Recovery · SSE"]
    ER["Engine Router & Dependency Manager\nSHA-256 Verified Portable Auto-Updater"]
    Tools["Local Media Engines\nyt-dlp · gallery-dl · FFmpeg · FFprobe"]
    FS["Authorized Downloads Directory\nTemplate Sanitizer + Path Containment"]

    Page -->|Scoped MutationObserver| US
    US -->|REST + SSE over 127.0.0.1| MW
    MW --> QM
    QM --> ER
    ER -->|Direct Command argv, no shell| Tools
    Tools -->|Staging -> Verified Move| FS
```

## Workspace Structure

### 1. `crates/socialdl-core`
- **`platforms`**: Central registry of all 20 authorized social media platforms, capabilities, engine preferences, strict URL validation, SSRF IP/hostname rejection, and tracking-parameter canonicalization.
- **`security`**: Loopback bind verification, DNS-rebinding `Host` guard, CSPRNG pairing codes (`XXXX-XXXX`), 256-bit bearer token generation (`sdl_<64-hex>`), SHA-256 hashing, constant-time digest comparison, filename sanitization, Windows reserved device name protection, and canonical base-directory path containment.
- **`config`**: Atomic TOML configuration management supporting standard OS directories (XDG on Linux, `%APPDATA%` on Windows, `Application Support` on macOS) as well as zero-install **Portable Mode** (`portable.marker` / `portable-data/`).
- **`storage`**: Bundled SQLite persistence (WAL mode + versioned schema migrations) for paired client hashes, persistent download queue, crash recovery (`Interrupted` state), duplicate detection, and download history (with Private Mode bypass).
- **`error`**: Structured 5-part error explanations (`what happened`, `component`, `possible_cause`, `remediation`, `retry_recommended`).

### 2. `crates/socialdl-engines`
- **`deps`**: Five-tier dependency discovery (`CustomUserPath` -> `SystemPath` -> `PortableDir` -> `KnownSystemDir` -> `ManagedBySocialDl`), GitHub Releases update detection, SHA-256 verified portable installer, and atomic binary swap with `.bak` rollback.
- **`ytdlp`**: Structured JSON media inspection (`--dump-single-json`), extraction of Cobalt/TikWM-style direct/original media stream URLs, machine-readable progress parsing (`--progress-template`), typed container/codec/audio argument builder, `--no-exec` / `--ignore-config` hardening, and optional Deno JS runtime integration (`--js-runtimes deno:<path>`).
- **`gallerydl`**: Multi-item carousel/album JSON inspection, selective item index downloading (`--range`), and optional post-download FFmpeg image conversion.
- **`ffmpeg`**: `FfprobeEngine` post-download stream/codec/integrity inspection and `FfmpegEngine` lossless remuxing (`-c copy`), audio extraction, and explicit format conversion.
- **`direct`**: Restricted native Rust HTTPS asset downloader with manual redirect hopping and per-hop DNS/IP SSRF verification.
- **`mock`**: Deterministic simulation engine compiled strictly for automated queue and API integration tests.

### 3. `crates/socialdl-server`
- **`security_mw`**: Axum middleware enforcing `Host` validation, strict origin reflection for registered social domains, `Access-Control-Allow-Private-Network: true`, CSRF header checks, 256 KiB payload limits, and sliding-window rate limits (including 6 req/min pairing brute-force defense).
- **`queue`**: Asynchronous scheduler with configurable concurrency limits, pause/resume, priorities, automatic exponential-backoff retries, process-tree cancellation (`taskkill /F /T` on Windows / `kill` on Unix), orphaned staging directory cleanup, and real-time `tokio::sync::broadcast` events.
- **`api`**: Versioned `/api/v1/*` REST and Server-Sent Events (`GET /api/v1/events`) handlers plus idle background dependency update monitor.
- **`system`**: Single-instance lockfile (`bridge.lock`) with live loopback socket probing, OS file/folder reveal restricted to the authorized download directory, non-admin OS login autostart helpers (Windows `HKCU\...\Run`, Linux XDG `.desktop`, macOS `LaunchAgents`), and sanitized JSON diagnostics.

### 4. `crates/socialdl-cli`
- Produces the single lean native executable `socialdl` (`socialdl.exe` on Windows).
- Running `socialdl` with no arguments starts the local bridge immediately and prints a first-time pairing code when no browser client is paired yet, enabling effortless double-click portable usage alongside full CLI subcommands (`serve`, `stop`, `status`, `pair`, `revoke`, `deps`, `inspect`, `download`, `config`, `doctor`, `open-dir`, `version`).

### 5. `userscript/`
- Built with `pnpm`, TypeScript, Vite, React 19, Tailwind CSS v4, and **HeroUI v3 (`@heroui/react` + `@heroui/styles`)**.
- Compiles into a single zero-CDN IIFE file (`userscript/dist/SocialDL.user.js`) with explicit `@match` rules and `@connect 127.0.0.1` / `localhost`.
- Isolates all styles inside Shadow DOM (`prepareShadowDomStyles` extracts `@property` declarations and scopes `:root` custom properties to `:host`) and portals HeroUI v3 `Drawer` and `Modal` overlays directly inside the Shadow Root via `UNSTABLE_portalContainer`.
- Uses `GM_xmlhttpRequest` / `GM.xmlHttpRequest` for cross-browser HTTPS-to-loopback requests and streams real-time progress via SSE with idle-zero adaptive polling fallback.
