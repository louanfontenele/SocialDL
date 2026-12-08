# Third-Party Licenses & Redistribution Policy

SocialDL's original Rust backend, CLI, packaging scripts, and TypeScript Userscript source code are licensed under the **MIT License** (see [LICENSE](./LICENSE)).

## External Runtime Media Tools (Not Bundled in Binary Releases)

SocialDL integrates with external open-source command-line tools already installed on the user's system or voluntarily downloaded on demand from their official upstream releases into the user's local tools directory. SocialDL binary archives (`SocialDL-*.zip` / `SocialDL-*.tar.gz`) **do not** bundle or redistribute FFmpeg, gallery-dl, yt-dlp, or Deno inside the release archive.

| Component | Upstream Project | License | Redistribution & Usage Notes |
| :--- | :--- | :--- | :--- |
| **yt-dlp** | https://github.com/yt-dlp/yt-dlp | Unlicense | Public-domain equivalent; standalone official releases may bundle Python/libraries subject to their own notices. |
| **gallery-dl** | https://codeberg.org/mikf/gallery-dl | GPL-2.0 | Invoked as a separate external process over CLI arguments (`--dump-json`, `--dest`); never linked into SocialDL. |
| **FFmpeg / FFprobe** | https://ffmpeg.org / https://github.com/BtbN/FFmpeg-Builds | LGPL-2.1+ or GPL-2.0+/GPL-3.0+ (build-dependent) | Invoked strictly as an external subprocess. Official `BtbN` GPL builds are downloaded directly from upstream by user request only. |
| **Deno** | https://deno.com / https://github.com/denoland/deno | MIT | Optional external JavaScript runtime used by `yt-dlp` EJS signature solvers. |

## Direct Rust Crate Dependencies

All direct Rust dependencies use permissive open-source licenses compatible with MIT distribution:

- `tokio` - MIT
- `axum` - MIT
- `tower` / `http` - MIT
- `serde` / `serde_json` / `toml` - MIT OR Apache-2.0
- `clap` - MIT OR Apache-2.0
- `reqwest` / `rustls` - MIT OR Apache-2.0 / ISC
- `tracing` / `tracing-subscriber` - MIT
- `thiserror` - MIT OR Apache-2.0
- `url` - MIT OR Apache-2.0
- `directories` - MIT OR Apache-2.0
- `rusqlite` (with bundled SQLite, Public Domain) - MIT
- `uuid` - MIT OR Apache-2.0
- `sha2` / `rand` / `hex` - MIT OR Apache-2.0
- `chrono` - MIT OR Apache-2.0
- `zip` - MIT

## Direct Userscript Frontend Dependencies

Bundled into `SocialDL.user.js`:

- `react` / `react-dom` - MIT (Copyright Meta Platforms, Inc. and affiliates)
- `@heroui/react` / `@heroui/styles` - MIT (HeroUI Inc.)
- `tailwindcss` - MIT (Tailwind Labs, Inc.)
- `lucide-react` - ISC (Lucide Contributors)
