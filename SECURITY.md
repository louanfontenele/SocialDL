# Security Policy & Threat Model

SocialDL treats the local HTTP bridge (`127.0.0.1` / `[::1]`) as a real attack surface rather than assuming `localhost` is implicitly trustworthy. Any website open in a user's browser may attempt cross-origin requests, DNS rebinding, or form-based CSRF attacks against local ports.

## Threat Model

| Threat Vector | Mitigation Implemented in SocialDL |
| :--- | :--- |
| **Remote Network Exposure** | `ensure_loopback_bind` rejects any non-loopback bind address (`0.0.0.0`, `::`, or LAN interfaces). Only `127.0.0.1` and `::1` are permitted. |
| **DNS Rebinding** | Outer `security_guard_middleware` validates the HTTP `Host` header against `127.0.0.1:<port>`, `localhost:<port>`, and `[::1]:<port>` before routing. Forged hosts return `403 Forbidden`. |
| **Cross-Origin Abuse (CORS)** | Wildcard CORS (`*`) is never emitted. `Origin` headers are validated against the exact hostname boundaries of the 20 registered HTTPS social platforms. Unregistered origins receive `403 Forbidden`. |
| **Cross-Site Request Forgery (CSRF)** | State-mutating HTTP methods (`POST`, `PATCH`, `PUT`, `DELETE`) carrying a browser `Origin` require explicit custom headers (`X-SocialDL-Client` or `Authorization: Bearer ...`), defeating HTML `<form>` CSRF attacks. |
| **Unauthenticated Local Access** | All operational endpoints require a 256-bit OS CSPRNG bearer token (`sdl_<64-hex>`) obtained via explicit one-time local pairing (`XXXX-XXXX`, 5-minute TTL, single redemption, 6 req/min anti-brute-force rate limit). |
| **Credential Theft from DOM / Logs** | Raw tokens and pairing codes are hashed with SHA-256 (`sha2`) before persistence in SQLite and compared in constant time. In the browser, tokens are stored exclusively via isolated Userscript storage (`GM_setValue` / `GM.setValue`), never in `window.localStorage`, cookies, URL query strings, or the page DOM. |
| **Command & Argument Injection** | External tools (`yt-dlp`, `gallery-dl`, `ffmpeg`, `ffprobe`) are invoked directly via `tokio::process::Command` without a shell (`cmd.exe` / `/bin/sh`). Browser clients cannot submit raw CLI flags; options are constructed from Rust enums and bounded integers, `--ignore-config` and `--no-exec` are enforced, and `--` terminates option parsing before the validated HTTPS URL. |
| **Arbitrary Site / SSRF Abuse** | SocialDL is strictly restricted to its 20 registered social platforms. `PlatformRegistry::validate_url` blocks non-HTTPS schemes, embedded credentials, custom ports, IPv4/IPv6 literals, `.local`/`.internal`, RFC1918 private networks, link-local (`169.254.0.0/16`, `fe80::/10`), and CGNAT (`100.64.0.0/10`). `DirectHttpEngine` re-verifies DNS resolution on every redirect hop (max 5 hops). |
| **Path Traversal & Reserved Filenames** | Metadata fields (`{title}`, `{author}`, `{platform}`, etc.) pass through `sanitize_filename_component` (stripping separators, control characters, trailing dots/spaces, and prefixing Windows reserved device names `CON`, `PRN`, `AUX`, `NUL`, `COM1-9`, `LPT1-9`) and `ensure_path_within_base` (verifying canonicalized ancestor containment to block symlink escape). |
| **Supply-Chain Tampering on Auto-Updates** | Dependency auto-installer/updater fetches releases exclusively from official upstream feeds (`yt-dlp/yt-dlp`, `codeberg.org/mikf/gallery-dl`, `BtbN/FFmpeg-Builds`, `denoland/deno`), verifies SHA-256 checksums before execution, smoke-tests staged binaries, and performs atomic swap with `.bak` rollback on failure. |

## Known OS Boundary Limitations

- **Local Same-User Malware**: Any native process already executing under the same OS user account has access to the user's filesystem and SQLite database without going through the HTTP bridge. SocialDL does not claim protection against a compromised local OS user account.
- **Subprocess Sandboxing**: While SocialDL passes `--no-exec`, `--ignore-config`, and isolated staging directories (`temp/task-<uuid>`) to `yt-dlp`, `gallery-dl`, and `ffmpeg`, those child processes run with the current non-administrative user's privileges unless wrapped in optional OS sandboxes (such as Bubblewrap/AppArmor on Linux or macOS Seatbelt).
- **Social Platform Cookies**: When the user voluntarily enables `BrowserProfile` or `CookieFile` authentication for their own authorized media, cookies are passed directly from the local browser profile or local cookie file to `yt-dlp`/`gallery-dl` on the user's machine and are never transmitted to any SocialDL server (none exists) or logged in error/diagnostic reports.

## Reporting a Vulnerability

Please report security vulnerabilities responsibly via GitHub Security Advisories at:

- https://github.com/louanfontenele/SocialDL/security/advisories/new

Include reproduction steps, affected OS/version, and impact assessment. Please allow reasonable time for remediation before public disclosure.
