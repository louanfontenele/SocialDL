import {
  ArrowLeftRight,
  Check,
  ChevronDown,
  Download,
  Film,
  Music,
  Search,
  VolumeX,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import type { OverlayCornerPref } from "../api/client";
import { type DownloadPreferences, defaultDownloadPreferences } from "../api/types";
import type { TranslationDictionary } from "../i18n/translations";
import {
  type HoveredMediaTarget,
  detectHoveredMediaAtPoint,
} from "../platforms/detector";

interface VideoCornerOverlayProps {
  corner: OverlayCornerPref;
  onToggleCorner: () => void;
  onQuickDownload: (url: string, prefs: DownloadPreferences) => Promise<void>;
  onInspect: (url: string) => void;
  t: TranslationDictionary;
}

export function VideoCornerOverlay({
  corner,
  onToggleCorner,
  onQuickDownload,
  onInspect,
  t,
}: VideoCornerOverlayProps) {
  const [target, setTarget] = useState<HoveredMediaTarget | null>(null);
  const [coords, setCoords] = useState<{ top: number; left: number; alignRight: boolean } | null>(
    null,
  );
  const [menuOpen, setMenuOpen] = useState(false);
  const [justQueued, setJustQueued] = useState(false);

  const hoveringOverlayRef = useRef(false);
  const hideTimerRef = useRef<number | null>(null);
  const rafPendingRef = useRef(false);
  const activeElementRef = useRef<Element | null>(null);

  const computeCoords = useCallback(
    (rect: DOMRect, activeCorner: OverlayCornerPref) => {
      if (activeCorner === "disabled") return null;
      const top = Math.max(10, Math.min(window.innerHeight - 52, rect.top + 12));
      if (activeCorner === "top-left") {
        const left = Math.max(10, Math.min(window.innerWidth - 190, rect.left + 12));
        return { top, left, alignRight: false };
      }
      // top-right: `left` stores distance from viewport left for right edge anchor
      const rightEdge = Math.max(180, Math.min(window.innerWidth - 10, rect.right - 12));
      return { top, left: rightEdge, alignRight: true };
    },
    [],
  );

  const clearHideTimer = () => {
    if (hideTimerRef.current !== null) {
      window.clearTimeout(hideTimerRef.current);
      hideTimerRef.current = null;
    }
  };

  const scheduleHide = useCallback(() => {
    clearHideTimer();
    hideTimerRef.current = window.setTimeout(() => {
      if (!hoveringOverlayRef.current) {
        setMenuOpen(false);
        setTarget(null);
        setCoords(null);
        activeElementRef.current = null;
      }
    }, 420);
  }, []);

  useEffect(() => {
    if (corner === "disabled") {
      setTarget(null);
      setCoords(null);
      setMenuOpen(false);
      return;
    }

    const onPointerMove = (e: MouseEvent) => {
      if (hoveringOverlayRef.current) {
        clearHideTimer();
        return;
      }
      if (rafPendingRef.current) return;
      rafPendingRef.current = true;

      const { clientX, clientY, target: evtTarget } = e;
      window.requestAnimationFrame(() => {
        rafPendingRef.current = false;
        const found = detectHoveredMediaAtPoint(clientX, clientY, evtTarget);
        if (found) {
          clearHideTimer();
          if (activeElementRef.current !== found.element) {
            setMenuOpen(false);
            setJustQueued(false);
          }
          activeElementRef.current = found.element;
          setTarget(found);
          setCoords(computeCoords(found.rect, corner));
        } else if (activeElementRef.current && !menuOpen) {
          scheduleHide();
        }
      });
    };

    const syncPositionOnScroll = () => {
      const el = activeElementRef.current;
      if (!el || !el.isConnected) {
        setTarget(null);
        setCoords(null);
        return;
      }
      if (document.fullscreenElement) {
        setTarget(null);
        setCoords(null);
        setMenuOpen(false);
        return;
      }
      const rect = el.getBoundingClientRect();
      if (rect.bottom < 40 || rect.top > window.innerHeight - 40) {
        setTarget(null);
        setCoords(null);
        setMenuOpen(false);
        activeElementRef.current = null;
        return;
      }
      setCoords(computeCoords(rect, corner));
    };

    window.addEventListener("mousemove", onPointerMove, { passive: true });
    window.addEventListener("scroll", syncPositionOnScroll, { passive: true, capture: true });
    window.addEventListener("resize", syncPositionOnScroll, { passive: true });
    document.addEventListener("fullscreenchange", syncPositionOnScroll);

    return () => {
      window.removeEventListener("mousemove", onPointerMove);
      window.removeEventListener("scroll", syncPositionOnScroll, true);
      window.removeEventListener("resize", syncPositionOnScroll);
      document.removeEventListener("fullscreenchange", syncPositionOnScroll);
      clearHideTimer();
    };
  }, [corner, computeCoords, menuOpen, scheduleHide]);

  // Recompute position immediately when user switches corner
  useEffect(() => {
    const el = activeElementRef.current;
    if (el && el.isConnected && corner !== "disabled") {
      setCoords(computeCoords(el.getBoundingClientRect(), corner));
    }
  }, [corner, computeCoords]);

  if (corner === "disabled" || !target || !coords) {
    return null;
  }

  const triggerDownload = async (prefs: DownloadPreferences) => {
    setMenuOpen(false);
    setJustQueued(true);
    await onQuickDownload(target.postUrl, prefs);
    window.setTimeout(() => setJustQueued(false), 1800);
  };

  return (
    <div
      data-socialdl-video-overlay="true"
      onMouseEnter={() => {
        hoveringOverlayRef.current = true;
        clearHideTimer();
      }}
      onMouseLeave={() => {
        hoveringOverlayRef.current = false;
        if (!menuOpen) {
          scheduleHide();
        }
      }}
      style={{
        position: "fixed",
        top: `${coords.top}px`,
        left: coords.alignRight ? undefined : `${coords.left}px`,
        right: coords.alignRight ? `${window.innerWidth - coords.left}px` : undefined,
        zIndex: 2147483635,
      }}
      className="pointer-events-auto select-none"
    >
      {/* Modern HeroUI v3 Split-Button Corner Pill */}
      <div className="flex items-center overflow-hidden rounded-xl border border-border bg-surface/92 text-foreground shadow-overlay backdrop-blur-md transition-opacity">
        <button
          type="button"
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            void triggerDownload(
              defaultDownloadPreferences(target.kind === "video" ? "auto" : "gallery"),
            );
          }}
          className="flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-foreground transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:outline-2 focus-visible:outline-accent"
        >
          {justQueued ? (
            <>
              <Check className="h-3.5 w-3.5 text-success" />
              <span>{t.overlayQueued}</span>
            </>
          ) : (
            <>
              <Download className="h-3.5 w-3.5 text-accent group-hover:text-current" />
              <span>
                {target.kind === "video"
                  ? t.overlayDownloadVideo
                  : t.overlayDownloadMedia}
              </span>
            </>
          )}
        </button>

        <span className="h-4 w-px bg-separator" aria-hidden="true" />

        <button
          type="button"
          aria-label="Download quality and stream options"
          aria-expanded={menuOpen}
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            setMenuOpen((prev) => !prev);
          }}
          className="flex items-center justify-center px-2 py-1.5 text-muted transition-colors hover:bg-surface-secondary hover:text-foreground focus-visible:outline-2 focus-visible:outline-accent"
        >
          <ChevronDown
            className={`h-3.5 w-3.5 transition-transform ${menuOpen ? "rotate-180" : ""}`}
          />
        </button>
      </div>

      {/* Quick Quality, Audio & Direct Stream URL Dropdown */}
      {menuOpen && (
        <div
          role="menu"
          className={`mt-1.5 flex w-56 flex-col gap-0.5 rounded-xl border border-border bg-overlay/96 p-1.5 text-xs text-overlay-foreground shadow-overlay backdrop-blur-md ${
            coords.alignRight ? "ml-auto" : "mr-auto"
          }`}
        >
          <button
            type="button"
            role="menuitem"
            onClick={() => void triggerDownload(defaultDownloadPreferences("auto"))}
            className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground transition-colors hover:bg-surface-secondary"
          >
            <Film className="h-3.5 w-3.5 text-accent" />
            <span>{t.overlayBestAuto}</span>
          </button>

          {target.kind === "video" && (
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
                className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground transition-colors hover:bg-surface-secondary"
              >
                <Film className="h-3.5 w-3.5 text-muted" />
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
                className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground transition-colors hover:bg-surface-secondary"
              >
                <Film className="h-3.5 w-3.5 text-muted" />
                <span>{t.overlayMp4720}</span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() => void triggerDownload(defaultDownloadPreferences("audio"))}
                className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground transition-colors hover:bg-surface-secondary"
              >
                <Music className="h-3.5 w-3.5 text-muted" />
                <span>{t.overlayAudioOnly}</span>
              </button>

              <button
                type="button"
                role="menuitem"
                onClick={() => void triggerDownload(defaultDownloadPreferences("video_mute"))}
                className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground transition-colors hover:bg-surface-secondary"
              >
                <VolumeX className="h-3.5 w-3.5 text-muted" />
                <span>{t.modeMute}</span>
              </button>
            </>
          )}

          <div className="my-1 h-px bg-separator" />

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setMenuOpen(false);
              onInspect(target.postUrl);
            }}
            className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left font-medium text-accent transition-colors hover:bg-accent/10"
          >
            <Search className="h-3.5 w-3.5" />
            <span>{t.overlayInspectUrls}</span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              onToggleCorner();
              setMenuOpen(false);
            }}
            className="flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-muted transition-colors hover:bg-surface-secondary hover:text-foreground"
          >
            <ArrowLeftRight className="h-3.5 w-3.5" />
            <span>{t.overlaySwitchCorner}</span>
          </button>
        </div>
      )}
    </div>
  );
}
