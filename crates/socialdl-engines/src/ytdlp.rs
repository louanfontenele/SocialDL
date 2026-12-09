use crate::deps::DependencyManager;
use crate::ffmpeg::FfprobeEngine;
use crate::traits::{
    DownloadEngine, EngineDownloadContext, EngineDownloadResult, terminate_child_tree,
};
use async_trait::async_trait;
use chrono::Utc;
use serde::Deserialize;
use socialdl_core::config::AppConfig;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    AudioFormat, CookiePolicy, DirectMediaUrl, DownloadMode, DownloadPreferences, DynamicRangePref,
    EngineKind, MediaFormatOption, MediaInspection, MediaKind, QualityPresetOption, SubtitleTrack,
    TaskProgress, TaskState, TransformMode, VideoCodecPref,
};
use socialdl_core::platforms::ValidatedMediaUrl;
use socialdl_core::security::resolve_safe_output_path;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub struct YtDlpEngine {
    deps: Arc<DependencyManager>,
}

impl YtDlpEngine {
    pub fn new(deps: Arc<DependencyManager>) -> Self {
        Self { deps }
    }
}

#[derive(Debug, Deserialize)]
struct YtDlpJsonDump {
    id: Option<String>,
    title: Option<String>,
    uploader: Option<String>,
    channel: Option<String>,
    upload_date: Option<String>,
    duration: Option<f64>,
    thumbnail: Option<String>,
    webpage_url: Option<String>,
    url: Option<String>,
    ext: Option<String>,
    #[serde(default)]
    formats: Vec<YtDlpFormatEntry>,
    #[serde(default)]
    entries: Vec<YtDlpEntryItem>,
    #[serde(default)]
    subtitles: HashMap<String, Vec<YtDlpSubEntry>>,
    #[serde(default)]
    automatic_captions: HashMap<String, Vec<YtDlpSubEntry>>,
}

