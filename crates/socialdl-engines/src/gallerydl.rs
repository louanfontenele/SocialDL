use crate::deps::DependencyManager;
use crate::ffmpeg::FfmpegEngine;
use crate::traits::{
    DownloadEngine, EngineDownloadContext, EngineDownloadResult, terminate_child_tree,
};
use crate::ytdlp::{
    collect_final_staged_files, looks_like_auth_error, move_or_copy_file, sanitize_stderr,
};
use async_trait::async_trait;
use chrono::Utc;
use serde_json::Value;
use socialdl_core::config::AppConfig;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    CookiePolicy, DirectMediaUrl, EngineKind, GalleryItem, ImageFormat, MediaInspection, MediaKind,
    QualityPresetOption, TaskProgress, TaskState,
};
use socialdl_core::platforms::ValidatedMediaUrl;
use socialdl_core::security::resolve_safe_output_path;
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub struct GalleryDlEngine {
    deps: Arc<DependencyManager>,
}

impl GalleryDlEngine {
    pub fn new(deps: Arc<DependencyManager>) -> Self {
        Self { deps }
    }
}

pub fn build_gallerydl_inspect_args(url: &ValidatedMediaUrl, config: &AppConfig) -> Vec<String> {
    let mut args = vec![
        "--ignore-config".to_string(),
        "--resolve-json".to_string(),
        "--range".to_string(),
        "1-500".to_string(),
    ];
    append_gallerydl_cookies(&mut args, config);
    args.push("--".to_string());
    args.push(url.normalized.to_string());
    args
}

pub fn build_gallerydl_download_args(
    url: &ValidatedMediaUrl,
    staging_dir: &Path,
    selected_indices: Option<&[usize]>,
    speed_limit_kbps: Option<u64>,
    config: &AppConfig,
) -> Vec<String> {
    let mut args = vec![
        "--ignore-config".to_string(),
        "--destination".to_string(),
        staging_dir.to_string_lossy().to_string(),
    ];

    if let Some(indices) = selected_indices
        && !indices.is_empty()
    {
        let range_spec: Vec<String> = indices
            .iter()
            .copied()
            .filter(|i| *i >= 1 && *i <= 500)
            .map(|i| i.to_string())
            .collect();
        if !range_spec.is_empty() {
            args.push("--range".to_string());
            args.push(range_spec.join(","));
        }
    }

    if let Some(kbps) = speed_limit_kbps.or(config.queue.global_speed_limit_kbps)
        && kbps > 0
    {
        args.push("--limit-rate".to_string());
        args.push(format!("{}k", kbps.clamp(16, 10_000_000)));
    }

    append_gallerydl_cookies(&mut args, config);
    args.push("--".to_string());
    args.push(url.normalized.to_string());
    args
}

fn append_gallerydl_cookies(args: &mut Vec<String>, config: &AppConfig) {
    match config.auth.cookie_policy {
        CookiePolicy::None => {}
        CookiePolicy::BrowserProfile => {
            if let Some(browser) = config.auth.browser_source {
                args.push("--cookies-from-browser".to_string());
                args.push(browser.as_ytdlp_arg().to_string());
            }
        }
        CookiePolicy::CookieFile => {
            if let Some(ref p) = config.auth.cookie_file_path
                && Path::new(p).is_file()
            {
                args.push("--cookies".to_string());
                args.push(p.clone());
            }
        }
    }
}

