# Local Bridge API v1 Reference

The SocialDL Rust Bridge exposes a versioned local REST + Server-Sent Events API bound strictly to loopback (`127.0.0.1:9847` by default, with optional `[::1]:9847`).

## Security & Headers

- **Host Header**: Must match `127.0.0.1:<port>`, `localhost:<port>`, or `[::1]:<port>`. Requests carrying any other `Host` header are rejected with `403 Forbidden` (`ERR_SECURITY_VIOLATION`) to block DNS rebinding.
- **Origin & CORS**: Cross-origin browser requests must carry an `Origin` matching one of the 20 registered HTTPS social platforms. Wildcard `*` is never emitted.
- **CSRF Protection**: State-mutating methods (`POST`, `PATCH`, `DELETE`) carrying an `Origin` header must include `X-SocialDL-Client: userscript/0.1.0` or `Authorization: Bearer <token>`.
- **Authentication**: All endpoints except `/api/v1/health`, `/api/v1/version`, and `/api/v1/pairing` require `Authorization: Bearer sdl_<64-hex>`.

---

## Endpoints

### Public Bootstrap Endpoints

| Method | Path | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Minimal liveness check (`{ status: "ok", bridge_version, protocol_version: "1.0", pairing_required: true }`). |
| `GET` | `/api/v1/version` | Returns bridge version, protocol version, host OS, and CPU architecture. |
| `POST` | `/api/v1/pairing` | Redeems a single-use `XXXX-XXXX` local pairing code (6 req/min rate limit) and returns `{ token, client_id, client_name, protocol_version }`. |

### Authentication Lifecycle

| Method | Path | Description |
| :--- | :--- | :--- |
| `POST` | `/api/v1/auth/rotate` | Atomically rotates the caller's bearer token and invalidates the previous token hash. |
| `POST` | `/api/v1/auth/revoke` | Revokes the caller's paired token immediately. |

### Capabilities, Platforms & Dependencies

| Method | Path | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/capabilities` | Returns active/queued task counts, queue pause state, discovered dependencies, and cached update notifications. |
| `GET` | `/api/v1/platforms` | Returns the full registry of 20 authorized social media platforms, domains, engines, capabilities, and limitations. |
| `GET` | `/api/v1/dependencies` | Discovers installed tools (`yt-dlp`, `ffmpeg`, `ffprobe`, `gallery-dl`, `deno`) across custom, PATH, portable, OS, and managed locations. |
| `POST` | `/api/v1/dependencies/check` | Queries official upstream GitHub Releases for newer tool versions. |
| `POST` | `/api/v1/dependencies/install` | Body: `{ "tool": "yt-dlp" \| "ffmpeg" \| "gallery-dl" \| "deno", "channel": "stable" \| "nightly" }`. Downloads, verifies SHA-256 checksum, smoke-tests, and atomically installs portable binary. |
| `POST` | `/api/v1/dependencies/update` | Body: `{ "tool": "all" \| "<name>" }`. Atomically updates outdated tools with `.bak` rollback safety. |

### Media Inspection & Downloads

| Method | Path | Description |
| :--- | :--- | :--- |
| `POST` | `/api/v1/media/inspect` | Body: `{ "url": "https://..." }`. Returns `MediaInspection` including formats, codecs, subtitles, gallery items, clean `canonical_url`, and Cobalt/TikWM-style `direct_urls`. |
| `POST` | `/api/v1/downloads` | Enqueues a single download task (`201 Created`). |
| `POST` | `/api/v1/downloads/bulk` | Enqueues up to 250 URLs in a single batch with automatic duplicate filtering. |
| `GET` | `/api/v1/downloads` | Lists all tasks in the persistent queue ordered by priority and creation time. |
| `GET` | `/api/v1/downloads/{id}` | Returns a single `DownloadTask` by UUID. |
| `DELETE` | `/api/v1/downloads/{id}` | Cancels (if active) and removes a task from storage. |
| `POST` | `/api/v1/downloads/{id}/cancel` | Terminates the active subprocess tree and cleans temporary staging files. |
| `POST` | `/api/v1/downloads/{id}/retry` | Resets a failed/cancelled/interrupted task back to `queued`. |
| `POST` | `/api/v1/downloads/{id}/priority` | Body: `{ "priority": -100..100 }`. Adjusts queue scheduling priority. |
| `POST` | `/api/v1/downloads/{id}/open` | Body: `{ "reveal_in_folder": boolean }`. Opens the file or reveals it in the OS file manager (verified within `download_dir`). |
| `POST` | `/api/v1/downloads/cancel-all` | Cancels all non-terminal tasks. |
| `POST` | `/api/v1/downloads/retry-failed` | Re-queues all `failed` and `interrupted` tasks. |
| `POST` | `/api/v1/downloads/clear-completed` | Clears terminal (`completed`, `failed`, `cancelled`) tasks from the active queue view. |

### Queue Control, Real-Time SSE, History, Settings & Diagnostics

| Method | Path | Description |
| :--- | :--- | :--- |
| `POST` | `/api/v1/queue/pause` | Pauses scheduling of new queued tasks. |
| `POST` | `/api/v1/queue/resume` | Resumes queue execution immediately. |
| `GET` | `/api/v1/events` | Authenticated Server-Sent Events stream emitting `connected`, `task_updated`, `queue_state_changed`, and `dependency_progress` JSON payloads. |
| `GET` | `/api/v1/history` | Lists completed download history (`?limit=150&platform=youtube`). |
| `DELETE` | `/api/v1/history` | Clears download history globally or for a specific `?platform=<id>`. |
| `GET` | `/api/v1/settings` | Reads full `AppConfig` JSON representation. |
| `PATCH` | `/api/v1/settings` | Validates and atomically writes updated `AppConfig`. |
| `GET` | `/api/v1/settings/export` | Exports configuration JSON for backup. |
| `POST` | `/api/v1/settings/import` | Validates and imports configuration JSON. |
| `GET` | `/api/v1/diagnostics` | Generates a sanitized system, permission, port, and dependency diagnostic report (zero secrets/cookies/tokens). |
| `POST` | `/api/v1/system/open-downloads` | Opens the configured root downloads directory in the native OS file manager. |
| `POST` | `/api/v1/system/autostart` | Body: `{ "enabled": boolean }`. Toggles non-admin OS login autostart. |
| `POST` | `/api/v1/system/shutdown` | Gracefully cancels active subprocesses and stops the local bridge. |

---

## Structured Error Envelope

Every error response returns a structured 5-part explanation:

```json
{
  "error": {
    "code": "ERR_MISSING_DEPENDENCY",
    "message": "Required tool 'yt-dlp' is not installed or could not be found.",
    "component": "Dependency Manager",
    "possible_cause": "'yt-dlp' is not in PATH, portable tools folder, or custom configured path.",
    "remediation": "Open SocialDL -> Dependencies and click 'Install yt-dlp', or run `socialdl deps install yt-dlp`.",
    "retry_recommended": true
  }
}
```
