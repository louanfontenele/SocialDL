import {
  Check,
  Copy,
  Download,
  ExternalLink,
  Film,
  Image as ImageIcon,
  Link2,
  Music,
  VolumeX,
} from "lucide-react";
import { useEffect, useState } from "react";
import {
  type AudioFormat,
  type DownloadMode,
  type DownloadPreferences,
  type ImageFormat,
  type MediaInspection,
  type QualityPresetOption,
  type TransformMode,
  type VideoCodecPref,
  type VideoContainer,
  defaultDownloadPreferences,
} from "../api/types";
import { formatBytes, formatDuration } from "../core/formatters";
import type { TranslationDictionary } from "../i18n/translations";
import { SdlButton, SdlCard, SdlChip, SdlModal, SdlSwitch } from "./ShadowPrimitives";

interface InspectionModalProps {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  inspection: MediaInspection | null;
  loading: boolean;
  onSubmitDownload: (url: string, prefs: DownloadPreferences, titleHint?: string) => Promise<boolean>;
  t: TranslationDictionary;
}

export function InspectionModal({
  isOpen,
  onOpenChange,
  inspection,
  loading,
  onSubmitDownload,
  t,
}: InspectionModalProps) {
  const [activeTab, setActiveTab] = useState<"formats" | "direct" | "gallery">("formats");
  const [mode, setMode] = useState<DownloadMode>("auto");
  const [selectedFormatId, setSelectedFormatId] = useState<string | null>(null);
  const [selectedQuality, setSelectedQuality] = useState<QualityPresetOption | null>(null);
  const [videoContainer, setVideoContainer] = useState<VideoContainer>("original");
  const [videoCodec, setVideoCodec] = useState<VideoCodecPref>("auto");
  const [audioFormat, setAudioFormat] = useState<AudioFormat>("original");
  const [audioBitrate, setAudioBitrate] = useState<number | null>(null);
  const [imageFormat, setImageFormat] = useState<ImageFormat>("original");
  const [transformMode, setTransformMode] = useState<TransformMode>("original");
  const [embedSubs, setEmbedSubs] = useState(false);
  const [embedThumb, setEmbedThumb] = useState(false);
  const [selectedGallery, setSelectedGallery] = useState<number[]>([]);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (inspection) {
      setSelectedFormatId(null);
      setSelectedQuality(null);
      if (inspection.is_gallery || inspection.gallery_items.length > 1) {
        setMode("gallery");
        setSelectedGallery(inspection.gallery_items.map((g) => g.index));
        setActiveTab("gallery");
      } else if (inspection.image_count > 0 && inspection.formats.length === 0) {
        setMode("image");
        setActiveTab("direct");
      } else {
        setMode("auto");
        setActiveTab("formats");
      }
    }
  }, [inspection]);

  const copyText = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      const el = document.createElement("textarea");
      el.value = value;
      document.body.appendChild(el);
      el.select();
      document.execCommand("copy");
      el.remove();
    }
    setCopiedId(id);
    window.setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1800);
  };

  const toggleGalleryIndex = (idx: number) => {
    setSelectedGallery((prev) =>
      prev.includes(idx) ? prev.filter((x) => x !== idx) : [...prev, idx].sort((a, b) => a - b),
    );
  };

  const handleStartDownload = async () => {
    if (!inspection) return;
    setSubmitting(true);
    try {
      const prefs: DownloadPreferences = {
        ...defaultDownloadPreferences(mode),
        format_id: selectedFormatId,
        max_height: selectedQuality?.tier ?? null,
        max_fps: selectedQuality?.fps ?? null,
        video_container: videoContainer,
        video_codec: videoCodec,
        audio_format: audioFormat,
        audio_bitrate_kbps: audioBitrate,
        image_format: imageFormat,
        transform_mode: transformMode,
        embed_subtitles: embedSubs,
        embed_thumbnail: embedThumb,
        selected_gallery_indices:
          inspection.gallery_items.length > 1 ? selectedGallery : null,
      };
      const queued = await onSubmitDownload(inspection.canonical_url, prefs, inspection.title);
      if (queued) onOpenChange(false);
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <SdlModal
      isOpen={isOpen}
      onClose={() => onOpenChange(false)}
      maxWidthClass="max-w-2xl"
      title={
        loading
          ? "Inspecting media streams & direct URLs..."
          : (inspection?.title ?? "Media Inspector")
      }
      footer={
        <div className="flex items-center justify-between">
          <SdlButton variant="tertiary" onClick={() => onOpenChange(false)}>
            {t.cancel}
          </SdlButton>
          <SdlButton
            variant="primary"
            disabled={
              loading ||
              !inspection ||
              submitting ||
              (inspection.gallery_items.length > 1 && selectedGallery.length === 0)
            }
            onClick={() => void handleStartDownload()}
          >
            <Download className="h-3.5 w-3.5" />
            {submitting
              ? "Queueing..."
              : inspection && inspection.gallery_items.length > 1
                ? `${t.downloadSelected} (${selectedGallery.length})`
                : t.downloadNow}
          </SdlButton>
        </div>
      }
    >
      {loading && (
        <div className="flex flex-col items-center justify-center gap-2.5 py-12 text-sm text-muted">
          <div className="h-6 w-6 animate-spin rounded-full border-2 border-accent border-t-transparent" />
          <span>Querying local extractor for formats, codecs, and direct URLs...</span>
        </div>
      )}

      {!loading && inspection && (
        <div className="flex flex-col gap-4">
          <SdlCard className="p-3">
            <div className="flex gap-3">
              {inspection.thumbnail_url && (
                <img
                  src={inspection.thumbnail_url}
                  alt={inspection.title}
                  className="h-20 w-32 shrink-0 rounded-xl bg-surface-tertiary object-cover"
                />
              )}
              <div className="flex min-w-0 flex-1 flex-col justify-between gap-1.5">
                <div className="flex flex-wrap items-center gap-1.5">
                  <SdlChip color="accent">{inspection.platform_name}</SdlChip>
                  <SdlChip>{inspection.engine_used.replace("_", "-")}</SdlChip>
                  {inspection.duration_seconds !== null && (
                    <SdlChip>{formatDuration(inspection.duration_seconds)}</SdlChip>
                  )}
                  {inspection.file_count > 1 && (
                    <SdlChip color="success">{inspection.file_count} items</SdlChip>
                  )}
                </div>
                <p className="truncate text-sm font-medium text-foreground">{inspection.title}</p>
                <p className="text-xs text-muted">
                  {inspection.author ? `@${inspection.author}` : "Unknown author"}
                  {inspection.upload_date ? ` · ${inspection.upload_date}` : ""}
                </p>
              </div>
            </div>

            <div className="mt-3 flex items-center justify-between gap-2 rounded-xl bg-surface-secondary px-2.5 py-1.5 text-xs">
              <div className="flex min-w-0 items-center gap-1.5">
                <Link2 className="h-3.5 w-3.5 shrink-0 text-muted" />
                <span className="font-medium text-muted">{t.canonicalUrlLabel}:</span>
                <code className="truncate font-mono text-foreground">
                  {inspection.canonical_url}
                </code>
              </div>
              <SdlButton
                size="xs"
                variant="ghost"
                onClick={() => void copyText("canonical", inspection.canonical_url)}
              >
                {copiedId === "canonical" ? (
                  <>
                    <Check className="h-3 w-3 text-success" />
                    {t.copied}
                  </>
                ) : (
                  <>
                    <Copy className="h-3 w-3" />
                    {t.copyUrl}
                  </>
                )}
              </SdlButton>
            </div>
          </SdlCard>

          <div className="flex flex-wrap gap-1.5">
            <SdlButton
              variant={mode === "auto" || mode === "video" ? "primary" : "secondary"}
              onClick={() => {
                setMode("auto");
                setSelectedFormatId(null);
                setSelectedQuality(null);
              }}
            >
              <Film className="h-3.5 w-3.5" />
              {t.modeAuto}
            </SdlButton>
            <SdlButton
              variant={mode === "audio" ? "primary" : "secondary"}
              onClick={() => {
                setMode("audio");
                setSelectedFormatId(null);
                setSelectedQuality(null);
              }}
            >
              <Music className="h-3.5 w-3.5" />
              {t.modeAudio}
            </SdlButton>
            <SdlButton
              variant={mode === "video_mute" ? "primary" : "secondary"}
              onClick={() => {
                setMode("video_mute");
                setSelectedFormatId(null);
                setSelectedQuality(null);
              }}
            >
              <VolumeX className="h-3.5 w-3.5" />
              {t.modeMute}
            </SdlButton>
            {(inspection.image_count > 0 || inspection.gallery_items.length > 0) && (
              <SdlButton
                variant={mode === "gallery" || mode === "image" ? "primary" : "secondary"}
                onClick={() =>
                  setMode(inspection.gallery_items.length > 1 ? "gallery" : "image")
                }
              >
                <ImageIcon className="h-3.5 w-3.5" />
                Original Images ({inspection.file_count})
              </SdlButton>
            )}
          </div>

          {/* Segmented Section Tabs */}
          <div className="flex gap-1 rounded-xl border border-border bg-surface-secondary p-1 text-xs">
            <button
              type="button"
              onClick={() => setActiveTab("formats")}
              className={`flex-1 cursor-pointer rounded-lg px-2.5 py-1.5 font-medium transition-colors ${
                activeTab === "formats"
                  ? "bg-surface text-foreground shadow-xs"
                  : "text-muted hover:text-foreground"
              }`}
            >
              {t.formatsTab} ({inspection.formats.length})
            </button>
            <button
              type="button"
              onClick={() => setActiveTab("direct")}
              className={`flex-1 cursor-pointer rounded-lg px-2.5 py-1.5 font-medium transition-colors ${
                activeTab === "direct"
                  ? "bg-surface text-foreground shadow-xs"
                  : "text-muted hover:text-foreground"
              }`}
            >
              Original URLs ({inspection.direct_urls.length})
            </button>
            {inspection.gallery_items.length > 1 && (
              <button
                type="button"
                onClick={() => setActiveTab("gallery")}
                className={`flex-1 cursor-pointer rounded-lg px-2.5 py-1.5 font-medium transition-colors ${
                  activeTab === "gallery"
                    ? "bg-surface text-foreground shadow-xs"
                    : "text-muted hover:text-foreground"
                }`}
              >
                {t.galleryTab} ({inspection.gallery_items.length})
              </button>
            )}
          </div>

          {activeTab === "formats" && (
            <div className="flex flex-col gap-3">
              {mode === "audio" ? (
                <div className="grid grid-cols-2 gap-3 rounded-xl bg-surface-secondary p-3 text-xs">
                  <label className="flex flex-col gap-1">
                    <span className="font-medium text-foreground">Audio Format</span>
                    <select
                      value={audioFormat}
                      onChange={(e) => setAudioFormat(e.target.value as AudioFormat)}
                      className="rounded-lg border border-border bg-surface px-2.5 py-1.5 text-foreground"
                    >
                      <option value="original">Original Stream (No Re-encode)</option>
                      <option value="mp3">MP3 (Conversion)</option>
                      <option value="m4a">M4A / AAC</option>
                      <option value="opus">Opus</option>
                      <option value="flac">FLAC (Lossless Container)</option>
                      <option value="wav">WAV (PCM)</option>
                      <option value="ogg">OGG Vorbis</option>
                    </select>
                  </label>
                  <label className="flex flex-col gap-1">
                    <span className="font-medium text-foreground">Target Bitrate</span>
                    <select
                      value={audioBitrate ?? ""}
                      onChange={(e) =>
                        setAudioBitrate(e.target.value ? Number(e.target.value) : null)
                      }
                      className="rounded-lg border border-border bg-surface px-2.5 py-1.5 text-foreground"
                    >
                      <option value="">Source Bitrate</option>
                      <option value="320">320 kbps</option>
                      <option value="192">192 kbps</option>
                      <option value="128">128 kbps</option>
                    </select>
                  </label>
                </div>
              ) : mode === "image" || mode === "gallery" ? (
                <div className="rounded-xl bg-surface-secondary p-3 text-xs">
                  <label className="flex flex-col gap-1">
                    <span className="font-medium text-foreground">Image Output Format</span>
                    <select
                      value={imageFormat}
                      onChange={(e) => setImageFormat(e.target.value as ImageFormat)}
                      className="rounded-lg border border-border bg-surface px-2.5 py-1.5 text-foreground"
                    >
                      <option value="original">Original Resolution & Format (Default)</option>
                      <option value="png">Convert to PNG via FFmpeg</option>
                      <option value="jpeg">Convert to JPEG via FFmpeg</option>
                      <option value="webp">Convert to WebP via FFmpeg</option>
                      <option value="avif">Convert to AVIF via FFmpeg</option>
                    </select>
                  </label>
                </div>
              ) : (
                <div className="grid grid-cols-3 gap-2 rounded-xl bg-surface-secondary p-3 text-xs">
                  <label className="flex flex-col gap-1">
                    <span className="font-medium text-foreground">Container</span>
                    <select
                      value={videoContainer}
                      onChange={(e) => setVideoContainer(e.target.value as VideoContainer)}
                      className="rounded-lg border border-border bg-surface px-2 py-1.5 text-foreground"
                    >
                      <option value="original">Original</option>
                      <option value="mp4">MP4</option>
                      <option value="mkv">MKV</option>
                      <option value="webm">WebM</option>
                      <option value="mov">MOV</option>
                    </select>
                  </label>
                  <label className="flex flex-col gap-1">
                    <span className="font-medium text-foreground">Codec Preference</span>
                    <select
                      value={videoCodec}
                      onChange={(e) => setVideoCodec(e.target.value as VideoCodecPref)}
                      className="rounded-lg border border-border bg-surface px-2 py-1.5 text-foreground"
                    >
                      <option value="auto">Best Available</option>
                      <option value="h264">H.264 (AVC)</option>
                      <option value="hevc">H.265 (HEVC)</option>
                      <option value="av1">AV1</option>
                      <option value="vp9">VP9</option>
                    </select>
                  </label>
                  <label className="flex flex-col gap-1">
                    <span className="font-medium text-foreground">Processing Mode</span>
                    <select
                      value={transformMode}
                      onChange={(e) => setTransformMode(e.target.value as TransformMode)}
                      className="rounded-lg border border-border bg-surface px-2 py-1.5 text-foreground"
                    >
                      <option value="original">Original / Lossless Remux</option>
                      <option value="lossless_remux">Lossless Remux (-c copy)</option>
                      <option value="reencode">Re-encode Conversion</option>
                    </select>
                  </label>
                </div>
              )}

              <div className="flex flex-wrap gap-5 px-1">
                <SdlSwitch
                  checked={embedThumb}
                  onChange={setEmbedThumb}
                  label="Embed thumbnail / cover"
                />
                {inspection.subtitles.length > 0 && (
                  <SdlSwitch
                    checked={embedSubs}
                    onChange={setEmbedSubs}
                    label={`Embed subtitles (${inspection.subtitles.length} tracks)`}
                  />
                )}
              </div>

              {(mode === "auto" || mode === "video" || mode === "video_mute") &&
                inspection.quality_options &&
                inspection.quality_options.length > 0 && (
                  <div className="flex flex-col gap-1.5">
                    <span className="px-1 text-xs font-medium text-muted">
                      {t.overlayAvailableQualities}
                    </span>
                    <div className="flex flex-wrap gap-1.5">
                      <button
                        type="button"
                        onClick={() => {
                          setSelectedFormatId(null);
                          setSelectedQuality(null);
                        }}
                        className={`cursor-pointer rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors ${
                          selectedFormatId === null
                            ? "border-accent bg-accent/15 text-foreground"
                            : "border-border bg-surface text-muted hover:text-foreground"
                        }`}
                      >
                        {t.modeAuto}
                      </button>
                      {inspection.quality_options.map((q) => (
                        <button
                          key={q.format_id}
                          type="button"
                          onClick={() => {
                            setSelectedFormatId(q.format_id);
                            setSelectedQuality(q);
                          }}
                          className={`inline-flex cursor-pointer items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors ${
                            selectedFormatId === q.format_id
                              ? "border-accent bg-accent/15 text-foreground"
                              : "border-border bg-surface text-muted hover:text-foreground"
                          }`}
                        >
                          <span>{q.label}</span>
                          {q.badge && (
                            <span className="rounded bg-surface-tertiary px-1 py-0.5 text-[9px] font-bold text-foreground">
                              {q.badge}
                            </span>
                          )}
                        </button>
                      ))}
                    </div>
                  </div>
                )}

              {inspection.formats.length > 0 && (
                <div className="max-h-52 overflow-y-auto rounded-xl border border-border">
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedFormatId(null);
                      setSelectedQuality(null);
                    }}
                    className={`flex w-full cursor-pointer items-center justify-between border-b border-separator px-3 py-2 text-left text-xs transition-colors ${
                      selectedFormatId === null
                        ? "bg-accent/15 font-semibold text-foreground"
                        : "bg-surface hover:bg-surface-secondary"
                    }`}
                  >
                    <span>Automatic Best Native Stream</span>
                    <SdlChip color="accent">Recommended</SdlChip>
                  </button>
                  {inspection.formats.slice(0, 30).map((f) => (
                    <button
                      key={f.format_id}
                      type="button"
                      onClick={() => {
                        setSelectedFormatId(f.format_id);
                        setSelectedQuality(null);
                      }}
                      className={`flex w-full cursor-pointer items-center justify-between border-b border-separator px-3 py-2 text-left text-xs transition-colors last:border-b-0 ${
                        selectedFormatId === f.format_id
                          ? "bg-accent/15 font-semibold text-foreground"
                          : "bg-surface hover:bg-surface-secondary"
                      }`}
                    >
                      <div className="flex flex-col">
                        <span className="text-foreground">{f.label}</span>
                        <span className="text-[11px] text-muted">
                          ID: {f.format_id}
                          {f.bitrate_kbps ? ` · ${Math.round(f.bitrate_kbps)} kbps` : ""}
                          {f.transform_mode === "lossless_remux"
                            ? " · Lossless FFmpeg Mux"
                            : " · Direct Native"}
                        </span>
                      </div>
                      <span className="font-mono text-xs tabular-nums text-muted">
                        {formatBytes(f.filesize_bytes, f.is_estimated_size)}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {activeTab === "direct" && (
            <div className="flex flex-col gap-2.5">
              <p className="text-xs text-muted">{t.directUrlsSubtitle}</p>
              {inspection.direct_urls.length === 0 ? (
                <div className="rounded-xl bg-surface-secondary p-4 text-center text-xs text-muted">
                  No single-file HTTPS stream URL exposed directly (stream uses segmented DASH/HLS manifest merged locally by SocialDL).
                </div>
              ) : (
                <div className="flex max-h-60 flex-col gap-2 overflow-y-auto">
                  {inspection.direct_urls.slice(0, 20).map((d) => (
                    <div
                      key={d.id}
                      className="flex flex-col gap-1.5 rounded-xl border border-border bg-surface p-2.5 text-xs"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="font-medium text-foreground">{d.label}</span>
                          {d.has_video && d.has_audio && (
                            <SdlChip color="success">Video + Audio</SdlChip>
                          )}
                          {d.requires_muxing && (
                            <SdlChip color="warning">Video Track Only</SdlChip>
                          )}
                          {d.requires_session_headers && (
                            <SdlChip color="danger">Session Cookie Bound</SdlChip>
                          )}
                        </div>
                        <span className="font-mono tabular-nums text-muted">
                          {formatBytes(d.filesize_bytes, d.is_estimated_size)}
                        </span>
                      </div>
                      <code className="block truncate rounded-lg bg-surface-secondary px-2 py-1 font-mono text-[11px] text-muted">
                        {d.url}
                      </code>
                      <div className="flex justify-end gap-1.5">
                        <SdlButton
                          size="xs"
                          variant="secondary"
                          onClick={() => void copyText(`direct-${d.id}`, d.url)}
                        >
                          {copiedId === `direct-${d.id}` ? (
                            <>
                              <Check className="h-3 w-3 text-success" />
                              {t.copied}
                            </>
                          ) : (
                            <>
                              <Copy className="h-3 w-3" />
                              {t.copyUrl}
                            </>
                          )}
                        </SdlButton>
                        <SdlButton
                          size="xs"
                          variant="tertiary"
                          onClick={() => window.open(d.url, "_blank", "noopener,noreferrer")}
                        >
                          <ExternalLink className="h-3 w-3" />
                          {t.openRawStream}
                        </SdlButton>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {activeTab === "gallery" && inspection.gallery_items.length > 1 && (
            <div className="flex flex-col gap-2.5">
              <div className="flex items-center justify-between text-xs">
                <span className="text-muted">
                  Selected {selectedGallery.length} of {inspection.gallery_items.length} items
                </span>
                <SdlButton
                  size="xs"
                  variant="secondary"
                  onClick={() =>
                    setSelectedGallery(
                      selectedGallery.length === inspection.gallery_items.length
                        ? []
                        : inspection.gallery_items.map((g) => g.index),
                    )
                  }
                >
                  {t.selectAll}
                </SdlButton>
              </div>
              <div className="grid max-h-56 grid-cols-3 gap-2 overflow-y-auto">
                {inspection.gallery_items.map((item) => {
                  const active = selectedGallery.includes(item.index);
                  return (
                    <button
                      key={item.index}
                      type="button"
                      onClick={() => toggleGalleryIndex(item.index)}
                      className={`flex cursor-pointer flex-col items-start gap-1 rounded-xl border p-2 text-left text-xs transition-all ${
                        active
                          ? "border-accent bg-accent/10"
                          : "border-border bg-surface opacity-70"
                      }`}
                    >
                      {item.thumbnail_url && (
                        <img
                          src={item.thumbnail_url}
                          alt={`Item ${item.index}`}
                          className="h-20 w-full rounded-lg bg-surface-tertiary object-cover"
                        />
                      )}
                      <div className="flex w-full items-center justify-between">
                        <span className="font-medium text-foreground">
                          #{item.index} {item.ext?.toUpperCase() ?? ""}
                        </span>
                        {item.width && item.height && (
                          <span className="text-[10px] text-muted">
                            {item.width}x{item.height}
                          </span>
                        )}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}
    </SdlModal>
  );
}