#[derive(Debug, Deserialize)]
struct YtDlpEntryItem {
    id: Option<String>,
    title: Option<String>,
    url: Option<String>,
    thumbnail: Option<String>,
    ext: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    filesize: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct YtDlpSubEntry {
    ext: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct YtDlpFormatEntry {
    format_id: Option<String>,
    format_note: Option<String>,
    ext: Option<String>,
    url: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    dynamic_range: Option<String>,
    vcodec: Option<String>,
    acodec: Option<String>,
    tbr: Option<f64>,
    abr: Option<f64>,
    filesize: Option<u64>,
    filesize_approx: Option<u64>,
    audio_channels: Option<u32>,
    language: Option<String>,
    protocol: Option<String>,
    #[serde(default)]
    http_headers: HashMap<String, String>,
}

/// Builds safe, strictly typed `yt-dlp` inspection arguments (never accepts raw CLI flags from browser).
pub fn build_inspect_args(
    url: &ValidatedMediaUrl,
    config: &AppConfig,
    deno_bin: Option<&Path>,
) -> Vec<String> {
    let mut args = vec![
        "--ignore-config".to_string(),
        "--no-exec".to_string(),
        "--no-warnings".to_string(),
        "--no-playlist".to_string(),
        "--skip-download".to_string(),
        "--socket-timeout".to_string(),
        "15".to_string(),
        "--dump-single-json".to_string(),
    ];

    append_optional_runtime_and_cookies(&mut args, config, deno_bin);
    args.push("--".to_string());
    args.push(url.normalized.to_string());
    args
}

/// Builds safe, strictly typed `yt-dlp` download arguments using enums and numeric limits only.
pub fn build_download_args(
    url: &ValidatedMediaUrl,
    prefs: &DownloadPreferences,
    config: &AppConfig,
    staging_dir: &Path,
    ffmpeg_bin: Option<&Path>,
    deno_bin: Option<&Path>,
) -> Vec<String> {
    let mut args = vec![
        "--ignore-config".to_string(),
        "--no-exec".to_string(),
        "--no-playlist".to_string(),
        "--newline".to_string(),
        "--progress".to_string(),
        "--progress-template".to_string(),
        "download:SDL_PROG|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".to_string(),
        "--paths".to_string(),
        staging_dir.to_string_lossy().to_string(),
        "--output".to_string(),
        "%(id)s_%(autonumber)s.%(ext)s".to_string(),
    ];

    if let Some(ff) = ffmpeg_bin {
        args.push("--ffmpeg-location".to_string());
        args.push(ff.to_string_lossy().to_string());
    }

    append_optional_runtime_and_cookies(&mut args, config, deno_bin);

    // Speed limit (prefer task preference, fallback to global queue config)
    if let Some(kbps) = prefs
        .speed_limit_kbps
        .or(config.queue.global_speed_limit_kbps)
        && kbps > 0
    {
        args.push("--limit-rate".to_string());
        args.push(format!("{}K", kbps.clamp(16, 10_000_000)));
    }

    let format_selector = build_format_selector(prefs);
    args.push("-f".to_string());
    args.push(format_selector);

    // Format sorting preferences:
    // When `max_height` is explicitly requested, `res:{h}` MUST precede `quality` so YouTube's
    // internal `quality` rank cannot override the chosen resolution cap and force 4K/max.
    let mut sort_keys: Vec<String> = Vec::new();
    if !matches!(prefs.mode, DownloadMode::Audio) {
        match prefs.max_height {
            Some(h) if h > 0 => {
                sort_keys.push(format!("res:{h}"));
                if let Some(fps) = prefs.max_fps
                    && fps > 0
                {
                    sort_keys.push(format!("fps:{fps}"));
                } else {
                    sort_keys.push("fps".into());
                }
                sort_keys.push("quality".into());
            }
            _ => {
                sort_keys.push("quality".into());
                sort_keys.push("res".into());
                if let Some(fps) = prefs.max_fps
                    && fps > 0
                {
                    sort_keys.push(format!("fps:{fps}"));
                } else {
                    sort_keys.push("fps".into());
                }
            }
        }
    } else {
        sort_keys.push("quality".into());
    }
    match prefs.video_codec {
        VideoCodecPref::Auto => {}
        VideoCodecPref::H264 => sort_keys.push("vcodec:h264".into()),
        VideoCodecPref::Hevc => sort_keys.push("vcodec:h265".into()),
        VideoCodecPref::Av1 => sort_keys.push("vcodec:av01".into()),
        VideoCodecPref::Vp9 => sort_keys.push("vcodec:vp9".into()),
    }
    match prefs.dynamic_range {
        DynamicRangePref::Auto => {
            if !matches!(prefs.mode, DownloadMode::Audio) {
                sort_keys.push("hdr".into());
            }
        }
        DynamicRangePref::Hdr => sort_keys.push("hdr".into()),
        DynamicRangePref::Sdr => sort_keys.push("+hdr".into()),
    }
    sort_keys.push("br".into());
    args.push("-S".to_string());
    args.push(sort_keys.join(","));

    match prefs.mode {
        DownloadMode::Audio => {
            args.push("--extract-audio".to_string());
            if let Some(ext) = prefs.audio_format.as_ext() {
                args.push("--audio-format".to_string());
                args.push(ext.to_string());
            } else {
                args.push("--audio-format".to_string());
                args.push("best".to_string());
            }
            if let Some(kbps) = prefs.audio_bitrate_kbps
                && !matches!(
                    prefs.audio_format,
                    AudioFormat::Original | AudioFormat::Flac | AudioFormat::Wav
                )
            {
                args.push("--audio-quality".to_string());
                args.push(format!("{}K", kbps.clamp(32, 320)));
            }
        }
        DownloadMode::Auto | DownloadMode::Video | DownloadMode::VideoMute => {
            if let Some(container_ext) = prefs.video_container.as_ext() {
                match prefs.transform_mode {
                    TransformMode::Reencode => {
                        args.push("--recode-video".to_string());
                        args.push(container_ext.to_string());
                    }
                    TransformMode::Original | TransformMode::LosslessRemux => {
                        args.push("--merge-output-format".to_string());
                        args.push(container_ext.to_string());
                        args.push("--remux-video".to_string());
                        args.push(container_ext.to_string());
                    }
                }
            }
        }
        DownloadMode::Image | DownloadMode::Gallery => {}
    }

    if prefs.preserve_metadata {
        args.push("--embed-metadata".to_string());
    }
    if prefs.embed_thumbnail {
        args.push("--embed-thumbnail".to_string());
    }
    if prefs.embed_subtitles {
        args.push("--embed-subs".to_string());
        if !prefs.subtitle_langs.is_empty() {
            let safe_langs: Vec<String> = prefs
                .subtitle_langs
                .iter()
                .filter(|l| {
                    !l.is_empty()
                        && l.len() <= 16
                        && l.chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                })
                .cloned()
                .collect();
            if !safe_langs.is_empty() {
                args.push("--sub-langs".to_string());
                args.push(safe_langs.join(","));
            }
        }
    }

    args.push("--".to_string());
    args.push(url.normalized.to_string());
    args
}

fn build_format_selector(prefs: &DownloadPreferences) -> String {
    if let Some(ref fid) = prefs.format_id {
        let trimmed = fid.trim();
        // Strictly validate format_id: reject leading '-' and allow only safe yt-dlp format tokens
        if !trimmed.is_empty()
            && trimmed.len() <= 64
            && !trimmed.starts_with('-')
            && trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '_')
        {
            if trimmed.contains('+')
                || matches!(prefs.mode, DownloadMode::Audio | DownloadMode::VideoMute)
            {
                return trimmed.to_string();
            }
            return format!("{trimmed}+bestaudio/{trimmed}");
        }
    }

    let fps_filter = match prefs.max_fps {
        Some(fps) if fps > 0 => format!("[fps<={fps}]"),
        _ => String::new(),
    };

    match prefs.mode {
        DownloadMode::Audio => {
            if let Some(ref lang) = prefs.audio_language
                && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return format!("bestaudio[language={lang}]/bestaudio/best");
            }
            "bestaudio/best".into()
        }
        DownloadMode::VideoMute => {
            if let Some(h) = prefs.max_height
                && h > 0
            {
                // +16px macroblock padding tolerance (e.g. 1088 -> 1080); aspect_ratio splits
                // landscape/square (`height<=cap`) and vertical Shorts/Reels (`width<=cap`) cleanly.
                let cap = h.saturating_add(16);
                return format!(
                    "bestvideo*[aspect_ratio>=1][height<={cap}]{fps_filter}[format_id!*=download][format_note!*=watermark]/bestvideo*[aspect_ratio<1][width<={cap}]{fps_filter}[format_id!*=download][format_note!*=watermark]/bestvideo*[height<={cap}]{fps_filter}[format_id!*=download][format_note!*=watermark]/best[height<={cap}]/best[width<={cap}]"
                );
            }
            format!(
                "bestvideo*{fps_filter}[format_id!*=download][format_note!*=watermark]/best{fps_filter}[format_id!*=download][format_note!*=watermark]/bestvideo*/best"
            )
        }
        _ => {
            if let Some(h) = prefs.max_height
                && h > 0
            {
                let cap = h.saturating_add(16);
                return format!(
                    "bestvideo*[aspect_ratio>=1][height<={cap}]{fps_filter}[format_id!*=download][format_note!*=watermark]+bestaudio/bestvideo*[aspect_ratio<1][width<={cap}]{fps_filter}[format_id!*=download][format_note!*=watermark]+bestaudio/bestvideo*[height<={cap}]{fps_filter}[format_id!*=download][format_note!*=watermark]+bestaudio/best[height<={cap}]/best[width<={cap}]"
                );
            }
            format!(
                "bestvideo*{fps_filter}[format_id!*=download][format_note!*=watermark]+bestaudio/best{fps_filter}[format_id!*=download][format_note!*=watermark]/bestvideo*+bestaudio/best"
            )
        }
    }
}

