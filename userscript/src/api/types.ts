export type EngineKind = "yt_dlp" | "gallery_dl" | "direct_http" | "mock";
export type MediaKind = "video" | "audio" | "image" | "gif" | "gallery" | "thumbnail";
export type DownloadMode = "auto" | "video" | "audio" | "video_mute" | "image" | "gallery";
export type TransformMode = "original" | "lossless_remux" | "reencode";
export type VideoContainer = "original" | "mp4" | "mkv" | "webm" | "mov";
export type VideoCodecPref = "auto" | "h264" | "hevc" | "av1" | "vp9";
export type DynamicRangePref = "auto" | "hdr" | "sdr";
export type AudioFormat = "original" | "mp3" | "m4a" | "aac" | "flac" | "wav" | "opus" | "ogg";
export type ImageFormat = "original" | "jpeg" | "png" | "webp" | "avif" | "gif" | "tiff";

export type TaskState =
  | "queued"
  | "inspecting"
  | "preparing"
  | "downloading"
  | "processing"
  | "converting"
  | "finalizing"
  | "completed"
  | "failed"
  | "cancelled"
  | "interrupted"
  | "retrying";

export interface ErrorExplanation {
  code: string;
  message: string;
  component: string;
  possible_cause: string;
  remediation: string;
  retry_recommended: boolean;
}

export interface DirectMediaUrl {
  id: string;
  label: string;
  url: string;
  media_kind: MediaKind;
  container: string | null;
  resolution: string | null;
  vcodec: string | null;
  acodec: string | null;
  filesize_bytes: number | null;
  is_estimated_size: boolean;
  has_audio: boolean;
  has_video: boolean;
  requires_muxing: boolean;
  requires_session_headers: boolean;
}

export interface MediaFormatOption {
  format_id: string;
  label: string;
  ext: string;
  width: number | null;
  height: number | null;
  resolution_label: string | null;
  fps: number | null;
  hdr: boolean;
  vcodec: string | null;
  acodec: string | null;
  bitrate_kbps: number | null;
  filesize_bytes: number | null;
  is_estimated_size: boolean;
  audio_channels: number | null;
  language: string | null;
  has_video: boolean;
  has_audio: boolean;
  transform_mode: TransformMode;
  direct_url: string | null;
}

export interface QualityPresetOption {
  format_id: string;
  tier: number | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  label: string;
  badge: string | null;
  ext: string;
  has_audio: boolean;
  filesize_bytes: number | null;
  is_estimated_size: boolean;
}

export interface GalleryItem {
  index: number;
  id: string | null;
  title: string | null;
  media_kind: MediaKind;
  width: number | null;
  height: number | null;
  ext: string | null;
  thumbnail_url: string | null;
  original_url: string | null;
  filesize_bytes: number | null;
}

export interface SubtitleTrack {
  lang: string;
  name: string | null;
  is_auto_generated: boolean;
  formats: string[];
}

export interface MediaInspection {
  source_url: string;
  canonical_url: string;
  platform_id: string;
  platform_name: string;
  engine_used: EngineKind;
  id: string | null;
  title: string;
  author: string | null;
  upload_date: string | null;
  duration_seconds: number | null;
  thumbnail_url: string | null;
  is_gallery: boolean;
  file_count: number;
  image_count: number;
  available_resolutions: number[];
  quality_options?: QualityPresetOption[];
  formats: MediaFormatOption[];
  direct_urls: DirectMediaUrl[];
  gallery_items: GalleryItem[];
  subtitles: SubtitleTrack[];
  languages: string[];
  inspected_at: string;
}

export interface DownloadPreferences {
  mode: DownloadMode;
  format_id?: string | null;
  max_height?: number | null;
  max_fps?: number | null;
  video_container: VideoContainer;
  video_codec: VideoCodecPref;
  dynamic_range: DynamicRangePref;
  audio_format: AudioFormat;
  audio_bitrate_kbps?: number | null;
  audio_language?: string | null;
  image_format: ImageFormat;
  transform_mode: TransformMode;
  preserve_metadata: boolean;
  embed_thumbnail: boolean;
  embed_subtitles: boolean;
  subtitle_langs: string[];
  selected_gallery_indices?: number[] | null;
  speed_limit_kbps?: number | null;
  custom_subdirectory?: string | null;
}

export interface TaskProgress {
  percent: number;
  speed_bps: number | null;
  downloaded_bytes: number;
  total_bytes: number | null;
  eta_seconds: number | null;
  elapsed_seconds: number;
  stage_label: string;
  current_item: number;
  total_items: number;
}

export interface ProbeSummary {
  container_format: string | null;
  duration_seconds: number | null;
  width: number | null;
  height: number | null;
  vcodec: string | null;
  acodec: string | null;
  fps: number | null;
  bitrate_bps: number | null;
  audio_channels: number | null;
  filesize_bytes: number;
  integrity_verified: boolean;
}