#[async_trait]
impl DownloadEngine for GalleryDlEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::GalleryDl
    }

    async fn inspect(
        &self,
        url: &ValidatedMediaUrl,
        config: &AppConfig,
    ) -> Result<MediaInspection, SocialDlError> {
        let bin = self.deps.resolve_binary_path("gallery-dl", config).await?;
        let args = build_gallerydl_inspect_args(url, config);

        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let output = tokio::time::timeout(Duration::from_secs(35), cmd.output())
            .await
            .map_err(|_| SocialDlError::Timeout {
                component: "gallery-dl Media Inspector".into(),
                seconds: 35,
            })??;

        if !output.status.success() {
            let stderr = sanitize_stderr(&String::from_utf8_lossy(&output.stderr));
            if looks_like_auth_error(&stderr) {
                return Err(SocialDlError::PlatformAuthRequired {
                    platform: url.platform.name.to_string(),
                    detail: stderr,
                });
            }
            return Err(SocialDlError::EngineExecution {
                tool: "gallery-dl".into(),
                reason: stderr,
                retryable: true,
            });
        }

        let root: Value =
            serde_json::from_slice(&output.stdout).map_err(|e| SocialDlError::EngineExecution {
                tool: "gallery-dl".into(),
                reason: format!("Failed parsing gallery-dl JSON: {e}"),
                retryable: false,
            })?;

        let inspection = parse_gallerydl_json(url, &root);
        if inspection.gallery_items.is_empty() {
            return Err(SocialDlError::Validation(
                "gallery-dl did not return any media items".into(),
            ));
        }
        Ok(inspection)
    }

    async fn download(
        &self,
        ctx: EngineDownloadContext,
        config: &AppConfig,
    ) -> Result<EngineDownloadResult, SocialDlError> {
        let bin = self.deps.resolve_binary_path("gallery-dl", config).await?;
        let ffmpeg_bin = self.deps.resolve_binary_path("ffmpeg", config).await.ok();
        std::fs::create_dir_all(&ctx.staging_dir)?;

        (ctx.on_progress)(
            TaskState::Inspecting,
            TaskProgress {
                stage_label: "Inspecting gallery items".into(),
                ..TaskProgress::default()
            },
        );
        let mut cancel = ctx.cancel_rx.clone();
        let inspection = tokio::select! {
            biased;
            _ = cancel.wait_for(|value| *value) => {
                return Err(SocialDlError::Validation("Task cancelled by user".into()));
            }
            result = self.inspect(&ctx.url, config) => result.ok(),
        };

        (ctx.on_progress)(
            TaskState::Downloading,
            TaskProgress {
                percent: 15.0,
                stage_label: "Downloading original gallery assets".into(),
                total_items: inspection.as_ref().map(|i| i.file_count).unwrap_or(1),
                ..TaskProgress::default()
            },
        );

        let args = build_gallerydl_download_args(
            &ctx.url,
            &ctx.staging_dir,
            ctx.preferences.selected_gallery_indices.as_deref(),
            ctx.preferences.speed_limit_kbps,
            config,
        );

        let mut cmd = Command::new(&bin);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn()?;

        // Drain stdout & stderr concurrently so OS pipe buffers never deadlock on large galleries
        let stdout_drain = child.stdout.take().map(|out| {
            tokio::spawn(async move {
                let mut reader = BufReader::new(out).lines();
                while let Ok(Some(_)) = reader.next_line().await {}
            })
        });
        let stderr_drain = child.stderr.take().map(|err| {
            tokio::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                let mut lines = Vec::new();
                while let Ok(Some(line)) = reader.next_line().await {
                    if lines.len() < 40 {
                        lines.push(line);
                    }
                }
                lines.join("\n")
            })
        });

        let started_at = Instant::now();
        let mut cancel_rx = ctx.cancel_rx.clone();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(ctx.timeout_seconds);

        let status = loop {
            tokio::select! {
                res = cancel_rx.changed() => {
                    if res.is_ok() && *cancel_rx.borrow() {
                        terminate_child_tree(&mut child).await;
                        let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                        return Err(SocialDlError::Validation("Task cancelled by user".into()));
                    }
                }
                _ = tokio::time::sleep_until(deadline) => {
                    terminate_child_tree(&mut child).await;
                    let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                    return Err(SocialDlError::Timeout {
                        component: "gallery-dl Downloader".into(),
                        seconds: ctx.timeout_seconds,
                    });
                }
                res = child.wait() => break res?,
            }
        };

        if let Some(h) = stdout_drain {
            let _ = h.await;
        }
        let stderr_text = if let Some(h) = stderr_drain {
            h.await.unwrap_or_default()
        } else {
            String::new()
        };

        if !status.success() {
            let _ = std::fs::remove_dir_all(&ctx.staging_dir);
            let clean_err = sanitize_stderr(&stderr_text);
            if looks_like_auth_error(&clean_err) {
                return Err(SocialDlError::PlatformAuthRequired {
                    platform: ctx.url.platform.name.to_string(),
                    detail: clean_err,
                });
            }
            return Err(SocialDlError::EngineExecution {
                tool: "gallery-dl".into(),
                reason: clean_err,
                retryable: true,
            });
        }

        let staged_files = collect_final_staged_files(&ctx.staging_dir)?;
        if staged_files.is_empty() {
            let _ = std::fs::remove_dir_all(&ctx.staging_dir);
            return Err(SocialDlError::EngineExecution {
                tool: "gallery-dl".into(),
                reason: "No media items downloaded by gallery-dl".into(),
                retryable: true,
            });
        }

        let title = inspection
            .as_ref()
            .map(|i| i.title.clone())
            .unwrap_or_else(|| "Gallery".into());
        let author = inspection.as_ref().and_then(|i| i.author.clone());
        let post_id = inspection
            .as_ref()
            .and_then(|i| i.id.clone())
            .unwrap_or_else(|| ctx.task_id.chars().take(8).collect());
        let date_str = Utc::now().format("%Y-%m-%d").to_string();

        let mut final_files = Vec::with_capacity(staged_files.len());

        for (idx, staged) in staged_files.iter().enumerate() {
            let orig_ext = staged
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("jpg")
                .to_string();

            let (working_file, final_ext) = if !matches!(
                orig_ext.to_ascii_lowercase().as_str(),
                "mp4" | "webm" | "mov" | "mkv" | "m4v"
            ) && ctx.preferences.image_format
                != ImageFormat::Original
                && let Some(target_ext) = ctx.preferences.image_format.as_ext()
                && !orig_ext.eq_ignore_ascii_case(target_ext)
                && let Some(ref ff) = ffmpeg_bin
            {
                (ctx.on_progress)(
                    TaskState::Converting,
                    TaskProgress {
                        percent: 90.0,
                        elapsed_seconds: started_at.elapsed().as_secs(),
                        stage_label: format!(
                            "Converting image {}/{} to {}",
                            idx + 1,
                            staged_files.len(),
                            target_ext.to_ascii_uppercase()
                        ),
                        current_item: idx + 1,
                        total_items: staged_files.len(),
                        ..TaskProgress::default()
                    },
                );
                let converted = staged.with_extension(target_ext);
                FfmpegEngine::convert_image(
                    ff,
                    staged,
                    &converted,
                    ctx.preferences.image_format,
                    ctx.preferences.preserve_metadata,
                )
                .await?;
                (converted, target_ext.to_string())
            } else {
                (staged.clone(), orig_ext)
            };

            let mut vars = HashMap::new();
            vars.insert("platform", ctx.url.platform.name.to_string());
            vars.insert(
                "author",
                author.clone().unwrap_or_else(|| "unknown".to_string()),
            );
            vars.insert("title", title.clone());
            vars.insert("id", post_id.clone());
            vars.insert("date", date_str.clone());
            vars.insert("resolution", "orig".to_string());
            vars.insert("ext", final_ext.clone());
            vars.insert("media_type", "Images".to_string());
            vars.insert("index", (idx + 1).to_string());

            let fname_tpl = if staged_files.len() > 1 {
                format!("{} [{}].{}", ctx.filename_template, idx + 1, final_ext)
            } else {
                format!("{}.{}", ctx.filename_template, final_ext)
            };

            let dest = resolve_safe_output_path(
                &ctx.final_base_dir,
                &ctx.subdir_template,
                &fname_tpl,
                &vars,
            )?;

            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            move_or_copy_file(&working_file, &dest)?;
            final_files.push(dest);
        }

        let _ = std::fs::remove_dir_all(&ctx.staging_dir);

        Ok(EngineDownloadResult {
            engine_used: EngineKind::GalleryDl,
            title: Some(title),
            author,
            thumbnail_url: inspection.as_ref().and_then(|i| i.thumbnail_url.clone()),
            resolved_direct_url: inspection
                .as_ref()
                .and_then(|i| i.direct_urls.first().map(|d| d.url.clone())),
            output_files: final_files,
            probe_summary: None,
        })
    }
}