fn append_optional_runtime_and_cookies(
    args: &mut Vec<String>,
    config: &AppConfig,
    deno_bin: Option<&Path>,
) {
    if let Some(deno) = deno_bin {
        args.push("--js-runtimes".to_string());
        args.push(format!("deno:{}", deno.to_string_lossy()));
    }

    match config.auth.cookie_policy {
        CookiePolicy::None => {}
        CookiePolicy::BrowserProfile => {
            if let Some(browser) = config.auth.browser_source {
                let mut spec = browser.as_ytdlp_arg().to_string();
                if let Some(ref profile) = config.auth.browser_profile_name {
                    let clean_prof: String = profile
                        .chars()
                        .filter(|c| {
                            c.is_ascii_alphanumeric()
                                || *c == ' '
                                || *c == '-'
                                || *c == '_'
                                || *c == '.'
                        })
                        .collect();
                    if !clean_prof.is_empty() {
                        spec.push(':');
                        spec.push_str(&clean_prof);
                    }
                }
                args.push("--cookies-from-browser".to_string());
                args.push(spec);
            }
        }
        CookiePolicy::CookieFile => {
            if let Some(ref path_str) = config.auth.cookie_file_path {
                let p = Path::new(path_str);
                if p.is_file() {
                    args.push("--cookies".to_string());
                    args.push(p.to_string_lossy().to_string());
                }
            }
        }
    }
}

