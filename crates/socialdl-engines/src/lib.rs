pub mod deps;
pub mod direct;
pub mod ffmpeg;
pub mod gallerydl;
pub mod mock;
pub mod traits;
pub mod ytdlp;

use crate::deps::DependencyManager;
use crate::direct::DirectHttpEngine;
use crate::gallerydl::GalleryDlEngine;
use crate::traits::{DownloadEngine, EngineDownloadContext, EngineDownloadResult};
use crate::ytdlp::YtDlpEngine;
use socialdl_core::config::AppConfig;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{DownloadMode, EngineKind, MediaInspection};
use socialdl_core::platforms::ValidatedMediaUrl;
use std::sync::Arc;

/// Coordinates real production engines (`yt-dlp`, `gallery-dl`, `direct-http`) with automatic
/// fallback according to each platform's registered capabilities and installed dependencies.
pub struct EngineRouter {
    pub deps: Arc<DependencyManager>,
    ytdlp: YtDlpEngine,
    gallerydl: GalleryDlEngine,
    direct: DirectHttpEngine,
    mock_override: Option<Arc<dyn DownloadEngine>>,
}

impl EngineRouter {
    pub fn new(deps: Arc<DependencyManager>) -> Result<Self, SocialDlError> {
        Ok(Self {
            ytdlp: YtDlpEngine::new(Arc::clone(&deps)),
            gallerydl: GalleryDlEngine::new(Arc::clone(&deps)),
            direct: DirectHttpEngine::new(Arc::clone(&deps))?,
            deps,
            mock_override: None,
        })
    }

    /// Exclusively for automated unit/integration testing of queue & API server without external network.
    pub fn with_test_engine(
        deps: Arc<DependencyManager>,
        test_engine: Arc<dyn DownloadEngine>,
    ) -> Result<Self, SocialDlError> {
        let mut router = Self::new(deps)?;
        router.mock_override = Some(test_engine);
        Ok(router)
    }

    pub async fn select_engine_order(
        &self,
        url: &ValidatedMediaUrl,
        mode: DownloadMode,
        config: &AppConfig,
    ) -> Vec<EngineKind> {
        if self.mock_override.is_some() {
            return vec![EngineKind::Mock];
        }

        let has_gallerydl = self
            .deps
            .resolve_binary_path("gallery-dl", config)
            .await
            .is_ok();
        let has_ytdlp = self
            .deps
            .resolve_binary_path("yt-dlp", config)
            .await
            .is_ok();

        let mut order = Vec::new();

        // Prefer gallery-dl for explicit image/gallery downloads when platform supports it
        if matches!(mode, DownloadMode::Image | DownloadMode::Gallery)
            && (url.platform.preferred_engine == EngineKind::GalleryDl
                || url
                    .platform
                    .fallback_engines
                    .contains(&EngineKind::GalleryDl))
            && has_gallerydl
        {
            order.push(EngineKind::GalleryDl);
        }

        for candidate in std::iter::once(url.platform.preferred_engine)
            .chain(url.platform.fallback_engines.iter().copied())
        {
            // Skip gallery-dl fallback on explicit TikTok `/video/` URLs (gallery-dl only handles TikTok `/photo/` slideshows)
            if candidate == EngineKind::GalleryDl
                && url.platform.id == "tiktok"
                && url.normalized.path().contains("/video/")
                && !matches!(mode, DownloadMode::Image | DownloadMode::Gallery)
            {
                continue;
            }
            if !order.contains(&candidate) {
                match candidate {
                    EngineKind::YtDlp if has_ytdlp => order.push(EngineKind::YtDlp),
                    EngineKind::GalleryDl if has_gallerydl => order.push(EngineKind::GalleryDl),
                    _ => {}
                }
            }
        }

        // If neither preferred binary was available yet, push the preferred engine anyway so a
        // structured MissingDependency explanation is returned clearly to the user.
        if order.is_empty() {
            order.push(url.platform.preferred_engine);
        }

        order
    }

    pub async fn inspect(
        &self,
        url: &ValidatedMediaUrl,
        config: &AppConfig,
    ) -> Result<MediaInspection, SocialDlError> {
        if let Some(ref mock) = self.mock_override {
            return mock.inspect(url, config).await;
        }

        let order = self
            .select_engine_order(url, DownloadMode::Auto, config)
            .await;
        let mut auth_err: Option<SocialDlError> = None;
        let mut last_err = None;

        for kind in order {
            let res = match kind {
                EngineKind::YtDlp => self.ytdlp.inspect(url, config).await,
                EngineKind::GalleryDl => self.gallerydl.inspect(url, config).await,
                EngineKind::DirectHttp => self.direct.inspect(url, config).await,
                EngineKind::Mock => unreachable!(),
            };
            match res {
                Ok(info) => return Ok(info),
                Err(e @ SocialDlError::PlatformAuthRequired { .. }) => {
                    if auth_err.is_none() {
                        auth_err = Some(e);
                    }
                }
                Err(e) => last_err = Some(e),
            }
        }

        Err(auth_err
            .or(last_err)
            .unwrap_or_else(|| SocialDlError::MissingDependency {
                name: "yt-dlp".into(),
                hint: "Install yt-dlp from the Dependencies tab.".into(),
            }))
    }

