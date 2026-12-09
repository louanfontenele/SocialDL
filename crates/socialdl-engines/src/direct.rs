use crate::deps::DependencyManager;
use crate::ffmpeg::FfmpegEngine;
use crate::traits::{DownloadEngine, EngineDownloadContext, EngineDownloadResult};
use async_trait::async_trait;
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use socialdl_core::config::AppConfig;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    DirectMediaUrl, EngineKind, ImageFormat, MediaInspection, MediaKind, TaskProgress, TaskState,
};
use socialdl_core::platforms::{PlatformRegistry, ValidatedMediaUrl};
use socialdl_core::security::{is_global_unicast_ip, resolve_safe_output_path};
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::lookup_host;

const MAX_DIRECT_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB cap

/// Complementary native Rust HTTPS direct asset engine restricted exclusively to validated
/// registered social platform URLs, with manual redirect validation and SSRF IP checks.
pub struct DirectHttpEngine {
    http: Client,
    deps: Arc<DependencyManager>,
}

impl DirectHttpEngine {
    pub fn new(deps: Arc<DependencyManager>) -> Result<Self, SocialDlError> {
        let http = Client::builder()
            .user_agent(format!("SocialDL/{}", env!("CARGO_PKG_VERSION")))
            .redirect(Policy::none())
            .no_proxy()
            .dns_resolver(Arc::new(PublicDnsResolver))
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|e| SocialDlError::Config(format!("DirectHttpEngine init error: {e}")))?;

        Ok(Self { http, deps })
    }

    async fn get_following_safe_redirects(
        &self,
        initial: &ValidatedMediaUrl,
    ) -> Result<reqwest::Response, SocialDlError> {
        let mut current = initial.normalized.clone();
        for _ in 0..=5 {
            if current.scheme() != "https"
                || (PlatformRegistry::validate_social_cdn_asset_url(
                    current.as_str(),
                    initial.platform,
                )
                .is_err()
                    && !PlatformRegistry::validate_url(current.as_str())
                        .is_ok_and(|v| v.platform.id == initial.platform.id))
            {
                return Err(SocialDlError::SecurityViolation(
                    "Redirect outside registered social/CDN domains".into(),
                ));
            }
            let resp = self.http.get(current.clone()).send().await.map_err(|e| {
                SocialDlError::EngineExecution {
                    tool: "direct-http".into(),
                    reason: format!("HTTPS request failed: {e}"),
                    retryable: true,
                }
            })?;

            if resp.status().is_redirection() {
                let loc = resp
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| {
                        SocialDlError::UnauthorizedUrl("Redirect missing Location header".into())
                    })?;
                current = current.join(loc).map_err(|e| {
                    SocialDlError::UnauthorizedUrl(format!("Invalid redirect target: {e}"))
                })?;
                continue;
            }

            return Ok(resp);
        }

        Err(SocialDlError::UnauthorizedUrl(
            "Too many HTTP redirects (> 5)".into(),
        ))
    }
}

// The resolver is used by the actual HTTP connection, not a separate preflight DNS lookup.
struct PublicDnsResolver;

impl Resolve for PublicDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addresses: Vec<_> = lookup_host((host.as_str(), 443)).await?.collect();
            if addresses.is_empty()
                || addresses
                    .iter()
                    .any(|addr| !is_global_unicast_ip(&addr.ip()))
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Blocked non-global DNS destination",
                )
                .into());
            }
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn infer_media_ext_from_content_type(ct: &str) -> Option<&'static str> {
    let mime = ct
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match mime.as_str() {
        "image/jpeg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        "image/avif" => Some("avif"),
        "image/gif" => Some("gif"),
        "video/mp4" => Some("mp4"),
        "video/webm" => Some("webm"),
        "audio/mpeg" => Some("mp3"),
        "audio/mp4" => Some("m4a"),
        "audio/ogg" => Some("ogg"),
        _ => None,
    }
}