/// Parses a structured `SDL_PROG|downloaded|total|estimate|speed|eta` line emitted by yt-dlp.
pub fn parse_ytdlp_progress_line(line: &str, elapsed_seconds: u64) -> Option<TaskProgress> {
    let payload = line.trim().strip_prefix("SDL_PROG|")?;
    let parts: Vec<&str> = payload.split('|').collect();
    if parts.len() < 5 {
        return None;
    }

    let downloaded_bytes = parse_opt_u64(parts[0]).unwrap_or(0);
    let total_bytes = parse_opt_u64(parts[1]).or_else(|| parse_opt_u64(parts[2]));
    let speed_bps = parse_opt_f64(parts[3]).map(|v| v.max(0.0) as u64);
    let eta_seconds = parse_opt_f64(parts[4]).map(|v| v.max(0.0) as u64);

    let percent = if let Some(total) = total_bytes
        && total > 0
    {
        ((downloaded_bytes as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    Some(TaskProgress {
        percent: (percent * 10.0).round() / 10.0,
        speed_bps,
        downloaded_bytes,
        total_bytes,
        eta_seconds,
        elapsed_seconds,
        stage_label: "Downloading media stream".into(),
        current_item: 1,
        total_items: 1,
    })
}

fn parse_opt_u64(s: &str) -> Option<u64> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed == "NA" || trimmed == "None" {
        return None;
    }
    trimmed
        .parse::<u64>()
        .ok()
        .or_else(|| trimmed.parse::<f64>().ok().map(|f| f.max(0.0) as u64))
}

fn parse_opt_f64(s: &str) -> Option<f64> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed == "NA" || trimmed == "None" {
        return None;
    }
    trimmed.parse::<f64>().ok()
}

#[async_trait]
impl DownloadEngine for YtDlpEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::YtDlp
    }

    async fn inspect(
        &self,
        url: &ValidatedMediaUrl,
        config: &AppConfig,
    ) -> Result<MediaInspection, SocialDlError> {
        let ytdlp_bin = self.deps.resolve_binary_path("yt-dlp", config).await?;
        let deno_bin = self.deps.resolve_binary_path("deno", config).await.ok();
        let args = build_inspect_args(url, config, deno_bin.as_deref());

        let mut cmd = Command::new(&ytdlp_bin);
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

        let output = tokio::time::timeout(Duration::from_secs(45), cmd.output())
            .await
            .map_err(|_| SocialDlError::Timeout {
                component: "yt-dlp Media Inspector".into(),
                seconds: 45,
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
                tool: "yt-dlp".into(),
                reason: stderr,
                retryable: true,
            });
        }

        let dump: YtDlpJsonDump =
            serde_json::from_slice(&output.stdout).map_err(|e| SocialDlError::EngineExecution {
                tool: "yt-dlp".into(),
                reason: format!("Failed decoding metadata JSON: {e}"),
                retryable: false,
            })?;

        Ok(map_ytdlp_dump_to_inspection(url, dump))
    }

    async fn download(
        &self,
        ctx: EngineDownloadContext,
        config: &AppConfig,
    ) -> Result<EngineDownloadResult, SocialDlError> {
        let ytdlp_bin = self.deps.resolve_binary_path("yt-dlp", config).await?;
        let ffmpeg_bin = self.deps.resolve_binary_path("ffmpeg", config).await.ok();
        let ffprobe_bin = self.deps.resolve_binary_path("ffprobe", config).await.ok();
        let deno_bin = self.deps.resolve_binary_path("deno", config).await.ok();

        std::fs::create_dir_all(&ctx.staging_dir)?;

        // Inspect metadata first so we get accurate title/author/id/direct_url for safe file naming
        (ctx.on_progress)(
            TaskState::Inspecting,
            TaskProgress {
                stage_label: "Inspecting media streams".into(),
                ..TaskProgress::default()
            },
        );
        let inspection = self.inspect(&ctx.url, config).await.ok();

        (ctx.on_progress)(
            TaskState::Preparing,
            TaskProgress {
                stage_label: "Preparing download pipeline".into(),
                ..TaskProgress::default()
            },
        );

        let args = build_download_args(
            &ctx.url,
            &ctx.preferences,
            config,
            &ctx.staging_dir,
            ffmpeg_bin.as_deref(),
            deno_bin.as_deref(),
        );

        let mut cmd = Command::new(&ytdlp_bin);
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
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| SocialDlError::EngineExecution {
                tool: "yt-dlp".into(),
                reason: "Failed capturing yt-dlp stdout".into(),
                retryable: true,
            })?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| SocialDlError::EngineExecution {
                tool: "yt-dlp".into(),
                reason: "Failed capturing yt-dlp stderr".into(),
                retryable: true,
            })?;

        let stderr_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            let mut lines = Vec::new();
            while let Ok(Some(line)) = reader.next_line().await {
                if lines.len() < 40 {
                    lines.push(line);
                }
            }
            lines.join("\n")
        });

        let started_at = Instant::now();
        let mut stdout_lines = BufReader::new(stdout).lines();
        let mut cancel_rx = ctx.cancel_rx.clone();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(ctx.timeout_seconds);

        loop {
            tokio::select! {
                _ = cancel_rx.changed() => {
                    if *cancel_rx.borrow() {
                        terminate_child_tree(&mut child).await;
                        let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                        return Err(SocialDlError::Validation("Task cancelled by user".into()));
                    }
                }
                _ = tokio::time::sleep_until(deadline) => {
                    terminate_child_tree(&mut child).await;
                    let _ = std::fs::remove_dir_all(&ctx.staging_dir);
                    return Err(SocialDlError::Timeout {
                        component: "yt-dlp Downloader".into(),
                        seconds: ctx.timeout_seconds,
                    });
                }
                line_res = stdout_lines.next_line() => {
                    match line_res {
                        Ok(Some(line)) => {
                            let elapsed = started_at.elapsed().as_secs();
                            if let Some(prog) = parse_ytdlp_progress_line(&line, elapsed) {
                                (ctx.on_progress)(TaskState::Downloading, prog);
                            } else if line.contains("[Merger]") || line.contains("[VideoRemuxer]") {
                                (ctx.on_progress)(
                                    TaskState::Processing,
                                    TaskProgress {
                                        percent: 98.0,
                                        elapsed_seconds: elapsed,
                                        stage_label: "Merging & remuxing streams via FFmpeg".into(),
                                        ..TaskProgress::default()
                                    },
                                );
                            } else if line.contains("[ExtractAudio]") || line.contains("[VideoConvertor]") {
                                (ctx.on_progress)(
                                    TaskState::Converting,
                                    TaskProgress {
                                        percent: 98.0,
                                        elapsed_seconds: elapsed,
                                        stage_label: "Converting media format via FFmpeg".into(),
                                        ..TaskProgress::default()
                                    },
                                );
                            }
                        }
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
            }
        }

        let status = child.wait().await?;
        let stderr_text = stderr_task.await.unwrap_or_default();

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
                tool: "yt-dlp".into(),
                reason: clean_err,
                retryable: true,
            });
        }

        (ctx.on_progress)(
            TaskState::Finalizing,
            TaskProgress {
                percent: 99.0,
                elapsed_seconds: started_at.elapsed().as_secs(),
                stage_label: "Verifying integrity & organizing files".into(),
                ..TaskProgress::default()
            },
        );

        let staged_files = collect_final_staged_files(&ctx.staging_dir)?;
        if staged_files.is_empty() {
            let _ = std::fs::remove_dir_all(&ctx.staging_dir);
            return Err(SocialDlError::EngineExecution {
                tool: "yt-dlp".into(),
                reason: "No media output file produced in staging directory".into(),
                retryable: true,
            });
        }

        let title = inspection
            .as_ref()
            .map(|i| i.title.clone())
            .unwrap_or_else(|| "SocialDL Media".into());
        let author = inspection.as_ref().and_then(|i| i.author.clone());
        let media_id = inspection
            .as_ref()
            .and_then(|i| i.id.clone())
            .unwrap_or_else(|| ctx.task_id.chars().take(8).collect());
        let date_str = inspection
            .as_ref()
            .and_then(|i| i.upload_date.clone())
            .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());

        let mut final_files = Vec::with_capacity(staged_files.len());
        let mut first_probe = None;

        for (idx, staged) in staged_files.iter().enumerate() {
            let ext = staged
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("mp4")
                .to_string();

            let probe = if let Some(ref fp) = ffprobe_bin {
                FfprobeEngine::probe_file(fp, staged).await.ok()
            } else {
                None
            };
            let resolution = probe
                .as_ref()
                .and_then(|p| match (p.width, p.height) {
                    (Some(w), Some(h)) if w > 0 && h > 0 => Some(format!("{}p", w.min(h))),
                    (_, Some(h)) if h > 0 => Some(format!("{h}p")),
                    _ => None,
                })
                .unwrap_or_else(|| "orig".into());

            if first_probe.is_none() {
                first_probe = probe;
            }

            let media_type_folder = match ctx.preferences.mode {
                DownloadMode::Audio => "Audio",
                DownloadMode::Image | DownloadMode::Gallery => "Images",
                _ => "Videos",
            };

            let mut vars = HashMap::new();
            vars.insert("platform", ctx.url.platform.name.to_string());
            vars.insert(
                "author",
                author.clone().unwrap_or_else(|| "unknown".to_string()),
            );
            vars.insert("title", title.clone());
            vars.insert("id", media_id.clone());
            vars.insert("date", date_str.clone());
            vars.insert("resolution", resolution);
            vars.insert("ext", ext.clone());
            vars.insert("media_type", media_type_folder.to_string());
            vars.insert("index", (idx + 1).to_string());

            let fname_tpl = if staged_files.len() > 1 && !ctx.filename_template.contains("{index}")
            {
                format!("{} ({}).{}", ctx.filename_template, idx + 1, ext)
            } else if ctx.filename_template.ends_with(".{ext}") {
                ctx.filename_template.clone()
            } else {
                format!("{}.{}", ctx.filename_template, ext)
            };

            let dest_path = resolve_safe_output_path(
                &ctx.final_base_dir,
                &ctx.subdir_template,
                &fname_tpl,
                &vars,
            )?;

            if let Some(parent) = dest_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            move_or_copy_file(staged, &dest_path)?;
            final_files.push(dest_path);
        }

        let _ = std::fs::remove_dir_all(&ctx.staging_dir);

        Ok(EngineDownloadResult {
            engine_used: EngineKind::YtDlp,
            title: Some(title),
            author,
            thumbnail_url: inspection.as_ref().and_then(|i| i.thumbnail_url.clone()),
            resolved_direct_url: inspection
                .as_ref()
                .and_then(|i| i.direct_urls.first().map(|d| d.url.clone())),
            output_files: final_files,
            probe_summary: first_probe,
        })
    }
}

