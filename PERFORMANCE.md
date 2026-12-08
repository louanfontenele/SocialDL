# Performance & Resource Footprint

Low resource consumption is a primary engineering differentiator for SocialDL. Rather than shipping a 150-300 MB Electron/Chromium desktop shell or requiring persistent Node.js and Python daemon processes, SocialDL compiles down to a single native stripped Rust binary paired with an in-browser Userscript.

## Reproducible Release Benchmarks

Measured on Windows `x86_64` (`rustc 1.100.1`, release profile `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`) using [`benchmarks/measure-release.ps1`](./benchmarks/measure-release.ps1):

| Metric | Engineering Target | Measured Result | Status |
| :--- | :--- | :--- | :--- |
| **Native Binary Size (`socialdl.exe`)** | 3 - 10 MB | **4.65 MB** (`4,874,240 bytes`) | Exceeds target (includes bundled SQLite + Rustls + Axum + Clap) |
| **Idle Working Set RAM** | < 15 MB | **12.06 MB** | Meets target |
| **Idle Private Memory** | < 15 MB | **2.36 MB** | Exceeds target |
| **Idle CPU Usage** | ~0% | **0.0%** | Zero idle polling loops; scheduler sleeps on `tokio::sync::Notify` |
| **CLI Cold Invocation (`socialdl version`)** | Fast startup | **183 ms** (first cold Windows Defender scan) | Pass |
| **Userscript Bundle (`SocialDL.user.js`)** | Zero external CDNs | **1,024.5 kB** raw / **214.1 kB** gzipped | Self-contained React 19 + HeroUI v3 + Tailwind v4 |

## Component Footprint Separation

During active downloads, external media tools run as transient child processes and exit immediately upon task completion:

1. **SocialDL Rust Bridge (`socialdl`)**: ~12 MB working set at rest; coordinates HTTP/SSE, SQLite persistence, and stdout line streaming without buffering media streams into memory.
2. **SocialDL Userscript**: Uses a single debounced `MutationObserver` (350 ms window) with a `WeakSet<Element>` cache to prevent duplicate DOM processing, and stops loopback polling completely whenever zero tasks are active.
3. **`yt-dlp` Subprocess**: Spawned per active video/audio task (~35-75 MB RAM while extracting, 0 MB at rest).
4. **`FFmpeg` / `FFprobe` Subprocess**: Spawned only during stream merging, lossless remuxing (`-c copy`), explicit format conversion, or post-download container verification; exits immediately after finalizing the file.
5. **`gallery-dl` Subprocess**: Spawned per active image/carousel download (~20-40 MB RAM while running, 0 MB at rest).

## Reproducing Benchmarks Locally

```powershell
# Windows PowerShell
cargo build --release -p socialdl-cli
powershell -NoProfile -ExecutionPolicy Bypass -File .\benchmarks\measure-release.ps1
```

```bash
# Linux / macOS
cargo build --release -p socialdl-cli
ls -lh target/release/socialdl
```
