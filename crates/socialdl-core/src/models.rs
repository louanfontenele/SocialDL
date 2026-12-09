use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    YtDlp,
    GalleryDl,
    DirectHttp,
    Mock,
}

impl EngineKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::GalleryDl => "gallery-dl",
            Self::DirectHttp => "direct-http",
            Self::Mock => "mock",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
    Gif,
    Gallery,
    Thumbnail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadMode {
    Auto,
    Video,
    Audio,
    VideoMute,
    Image,
    Gallery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformMode {
    Original,
    LosslessRemux,
    Reencode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoContainer {
    Original,
    Mp4,
    Mkv,
    Webm,
    Mov,
}

impl VideoContainer {
    pub fn as_ext(&self) -> Option<&'static str> {
        match self {
            Self::Original => None,
            Self::Mp4 => Some("mp4"),
            Self::Mkv => Some("mkv"),
            Self::Webm => Some("webm"),
            Self::Mov => Some("mov"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodecPref {
    Auto,
    H264,
    Hevc,
    Av1,
    Vp9,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioFormat {
    Original,
    Mp3,
    M4a,
    Aac,
    Flac,
    Wav,
    Opus,
    Ogg,
}

impl AudioFormat {
    pub fn as_ext(&self) -> Option<&'static str> {
        match self {
            Self::Original => None,
            Self::Mp3 => Some("mp3"),
            Self::M4a => Some("m4a"),
            Self::Aac => Some("aac"),
            Self::Flac => Some("flac"),
            Self::Wav => Some("wav"),
            Self::Opus => Some("opus"),
            Self::Ogg => Some("ogg"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFormat {
    Original,
    Jpeg,
    Png,
    Webp,
    Avif,
    Gif,
    Tiff,
}

impl ImageFormat {
    pub fn as_ext(&self) -> Option<&'static str> {
        match self {
            Self::Original => None,
            Self::Jpeg => Some("jpg"),
            Self::Png => Some("png"),
            Self::Webp => Some("webp"),
            Self::Avif => Some("avif"),
            Self::Gif => Some("gif"),
            Self::Tiff => Some("tiff"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynamicRangePref {
    Auto,
    Hdr,
    Sdr,
}

/// Direct / Original media stream URL transparency entry (Cobalt / TikWM inspired)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectMediaUrl {
    pub id: String,
    pub label: String,
    pub url: String,
    pub media_kind: MediaKind,
    pub container: Option<String>,
    pub resolution: Option<String>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize_bytes: Option<u64>,
    pub is_estimated_size: bool,
    pub has_audio: bool,
    pub has_video: bool,
    pub requires_muxing: bool,
    pub requires_session_headers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFormatOption {
    pub format_id: String,
    pub label: String,
    pub ext: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub resolution_label: Option<String>,
    pub fps: Option<f64>,
    pub hdr: bool,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub bitrate_kbps: Option<f64>,
    pub filesize_bytes: Option<u64>,
    pub is_estimated_size: bool,
    pub audio_channels: Option<u32>,
    pub language: Option<String>,
    pub has_video: bool,
    pub has_audio: bool,
    pub transform_mode: TransformMode,
    pub direct_url: Option<String>,
}

/// Curated YouTube-style quality preset derived strictly from real available formats
/// (standard resolution tiers or exact native size, including 8K when available).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityPresetOption {
    pub format_id: String,
    pub tier: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<u32>,
    pub label: String,
    pub badge: Option<String>,
    pub ext: String,
    pub has_audio: bool,
    pub filesize_bytes: Option<u64>,
    pub is_estimated_size: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleTrack {
    pub lang: String,
    pub name: Option<String>,
    pub is_auto_generated: bool,
    pub formats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryItem {
    pub index: usize,
    pub id: Option<String>,
    pub title: Option<String>,
    pub media_kind: MediaKind,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub ext: Option<String>,
    pub thumbnail_url: Option<String>,
    pub original_url: Option<String>,
    pub filesize_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInspection {
    pub source_url: String,
    pub canonical_url: String,
    pub platform_id: String,
    pub platform_name: String,
    pub engine_used: EngineKind,
    pub id: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub upload_date: Option<String>,
    pub duration_seconds: Option<f64>,
    pub thumbnail_url: Option<String>,
    pub is_gallery: bool,
    pub file_count: usize,
    pub image_count: usize,
    pub available_resolutions: Vec<u32>,
    #[serde(default)]
    pub quality_options: Vec<QualityPresetOption>,
    pub formats: Vec<MediaFormatOption>,
    pub direct_urls: Vec<DirectMediaUrl>,
    pub gallery_items: Vec<GalleryItem>,
    pub subtitles: Vec<SubtitleTrack>,
    pub languages: Vec<String>,
    pub inspected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookiePolicy {
    None,
    BrowserProfile,
    CookieFile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadPreferences {
    #[serde(default = "default_mode")]
    pub mode: DownloadMode,
    pub format_id: Option<String>,
    pub max_height: Option<u32>,
    #[serde(default)]
    pub max_fps: Option<u32>,
    #[serde(default = "default_video_container")]
    pub video_container: VideoContainer,
    #[serde(default = "default_video_codec")]
    pub video_codec: VideoCodecPref,
    #[serde(default = "default_dynamic_range")]
    pub dynamic_range: DynamicRangePref,
    #[serde(default = "default_audio_format")]
    pub audio_format: AudioFormat,
    pub audio_bitrate_kbps: Option<u32>,
    pub audio_language: Option<String>,
    #[serde(default = "default_image_format")]
    pub image_format: ImageFormat,
    #[serde(default = "default_transform_mode")]
    pub transform_mode: TransformMode,
    #[serde(default = "default_true")]
    pub preserve_metadata: bool,
    #[serde(default)]
    pub embed_thumbnail: bool,
    #[serde(default)]
    pub embed_subtitles: bool,
    pub subtitle_langs: Vec<String>,
    pub selected_gallery_indices: Option<Vec<usize>>,
    pub speed_limit_kbps: Option<u64>,
    pub custom_subdirectory: Option<String>,
}

fn default_mode() -> DownloadMode {
    DownloadMode::Auto
}
fn default_video_container() -> VideoContainer {
    VideoContainer::Original
}
fn default_video_codec() -> VideoCodecPref {
    VideoCodecPref::Auto
}
fn default_dynamic_range() -> DynamicRangePref {
    DynamicRangePref::Auto
}
fn default_audio_format() -> AudioFormat {
    AudioFormat::Original
}
fn default_image_format() -> ImageFormat {
    ImageFormat::Original
}
fn default_transform_mode() -> TransformMode {
    TransformMode::Original
}
fn default_true() -> bool {
    true
}

impl Default for DownloadPreferences {
    fn default() -> Self {
        Self {
            mode: DownloadMode::Auto,
            format_id: None,
            max_height: None,
            max_fps: None,
            video_container: VideoContainer::Original,
            video_codec: VideoCodecPref::Auto,
            dynamic_range: DynamicRangePref::Auto,
            audio_format: AudioFormat::Original,
            audio_bitrate_kbps: None,
            audio_language: None,
            image_format: ImageFormat::Original,
            transform_mode: TransformMode::Original,
            preserve_metadata: true,
            embed_thumbnail: false,
            embed_subtitles: false,
            subtitle_langs: Vec::new(),
            selected_gallery_indices: None,
            speed_limit_kbps: None,
            custom_subdirectory: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateDownloadRequest {
    pub url: String,
    #[serde(default)]
    pub preferences: DownloadPreferences,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub allow_duplicate: bool,
    pub title_hint: Option<String>,
    pub author_hint: Option<String>,
    #[serde(default)]
    pub fallback_media_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkDownloadItem {
    pub url: String,
    pub preferences: Option<DownloadPreferences>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkDownloadRequest {
    pub items: Vec<BulkDownloadItem>,
    #[serde(default)]
    pub global_preferences: DownloadPreferences,
    #[serde(default)]
    pub skip_duplicates: bool,
}

/// All 12 mandatory task states from specification section 15
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Queued,
    Inspecting,
    Preparing,
    Downloading,
    Processing,
    Converting,
    Finalizing,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
    Retrying,
}

impl TaskState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Inspecting => "inspecting",
            Self::Preparing => "preparing",
            Self::Downloading => "downloading",
            Self::Processing => "processing",
            Self::Converting => "converting",
            Self::Finalizing => "finalizing",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
            Self::Retrying => "retrying",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "queued" => Self::Queued,
            "inspecting" => Self::Inspecting,
            "preparing" => Self::Preparing,
            "downloading" => Self::Downloading,
            "processing" => Self::Processing,
            "converting" => Self::Converting,
            "finalizing" => Self::Finalizing,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "interrupted" => Self::Interrupted,
            "retrying" => Self::Retrying,
            _ => Self::Failed,
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Inspecting
                | Self::Preparing
                | Self::Downloading
                | Self::Processing
                | Self::Converting
                | Self::Finalizing
        )
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskProgress {
    pub percent: f64,
    pub speed_bps: Option<u64>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub eta_seconds: Option<u64>,
    pub elapsed_seconds: u64,
    pub stage_label: String,
    pub current_item: usize,
    pub total_items: usize,
}

impl Default for TaskProgress {
    fn default() -> Self {
        Self {
            percent: 0.0,
            speed_bps: None,
            downloaded_bytes: 0,
            total_bytes: None,
            eta_seconds: None,
            elapsed_seconds: 0,
            stage_label: "Waiting in queue".into(),
            current_item: 1,
            total_items: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeSummary {
    pub container_format: Option<String>,
    pub duration_seconds: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub fps: Option<f64>,
    pub bitrate_bps: Option<u64>,
    pub audio_channels: Option<u32>,
    pub filesize_bytes: u64,
    pub integrity_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: Uuid,
    pub source_url: String,
    pub canonical_url: String,
    pub platform_id: String,
    pub platform_name: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub thumbnail_url: Option<String>,
    pub engine: EngineKind,
    pub preferences: DownloadPreferences,
    pub state: TaskState,
    pub priority: i32,
    pub retry_count: u32,
    pub max_retries: u32,
    pub progress: TaskProgress,
    pub output_files: Vec<String>,
    pub output_dir: Option<String>,
    pub resolved_direct_url: Option<String>,
    #[serde(default)]
    pub fallback_media_url: Option<String>,
    pub probe_summary: Option<ProbeSummary>,
    pub error: Option<crate::error::ErrorExplanation>,
    pub can_resume: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub id: Uuid,
    pub task_id: Uuid,
    pub canonical_url: String,
    pub platform_id: String,
    pub title: String,
    pub author: Option<String>,
    pub mode: DownloadMode,
    pub output_files: Vec<String>,
    pub filesize_bytes: u64,
    pub engine: EngineKind,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencySource {
    CustomUserPath,
    SystemPath,
    PortableDir,
    KnownSystemDir,
    ManagedBySocialDl,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyInfo {
    pub name: String,
    pub required: bool,
    pub available: bool,
    pub selected_path: Option<String>,
    pub version: Option<String>,
    pub architecture: Option<String>,
    pub source: Option<DependencySource>,
    pub compatible: bool,
    pub update_available: Option<String>,
    pub discovered_candidates: Vec<DiscoveredCandidate>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredCandidate {
    pub path: String,
    pub version: Option<String>,
    pub source: DependencySource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum BridgeEvent {
    Connected {
        version: String,
        queue_paused: bool,
        active_tasks: usize,
    },
    TaskUpdated(Box<DownloadTask>),
    QueueStateChanged {
        paused: bool,
        queued_count: usize,
        active_count: usize,
    },
    DependencyProgress {
        name: String,
        stage: String,
        percent: Option<f64>,
    },
    Heartbeat {
        timestamp: DateTime<Utc>,
    },
}