fn map_ytdlp_dump_to_inspection(url: &ValidatedMediaUrl, dump: YtDlpJsonDump) -> MediaInspection {
    let mut resolutions = BTreeSet::new();
    let mut languages = BTreeSet::new();
    let mut formats = Vec::new();
    let mut direct_urls = Vec::new();

    for f in &dump.formats {
        let Some(ref fid) = f.format_id else {
            continue;
        };
        let ext = f.ext.clone().unwrap_or_else(|| "bin".into());
        if ext == "mhtml" {
            continue; // skip storyboard sprite sheets
        }

        let vcodec = normalize_codec(f.vcodec.as_deref());
        let acodec = normalize_codec(f.acodec.as_deref());
        let has_video = vcodec.is_some();
        let has_audio = acodec.is_some();
        if !has_video && !has_audio {
            continue;
        }

        let short_side = match (f.width, f.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => Some(w.min(h)),
            (_, Some(h)) if h > 0 => Some(h),
            (Some(w), None) if w > 0 => Some(w),
            _ => None,
        };

        if let Some(res_dim) = short_side {
            resolutions.insert(res_dim);
        }
        if let Some(ref lang) = f.language
            && !lang.is_empty()
        {
            languages.insert(lang.clone());
        }

        let hdr = f
            .dynamic_range
            .as_deref()
            .map(|dr| dr != "SDR" && !dr.is_empty())
            .unwrap_or(false);

        let (filesize_bytes, is_estimated_size) = match (f.filesize, f.filesize_approx) {
            (Some(exact), _) => (Some(exact), false),
            (None, Some(approx)) => (Some(approx), true),
            (None, None) => (None, false),
        };

        let resolution_label = match (f.width, f.height, short_side) {
            (Some(w), Some(h), Some(s)) if h > w => Some(format!("{s}p ({w}x{h})")),
            (_, _, Some(s)) => Some(format!("{s}p")),
            _ => None,
        };

        let label = build_human_format_label(
            resolution_label.as_deref(),
            f.format_note.as_deref(),
            &ext,
            vcodec.as_deref(),
            acodec.as_deref(),
            f.fps,
            hdr,
        );

        let is_manifest_stream = matches!(
            f.protocol.as_deref(),
            Some("m3u8" | "m3u8_native" | "http_dash_segments")
        );

        if let Some(ref stream_url) = f.url
            && stream_url.starts_with("https://")
            && !is_manifest_stream
        {
            let requires_headers = f.http_headers.keys().any(|k| {
                k.eq_ignore_ascii_case("cookie") || k.eq_ignore_ascii_case("authorization")
            });

            direct_urls.push(DirectMediaUrl {
                id: fid.clone(),
                label: label.clone(),
                url: stream_url.clone(),
                media_kind: if has_video {
                    MediaKind::Video
                } else {
                    MediaKind::Audio
                },
                container: Some(ext.clone()),
                resolution: resolution_label.clone(),
                vcodec: vcodec.clone(),
                acodec: acodec.clone(),
                filesize_bytes,
                is_estimated_size,
                has_audio,
                has_video,
                requires_muxing: has_video && !has_audio,
                requires_session_headers: requires_headers,
            });
        }

        formats.push(MediaFormatOption {
            format_id: fid.clone(),
            label,
            ext,
            width: f.width,
            height: f.height,
            resolution_label,
            fps: f.fps,
            hdr,
            vcodec,
            acodec,
            bitrate_kbps: f.tbr.or(f.abr),
            filesize_bytes,
            is_estimated_size,
            audio_channels: f.audio_channels,
            language: f.language.clone(),
            has_video,
            has_audio,
            transform_mode: if has_video && !has_audio {
                TransformMode::LosslessRemux
            } else {
                TransformMode::Original
            },
            direct_url: f.url.clone(),
        });
    }

    // Fallback single direct URL if top-level `url` is populated and `formats` was empty
    if direct_urls.is_empty()
        && let Some(ref top_url) = dump.url
        && top_url.starts_with("https://")
    {
        direct_urls.push(DirectMediaUrl {
            id: "original".into(),
            label: "Original Direct Stream".into(),
            url: top_url.clone(),
            media_kind: MediaKind::Video,
            container: dump.ext.clone(),
            resolution: None,
            vcodec: None,
            acodec: None,
            filesize_bytes: None,
            is_estimated_size: false,
            has_audio: true,
            has_video: true,
            requires_muxing: false,
            requires_session_headers: false,
        });
    }

    // Sort formats: clean non-watermarked first, then highest pixel resolution, bitrate, and FPS
    formats.sort_by(|a, b| {
        let wm_a = a.format_id.eq_ignore_ascii_case("download")
            || a.label.to_ascii_lowercase().contains("watermark");
        let wm_b = b.format_id.eq_ignore_ascii_case("download")
            || b.label.to_ascii_lowercase().contains("watermark");
        let area_a = (a.width.unwrap_or(0) as u64) * (a.height.unwrap_or(0) as u64);
        let area_b = (b.width.unwrap_or(0) as u64) * (b.height.unwrap_or(0) as u64);
        (wm_a as u8)
            .cmp(&(wm_b as u8))
            .then_with(|| area_b.cmp(&area_a))
            .then_with(|| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)))
            .then_with(|| {
                b.bitrate_kbps
                    .unwrap_or(0.0)
                    .partial_cmp(&a.bitrate_kbps.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                b.fps
                    .unwrap_or(0.0)
                    .partial_cmp(&a.fps.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| (b.has_audio as u8).cmp(&(a.has_audio as u8)))
    });

    // Sort direct_urls so progressive (video+audio) high-res comes first (like Cobalt / TikWM)
    direct_urls.sort_by(|a, b| {
        ((b.has_video && b.has_audio) as u8)
            .cmp(&((a.has_video && a.has_audio) as u8))
            .then_with(|| {
                b.filesize_bytes
                    .unwrap_or(0)
                    .cmp(&a.filesize_bytes.unwrap_or(0))
            })
    });

    let mut subtitles = Vec::new();
    for (lang, tracks) in &dump.subtitles {
        let name = tracks.iter().find_map(|t| t.name.clone());
        let exts: Vec<String> = tracks.iter().filter_map(|t| t.ext.clone()).collect();
        subtitles.push(SubtitleTrack {
            lang: lang.clone(),
            name,
            is_auto_generated: false,
            formats: exts,
        });
    }
    for (lang, tracks) in &dump.automatic_captions {
        if dump.subtitles.contains_key(lang) {
            continue;
        }
        let name = tracks.iter().find_map(|t| t.name.clone());
        let exts: Vec<String> = tracks.iter().filter_map(|t| t.ext.clone()).collect();
        subtitles.push(SubtitleTrack {
            lang: lang.clone(),
            name,
            is_auto_generated: true,
            formats: exts,
        });
    }

    let gallery_items: Vec<socialdl_core::models::GalleryItem> = dump
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| socialdl_core::models::GalleryItem {
            index: i + 1,
            id: e.id.clone(),
            title: e.title.clone(),
            media_kind: MediaKind::Video,
            width: e.width,
            height: e.height,
            ext: e.ext.clone(),
            thumbnail_url: e.thumbnail.clone(),
            original_url: e.url.clone(),
            filesize_bytes: e.filesize,
        })
        .collect();

    let available_resolutions: Vec<u32> = resolutions.into_iter().rev().collect();
    let quality_options = extract_quality_options(&formats);
    let author = dump.uploader.or(dump.channel);
    let canonical_url = dump
        .webpage_url
        .as_deref()
        .and_then(|u| socialdl_core::platforms::PlatformRegistry::validate_url(u).ok())
        .map(|v| v.canonical)
        .unwrap_or_else(|| url.canonical.clone());

    MediaInspection {
        source_url: url.original.clone(),
        canonical_url,
        platform_id: url.platform.id.to_string(),
        platform_name: url.platform.name.to_string(),
        engine_used: EngineKind::YtDlp,
        id: dump.id,
        title: dump.title.unwrap_or_else(|| "Untitled Media".into()),
        author,
        upload_date: format_ytdlp_date(dump.upload_date.as_deref()),
        duration_seconds: dump.duration,
        thumbnail_url: dump.thumbnail,
        is_gallery: gallery_items.len() > 1,
        file_count: gallery_items.len().max(1),
        image_count: 0,
        available_resolutions,
        quality_options,
        formats,
        direct_urls,
        gallery_items,
        subtitles,
        languages: languages.into_iter().collect(),
        inspected_at: Utc::now(),
    }
}

