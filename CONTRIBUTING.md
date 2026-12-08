# Contributing to SocialDL

Thank you for your interest in contributing to SocialDL!

## Core Engineering Principles

1. **100% Local & Privacy-First**: Never introduce telemetry, analytics, ads, user accounts, cloud backends, or external CDNs.
2. **Security Over Convenience**:
   - Never execute external binaries through a shell (`sh -c`, `cmd /c` with concatenated user input).
   - Never accept raw CLI flags from the browser; map all options through strongly typed Rust structs and enums.
   - Never weaken loopback binding, `Host` validation, strict registered-origin CORS, or path-containment checks.
   - Never add wildcard `@match *://*/*` or `@connect *` rules to the Userscript.
3. **Minimal Footprint**: Prefer the Rust standard library before adding new crates. Enable only minimal crate features, and verify every new dependency with `cargo clippy` and `cargo audit`.
4. **Honest Capabilities**: Never fake platform support, invent media resolutions, or claim lossy-to-lossless audio conversions improve source quality.

## Local Development Setup

### Prerequisites
- **Rust**: Stable toolchain (`1.85+`)
- **Node.js & pnpm**: Node `22+` and `pnpm` (used strictly at build time to compile `SocialDL.user.js`; end users never need Node.js installed)
- **Runtime Tools (for live integration testing)**: `yt-dlp`, `ffmpeg`, `ffprobe`, and optionally `gallery-dl` / `deno`

### Building & Testing the Rust Workspace

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p socialdl-cli
```

### Building & Testing the Userscript

```bash
cd userscript
pnpm install
pnpm run typecheck
pnpm test
pnpm run build
```

The standalone compiled Userscript is emitted to `userscript/dist/SocialDL.user.js`.

## Pull Request Checklist

- [ ] `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass with zero warnings.
- [ ] `cargo test --workspace` passes on your host OS.
- [ ] `pnpm run typecheck`, `pnpm test`, and `pnpm run build` succeed in `userscript/`.
- [ ] New security-sensitive logic includes negative/abuse unit tests.
- [ ] Documentation (`README.md`, `CHANGELOG.md`, `COMPATIBILITY.md`) is updated in `en-US` to reflect real behavior.
