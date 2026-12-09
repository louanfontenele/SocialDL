import {
  ArrowLeftRight,
  Check,
  ChevronDown,
  Download,
  Film,
  GripVertical,
  Image as ImageIcon,
  KeyRound,
  Layers,
  Loader2,
  Music,
  Search,
  VolumeX,
  X,
} from "lucide-react";
import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { OverlayCornerPref, OverlaySizePref } from "../api/client";
import {
  type DownloadPreferences,
  type DownloadMode,
  type MediaInspection,
  type QualityPresetOption,
  defaultDownloadPreferences,
} from "../api/types";
import { formatBytes } from "../core/formatters";
import type { TranslationDictionary } from "../i18n/translations";
import {
  type HoveredMediaTarget,
  detectActiveViewportVideo,
  detectHoveredMediaAtPoint,
  getVisibleElementRect,
  getVideoQualityHint,
} from "../platforms/detector";

interface VideoCornerOverlayProps {
  corner: OverlayCornerPref;
  sizePref: OverlaySizePref;
  onSetCorner: (next: OverlayCornerPref) => void;
  connState: "checking" | "online_paired" | "online_unpaired" | "offline";
  onOpenPairing: () => void;
  onQuickDownload: (
    url: string,
    prefs: DownloadPreferences,
    fallbackMediaUrl?: string,
  ) => Promise<boolean>;
  onFetchInspection: (url: string) => Promise<MediaInspection>;
  onInspect: (url: string, mode?: DownloadMode) => void;
  t: TranslationDictionary;
}

interface OverlayPosition {
  top: number;
  left: number;
  alignRight: boolean;
  openUpward: boolean;
  compact: boolean;
}

const DEFAULT_PILL_WIDTH = 224;
const DEFAULT_PILL_HEIGHT = 34;
const COMPACT_PILL_WIDTH = 112;
const COMPACT_PILL_HEIGHT = 32;
const COMPACT_WIDTH_THRESHOLD = 460;
const COMPACT_HEIGHT_THRESHOLD = 260;

function resolveIsCompact(rect: DOMRect, sizePref: OverlaySizePref): boolean {
  if (sizePref === "compact") return true;
  if (sizePref === "full") return false;
  return rect.width < COMPACT_WIDTH_THRESHOLD || rect.height < COMPACT_HEIGHT_THRESHOLD;
}

/**
 * Checks if a small native player button (e.g. TikTok mute/search icon, X/Instagram audio toggle)
 * sits right at `(x, y)` inside the video corner so we can nudge clear of it.
 */
function hasNativeControlAtPoint(videoEl: Element, x: number, y: number): boolean {
  if (typeof document.elementsFromPoint !== "function") return false;
  if (x < 2 || y < 2 || x > window.innerWidth - 2 || y > window.innerHeight - 2) {
    return false;
  }
  const hits = document.elementsFromPoint(x, y);
  for (const el of hits) {
    if (el.id === "socialdl-shadow-host") continue;
    if (el === videoEl || el.contains(videoEl)) break;
    const interactive = el.closest(
      'button, [role="button"], [role="slider"], input, a[href]',
    );
    if (interactive && !interactive.contains(videoEl)) {
      const r = interactive.getBoundingClientRect();
      if (r.width > 0 && r.width <= 120 && r.height > 0 && r.height <= 90) {
        return true;
      }
    }
  }
  return false;
}