const STANDARD_QUALITY_TIERS: &[u32] = &[2160, 1440, 1080, 720, 480, 360, 240, 144];

fn match_standard_quality_tier(short_side: u32) -> Option<u32> {
    // Allow +/-16px tolerance for encoder macroblock alignment (e.g. 1088 -> 1080)
    STANDARD_QUALITY_TIERS
        .iter()
        .copied()
        .find(|&tier| short_side.abs_diff(tier) <= 16)
}

/// Curates real, supported video quality presets capped to the standard YouTube tier ladder
/// (`2160p60 4K`, `1440p60 HD`, `1080p60 HD`, `720p60`, `480p`, `360p`, `240p`, `144p`),
/// surfacing 60fps only when the media actually provides >=48fps streams, omitting unavailable tiers,
/// and falling back to exact native dimensions (`WxH`) when media uses non-standard dimensions.
pub fn extract_quality_options(formats: &[MediaFormatOption]) -> Vec<QualityPresetOption> {
    let mut by_tier: BTreeMap<u32, (u8, u64, QualityPresetOption)> = BTreeMap::new();
    let mut non_standard_fallback: Option<(u64, QualityPresetOption)> = None;

    for f in formats {
        if !f.has_video {
            continue;
        }
        let is_watermark = f.format_id.eq_ignore_ascii_case("download")
            || f.label.to_ascii_lowercase().contains("watermark");
        if is_watermark {
            continue;
        }

        let short_side = match (f.width, f.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => w.min(h),
            (_, Some(h)) if h > 0 => h,
            (Some(w), None) if w > 0 => w,
            _ => continue,
        };

        // Cap presets to 2160p (4K) max tier
        if short_side > 2176 {
            continue;
        }

        let raw_fps = f.fps.unwrap_or(0.0);
        let rounded_fps = if raw_fps > 0.0 {
            Some(raw_fps.round() as u32)
        } else {
            None
        };
        let bitrate = f.bitrate_kbps.unwrap_or(0.0).max(0.0) as u64;

        if let Some(tier) = match_standard_quality_tier(short_side) {
            let is_high_fps = tier >= 720 && raw_fps >= 48.0;
            let label = if is_high_fps {
                format!("{tier}p{}", rounded_fps.unwrap_or(60))
            } else {
                format!("{tier}p")
            };
            let badge = match tier {
                2160 => Some("4K".to_string()),
                1440 | 1080 => Some("HD".to_string()),
                _ => None,
            };

            let vc = f.vcodec.as_deref().unwrap_or("");
            let codec_rank: u8 = if vc.starts_with("avc1") || vc.starts_with("h264") {
                3
            } else if vc.starts_with("vp9") || vc.starts_with("vp09") {
                2
            } else {
                1
            };
            let priority: u8 = (if is_high_fps { 10 } else { 0 }) + codec_rank;

            let option = QualityPresetOption {
                format_id: f.format_id.clone(),
                tier: Some(tier),
                width: f.width,
                height: f.height,
                fps: rounded_fps,
                label,
                badge,
                ext: f.ext.clone(),
                has_audio: f.has_audio,
                filesize_bytes: f.filesize_bytes,
                is_estimated_size: f.is_estimated_size,
            };

            let should_replace = match by_tier.get(&tier) {
                None => true,
                Some((prev_prio, prev_br, _)) => (priority, bitrate) > (*prev_prio, *prev_br),
            };
            if should_replace {
                by_tier.insert(tier, (priority, bitrate, option));
            }
        } else {
            let label = match (f.width, f.height) {
                (Some(w), Some(h)) => format!("{w}x{h}"),
                _ => format!("{short_side}p"),
            };
            let option = QualityPresetOption {
                format_id: f.format_id.clone(),
                tier: None,
                width: f.width,
                height: f.height,
                fps: rounded_fps,
                label,
                badge: None,
                ext: f.ext.clone(),
                has_audio: f.has_audio,
                filesize_bytes: f.filesize_bytes,
                is_estimated_size: f.is_estimated_size,
            };
            if non_standard_fallback
                .as_ref()
                .is_none_or(|(prev_br, _)| bitrate > *prev_br)
            {
                non_standard_fallback = Some((bitrate, option));
            }
        }
    }

    if !by_tier.is_empty() {
        by_tier.into_values().rev().map(|(_, _, opt)| opt).collect()
    } else {
        non_standard_fallback.into_iter().map(|(_, opt)| opt).collect()
    }
}

