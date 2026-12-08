import { Button, Card, Chip, Modal, Switch, Tabs } from "@heroui/react";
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
  type TransformMode,
  type VideoCodecPref,
  type VideoContainer,
  defaultDownloadPreferences,
} from "../api/types";
import { formatBytes, formatDuration } from "../core/formatters";
import type { TranslationDictionary } from "../i18n/translations";

interface InspectionModalProps {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  portalContainer: HTMLElement | null;
  inspection: MediaInspection | null;
  loading: boolean;
  onSubmitDownload: (url: string, prefs: DownloadPreferences, titleHint?: string) => Promise<void>;
  t: TranslationDictionary;
}

export function InspectionModal({
  isOpen,
  onOpenChange,
  portalContainer,
  inspection,
  loading,
  onSubmitDownload,
  t,
}: InspectionModalProps) {
  const [mode, setMode] = useState<DownloadMode>("auto");
  const [selectedFormatId, setSelectedFormatId] = useState<string | null>(null);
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
      if (inspection.is_gallery || inspection.gallery_items.length > 1) {
        setMode("gallery");
        setSelectedGallery(inspection.gallery_items.map((g) => g.index));
      } else if (inspection.image_count > 0 && inspection.formats.length === 0) {
        setMode("image");
      } else {
        setMode("auto");
      }
    }
  }, [inspection]);

  const copyText = async (id: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1800);
    } catch {
      // Fallback textarea copy
      const el = document.createElement("textarea");
      el.value = value;
      document.body.appendChild(el);
      el.select();
      document.execCommand("copy");
      el.remove();
      setCopiedId(id);
      window.setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1800);
    }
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
      await onSubmitDownload(inspection.canonical_url, prefs, inspection.title);
      onOpenChange(false);
    } finally {
      setSubmitting(false);
    }
  };

  if (!portalContainer) return null;

  return (
    <Modal>
      <Modal.Backdrop
        isOpen={isOpen}
        onOpenChange={onOpenChange}
        UNSTABLE_portalContainer={portalContainer}
      >
        <Modal.Container placement="center" scroll="inside" size="lg">
          <Modal.Dialog className="max-h-[88vh] w-full max-w-2xl border border-border bg-overlay text-overlay-foreground shadow-overlay">
            <Modal.CloseTrigger />
            <Modal.Header className="border-b border-separator pb-3">
              <Modal.Heading className="text-base font-semibold text-foreground">
                {loading
                  ? "Inspecting media streams & direct URLs..."
                  : (inspection?.title ?? "Media Inspector")}
              </Modal.Heading>
            </Modal.Header>

            <Modal.Body className="flex flex-col gap-4 py-4">
              {loading && (
                <div className="flex flex-col items-center justify-center gap-2 py-12 text-sm text-muted">
                  <div className="h-6 w-6 animate-spin rounded-full border-2 border-accent border-t-transparent" />
                  <span>Querying local extractor for formats, codecs, and direct URLs...</span>
                </div>
              )}

              {!loading && inspection && (
                <>
                  {/* Media Summary Header Card */}
                  <Card variant="default" className="p-3">
                    <div className="flex gap-3">
                      {inspection.thumbnail_url && (
                        <img
                          src={inspection.thumbnail_url}
                          alt={inspection.title}
                          className="h-20 w-32 shrink-0 rounded-lg bg-surface-tertiary object-cover"
                        />
                      )}
                      <div className="flex min-w-0 flex-1 flex-col justify-between gap-1.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <Chip color="accent" size="sm" variant="soft">
                            {inspection.platform_name}
                          </Chip>
                          <Chip size="sm" variant="secondary">
                            {inspection.engine_used.replace("_", "-")}
                          </Chip>
                          {inspection.duration_seconds !== null && (
                            <Chip size="sm" variant="secondary">
                              {formatDuration(inspection.duration_seconds)}
                            </Chip>
                          )}
                          {inspection.file_count > 1 && (
                            <Chip color="success" size="sm" variant="soft">
                              {inspection.file_count} items
                            </Chip>
                          )}
                        </div>
                        <p className="truncate text-sm font-medium text-foreground">
                          {inspection.title}
                        </p>
                        <p className="text-xs text-muted">
                          {inspection.author ? `@${inspection.author}` : "Unknown author"}
                          {inspection.upload_date ? ` · ${inspection.upload_date}` : ""}
                        </p>
                      </div>
                    </div>

                    {/* De-tracked Canonical URL bar */}
                    <div className="mt-3 flex items-center justify-between gap-2 rounded-lg bg-surface-tertiary px-2.5 py-1.5 text-xs">
                      <div className="flex min-w-0 items-center gap-1.5">
                        <Link2 className="h-3.5 w-3.5 shrink-0 text-muted" />
                        <span className="font-medium text-muted">{t.canonicalUrlLabel}:</span>
                        <code className="truncate font-mono text-foreground">
                          {inspection.canonical_url}
                        </code>
                      </div>
                      <Button
                        size="sm"
                        variant="ghost"
                        onPress={() => copyText("canonical", inspection.canonical_url)}
                      >
                        {copiedId === "canonical" ? (
                          <>
                            <Check className="mr-1 h-3 w-3 text-success" />
                            {t.copied}
                          </>
                        ) : (
                          <>
                            <Copy className="mr-1 h-3 w-3" />
                            {t.copyUrl}
                          </>
                        )}
                      </Button>
                    </div>
                  </Card>

                  {/* Mode Selector Bar (Cobalt-style quick modes) */}
                  <div className="flex flex-wrap gap-1.5">
                    <Button
                      size="sm"
                      variant={mode === "auto" || mode === "video" ? "primary" : "secondary"}
                      onPress={() => setMode("auto")}
                    >
                      <Film className="mr-1.5 h-3.5 w-3.5" />
                      {t.modeAuto}
                    </Button>
                    <Button
                      size="sm"
                      variant={mode === "audio" ? "primary" : "secondary"}
                      onPress={() => setMode("audio")}
                    >
                      <Music className="mr-1.5 h-3.5 w-3.5" />
                      {t.modeAudio}
                    </Button>
                    <Button
                      size="sm"
                      variant={mode === "video_mute" ? "primary" : "secondary"}
                      onPress={() => setMode("video_mute")}
                    >
                      <VolumeX className="mr-1.5 h-3.5 w-3.5" />
                      {t.modeMute}
                    </Button>
                    {(inspection.image_count > 0 || inspection.gallery_items.length > 0) && (
                      <Button
                        size="sm"
                        variant={mode === "gallery" || mode === "image" ? "primary" : "secondary"}
                        onPress={() =>
                          setMode(inspection.gallery_items.length > 1 ? "gallery" : "image")
                        }
                      >
                        <ImageIcon className="mr-1.5 h-3.5 w-3.5" />
                        Original Images ({inspection.file_count})
                      </Button>
                    )}
                  </div>

                  {/* Tabs: Formats/Codecs, Direct Stream URLs (Cobalt/TikWM style), Gallery */}
                  <Tabs className="w-full">
                    <Tabs.ListContainer>
                      <Tabs.List aria-label="Inspection Sections">
                        <Tabs.Tab id="formats">
                          {t.formatsTab} ({inspection.formats.length})
                          <Tabs.Indicator />
                        </Tabs.Tab>
                        <Tabs.Tab id="direct-urls">
                          Original URLs ({inspection.direct_urls.length})
                          <Tabs.Indicator />
                        </Tabs.Tab>
                        {inspection.gallery_items.length > 1 && (
                          <Tabs.Tab id="gallery">
                            {t.galleryTab} ({inspection.gallery_items.length})
                            <Tabs.Indicator />
                          </Tabs.Tab>
                        )}
                      </Tabs.List>
                    </Tabs.ListContainer>

                    {/* Tab 1: Formats, Containers & Conversion Options */}
                    <Tabs.Panel id="formats" className="flex flex-col gap-3 pt-3">
                      {mode === "audio" ? (
                        <div className="grid grid-cols-2 gap-3 rounded-xl bg-surface-secondary p-3 text-xs">
                          <label className="flex flex-col gap-1">
                            <span className="font-medium text-foreground">Audio Format</span>
                            <select
                              value={audioFormat}
                              onChange={(e) => setAudioFormat(e.target.value as AudioFormat)}
                              className="rounded-lg border border-border bg-field px-2.5 py-1.5 text-foreground"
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
                            <span className="font-medium text-foreground">
                              Target Bitrate (Note: does not increase source quality)
                            </span>
                            <select
                              value={audioBitrate ?? ""}
                              onChange={(e) =>
                                setAudioBitrate(e.target.value ? Number(e.target.value) : null)
                              }
                              className="rounded-lg border border-border bg-field px-2.5 py-1.5 text-foreground"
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
                              className="rounded-lg border border-border bg-field px-2.5 py-1.5 text-foreground"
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
                              className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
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
                              className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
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
                              className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
                            >
                              <option value="original">Original / Lossless Remux</option>
                              <option value="lossless_remux">Lossless Remux (-c copy)</option>
                              <option value="reencode">Re-encode Conversion</option>
                            </select>
                          </label>
                        </div>
                      )}

                      <div className="flex flex-wrap gap-4 px-1 text-xs">
                        <Switch isSelected={embedThumb} onChange={setEmbedThumb}>
                          <Switch.Content>
                            <Switch.Control>
                              <Switch.Thumb />
                            </Switch.Control>
                            Embed thumbnail / cover
                          </Switch.Content>
                        </Switch>
                        {inspection.subtitles.length > 0 && (
                          <Switch isSelected={embedSubs} onChange={setEmbedSubs}>
                            <Switch.Content>
                              <Switch.Control>
                                <Switch.Thumb />
                              </Switch.Control>
                              Embed subtitles ({inspection.subtitles.length} tracks)
                            </Switch.Content>
                          </Switch>
                        )}
                      </div>

                      {inspection.formats.length > 0 && (
                        <div className="max-h-52 overflow-y-auto rounded-xl border border-border">
                          <button
                            type="button"
                            onClick={() => setSelectedFormatId(null)}
                            className={`flex w-full items-center justify-between border-b border-separator px-3 py-2 text-left text-xs transition-colors ${
                              selectedFormatId === null
                                ? "bg-accent/15 font-semibold text-foreground"
                                : "bg-surface hover:bg-surface-secondary"
                            }`}
                          >
                            <span>Automatic Best Native Stream</span>
                            <Chip size="sm" variant="soft" color="accent">
                              Recommended
                            </Chip>
                          </button>
                          {inspection.formats.slice(0, 30).map((f) => (
                            <button
                              key={f.format_id}
                              type="button"
                              onClick={() => setSelectedFormatId(f.format_id)}
                              className={`flex w-full items-center justify-between border-b border-separator px-3 py-2 text-left text-xs last:border-b-0 transition-colors ${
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
                    </Tabs.Panel>

                    {/* Tab 2: Cobalt.tools / TikWM-inspired Direct / Original Stream URL Viewer */}
                    <Tabs.Panel id="direct-urls" className="flex flex-col gap-2.5 pt-3">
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
                                    <Chip color="success" size="sm" variant="soft">
                                      Video + Audio
                                    </Chip>
                                  )}
                                  {d.requires_muxing && (
                                    <Chip color="warning" size="sm" variant="soft">
                                      Video Track Only
                                    </Chip>
                                  )}
                                  {d.requires_session_headers && (
                                    <Chip color="danger" size="sm" variant="soft">
                                      Session Cookie Bound
                                    </Chip>
                                  )}
                                </div>
                                <span className="font-mono tabular-nums text-muted">
                                  {formatBytes(d.filesize_bytes, d.is_estimated_size)}
                                </span>
                              </div>
                              <code className="block truncate rounded bg-surface-secondary px-2 py-1 font-mono text-[11px] text-muted">
                                {d.url}
                              </code>
                              <div className="flex justify-end gap-1.5">
                                <Button
                                  size="sm"
                                  variant="secondary"
                                  onPress={() => copyText(`direct-${d.id}`, d.url)}
                                >
                                  {copiedId === `direct-${d.id}` ? (
                                    <>
                                      <Check className="mr-1 h-3 w-3 text-success" />
                                      {t.copied}
                                    </>
                                  ) : (
                                    <>
                                      <Copy className="mr-1 h-3 w-3" />
                                      {t.copyUrl}
                                    </>
                                  )}
                                </Button>
                                <Button
                                  size="sm"
                                  variant="tertiary"
                                  onPress={() => window.open(d.url, "_blank", "noopener,noreferrer")}
                                >
                                  <ExternalLink className="mr-1 h-3 w-3" />
                                  {t.openRawStream}
                                </Button>
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </Tabs.Panel>

                    {/* Tab 3: Gallery Multi-Select */}
                    {inspection.gallery_items.length > 1 && (
                      <Tabs.Panel id="gallery" className="flex flex-col gap-2.5 pt-3">
                        <div className="flex items-center justify-between text-xs">
                          <span className="text-muted">
                            Selected {selectedGallery.length} of {inspection.gallery_items.length} items
                          </span>
                          <Button
                            size="sm"
                            variant="secondary"
                            onPress={() =>
                              setSelectedGallery(
                                selectedGallery.length === inspection.gallery_items.length
                                  ? []
                                  : inspection.gallery_items.map((g) => g.index),
                              )
                            }
                          >
                            {t.selectAll}
                          </Button>
                        </div>
                        <div className="grid max-h-56 grid-cols-3 gap-2 overflow-y-auto">
                          {inspection.gallery_items.map((item) => {
                            const active = selectedGallery.includes(item.index);
                            return (
                              <button
                                key={item.index}
                                type="button"
                                onClick={() => toggleGalleryIndex(item.index)}
                                className={`flex flex-col items-start gap-1 rounded-xl border p-2 text-left text-xs transition-all ${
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
                      </Tabs.Panel>
                    )}
                  </Tabs>
                </>
              )}
            </Modal.Body>

            <Modal.Footer className="flex items-center justify-between border-t border-separator pt-3">
              <Button variant="tertiary" size="sm" onPress={() => onOpenChange(false)}>
                {t.cancel}
              </Button>
              <Button
                variant="primary"
                size="sm"
                isDisabled={
                  loading ||
                  !inspection ||
                  submitting ||
                  (inspection.gallery_items.length > 1 && selectedGallery.length === 0)
                }
                onPress={handleStartDownload}
              >
                <Download className="mr-1.5 h-3.5 w-3.5" />
                {submitting
                  ? "Queueing..."
                  : inspection && inspection.gallery_items.length > 1
                    ? `${t.downloadSelected} (${selectedGallery.length})`
                    : t.downloadNow}
              </Button>
            </Modal.Footer>
          </Modal.Dialog>
        </Modal.Container>
      </Modal.Backdrop>
    </Modal>
  );
}