    pub async fn download(
        &self,
        ctx: EngineDownloadContext,
        config: &AppConfig,
    ) -> Result<EngineDownloadResult, SocialDlError> {
        if let Some(ref mock) = self.mock_override {
            return mock.download(ctx, config).await;
        }

        let order = self
            .select_engine_order(&ctx.url, ctx.preferences.mode, config)
            .await;
        let mut auth_err: Option<SocialDlError> = None;
        let mut last_err = None;

        for kind in order {
            let step_ctx = ctx.clone();
            let res = match kind {
                EngineKind::YtDlp => self.ytdlp.download(step_ctx, config).await,
                EngineKind::GalleryDl => self.gallerydl.download(step_ctx, config).await,
                EngineKind::DirectHttp => self.direct.download(step_ctx, config).await,
                EngineKind::Mock => unreachable!(),
            };
            match res {
                Ok(out) => return Ok(out),
                Err(SocialDlError::Validation(msg)) if msg.contains("cancelled") => {
                    return Err(SocialDlError::Validation(msg));
                }
                Err(e @ SocialDlError::PlatformAuthRequired { .. }) => {
                    if auth_err.is_none() {
                        auth_err = Some(e);
                    }
                }
                Err(e) => last_err = Some(e),
            }
        }

        // Verified social CDN fallback for hovered high-res images when extractor requires cookies or lacks gallery support
        if matches!(
            ctx.preferences.mode,
            DownloadMode::Image | DownloadMode::Gallery
        ) && let Some(ref cdn_raw) = ctx.fallback_media_url
            && let Ok(cdn_url) =
                socialdl_core::platforms::PlatformRegistry::validate_social_cdn_asset_url(
                    cdn_raw,
                    ctx.url.platform,
                )
        {
            let mut cdn_ctx = ctx.clone();
            cdn_ctx.url = cdn_url;
            if let Ok(out) = self.direct.download(cdn_ctx, config).await {
                return Ok(out);
            }
        }

        Err(auth_err
            .or(last_err)
            .unwrap_or_else(|| SocialDlError::MissingDependency {
                name: "yt-dlp".into(),
                hint: "Install yt-dlp from the Dependencies tab.".into(),
            }))
    }
}

#[cfg(test)]
mod tests {
    use crate::deps::parse_sha256_manifest;
    use crate::ytdlp::{build_download_args, build_inspect_args, parse_ytdlp_progress_line};
    use socialdl_core::config::{AppConfig, AppDirectories};
    use socialdl_core::models::{
        AudioFormat, DownloadMode, DownloadPreferences, TransformMode, VideoContainer,
    };
    use socialdl_core::platforms::PlatformRegistry;
    use std::path::Path;

    #[test]
    fn test_ytdlp_argument_injection_protection() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirectories {
            portable: true,
            config_dir: tmp.path().join("cfg"),
            data_dir: tmp.path().join("data"),
            temp_dir: tmp.path().join("tmp"),
            managed_tools_dir: tmp.path().join("tools"),
            portable_tools_dir: tmp.path().join("ptools"),
        };
        let cfg = AppConfig::default_for_dirs(&dirs);
        let url = PlatformRegistry::validate_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
            .expect("valid url");

        let inspect_args = build_inspect_args(&url, &cfg, None);
        assert!(inspect_args.contains(&"--no-exec".to_string()));
        assert!(inspect_args.contains(&"--ignore-config".to_string()));
        // Must end with `--` followed by the normalized URL
        let len = inspect_args.len();
        assert_eq!(inspect_args[len - 2], "--");
        assert_eq!(
            inspect_args[len - 1],
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );

        // Malicious format_id attempt must be ignored and fall back to safe default selector
        let mut prefs = DownloadPreferences {
            mode: DownloadMode::Video,
            format_id: Some("137; --exec calc.exe".into()),
            max_height: Some(1080),
            video_container: VideoContainer::Mp4,
            transform_mode: TransformMode::LosslessRemux,
            ..DownloadPreferences::default()
        };
        let dl_args = build_download_args(&url, &prefs, &cfg, Path::new("/tmp/stage"), None, None);
        assert!(
            !dl_args.iter().any(|a| a.contains("calc.exe")),
            "Malicious format_id token must never leak into arguments"
        );
        assert!(dl_args.contains(&"--remux-video".to_string()));
        assert!(dl_args.contains(&"mp4".to_string()));

        // Audio mode test
        prefs.mode = DownloadMode::Audio;
        prefs.audio_format = AudioFormat::Mp3;
        prefs.audio_bitrate_kbps = Some(192);
        let audio_args =
            build_download_args(&url, &prefs, &cfg, Path::new("/tmp/stage"), None, None);
        assert!(audio_args.contains(&"--extract-audio".to_string()));
        assert!(audio_args.contains(&"mp3".to_string()));
        assert!(audio_args.contains(&"192K".to_string()));
    }

    #[test]
    fn test_ytdlp_structured_progress_parser() {
        let line = "SDL_PROG|5242880|10485760|NA|1048576.5|5";
        let prog = parse_ytdlp_progress_line(line, 4).expect("must parse structured progress");
        assert_eq!(prog.downloaded_bytes, 5_242_880);
        assert_eq!(prog.total_bytes, Some(10_485_760));
        assert_eq!(prog.percent, 50.0);
        assert_eq!(prog.speed_bps, Some(1_048_576));
        assert_eq!(prog.eta_seconds, Some(5));
        assert_eq!(prog.elapsed_seconds, 4);
    }

    #[test]
    fn test_sha256_manifest_parser() {
        let manifest = "\
# Official SHA2-256SUMS
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  yt-dlp_linux
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef *yt-dlp.exe
";
        assert_eq!(
            parse_sha256_manifest(manifest, "yt-dlp.exe").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            parse_sha256_manifest(manifest, "yt-dlp_linux").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert!(parse_sha256_manifest(manifest, "missing.exe").is_none());
    }
}
