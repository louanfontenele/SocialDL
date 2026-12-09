# Project Task Tracker (TODO)

## Completed Tasks

- [x] **Phase 1 - Foundation**: Initialize Git & Cargo workspace, `.gitignore`, MIT `LICENSE`, configuration manager (standard + portable mode), and SQLite migrations (`crates/socialdl-core`).
- [x] **Phase 2 - Smart Dependency Manager**: Implement 5-tier binary discovery, version probing, official GitHub Releases update checker, SHA-256 checksum verification, and atomic binary installer/updater with backup rollback (`crates/socialdl-engines/src/deps.rs`).
- [x] **Phase 3 - Download Engines**: Implement `YtDlpEngine` (`--dump-single-json`, `--progress-template`, `--no-exec`, `--js-runtimes deno`), `GalleryDlEngine` (`--dump-json`, `--range`), `FfmpegEngine`, `FfprobeEngine`, and restricted `DirectHttpEngine`.
- [x] **Phase 4 - Hardened Bridge API & CLI**: Implement Axum `/api/v1/*` REST + SSE endpoints, DNS-rebinding/CORS/CSRF/rate-limit middleware, single-instance lockfile, and full `socialdl` CLI (`serve`, `stop`, `status`, `pair`, `revoke`, `deps`, `inspect`, `download`, `config`, `doctor`, `open-dir`, `version`).
- [x] **Phase 5 - Queue, Bulk & History**: Implement 12-state queue manager, concurrency control, pause/resume, retry backoff, duplicate prevention, crash recovery, Private Mode, and Bulk `.txt` import/export.
- [x] **Phase 6 - HeroUI v3 Shadow DOM Userscript**: Build standalone `userscript/dist/SocialDL.user.js` with `pnpm`, React 19, Tailwind CSS v4, `@heroui/react` v3, Shadow DOM CSS isolation, Cobalt-style quick URL bar, Direct Stream URL viewer, contextual DOM pills, and `en-US`/`pt-BR` i18n.
- [x] **Phase 7 - Security Hardening & Supply-Chain Audit**: Resolve all Dependabot advisories (`zip` upgraded to `9.9.0`), enforce zero Clippy warnings (`-D warnings`), and pass SSRF/DNS-rebinding/CSRF/injection/traversal tests.
- [x] **Phase 8 - CI/CD, Real Integration Verification & Documentation**: Configure `.github/workflows/ci.yml` and `release.yml`, verify release binary benchmarks and live extractor execution, and publish complete documentation.

## Open Follow-Up Tasks (Post-v0.1.0)

- [ ] Add optional compile-time `tray` feature crate for non-headless desktop tray icon users.
- [ ] Add native Linux container matrix smoke tests across Alpine, Fedora, and Arch in weekly scheduled CI.
- [ ] Provision optional Authenticode (Windows) and Developer ID (macOS) signing secrets for tagged releases.


## 0.4.10 follow-up validation

- [ ] Real authenticated and public post smoke tests on X, Reddit, TikTok, Instagram, Facebook, Threads, Bluesky and Pinterest.
- [ ] Browser performance benchmarks (CPU, RSS, long tasks, idle tabs) on Chromium and Gecko.
- [ ] Full subprocess sandbox and cancellation across OS-specific process groups.
- [ ] Reuse extracted metadata during the download itself and avoid duplicate extractor startup.
- [ ] Resolve remaining maintenance/yanked dependency warnings with lockfile validation.