export function VideoCornerOverlay({
  corner,
  sizePref,
  onSetCorner,
  connState,
  onOpenPairing,
  onQuickDownload,
  onFetchInspection,
  onInspect,
  t,
}: VideoCornerOverlayProps) {
  const [target, setTarget] = useState<HoveredMediaTarget | null>(null);
  const [pos, setPos] = useState<OverlayPosition | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [justQueued, setJustQueued] = useState(false);
  const [restingFade, setRestingFade] = useState(false);
  const [qualityOptions, setQualityOptions] = useState<QualityPresetOption[] | null>(null);
  const [loadingQualities, setLoadingQualities] = useState(false);

  const pillRef = useRef<HTMLDivElement | null>(null);
  const posRef = useRef<OverlayPosition | null>(null);
  const onFetchInspectionRef = useRef(onFetchInspection);
  onFetchInspectionRef.current = onFetchInspection;
  const inspectionCacheRef = useRef<Map<string, { ts: number; options: QualityPresetOption[] }>>(new Map());
  const hoveringOverlayRef = useRef(false);
  const hideTimerRef = useRef<number | null>(null);
  const fadeTimerRef = useRef<number | null>(null);
  const rafPendingRef = useRef(false);
  const scrollRafRef = useRef(false);
  const lastPointerRef = useRef<{ x: number; y: number } | null>(null);
  const activeElementRef = useRef<Element | null>(null);
  const dismissedElementsRef = useRef<WeakSet<Element>>(new WeakSet());
  const customDragOffsetRef = useRef<{ dx: number; dy: number } | null>(null);
  const draggingRef = useRef<{
    startX: number;
    startY: number;
    origLeft: number;
    origTop: number;
  } | null>(null);

  const computeSmartPosition = useCallback(
    (
      mediaEl: Element,
      rect: DOMRect,
      activeCorner: OverlayCornerPref,
    ): OverlayPosition | null => {
      if (activeCorner === "disabled") return null;

      const compact = resolveIsCompact(rect, sizePref);
      const inset = compact ? 8 : 10;
      const domW = pillRef.current?.offsetWidth || 0;
      const domH = pillRef.current?.offsetHeight || 0;
      // Avoid using stale previous-mode DOM width when switching between full and compact media
      const sameModeAsDom = posRef.current?.compact === compact;
      const measuredW =
        sameModeAsDom && domW > 0 ? domW : compact ? COMPACT_PILL_WIDTH : DEFAULT_PILL_WIDTH;
      const measuredH =
        sameModeAsDom && domH > 0 ? domH : compact ? COMPACT_PILL_HEIGHT : DEFAULT_PILL_HEIGHT;

      if (customDragOffsetRef.current) {
        const clampedLeft = Math.max(
          8,
          Math.min(
            window.innerWidth - measuredW - 8,
            rect.left + customDragOffsetRef.current.dx,
          ),
        );
        const clampedTop = Math.max(
          8,
          Math.min(
            window.innerHeight - measuredH - 8,
            rect.top + customDragOffsetRef.current.dy,
          ),
        );
        return {
          top: Math.round(clampedTop),
          left: Math.round(clampedLeft),
          alignRight: clampedLeft + measuredW / 2 > window.innerWidth / 2,
          openUpward: window.innerHeight - (clampedTop + measuredH) < 235,
          compact,
        };
      }

      const alignRight = activeCorner === "top-right";
      const idealLeft = alignRight
        ? Math.max(
            8,
            Math.min(window.innerWidth - measuredW - 8, rect.right - measuredW - inset),
          )
        : Math.max(8, Math.min(window.innerWidth - measuredW - 8, rect.left + inset));

      // Always place cleanly INSIDE the media frame's top corner (never covering post text above)
      let insideTop = Math.max(
        8,
        Math.min(window.innerHeight - measuredH - 8, rect.top + inset),
      );
      const checkX = alignRight ? idealLeft + measuredW - 16 : idealLeft + 16;
      if (
        hasNativeControlAtPoint(mediaEl, checkX, insideTop + measuredH / 2) &&
        insideTop + 40 < rect.bottom - measuredH - 8
      ) {
        insideTop += 38;
      }

      return {
        top: Math.round(insideTop),
        left: Math.round(idealLeft),
        alignRight,
        openUpward: window.innerHeight - (insideTop + measuredH) < 235,
        compact,
      };
    },
    [sizePref],
  );

  const clearTimers = useCallback(() => {
    if (hideTimerRef.current !== null) {
      window.clearTimeout(hideTimerRef.current);
      hideTimerRef.current = null;
    }
    if (fadeTimerRef.current !== null) {
      window.clearTimeout(fadeTimerRef.current);
      fadeTimerRef.current = null;
    }
  }, []);

  const armRestingFade = useCallback(() => {
    if (fadeTimerRef.current !== null) window.clearTimeout(fadeTimerRef.current);
    setRestingFade(false);
    fadeTimerRef.current = window.setTimeout(() => {
      if (!hoveringOverlayRef.current && !draggingRef.current) {
        setRestingFade(true);
      }
    }, 2600);
  }, []);

  const lockTarget = useCallback(
    (found: HoveredMediaTarget, activeCorner: OverlayCornerPref) => {
      if (dismissedElementsRef.current.has(found.element)) return;
      if (hideTimerRef.current !== null) {
        window.clearTimeout(hideTimerRef.current);
        hideTimerRef.current = null;
      }
      if (activeElementRef.current !== found.element) {
        setMenuOpen(false);
        setJustQueued(false);
        customDragOffsetRef.current = null;
      }
      activeElementRef.current = found.element;
      setTarget(found);
      setPos(computeSmartPosition(found.element, found.rect, activeCorner));
      armRestingFade();
    },
    [armRestingFade, computeSmartPosition],
  );

  const scheduleHideIfNoActiveVideo = useCallback(
    (activeCorner: OverlayCornerPref) => {
      if (hideTimerRef.current !== null) window.clearTimeout(hideTimerRef.current);
      hideTimerRef.current = window.setTimeout(() => {
        hideTimerRef.current = null;
        if (hoveringOverlayRef.current || draggingRef.current) return;
        // On vertical feeds (TikTok / Shorts / Reels), keep subtle pill anchored to actively playing video
        const playing = detectActiveViewportVideo(true);
        if (playing && !dismissedElementsRef.current.has(playing.element)) {
          activeElementRef.current = playing.element;
          setTarget(playing);
          setPos(computeSmartPosition(playing.element, playing.rect, activeCorner));
          setRestingFade(true);
          return;
        }
        setMenuOpen(false);
        setTarget(null);
        setPos(null);
        activeElementRef.current = null;
      }, 650);
    },
    [computeSmartPosition],
  );

  useEffect(() => {
    if (corner === "disabled") {
      setTarget(null);
      setPos(null);
      setMenuOpen(false);
      return;
    }

    // Initial & playback auto-detection so TikTok / Shorts / Reels show the pill immediately
    const syncActivePlayingVideo = () => {
      if (document.hidden || hoveringOverlayRef.current || draggingRef.current) return;
      const activeVid = detectActiveViewportVideo(true);
      if (activeVid && !dismissedElementsRef.current.has(activeVid.element)) {
        lockTarget(activeVid, corner);
      }
    };

    const initTimer = window.setTimeout(syncActivePlayingVideo, 350);
    let pointerFrame = 0;
    let scrollFrame = 0;
    let clickTimer: number | undefined;
    let lastProbe = -Infinity;

    // Capture-phase pointermove pierces TikTok xgplayer & custom player stopPropagation()
    const onPointerMove = (e: PointerEvent | MouseEvent) => {
      if (draggingRef.current && activeElementRef.current) {
        const dxScreen = e.clientX - draggingRef.current.startX;
        const dyScreen = e.clientY - draggingRef.current.startY;
        const nextLeft = Math.max(
          8,
          Math.min(
            window.innerWidth - (pillRef.current?.offsetWidth || DEFAULT_PILL_WIDTH) - 8,
            draggingRef.current.origLeft + dxScreen,
          ),
        );
        const nextTop = Math.max(
          8,
          Math.min(
            window.innerHeight - (pillRef.current?.offsetHeight || DEFAULT_PILL_HEIGHT) - 8,
            draggingRef.current.origTop + dyScreen,
          ),
        );
        const rect = getVisibleElementRect(activeElementRef.current);
        customDragOffsetRef.current = {
          dx: nextLeft - rect.left,
          dy: nextTop - rect.top,
        };
        setPos({
          top: Math.round(nextTop),
          left: Math.round(nextLeft),
          alignRight: nextLeft > rect.left + rect.width / 2,
          openUpward: window.innerHeight - (nextTop + DEFAULT_PILL_HEIGHT) < 235,
          compact: resolveIsCompact(rect, sizePref),
        });
        return;
      }

      if (hoveringOverlayRef.current) {
        setRestingFade(false);
        return;
      }

      const { clientX, clientY, target: evtTarget } = e;
      lastPointerRef.current = { x: clientX, y: clientY };
      if (document.hidden || rafPendingRef.current || performance.now() - lastProbe < 80) return;
      lastProbe = performance.now();
      rafPendingRef.current = true;
      pointerFrame = window.requestAnimationFrame(() => {
        rafPendingRef.current = false;
        const found = detectHoveredMediaAtPoint(clientX, clientY, evtTarget, true);
        if (found && !dismissedElementsRef.current.has(found.element)) {
          lockTarget(found, corner);
        } else if (activeElementRef.current && !menuOpen && hideTimerRef.current === null) {
          scheduleHideIfNoActiveVideo(corner);
        }
      });
    };

    const onPointerUp = () => {
      if (!draggingRef.current) return;
      const el = activeElementRef.current;
      draggingRef.current = null;
      const curPos = posRef.current;
      if (el && curPos) {
        const rect = getVisibleElementRect(el);
        const pillMid = curPos.left + (pillRef.current?.offsetWidth || DEFAULT_PILL_WIDTH) / 2;
        const preferred: OverlayCornerPref =
          pillMid < rect.left + rect.width / 2 ? "top-left" : "top-right";
        if (preferred !== corner) {
          onSetCorner(preferred);
        }
      }
    };

    const syncPositionOnScrollOrResize = () => {
      if (document.fullscreenElement) {
        setTarget(null);
        setPos(null);
        setMenuOpen(false);
        return;
      }
      if (scrollRafRef.current) return;
      scrollRafRef.current = true;
      scrollFrame = window.requestAnimationFrame(() => {
        scrollRafRef.current = false;
        if (hoveringOverlayRef.current || draggingRef.current) return;

        // 1. Re-probe media directly under the stationary cursor first so scrolling from an Image post
        //    to a Video post (or sliding a carousel from Image -> Video) switches immediately!
        if (lastPointerRef.current) {
          const underCursor = detectHoveredMediaAtPoint(
            lastPointerRef.current.x,
            lastPointerRef.current.y,
            null,
            true,
          );
          if (underCursor && !dismissedElementsRef.current.has(underCursor.element)) {
            lockTarget(underCursor, corner);
            return;
          }
        }

        // 2. If nothing is directly under the cursor, prefer an actively playing dominant viewport video
        const playingVid = detectActiveViewportVideo(true);
        if (playingVid && !dismissedElementsRef.current.has(playingVid.element)) {
          lockTarget(playingVid, corner);
          return;
        }

        // 3. Otherwise keep tracking current target while it remains comfortably inside the viewport
        const el = activeElementRef.current;
        if (!el || !el.isConnected) {
          setTarget(null);
          setPos(null);
          setMenuOpen(false);
          activeElementRef.current = null;
          return;
        }
        const rect = getVisibleElementRect(el);
        if (rect.bottom < 80 || rect.top > window.innerHeight - 80) {
          activeElementRef.current = null;
          setTarget(null);
          setPos(null);
          setMenuOpen(false);
          return;
        }
        setTarget((prev) => (prev ? { ...prev, rect } : prev));
        setPos(computeSmartPosition(el, rect, corner));
      });
    };

    // Re-check media shortly after clicks (handles Instagram / X / TikTok carousel Next/Prev slide buttons!)
    const onPageClick = () => {
      if (hoveringOverlayRef.current) return;
      if (clickTimer !== undefined) window.clearTimeout(clickTimer);
      clickTimer = window.setTimeout(syncPositionOnScrollOrResize, 140);
    };

    window.addEventListener("pointermove", onPointerMove, { capture: true, passive: true });
    window.addEventListener("pointerup", onPointerUp, { capture: true, passive: true });
    window.addEventListener("click", onPageClick, { capture: true, passive: true });
    window.addEventListener("scroll", syncPositionOnScrollOrResize, {
      capture: true,
      passive: true,
    });
    window.addEventListener("resize", syncPositionOnScrollOrResize, { passive: true });
    document.addEventListener("play", syncActivePlayingVideo, true);
    document.addEventListener("loadeddata", syncPositionOnScrollOrResize, true);
    document.addEventListener("loadedmetadata", syncPositionOnScrollOrResize, true);
    document.addEventListener("fullscreenchange", syncPositionOnScrollOrResize);

    return () => {
      window.clearTimeout(initTimer);
      window.cancelAnimationFrame(pointerFrame);
      window.cancelAnimationFrame(scrollFrame);
      if (clickTimer !== undefined) window.clearTimeout(clickTimer);
      rafPendingRef.current = false;
      scrollRafRef.current = false;
      window.removeEventListener("pointermove", onPointerMove, true);
      window.removeEventListener("pointerup", onPointerUp, true);
      window.removeEventListener("click", onPageClick, true);
      window.removeEventListener("scroll", syncPositionOnScrollOrResize, true);
      window.removeEventListener("resize", syncPositionOnScrollOrResize);
      document.removeEventListener("play", syncActivePlayingVideo, true);
      document.removeEventListener("loadeddata", syncPositionOnScrollOrResize, true);
      document.removeEventListener("loadedmetadata", syncPositionOnScrollOrResize, true);
      document.removeEventListener("fullscreenchange", syncPositionOnScrollOrResize);
      clearTimers();
    };
  }, [
    clearTimers,
    computeSmartPosition,
    corner,
    lockTarget,
    menuOpen,
    onSetCorner,
    scheduleHideIfNoActiveVideo,
    sizePref,
  ]);

  useEffect(() => {
    posRef.current = pos;
  }, [pos]);

  // Snap horizontal position to the actual rendered pill width (eliminates 1-frame offset on mode switch)
  useLayoutEffect(() => {
    if (!pos || !target || !pillRef.current || customDragOffsetRef.current || draggingRef.current) {
      return;
    }
    const actualW = pillRef.current.offsetWidth;
    if (actualW <= 0) return;
    const inset = pos.compact ? 8 : 10;
    const exactLeft = pos.alignRight
      ? Math.round(
          Math.max(8, Math.min(window.innerWidth - actualW - 8, target.rect.right - actualW - inset)),
        )
      : Math.round(Math.max(8, Math.min(window.innerWidth - actualW - 8, target.rect.left + inset)));
    if (Math.abs(exactLeft - pos.left) > 1) {
      setPos((prev) => (prev ? { ...prev, left: exactLeft } : prev));
    }
  }, [pos, target, submitting, justQueued, connState]);

  const targetPostUrl = target?.postUrl ?? null;
  const targetKind = target?.kind ?? null;
  const targetVideo = target?.videoElement;

  // Adaptive streams change resolution without replacing the video element.
  useEffect(() => {
    if (!targetVideo) return;
    const update = () => {
      const hint = getVideoQualityHint(targetVideo);
      setTarget((prev) => prev?.videoElement === targetVideo && prev.qualityHint !== hint
        ? { ...prev, qualityHint: hint }
        : prev);
    };
    update();
    targetVideo.addEventListener("resize", update);
    targetVideo.addEventListener("loadedmetadata", update);
    targetVideo.addEventListener("emptied", update);
    return () => {
      targetVideo.removeEventListener("resize", update);
      targetVideo.removeEventListener("loadedmetadata", update);
      targetVideo.removeEventListener("emptied", update);
    };
  }, [targetVideo]);

  // Fetch real available video qualities lazily when the quality dropdown opens (cached per URL).
  // Depend strictly on primitive `targetPostUrl` & `targetKind` so hover/scroll rect updates or parent
  // re-renders NEVER abort and respawn `POST /api/v1/media/inspect` in a loop.
  useEffect(() => {
    if (!menuOpen || !targetPostUrl || targetKind !== "video" || connState !== "online_paired") {
      return;
    }
    const cached = inspectionCacheRef.current.get(targetPostUrl);
    if (cached && Date.now() - cached.ts < 5 * 60_000) {
      setQualityOptions(cached.options);
      setLoadingQualities(false);
      return;
    }

    let cancelled = false;
    setQualityOptions(null);
    setLoadingQualities(true);
    void onFetchInspectionRef
      .current(targetPostUrl)
      .then((res) => {
        if (cancelled) return;
        const opts = res.quality_options ?? [];
        if (inspectionCacheRef.current.size > 40) {
          const oldest = inspectionCacheRef.current.keys().next().value;
          if (oldest) inspectionCacheRef.current.delete(oldest);
        }
        inspectionCacheRef.current.set(targetPostUrl, { ts: Date.now(), options: opts });
        setQualityOptions(opts);
      })
      .catch(() => {
        if (!cancelled) setQualityOptions([]);
      })
      .finally(() => {
        if (!cancelled) setLoadingQualities(false);
      });

    return () => {
      cancelled = true;
    };
  }, [menuOpen, targetPostUrl, targetKind, connState]);

  useEffect(() => {
    const el = activeElementRef.current;
    if (el && el.isConnected && corner !== "disabled") {
      customDragOffsetRef.current = null;
      const rect = getVisibleElementRect(el);
      setTarget((prev) => (prev ? { ...prev, rect } : prev));
      setPos(computeSmartPosition(el, rect, corner));
    }
  }, [corner, sizePref, computeSmartPosition]);

  if (corner === "disabled" || !target || !pos) {
    return null;
  }

  // The badge describes observed playback, not an unverified maximum available stream.
  const playbackQuality = target.kind === "video" ? target.qualityHint : undefined;
  const qualityBadge = playbackQuality === "4320p" ? "8K"
    : playbackQuality === "2160p" ? "4K"
    : playbackQuality === "1440p" ? "QHD"
    : playbackQuality === "1080p" ? "FULL HD"
    : playbackQuality === "720p" ? "HD"
    : playbackQuality;
  const triggerDownload = async (prefs: DownloadPreferences) => {
    setMenuOpen(false);
    if (connState === "online_unpaired") {
      onOpenPairing();
      return;
    }
    setSubmitting(true);
    try {
      const ok = await onQuickDownload(target.postUrl, prefs, target.directMediaUrl);
      if (ok) {
        setJustQueued(true);
        window.setTimeout(() => setJustQueued(false), 2200);
      }
    } finally {
      setSubmitting(false);
    }
  };

  const dismissCurrentVideo = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    dismissedElementsRef.current.add(target.element);
    setMenuOpen(false);
    setTarget(null);
    setPos(null);
    activeElementRef.current = null;
  };

  return (
    <div
      ref={pillRef}
      data-socialdl-video-overlay="true"
      onMouseEnter={() => {
        hoveringOverlayRef.current = true;
        setRestingFade(false);
        if (hideTimerRef.current !== null) {
          window.clearTimeout(hideTimerRef.current);
          hideTimerRef.current = null;
        }
      }}
      onMouseLeave={() => {
        hoveringOverlayRef.current = false;
        if (!menuOpen) {
          armRestingFade();
        }
      }}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      style={{
        position: "fixed",
        top: `${pos.top}px`,
        left: `${pos.left}px`,
        zIndex: 2147483644,
      }}
      className={`pointer-events-auto select-none transition-opacity duration-200 ${
        restingFade && !menuOpen ? "opacity-60 hover:opacity-100" : "opacity-100"
      }`}
    >
      {/* Adaptive Split Download Pill — Full on standard videos, Compact `[ icon | ▾ ]` on smaller videos/media */}
      <div
        className={`flex items-center overflow-hidden rounded-xl border border-white/22 bg-zinc-950/92 text-zinc-50 shadow-[0_6px_20px_rgba(0,0,0,0.45),0_1px_2px_rgba(0,0,0,0.3)] backdrop-blur-md ${
          pos.compact ? "h-[32px]" : "h-[34px]"
        }`}
      >
        {/* 6-dot Drag Handle (Full Mode) */}
        {!pos.compact && (
          <>
            <div
              role="presentation"
              title="Drag to reposition button"
              onPointerDown={(e) => {
                e.preventDefault();
                e.stopPropagation();
                draggingRef.current = {
                  startX: e.clientX,
                  startY: e.clientY,
                  origLeft: pos.left,
                  origTop: pos.top,
                };
              }}
              className="flex h-full cursor-grab items-center px-1.5 text-zinc-400 transition-colors hover:bg-white/10 hover:text-zinc-100 active:cursor-grabbing"
            >
              <GripVertical className="h-3.5 w-3.5" />
            </div>

            <span className="h-4 w-px bg-white/14" aria-hidden="true" />
          </>
        )}

        {/* Primary Download Action */}
        <button
          type="button"
          disabled={submitting}
          title={
            target.kind === "video"
              ? `${t.overlayDownloadVideo} (${playbackQuality ? `${t.overlayPlaybackQuality}: ${playbackQuality}` : t.overlayBestBadge})`
              : target.kind === "image"
                ? target.isGallery
                  ? t.overlayDownloadGallery
                  : t.overlayDownloadImage
                : t.overlayDownloadMedia
          }
          aria-label={
            target.kind === "video"
              ? t.overlayDownloadVideo
              : target.kind === "image"
                ? target.isGallery
                  ? t.overlayDownloadGallery
                  : t.overlayDownloadImage
                : t.overlayDownloadMedia
          }
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            const defaultMode =
              target.kind === "video"
                ? "auto"
                : target.isGallery
                  ? "gallery"
                  : "image";
            void triggerDownload(defaultDownloadPreferences(defaultMode));
          }}
          className={`flex h-full cursor-pointer items-center justify-center gap-1.5 text-[12.5px] font-semibold text-zinc-50 transition-colors hover:bg-blue-600 hover:text-white focus-visible:outline-2 focus-visible:outline-blue-400 ${
            pos.compact ? "px-2" : "px-2.5"
          }`}
        >
          {submitting ? (
            <>
              <Loader2 className="h-3.5 w-3.5 animate-spin text-blue-400" />
              {!pos.compact && <span>Sending...</span>}
            </>
          ) : justQueued ? (
            <>
              <Check className="h-3.5 w-3.5 text-emerald-400" />
              {!pos.compact && <span>{t.overlayQueued}</span>}
            </>
          ) : connState === "online_unpaired" ? (
            <>
              <KeyRound className="h-3.5 w-3.5 text-amber-400" />
              {!pos.compact && <span>{t.pairBridge}</span>}
            </>
          ) : (
            <>
              <span className="flex h-5 w-5 items-center justify-center rounded-md bg-blue-500/25 text-blue-300">
                {target.kind === "image" ? (
                  <ImageIcon className="h-3.5 w-3.5" />
                ) : (
                  <Download className="h-3.5 w-3.5" />
                )}
              </span>
              {!pos.compact && (
                <>
                  <span>
                    {target.kind === "video"
                      ? t.overlayDownloadVideo
                      : target.kind === "image"
                        ? target.isGallery
                          ? t.overlayDownloadGallery
                          : t.overlayDownloadImage
                        : t.overlayDownloadMedia}
                  </span>
                  {target.kind !== "video" && <span className="rounded bg-blue-500/25 px-1.5 py-0.5 font-mono text-[10px] leading-none font-semibold text-blue-200">{t.overlayBestBadge}</span>}
                </>
              )}
              {target.kind === "video" && (
                <span title={`${t.overlayPlaybackQuality}: ${playbackQuality ?? "—"}`} className="whitespace-nowrap rounded bg-blue-500/25 px-1.5 py-0.5 font-mono text-[10px] leading-none font-semibold text-blue-200">
                  {qualityBadge ?? "—"}
                </span>
              )}
            </>
          )}
        </button>

        <span className="h-4 w-px bg-white/14" aria-hidden="true" />

        {/* Quality & Stream Inspector Dropdown Trigger */}
        <button
          type="button"
          aria-label="Download quality and stream options"
          aria-expanded={menuOpen}
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            setMenuOpen((prev) => !prev);
          }}
          className="flex h-full cursor-pointer items-center justify-center px-2 text-zinc-300 transition-colors hover:bg-white/12 hover:text-white"
        >
          <ChevronDown
            className={`h-3.5 w-3.5 transition-transform duration-150 ${
              menuOpen ? "rotate-180" : ""
            }`}
          />
        </button>

        {/* Dismiss on This Video (Full Mode; in Compact Mode available inside dropdown menu) */}
        {!pos.compact && (
          <>
            <span className="h-4 w-px bg-white/14" aria-hidden="true" />
            <button
              type="button"
              title={t.overlayHideOnMedia}
              aria-label={t.overlayHideOnMedia}
              onClick={dismissCurrentVideo}
              className="flex h-full cursor-pointer items-center justify-center px-1.5 text-zinc-400 transition-colors hover:bg-red-500/25 hover:text-red-200"
            >
              <X className="h-3 w-3" />
            </button>
          </>
        )}
      </div>

      {/* Viewport-fitted Quality, Audio & Direct Stream URL Dropdown */}
      {menuOpen && (
        <div
          role="menu"
          style={{
            position: "absolute",
            ...(pos.openUpward ? { bottom: "42px" } : { top: "42px" }),
            ...(pos.alignRight ? { right: 0 } : { left: 0 }),
          }}
          className="z-[2147483645] flex w-60 flex-col gap-0.5 rounded-xl border border-white/16 bg-zinc-950/96 p-1.5 text-xs text-zinc-100 shadow-2xl backdrop-blur-md"
        >
          {target.kind === "image" ? (
            <>
              <button
                type="button"
                role="menuitem"
                onClick={() =>
                  void triggerDownload(
                    defaultDownloadPreferences(target.isGallery ? "gallery" : "image"),
                  )
                }
                className="flex cursor-pointer items-center justify-between gap-2 rounded-lg bg-blue-500/15 px-2.5 py-1.5 text-left font-semibold text-blue-100 transition-colors hover:bg-blue-500/25"
              >
                <span className="flex items-center gap-2">
                  <ImageIcon className="h-3.5 w-3.5 text-blue-400" />
                  <span>{t.overlayOriginalImage}</span>
                </span>
                <span className="flex items-center gap-1">
                  {target.qualityHint && (
                    <span className="font-mono text-[10px] text-blue-200">
                      {target.qualityHint}
                    </span>
                  )}
                  <Check className="h-3.5 w-3.5 shrink-0 text-blue-400" />
                </span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() => void triggerDownload(defaultDownloadPreferences("gallery"))}
                className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
              >
                <Layers className="h-3.5 w-3.5 text-zinc-400" />
                <span>{t.overlayAllGalleryImages}</span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() =>
                  void triggerDownload({
                    ...defaultDownloadPreferences("image"),
                    image_format: "png",
                  })
                }
                className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
              >
                <ImageIcon className="h-3.5 w-3.5 text-zinc-400" />
                <span>{t.overlayImagePng}</span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() =>
                  void triggerDownload({
                    ...defaultDownloadPreferences("image"),
                    image_format: "jpeg",
                  })
                }
                className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
              >
                <ImageIcon className="h-3.5 w-3.5 text-zinc-400" />
                <span>{t.overlayImageJpg}</span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() =>
                  void triggerDownload({
                    ...defaultDownloadPreferences("image"),
                    image_format: "webp",
                  })
                }
                className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
              >
                <ImageIcon className="h-3.5 w-3.5 text-zinc-400" />
                <span>{t.overlayImageWebp}</span>
              </button>
            </>
          ) : (
            <button
              type="button"
              role="menuitem"
              onClick={() => void triggerDownload(defaultDownloadPreferences("auto"))}
              className="flex cursor-pointer items-center justify-between gap-2 rounded-lg bg-blue-500/15 px-2.5 py-1.5 text-left font-semibold text-blue-100 transition-colors hover:bg-blue-500/25"
            >
              <span className="flex items-center gap-2">
                <Film className="h-3.5 w-3.5 text-blue-400" />
                <span>{t.overlayBestAuto}</span>
              </span>
              <Check className="h-3.5 w-3.5 shrink-0 text-blue-400" />
            </button>
          )}

          {target.kind === "video" && (
            <>
              {loadingQualities && (
                <div className="flex items-center gap-2 px-2.5 py-1.5 text-[11px] text-zinc-400">
                  <Loader2 className="h-3 w-3 animate-spin text-blue-400" />
                  <span>{t.overlayLoadingQualities}</span>
                </div>
              )}

              {!loadingQualities && qualityOptions && qualityOptions.length > 0 && (
                <div className="flex max-h-56 flex-col gap-0.5 overflow-y-auto py-0.5">
                  {qualityOptions.map((opt) => (
                    <button
                      key={opt.format_id}
                      type="button"
                      role="menuitem"
                      onClick={() =>
                        void triggerDownload({
                          ...defaultDownloadPreferences("video"),
                          format_id: opt.format_id,
                          max_height: opt.tier ?? null,
                          max_fps: opt.fps ?? null,
                          video_container: "mp4",
                        })
                      }
                      className="flex cursor-pointer items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
                    >
                      <span className="flex items-center gap-1.5 font-medium">
                        <Film className="h-3.5 w-3.5 shrink-0 text-zinc-400" />
                        <span>{opt.label}</span>
                        {opt.badge && (
                          <span className="rounded bg-white/15 px-1 py-0.5 text-[9px] leading-none font-bold tracking-wide text-zinc-200">
                            {opt.badge}
                          </span>
                        )}
                      </span>
                      {opt.filesize_bytes !== null && (
                        <span className="font-mono text-[10px] text-zinc-400 tabular-nums">
                          {formatBytes(opt.filesize_bytes, opt.is_estimated_size)}
                        </span>
                      )}
                    </button>
                  ))}
                </div>
              )}

              {!loadingQualities && (!qualityOptions || qualityOptions.length === 0) && (
                <>
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() =>
                      void triggerDownload({
                        ...defaultDownloadPreferences("video"),
                        max_height: 1080,
                        video_container: "mp4",
                      })
                    }
                    className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
                  >
                    <Film className="h-3.5 w-3.5 text-zinc-400" />
                    <span>{t.overlayMp41080}</span>
                  </button>

                  <button
                    type="button"
                    role="menuitem"
                    onClick={() =>
                      void triggerDownload({
                        ...defaultDownloadPreferences("video"),
                        max_height: 720,
                        video_container: "mp4",
                      })
                    }
                    className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
                  >
                    <Film className="h-3.5 w-3.5 text-zinc-400" />
                    <span>{t.overlayMp4720}</span>
                  </button>
                </>
              )}

              <button
                type="button"
                role="menuitem"
                onClick={() => void triggerDownload(defaultDownloadPreferences("audio"))}
                className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
              >
                <Music className="h-3.5 w-3.5 text-zinc-400" />
                <span>{t.overlayAudioOnly}</span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() => void triggerDownload(defaultDownloadPreferences("video_mute"))}
                className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-100 transition-colors hover:bg-white/12"
              >
                <VolumeX className="h-3.5 w-3.5 text-zinc-400" />
                <span>{t.modeMute}</span>
              </button>
            </>
          )}

          <div className="my-1 h-px bg-white/12" />

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setMenuOpen(false);
              onInspect(target.postUrl, target.kind === "image" ? "gallery" : "auto");
            }}
            className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left font-medium text-blue-400 transition-colors hover:bg-blue-500/15"
          >
            <Search className="h-3.5 w-3.5" />
            <span>{t.overlayInspectUrls}</span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              customDragOffsetRef.current = null;
              onSetCorner(corner === "top-right" ? "top-left" : "top-right");
              setMenuOpen(false);
            }}
            className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-300 transition-colors hover:bg-white/10 hover:text-white"
          >
            <ArrowLeftRight className="h-3.5 w-3.5" />
            <span>{t.overlaySwitchCorner}</span>
          </button>

          {pos.compact && (
            <button
              type="button"
              role="menuitem"
              onClick={dismissCurrentVideo}
              className="flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-zinc-400 transition-colors hover:bg-red-500/20 hover:text-red-200"
            >
              <X className="h-3.5 w-3.5" />
              <span>{t.overlayHideOnMedia}</span>
            </button>
          )}
        </div>
      )}
    </div>
  );
}