/// Parses gallery-dl `--dump-json` array tuples `[code, url_or_meta, meta]` into `MediaInspection`.
pub fn parse_gallerydl_json(url: &ValidatedMediaUrl, root: &Value) -> MediaInspection {
    let mut gallery_items = Vec::new();
    let mut direct_urls = Vec::new();
    let mut title: Option<String> = None;
    let mut author: Option<String> = None;
    let mut post_id: Option<String> = None;

    if let Some(arr) = root.as_array() {
        for tuple in arr {
            let Some(elems) = tuple.as_array() else {
                continue;
            };
            if elems.len() < 2 {
                continue;
            }
            let code = elems[0].as_i64().unwrap_or(0);
            if code == 2
                && let Some(meta) = elems
                    .get(1)
                    .and_then(|v| v.as_object())
                    .or_else(|| elems.get(2).and_then(|v| v.as_object()))
            {
                if title.is_none() {
                    title = meta
                        .get("title")
                        .or_else(|| meta.get("description"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.chars().take(90).collect());
                }
                if author.is_none() {
                    author = meta
                        .get("username")
                        .or_else(|| meta.get("author"))
                        .or_else(|| meta.get("user").and_then(|u| u.get("name")))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                }
                if post_id.is_none() {
                    post_id = meta
                        .get("post_id")
                        .or_else(|| meta.get("tweet_id"))
                        .or_else(|| meta.get("id"))
                        .map(|v| v.to_string().trim_matches('"').to_string());
                }
            } else if code == 3 {
                let asset_url = elems.get(1).and_then(|v| v.as_str()).map(|s| s.to_string());
                let meta = elems.get(2).and_then(|v| v.as_object());

                let ext = meta
                    .and_then(|m| m.get("extension"))
                    .and_then(|v| v.as_str())
                    .map(str::to_ascii_lowercase)
                    .or_else(|| {
                        let parsed = url::Url::parse(asset_url.as_deref()?).ok()?;
                        let ext = parsed.path().rsplit_once('.')?.1.to_ascii_lowercase();
                        matches!(
                            ext.as_str(),
                            "jpg"
                                | "jpeg"
                                | "png"
                                | "webp"
                                | "gif"
                                | "avif"
                                | "mp4"
                                | "webm"
                                | "mov"
                                | "mkv"
                                | "m4v"
                        )
                        .then_some(ext)
                    });
                let width = meta
                    .and_then(|m| m.get("width"))
                    .and_then(|v| v.as_u64())
                    .map(|w| w as u32);
                let height = meta
                    .and_then(|m| m.get("height"))
                    .and_then(|v| v.as_u64())
                    .map(|h| h as u32);

                let idx = gallery_items.len() + 1;
                let is_video =
                    matches!(ext.as_deref(), Some("mp4" | "webm" | "mov" | "mkv" | "m4v"));
                let kind = if is_video {
                    MediaKind::Video
                } else if ext.as_deref() == Some("gif") {
                    MediaKind::Gif
                } else {
                    MediaKind::Image
                };

                if let Some(ref u) = asset_url
                    && u.starts_with("https://")
                {
                    direct_urls.push(DirectMediaUrl {
                        id: format!("item-{idx}"),
                        label: format!(
                            "Item #{} ({}{})",
                            idx,
                            ext.as_deref().unwrap_or("orig").to_ascii_uppercase(),
                            match (width, height) {
                                (Some(w), Some(h)) => format!(" {w}x{h}"),
                                _ => String::new(),
                            }
                        ),
                        url: u.clone(),
                        media_kind: kind,
                        container: ext.clone(),
                        resolution: match (width, height) {
                            (Some(w), Some(h)) => Some(format!("{w}x{h}")),
                            _ => None,
                        },
                        vcodec: None,
                        acodec: None,
                        filesize_bytes: None,
                        is_estimated_size: false,
                        has_audio: is_video,
                        has_video: is_video,
                        requires_muxing: false,
                        requires_session_headers: false,
                    });
                }

                gallery_items.push(GalleryItem {
                    index: idx,
                    id: meta
                        .and_then(|m| m.get("filename"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    title: None,
                    media_kind: kind,
                    width,
                    height,
                    ext,
                    thumbnail_url: asset_url.clone(),
                    original_url: asset_url,
                    filesize_bytes: None,
                });
            }
        }
    }

    let image_count = gallery_items
        .iter()
        .filter(|g| matches!(g.media_kind, MediaKind::Image | MediaKind::Gif))
        .count();
    let thumbnail_url = gallery_items.first().and_then(|g| g.thumbnail_url.clone());
    let quality_options: Vec<QualityPresetOption> = gallery_items
        .first()
        .map(|first| {
            let label = match (first.width, first.height) {
                (Some(w), Some(h)) => format!("{w}x{h}"),
                _ => "Original".to_string(),
            };
            vec![QualityPresetOption {
                format_id: "original".into(),
                tier: None,
                width: first.width,
                height: first.height,
                fps: None,
                label,
                badge: None,
                ext: first.ext.clone().unwrap_or_else(|| "jpg".into()),
                has_audio: false,
                filesize_bytes: first.filesize_bytes,
                is_estimated_size: false,
            }]
        })
        .unwrap_or_default();

    MediaInspection {
        source_url: url.original.clone(),
        canonical_url: url.canonical.clone(),
        platform_id: url.platform.id.to_string(),
        platform_name: url.platform.name.to_string(),
        engine_used: EngineKind::GalleryDl,
        id: post_id,
        title: title.unwrap_or_else(|| format!("{} Post", url.platform.name)),
        author,
        upload_date: None,
        duration_seconds: None,
        thumbnail_url,
        is_gallery: gallery_items.len() > 1,
        file_count: gallery_items.len().max(1),
        image_count,
        available_resolutions: Vec::new(),
        quality_options,
        formats: Vec::new(),
        direct_urls,
        gallery_items,
        subtitles: Vec::new(),
        languages: Vec::new(),
        inspected_at: Utc::now(),
    }
}