fn normalize_codec(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.is_empty() || s == "none" {
        None
    } else {
        Some(s.to_string())
    }
}

fn build_human_format_label(
    res: Option<&str>,
    note: Option<&str>,
    ext: &str,
    vcodec: Option<&str>,
    acodec: Option<&str>,
    fps: Option<f64>,
    hdr: bool,
) -> String {
    let mut parts = Vec::new();
    if let Some(r) = res {
        parts.push(r.to_string());
    } else if vcodec.is_none() && acodec.is_some() {
        parts.push("Audio Only".to_string());
    }
    if let Some(f) = fps
        && f > 31.0
    {
        parts.push(format!("{}fps", f.round() as u32));
    }
    if hdr {
        parts.push("HDR".to_string());
    }
    parts.push(ext.to_ascii_uppercase());
    if let Some(vc) = vcodec {
        let short_vc = vc.split('.').next().unwrap_or(vc);
        parts.push(short_vc.to_string());
    }
    if let Some(ac) = acodec {
        let short_ac = ac.split('.').next().unwrap_or(ac);
        parts.push(short_ac.to_string());
    } else if vcodec.is_some() {
        parts.push("video-only (remux w/ audio)".to_string());
    }
    if parts.is_empty()
        && let Some(n) = note
    {
        return n.to_string();
    }
    parts.join(" · ")
}

