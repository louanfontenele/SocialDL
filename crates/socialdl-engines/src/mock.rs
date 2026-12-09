use crate::traits::{DownloadEngine, EngineDownloadContext, EngineDownloadResult};
use async_trait::async_trait;
use chrono::Utc;
use socialdl_core::config::AppConfig;
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    DirectMediaUrl, EngineKind, MediaFormatOption, MediaInspection, MediaKind, QualityPresetOption,
    TaskProgress, TaskState, TransformMode,
};
use socialdl_core::platforms::ValidatedMediaUrl;
use socialdl_core::security::resolve_safe_output_path;
use std::collections::HashMap;
use std::time::Duration;

/// Simulated engine used EXCLUSIVELY in automated unit and integration tests.
/// Never registered or dispatched in production bridge runtime.
pub struct MockEngine {
    pub step_delay_ms: u64,
    pub simulate_failure: bool,
}

impl MockEngine {
    pub fn new(step_delay_ms: u64, simulate_failure: bool) -> Self {
        Self {
            step_delay_ms,
            simulate_failure,
        }
    }
}

#[async_trait]
impl DownloadEngine for MockEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::Mock
    }

    async fn inspect(
        &self,
        url: &ValidatedMediaUrl,
        _config: &AppConfig,
    ) -> Result<MediaInspection, SocialDlError> {
        Ok(MediaInspection {
            source_url: url.original.clone(),
            canonical_url: url.canonical.clone(),
            platform_id: url.platform.id.to_string(),
            platform_name: url.platform.name.to_string(),
            engine_used: EngineKind::Mock,
            id: Some("mock-123".into()),
            title: "Mock Test Media".into(),
            author: Some("SocialDL Test Suite".into()),
            upload_date: Some("2026-12-08".into()),
            duration_seconds: Some(12.5),
            thumbnail_url: None,
            is_gallery: false,
            file_count: 1,
            image_count: 0,
            available_resolutions: vec![1080, 720],
            quality_options: vec![QualityPresetOption {
                format_id: "137+140".into(),
                tier: Some(1080),
                width: Some(1920),
                height: Some(1080),
                fps: Some(30),
                label: "1080p".into(),
                badge: Some("HD".into()),
                ext: "mp4".into(),
                has_audio: true,
                filesize_bytes: Some(4_000_000),
                is_estimated_size: false,
            }],
            formats: vec![MediaFormatOption {
                format_id: "137+140".into(),
                label: "1080p · MP4 · avc1 · mp4a".into(),
                ext: "mp4".into(),
                width: Some(1920),
                height: Some(1080),
                resolution_label: Some("1080p".into()),
                fps: Some(30.0),
                hdr: false,
                vcodec: Some("avc1".into()),
                acodec: Some("mp4a".into()),
                bitrate_kbps: Some(2500.0),
                filesize_bytes: Some(4_000_000),
                is_estimated_size: false,
                audio_channels: Some(2),
                language: Some("en".into()),
                has_video: true,
                has_audio: true,
                transform_mode: TransformMode::Original,
                direct_url: Some("https://cdn.example.invalid/mock.mp4".into()),
            }],
            direct_urls: vec![DirectMediaUrl {
                id: "18".into(),
                label: "1080p · MP4".into(),
                url: "https://cdn.example.invalid/mock.mp4".into(),
                media_kind: MediaKind::Video,
                container: Some("mp4".into()),
                resolution: Some("1080p".into()),
                vcodec: Some("avc1".into()),
                acodec: Some("mp4a".into()),
                filesize_bytes: Some(4_000_000),
                is_estimated_size: false,
                has_audio: true,
                has_video: true,
                requires_muxing: false,
                requires_session_headers: false,
            }],
            gallery_items: Vec::new(),
            subtitles: Vec::new(),
            languages: vec!["en".into()],
            inspected_at: Utc::now(),
        })
    }

    async fn download(
        &self,
        ctx: EngineDownloadContext,
        _config: &AppConfig,
    ) -> Result<EngineDownloadResult, SocialDlError> {
        let mut cancel_rx = ctx.cancel_rx.clone();

        for step in [25u64, 50, 75, 100] {
            tokio::select! {
                _ = cancel_rx.changed() => {
                    if *cancel_rx.borrow() {
                        return Err(SocialDlError::Validation("Cancelled in mock engine".into()));
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(self.step_delay_ms)) => {}
            }

            if self.simulate_failure && step == 50 {
                return Err(SocialDlError::EngineExecution {
                    tool: "mock".into(),
                    reason: "Simulated transient network failure".into(),
                    retryable: true,
                });
            }

            (ctx.on_progress)(
                TaskState::Downloading,
                TaskProgress {
                    percent: step as f64,
                    speed_bps: Some(1_000_000),
                    downloaded_bytes: step * 1024,
                    total_bytes: Some(100 * 1024),
                    eta_seconds: Some(1),
                    elapsed_seconds: 1,
                    stage_label: format!("Mock downloading {step}%"),
                    current_item: 1,
                    total_items: 1,
                },
            );
        }

        let mut vars = HashMap::new();
        vars.insert("platform", ctx.url.platform.name.to_string());
        vars.insert("author", "TestSuite".to_string());
        vars.insert("title", "Mock Test Media".to_string());
        vars.insert("id", "mock123".to_string());
        vars.insert("date", "2026-12-08".to_string());
        vars.insert("resolution", "1080p".to_string());
        vars.insert("ext", "mp4".to_string());
        vars.insert("media_type", "Videos".to_string());
        vars.insert("index", "1".to_string());

        let dest = resolve_safe_output_path(
            &ctx.final_base_dir,
            &ctx.subdir_template,
            &format!("{}.mp4", ctx.filename_template),
            &vars,
        )?;

        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&dest, b"MOCK_MP4_PAYLOAD_FOR_AUTOMATED_TESTS")?;

        Ok(EngineDownloadResult {
            engine_used: EngineKind::Mock,
            title: Some("Mock Test Media".into()),
            author: Some("TestSuite".into()),
            thumbnail_url: None,
            resolved_direct_url: Some("https://cdn.example.invalid/mock.mp4".into()),
            output_files: vec![dest],
            probe_summary: None,
        })
    }
}
