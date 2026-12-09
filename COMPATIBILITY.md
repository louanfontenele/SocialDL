# Compatibility Matrix

In accordance with SocialDL's honesty-first engineering policy, every operating system, architecture, Linux distribution, browser, and Userscript manager is classified explicitly based on real verification status rather than blanket claims of universal support.

### Classification Legend

- **Officially Supported & Tested**: Compiled and executed natively with automated and real integration tests passing.
- **Compiled (CI Verified), Not Yet Natively Benchmarked**: Cross-compiled or built in GitHub Actions release matrix; core portable primitives are compatible.
- **Compatible With Configuration**: Works once external runtime dependencies (`yt-dlp`, `ffmpeg`, `gallery-dl`) are supplied via the OS package manager.
- **Experimental**: Architecturally portable Rust code, pending dedicated hardware validation.
- **Unsupported**: Explicitly out of scope due to security or sandbox constraints.

---

## 1. Operating Systems & Architectures

| OS / Distribution | Architecture / Target | Status | Minimum Version | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **Windows 10 / 11 / Server 2019+** | `x86_64-pc-windows-msvc` | **Officially Supported & Tested** | Windows 10 (1903+) | Natively tested with `yt-dlp`, `ffmpeg`, `ffprobe`, and portable `gallery-dl`. |
| **Windows 11 ARM** | `aarch64-pc-windows-msvc` | **Compiled (CI Verified)** | Windows 11 ARM64 | Release artifact built in CI; native `yt-dlp_arm64.exe`, `deno`, and `BtbN` `winarm64` FFmpeg supported. |
| **Windows 7 / 8.1 / 32-bit x86** | `i686-pc-windows-msvc` | **Unsupported** | N/A | Modern Rust (`1.89+`) and TLS stacks target Windows 10+ for security compliance. |
| **Ubuntu / Debian / Mint / Pop!_OS / Zorin / elementary / Kali / MX** | `x86_64-unknown-linux-gnu` & `musl` | **Officially Supported & Tested (CI)** | glibc 2.31+ (or any kernel 4.19+ via MUSL) | Static `musl` binary eliminates `glibc` version mismatches across older Debian/LTS releases. |
| **Ubuntu / Debian / Raspberry Pi OS (64-bit)** | `aarch64-unknown-linux-gnu` & `musl` | **Compiled (CI Verified)** | Kernel 5.4+ | Static `musl` and `gnu` ARM64 artifacts built in CI. |
| **Arch / Manjaro / EndeavourOS / CachyOS / Garuda** | `x86_64-unknown-linux-gnu` | **Compatible (AUR PKGBUILD Provided)** | Rolling | `packaging/linux/aur/PKGBUILD` provided; works headless or with XDG autostart. |
| **Fedora / RHEL / Rocky / AlmaLinux / Nobara / Bazzite / SteamOS** | `x86_64-unknown-linux-musl` & `gnu` | **Compatible** | RHEL 8+ / Fedora 38+ | Immutable distros (SteamOS, Bazzite) work seamlessly using the portable `musl` binary in `$HOME/.local/bin`. |
| **Alpine / Void / Gentoo / Slackware / antiX** | `x86_64-unknown-linux-musl` | **Officially Supported & Tested (CI MUSL)** | Alpine 3.18+ | Zero dependency on `systemd`, `glibc`, `GTK`, `Qt`, `X11`, or `Wayland`. |
| **NixOS** | `x86_64-linux` / `aarch64-linux` | **Compatible With Configuration** | NixOS 24.05+ | `packaging/linux/nix/default.nix` provided; supply `yt-dlp`, `ffmpeg`, `gallery-dl` via Nix packages. |
| **Linux ARMv7 / 32-bit x86 / RISC-V 64** | `armv7` / `i686` / `riscv64gc` | **Experimental** | Kernel 5.4+ | Source builds via `cargo build --release`; dependencies must be installed via system packages. |
| **Flatpak / Strict Snap Confinement** | All Linux | **Unsupported (Without Sandbox Hole)** | N/A | Strict container sandboxes block spawning host `yt-dlp`/`ffmpeg` binaries; use portable `musl` binary instead. |
| **macOS (Apple Silicon M1-M4)** | `aarch64-apple-darwin` | **Officially Supported & Tested (CI)** | macOS 12 Monterey+ | Native ARM64 + Universal binary published; supports `LaunchAgents`. |
| **macOS (Intel)** | `x86_64-apple-darwin` | **Compiled (CI Verified)** | macOS 11 Big Sur+ | Included in standalone x64 archive and `SocialDL-macOS-universal.zip`. |