fn format_ytdlp_date(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        Some(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]))
    } else if !s.is_empty() {
        Some(s.to_string())
    } else {
        None
    }
}

pub fn collect_final_staged_files(dir: &Path) -> Result<Vec<PathBuf>, SocialDlError> {
    let mut files = Vec::new();
    if !dir.exists() {
        return Ok(files);
    }
    collect_recursive(dir, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_recursive(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), SocialDlError> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            collect_recursive(&p, out)?;
        } else {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.ends_with(".part") || name.ends_with(".ytdl") || name.ends_with(".temp") {
                continue;
            }
            out.push(p);
        }
    }
    Ok(())
}

pub fn move_or_copy_file(src: &Path, dst: &Path) -> Result<(), SocialDlError> {
    if std::fs::rename(src, dst).is_err() {
        std::fs::copy(src, dst)?;
        let _ = std::fs::remove_file(src);
    }
    Ok(())
}

pub fn sanitize_stderr(raw: &str) -> String {
    // Strip any accidental raw HTTP Cookie header values from stderr messages before returning or storing
    let last_err = raw
        .lines()
        .rev()
        .find(|l| l.contains("ERROR:") || !l.trim().is_empty())
        .unwrap_or("External extractor exited with error")
        .trim();

    let lower = last_err.to_ascii_lowercase();
    if (lower.contains("set-cookie:") || lower.contains("cookie:")) && last_err.contains('=') {
        "Authentication/cookie error returned by extractor (sensitive cookie details redacted)"
            .into()
    } else {
        last_err.chars().take(400).collect()
    }
}

pub fn looks_like_auth_error(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("sign in")
        || lower.contains("log in for access")
        || lower.contains("comfortable for some audiences")
        || lower.contains("login required")
        || lower.contains("cookies")
        || lower.contains("private video")
        || lower.contains("members-only")
        || lower.contains("nsfw")
        || lower.contains("age-restricted")
}