export interface DownloadTask {
  id: string;
  source_url: string;
  canonical_url: string;
  platform_id: string;
  platform_name: string;
  title: string | null;
  author: string | null;
  thumbnail_url: string | null;
  engine: EngineKind;
  preferences: DownloadPreferences;
  state: TaskState;
  priority: number;
  retry_count: number;
  max_retries: number;
  progress: TaskProgress;
  output_files: string[];
  output_dir: string | null;
  resolved_direct_url: string | null;
  probe_summary: ProbeSummary | null;
  error: ErrorExplanation | null;
  can_resume: boolean;
  created_at: string;
  updated_at: string;
  completed_at: string | null;
}

export interface HistoryRecord {
  id: string;
  task_id: string;
  canonical_url: string;
  platform_id: string;
  title: string;
  author: string | null;
  mode: DownloadMode;
  output_files: string[];
  filesize_bytes: number;
  engine: EngineKind;
  completed_at: string;
}

export interface DependencyInfo {
  name: string;
  required: boolean;
  available: boolean;
  selected_path: string | null;
  version: string | null;
  architecture: string | null;
  source: string | null;
  compatible: boolean;
  update_available: string | null;
  discovered_candidates: Array<{ path: string; version: string | null; source: string }>;
  notes: string | null;
}

export interface UpdateCheckSummary {
  tool: string;
  installed_version: string | null;
  latest_version: string | null;
  update_available: boolean;
  can_auto_install: boolean;
  release_url: string | null;
}

export interface AppConfig {
  config_version: number;
  network: {
    host: string;
    port: number;
    enable_ipv6_loopback: boolean;
    requests_per_minute: number;
  };
  queue: {
    max_concurrent_downloads: number;
    max_retries: number;
    task_timeout_seconds: number;
    prevent_duplicates: boolean;
    global_speed_limit_kbps?: number | null;
  };
  paths: {
    download_dir: string;
    organization:
      | "by_platform_and_author"
      | "by_platform"
      | "by_media_type"
      | "by_date"
      | "flat_global"
      | "custom";
    custom_subdir_template: string;
    filename_template: string;
  };
  dependencies: {
    yt_dlp_path?: string | null;
    ffmpeg_path?: string | null;
    ffprobe_path?: string | null;
    gallery_dl_path?: string | null;
    deno_path?: string | null;
    update_channel: "stable" | "nightly" | "manual";
    auto_check_updates: boolean;
    auto_update_managed: boolean;
  };
  auth: {
    cookie_policy: "none" | "browser_profile" | "cookie_file";
    browser_source?: "chrome" | "chromium" | "brave" | "edge" | "firefox" | "vivaldi" | "opera" | null;
    browser_profile_name?: string | null;
    cookie_file_path?: string | null;
  };
  ui: {
    language: string;
    theme: string;
    private_mode: boolean;
    desktop_notifications: boolean;
  };
  defaults: DownloadPreferences;
  platform_overrides: Record<string, DownloadPreferences>;
}

export interface DiagnosticReport {
  generated_at: string;
  bridge_version: string;
  protocol_version: string;
  os: string;
  arch: string;
  portable_mode: boolean;
  listen_address: string;
  ipv6_enabled: boolean;
  download_dir: string;
  download_dir_writable: boolean;
  autostart_enabled: boolean;
  private_mode: boolean;
  queue_paused: boolean;
  active_tasks: number;
  queued_tasks: number;
  paired_clients_count: number;
  cookie_policy: string;
  dependencies: DependencyInfo[];
}

export type BridgeEvent =
  | {
      event: "connected";
      data: { version: string; queue_paused: boolean; active_tasks: number };
    }
  | { event: "task_updated"; data: DownloadTask }
  | {
      event: "queue_state_changed";
      data: { paused: boolean; queued_count: number; active_count: number };
    }
  | {
      event: "dependency_progress";
      data: { name: string; stage: string; percent: number | null };
    }
  | { event: "heartbeat"; data: { timestamp: string } };

export function defaultDownloadPreferences(mode: DownloadMode = "auto"): DownloadPreferences {
  return {
    mode,
    format_id: null,
    max_height: null,
    max_fps: null,
    video_container: "original",
    video_codec: "auto",
    dynamic_range: "auto",
    audio_format: "original",
    audio_bitrate_kbps: null,
    audio_language: null,
    image_format: "original",
    transform_mode: "original",
    preserve_metadata: true,
    embed_thumbnail: false,
    embed_subtitles: false,
    subtitle_langs: [],
    selected_gallery_indices: null,
    speed_limit_kbps: null,
    custom_subdirectory: null,
  };
}