---

## 2. Browsers & Userscript Managers

| Browser | Engine | Recommended Manager | Status | Loopback & Mixed-Content Notes |
| :--- | :--- | :--- | :--- | :--- |
| **Google Chrome / Chromium** | Blink | Violentmonkey / Tampermonkey | **Officially Supported** | `GM_xmlhttpRequest` with `@connect 127.0.0.1` bypasses Private Network Access prompts cleanly. |
| **Brave** | Blink | Violentmonkey / Tampermonkey | **Officially Supported** | Brave Shields block page `fetch()` to `127.0.0.1`, so SocialDL automatically routes via privileged `GM_xmlhttpRequest`. |
| **Microsoft Edge / Vivaldi / Opera** | Blink | Violentmonkey / Tampermonkey | **Officially Supported** | Full Shadow DOM and `GM_xmlhttpRequest` support. |
| **Firefox / Waterfox / Floorp** | Gecko | Violentmonkey / Tampermonkey | **Officially Supported** | Privileged Userscript XHR avoids HTTPS-to-HTTP mixed-content blocks on loopback. |
| **LibreWolf** | Gecko (Hardened) | Violentmonkey | **Compatible With Configuration** | Works out of the box via `GM_xmlhttpRequest`; `prefers-reduced-motion` and strict privacy settings respected. |
| **Greasemonkey 4** | Gecko | Greasemonkey | **Experimental** | Supported via `GM.xmlHttpRequest` / `GM.getValue` async compatibility shim in `src/core/gm.ts`. |

---

## 3. Registered Social Media Platforms

| Platform | Videos | Audio | Images / Galleries | Preferred Engine | Fallback Engine | Auth Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **YouTube** | Yes | Yes | Thumbnails | `yt-dlp` | - | Public works directly; optional cookies for age-restricted/member videos owned/authorized by user. |
| **YouTube Shorts** | Yes | Yes | Thumbnails | `yt-dlp` | - | Public works directly. |
| **Instagram** | Yes | Yes | Yes (Carousels) | `yt-dlp` | `gallery-dl` | Stories and many carousels require authorized browser cookies. |
| **Facebook** | Yes | Yes | Yes | `yt-dlp` | `gallery-dl` | Public reels/videos work directly; private groups require cookies. |
| **X / Twitter** | Yes | Yes | Yes (Multi-image) | `yt-dlp` | `gallery-dl` | Age-restricted/NSFW posts require authorized user cookies. |
| **TikTok** | Yes | Yes | Photo slideshows | `yt-dlp` | `gallery-dl` | Supported with direct stream URL extraction. |
| **Reddit** | Yes | Yes | Yes (Galleries) | `yt-dlp` | `gallery-dl` | `v.redd.it` video + audio automatically merged via FFmpeg. |
| **Pinterest** | Yes | When available | Yes (Original res) | `gallery-dl` | `yt-dlp` | Prefers `gallery-dl` for original image assets. |
| **Bluesky** | Yes | Yes | Yes | `yt-dlp` | `gallery-dl` | Public posts work without authentication. |
| **Threads** | Partial | Partial | Partial | `yt-dlp` | `gallery-dl` | Depends on public post visibility and upstream extractor support. |
| **Tumblr** | Yes | Yes | Yes | `gallery-dl` | `yt-dlp` | Supports artist/blog subdomains (`*.tumblr.com`). |
| **Twitch** | VODs / Clips | Yes | Thumbnails | `yt-dlp` | - | Subscriber-only VODs require authorized subscriber cookies. |
| **Vimeo** | Yes | Yes | Thumbnails | `yt-dlp` | - | Public videos supported. |
| **Dailymotion** | Yes | Yes | Thumbnails | `yt-dlp` | - | Public videos supported. |
| **SoundCloud** | N/A | Yes | Cover Art | `yt-dlp` | - | Go+ DRM tracks are never bypassed. |
| **Bandcamp** | N/A | Yes | Cover Art | `yt-dlp` | - | Supports artist subdomains (`*.bandcamp.com`). |
| **VK** | Partial | Partial | Partial | `yt-dlp` | `gallery-dl` | Some walls require authenticated cookies. |
| **Flickr** | When allowed | N/A | Yes | `gallery-dl` | `yt-dlp` | Respects author download permissions. |
| **Snapchat** | Public Spotlight | Public Spotlight | Public Story | `yt-dlp` | - | Public web links only. |
| **Bilibili** | Yes | Yes | Yes | `yt-dlp` | `gallery-dl` | 1080p60/4K requires user account cookie. |