#[async_trait]
impl DownloadEngine for DirectHttpEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::DirectHttp
    }

    async fn inspect(
        &self,
        url: &ValidatedMediaUrl,
        _config: &AppConfig,
    ) -> Result<MediaInspection, SocialDlError> {
        let resp = self.get_following_safe_redirects(url).await?;
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");

        let ext = infer_media_ext_from_content_type(ct).ok_or_else(|| {
            SocialDlError::Validation(format!(
                "URL does not point directly to a media asset (Content-Type: {ct})"
            ))
        })?;

        let size = resp.content_length();
        let kind = if ct.starts_with("video/") {
            MediaKind::Video
        } else if ct.starts_with("audio/") {
            MediaKind::Audio
        } else if ext == "gif" {
            MediaKind::Gif
        } else {
            MediaKind::Image
        };

        Ok(MediaInspection {
            source_url: url.original.clone(),
            canonical_url: url.canonical.clone(),
            platform_id: url.platform.id.to_string(),
            platform_name: url.platform.name.to_string(),
            engine_used: EngineKind::DirectHttp,
            id: None,
            title: format!("{} Direct Asset", url.platform.name),
            author: None,
            upload_date: None,
            duration_seconds: None,
            thumbnail_url: if matches!(kind, MediaKind::Image | MediaKind::Gif) {
                Some(url.canonical.clone())
            } else {
                None
            },
            is_gallery: false,
            file_count: 1,
            image_count: usize::from(matches!(kind, MediaKind::Image | MediaKind::Gif)),
            available_resolutions: Vec::new(),
            quality_options: Vec::new(),
            formats: Vec::new(),
            direct_urls: vec![DirectMediaUrl {
                id: "direct".into(),
                label: format!("Original {}", ext.to_ascii_uppercase()),
                url: url.canonical.clone(),
                media_kind: kind,
                container: Some(ext.to_string()),
                resolution: None,
                vcodec: None,
                acodec: None,
                filesize_bytes: size,
                is_estimated_size: false,
                has_audio: matches!(kind, MediaKind::Video | MediaKind::Audio),
                has_video: kind == MediaKind::Video,
                requires_muxing: false,
                requires_session_headers: false,
            }],
            gallery_items: Vec::new(),
            subtitles: Vec::new(),
            languages: Vec::new(),
            inspected_at: Utc::now(),
        })
    }

    async fn download(
        &self,
        ctx: EngineDownloadContext,
        config: &AppConfig,
    ) -> Result<EngineDownloadResult, SocialDlError> {
        let resp = self.get_following_safe_redirects(&ctx.url).await?;
        if !resp.status().is_success() {
            return Err(SocialDlError::EngineExecution {
                tool: "direct-http".into(),
                reason: format!("Upstream returned HTTP {}", resp.status()),
                retryable: true,
            });
        }

        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        let ext = infer_media_ext_from_content_type(&ct).ok_or_else(|| {
            SocialDlError::SecurityViolation(format!(
                "Refusing direct HTTP download of non-media Content-Type '{ct}'"
            ))
        })?;

        let total = resp.content_length();
        if let Some(t) = total
            && t > MAX_DIRECT_BYTES
        {
            return Err(SocialDlError::SecurityViolation(
                "Direct asset exceeds 2 GiB safety limit".into(),
            ));
        }

        std::fs::create_dir_all(&ctx.staging_dir)?;
        let staged_file = ctx.staging_dir.join(format!("direct.{ext}"));
        let mut file = std::fs::File::create(&staged_file)?;

        let mut stream = resp.bytes_stream();
        let mut downloaded = 0u64;
        let started_at = Instant::now();
        let mut cancel_rx = ctx.cancel_rx.clone();

        loop {
            tokio::select! {
                _ = cancel_rx.changed() => {
                    if *cancel_rx.borrow() {
                        drop(file);
                        let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                        return Err(SocialDlError::Validation("Task cancelled by user".into()));
                    }
                }
                chunk_opt = stream.next() => {
                    match chunk_opt {
                        Some(Ok(chunk)) => {
                            downloaded += chunk.len() as u64;
                            if downloaded > MAX_DIRECT_BYTES {
                                drop(file);
                                let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                                return Err(SocialDlError::SecurityViolation("Asset exceeded 2 GiB stream cap".into()));
                            }
                            file.write_all(&chunk)?;
                            let elapsed = started_at.elapsed().as_secs();
                            let pct = total.filter(|t| *t > 0).map(|t| (downloaded as f64 / t as f64) * 100.0).unwrap_or(50.0);
                            (ctx.on_progress)(
                                TaskState::Downloading,
                                TaskProgress {
                                    percent: (pct * 10.0).round() / 10.0,
                                    speed_bps: downloaded.checked_div(elapsed),
                                    downloaded_bytes: downloaded,
                                    total_bytes: total,
                                    eta_seconds: None,
                                    elapsed_seconds: elapsed,
                                    stage_label: "Downloading direct media asset".into(),
                                    current_item: 1,
                                    total_items: 1,
                                },
                            );
                        }
                        Some(Err(e)) => {
                            drop(file);
                            let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                            return Err(SocialDlError::EngineExecution {
                                tool: "direct-http".into(),
                                reason: format!("Stream error: {e}"),
                                retryable: true,
                            });
                        }
                        None => break,
                    }
                }
            }
        }
        file.sync_all()?;
        drop(file);

        let is_image = ct.starts_with("image/");
        let (working_file, final_ext) = if is_image
            && ctx.preferences.image_format != ImageFormat::Original
            && let Some(target_ext) = ctx.preferences.image_format.as_ext()
            && !ext.eq_ignore_ascii_case(target_ext)
            && let Ok(ff) = self.deps.resolve_binary_path("ffmpeg", config).await
        {
            (ctx.on_progress)(
                TaskState::Converting,
                TaskProgress {
                    percent: 94.0,
                    elapsed_seconds: started_at.elapsed().as_secs(),
                    stage_label: format!("Converting image to {}", target_ext.to_ascii_uppercase()),
                    ..TaskProgress::default()
                },
            );
            let converted = staged_file.with_extension(target_ext);
            FfmpegEngine::convert_image(
                &ff,
                &staged_file,
                &converted,
                ctx.preferences.image_format,
                ctx.preferences.preserve_metadata,
            )
            .await?;
            (converted, target_ext.to_string())
        } else {
            (staged_file, ext.to_string())
        };

        let clean_title = ctx
            .title_hint
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if is_image {
                    format!("{} Image", ctx.url.platform.name)
                } else {
                    format!("{} Media", ctx.url.platform.name)
                }
            });
        let clean_author = ctx
            .author_hint
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "posts".to_string());

        let mut vars = HashMap::new();
        vars.insert("platform", ctx.url.platform.name.to_string());
        vars.insert("author", clean_author);
        vars.insert("title", clean_title.clone());
        vars.insert("id", ctx.task_id.chars().take(8).collect());
        vars.insert("date", Utc::now().format("%Y-%m-%d").to_string());
        vars.insert("resolution", "orig".to_string());
        vars.insert("ext", final_ext.clone());
        vars.insert(
            "media_type",
            if is_image {
                "Images".to_string()
            } else {
                "Media".to_string()
            },
        );
        vars.insert("index", "1".to_string());

        let dest = resolve_safe_output_path(
            &ctx.final_base_dir,
            &ctx.subdir_template,
            &format!("{}.{}", ctx.filename_template, final_ext),
            &vars,
        )?;

        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        crate::ytdlp::move_or_copy_file(&working_file, &dest)?;
        let _ = std::fs::remove_dir_all(&ctx.staging_dir);

        Ok(EngineDownloadResult {
            engine_used: EngineKind::DirectHttp,
            title: Some(clean_title),
            author: ctx.author_hint,
            thumbnail_url: None,
            resolved_direct_url: Some(ctx.url.canonical),
            output_files: vec![dest],
            probe_summary: None,
        })
    }
}
