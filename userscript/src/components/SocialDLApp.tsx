import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Download,
  FileDown,
  FolderOpen,
  History,
  KeyRound,
  Layers,
  Moon,
  Pause,
  Play,
  RefreshCw,
  Search,
  Settings,
  Stethoscope,
  Sun,
  Trash2,
  Upload,
  Wrench,
  XCircle,
} from "lucide-react";
import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  BridgeApiError,
  type LocalBridgeClient,
  type OverlayCornerPref,
  type LauncherPref,
  type OverlaySizePref,
} from "../api/client";
import {
  type AppConfig,
  type DependencyInfo,
  type DiagnosticReport,
  type DownloadMode,
  type DownloadPreferences,
  type DownloadTask,
  type ErrorExplanation,
  type HistoryRecord,
  type MediaInspection,
  type UpdateCheckSummary,
  defaultDownloadPreferences,
} from "../api/types";
import { formatBytes, formatSpeed } from "../core/formatters";
import { gmNotify, gmRegisterMenu } from "../core/gm";
import { TRANSLATIONS, type SupportedLocale } from "../i18n/translations";
import {
  resolveCurrentPageMediaUrl,
  startContextualMediaDetector,
} from "../platforms/detector";
import { InspectionModal } from "./InspectionModal";
import { PairingModal } from "./PairingModal";
import {
  SdlButton,
  SdlCard,
  SdlChip,
  SdlDrawer,
  SdlProgressBar,
  SdlSwitch,
} from "./ShadowPrimitives";
import { VideoCornerOverlay } from "./VideoCornerOverlay";

interface SocialDLAppProps {
  client: LocalBridgeClient;
}

type BridgeConnectionState = "checking" | "online_paired" | "online_unpaired" | "offline";
type WorkspaceTabId = "queue" | "bulk" | "history" | "deps" | "settings" | "diagnostics";

export function SocialDLApp({ client }: SocialDLAppProps) {
  const [themePref, setThemePref] = useState<"system" | "light" | "dark">("system");
  const [systemDark, setSystemDark] = useState(
    () => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true,
  );
  const resolvedTheme = themePref === "system" ? (systemDark ? "dark" : "light") : themePref;

  const [locale, setLocale] = useState<SupportedLocale>("en-US");
  const [overlayCorner, setOverlayCorner] = useState<OverlayCornerPref>("top-right");
  const [overlaySize, setOverlaySize] = useState<OverlaySizePref>("auto");
  const [launcher, setLauncher] = useState<LauncherPref>("compact");
  const t = TRANSLATIONS[locale];

  const [connState, setConnState] = useState<BridgeConnectionState>("checking");
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [activeTab, setActiveTab] = useState<WorkspaceTabId>("queue");
  const [pairingOpen, setPairingOpen] = useState(false);
  const [inspectOpen, setInspectOpen] = useState(false);

  const [quickUrl, setQuickUrl] = useState(() => resolveCurrentPageMediaUrl() ?? "");
  const [quickMode, setQuickMode] = useState<DownloadMode>("auto");
  const [currentPageMediaUrl, setCurrentPageMediaUrl] = useState<string | null>(() =>
    resolveCurrentPageMediaUrl(),
  );

  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [queuePaused, setQueuePaused] = useState(false);
  const [history, setHistory] = useState<HistoryRecord[]>([]);
  const [dependencies, setDependencies] = useState<DependencyInfo[]>([]);
  const [updates, setUpdates] = useState<UpdateCheckSummary[]>([]);
  const [depProgress, setDepProgress] = useState<
    Record<string, { stage: string; percent: number | null }>
  >({});
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [installingTool, setInstallingTool] = useState<string | null>(null);

  const [settings, setSettings] = useState<AppConfig | null>(null);
  const [settingsSavedMsg, setSettingsSavedMsg] = useState(false);
  const [diagnostics, setDiagnostics] = useState<DiagnosticReport | null>(null);

  const [inspection, setInspection] = useState<MediaInspection | null>(null);
  const [inspectLoading, setInspectLoading] = useState(false);
  const [bannerError, setBannerError] = useState<ErrorExplanation | null>(null);

  const [bulkText, setBulkText] = useState("");
  const [bulkMode, setBulkMode] = useState<DownloadMode>("auto");
  const [bulkSummaryMsg, setBulkSummaryMsg] = useState<string | null>(null);
  const [cookiesStatusMsg, setCookiesStatusMsg] = useState<string | null>(null);
  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const cookiesFileInputRef = useRef<HTMLInputElement | null>(null);
  const sseConnectedRef = useRef(false);
  const refreshInFlightRef = useRef(false);
  const lastAutoProbeRef = useRef(0);
  const tasksRef = useRef<DownloadTask[]>([]);
  const [visible, setVisible] = useState(() => !document.hidden);

  // Sync system dark mode listener
  useEffect(() => {
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!mq) return;
    const handler = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", handler);
    return () => mq.removeEventListener("change", handler);
  }, []);

  const refreshBridgeData = useCallback(async () => {
    if (refreshInFlightRef.current) return;
    refreshInFlightRef.current = true;
    try {
      const health = await client.checkHealth();
      if (!health.online) {
        client.stopSse();
        sseConnectedRef.current = false;
        setConnState("offline");
        return;
      }
      if (!client.hasToken()) {
        setConnState("online_unpaired");
        return;
      }
      const [caps, dlList, histList, cfg] = await Promise.all([
        client.getCapabilities(),
        client.listDownloads(),
        client.listHistory(),
        client.getSettings(),
      ]);
      setConnState("online_paired");
      setBannerError((prev) =>
        prev?.code === "ERR_BRIDGE_OFFLINE" ? null : prev,
      );
      setQueuePaused(caps.queue_paused);
      setDependencies(caps.dependencies);
      setUpdates(caps.updates);
      setTasks(dlList);
      setHistory(histList);
      setSettings((previous) => previous ?? cfg);

      if (!sseConnectedRef.current) {
        const ok = await client.connectSseStream((evt) => {
          if (evt.event === "task_updated") {
            const updatedTask = evt.data;
            setTasks((prev) => {
              const exists = prev.some((x) => x.id === updatedTask.id);
              if (exists) {
                return prev.map((x) => (x.id === updatedTask.id ? updatedTask : x));
              }
              return [updatedTask, ...prev];
            });
            if (updatedTask.state === "completed") {
              gmNotify(
                "SocialDL Download Complete",
                updatedTask.title ?? updatedTask.canonical_url,
              );
              void client.listHistory().then(setHistory).catch(() => {});
            }
          } else if (evt.event === "queue_state_changed") {
            setQueuePaused(evt.data.paused);
          } else if (evt.event === "dependency_progress") {
            setDepProgress((prev) => ({
              ...prev,
              [evt.data.name]: { stage: evt.data.stage, percent: evt.data.percent },
            }));
          }
        });
        sseConnectedRef.current = ok;
      }
    } catch (err) {
      if (err instanceof BridgeApiError) {
        if (err.status === 401) {
          setConnState("online_unpaired");
        } else if (err.status === 429) {
          setConnState("online_paired");
        } else {
          setConnState("offline");
        }
      } else {
        setConnState("offline");
      }
    } finally {
      refreshInFlightRef.current = false;
    }
  }, [client]);

  // Initial load of saved preferences & bridge connection
  useEffect(() => {
    void (async () => {
      await client.init();
      const [savedTheme, savedLang, savedCorner, savedSize, savedLauncher] = await Promise.all([
        client.getStoredTheme(),
        client.getStoredLocale(),
        client.getStoredOverlayCorner(),
        client.getStoredOverlaySize(),
        client.getStoredLauncher(),
      ]);
      setThemePref(savedTheme);
      setLocale(savedLang);
      setOverlayCorner(savedCorner);
      setOverlaySize(savedSize);
      setLauncher(savedLauncher);
      await refreshBridgeData();
    })();
    return () => client.stopSse();
  }, [client, refreshBridgeData]);

  // Hidden tabs perform no automatic polling. Reconcile when returning to a tab.
  useEffect(() => {
    const onVisibility = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", onVisibility);
    return () => document.removeEventListener("visibilitychange", onVisibility);
  }, []);

  useEffect(() => {
    if (!visible) return;
    const throttledProbe = () => {
      const now = Date.now();
      if (document.hidden || now - lastAutoProbeRef.current < 3000) return;
      lastAutoProbeRef.current = now;
      void refreshBridgeData();
    };
    window.addEventListener("focus", throttledProbe);
    const timer = connState !== "online_paired" && drawerOpen
      ? window.setInterval(throttledProbe, 10000)
      : null;
    return () => {
      window.removeEventListener("focus", throttledProbe);
      if (timer !== null) window.clearInterval(timer);
    };
  }, [connState, drawerOpen, visible, refreshBridgeData]);

  useEffect(() => {
    tasksRef.current = tasks;
  }, [tasks]);

  useEffect(() => {
    if (drawerOpen && visible) void refreshBridgeData();
  }, [drawerOpen, visible, refreshBridgeData]);

  const hasActiveTasks = tasks.some(
    (x) => !["completed", "failed", "cancelled", "interrupted"].includes(x.state),
  );

  // Sequential polling: never overlap requests or reset timers on each progress update.
  useEffect(() => {
    if (!visible || connState !== "online_paired" || (!drawerOpen && !hasActiveTasks)) return;
    let disposed = false;
    let timer: number | undefined;
    const poll = async () => {
      try {
        const latest = await client.listDownloads();
        if (disposed) return;
        const previous = new Map(tasksRef.current.map((task) => [task.id, task.state]));
        const completed = latest.filter((task) =>
          task.state === "completed" && previous.has(task.id) && previous.get(task.id) !== "completed",
        );
        tasksRef.current = latest;
        setTasks(latest);
        if (completed.length > 0) {
          if (document.hasFocus()) {
            for (const item of completed) gmNotify("SocialDL Download Complete", item.title ?? item.canonical_url);
          }
          void client.listHistory().then((items) => { if (!disposed) setHistory(items); }).catch(() => {});
        }
      } catch (error) {
        if (!disposed) {
          if (error instanceof BridgeApiError && error.status === 401) setConnState("online_unpaired");
          else if (!(error instanceof BridgeApiError && error.status === 429)) setConnState("offline");
        }
      } finally {
        if (!disposed) timer = window.setTimeout(poll, hasActiveTasks ? 1500 : 10000);
      }
    };
    timer = window.setTimeout(poll, hasActiveTasks ? 1500 : 10000);
    return () => {
      disposed = true;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [hasActiveTasks, drawerOpen, visible, connState, client]);

  const ensurePairedAndReady = useCallback(async (): Promise<boolean> => {
    // Fast path: when already paired and connected, skip redundant /health pre-flight
    // so heavy local extractions never trigger a false ERR_BRIDGE_OFFLINE timeout.
    if (connState === "online_paired" && client.hasToken()) {
      return true;
    }
    const health = await client.checkHealth();
    if (!health.online) {
      setConnState("offline");
      setDrawerOpen(true);
      setBannerError({
        code: "ERR_BRIDGE_OFFLINE",
        message: `SocialDL Rust Bridge is not running on 127.0.0.1:${client.getPort()}.`,
        component: "Local Bridge Connection",
        possible_cause: "The native `socialdl` executable has not been launched yet.",
        remediation:
          "Start `socialdl` (or `socialdl.exe`) on your computer, then retry.",
        retry_recommended: true,
      });
      return false;
    }
    if (!client.hasToken()) {
      setConnState("online_unpaired");
      setPairingOpen(true);
      return false;
    }
    setConnState("online_paired");
    setBannerError((prev) => (prev?.code === "ERR_BRIDGE_OFFLINE" ? null : prev));
    return true;
  }, [client, connState]);

  const handleSubmitDownload = useCallback(
    async (
      targetUrl: string,
      prefs: DownloadPreferences,
      titleHint?: string,
      fallbackMediaUrl?: string,
    ): Promise<boolean> => {
      if (!(await ensurePairedAndReady())) return false;
      setBannerError(null);
      try {
        const created = await client.createDownload({
          url: targetUrl,
          preferences: prefs,
          title_hint: titleHint,
          fallback_media_url: fallbackMediaUrl,
        });
        setTasks((prev) => [created, ...prev.filter((x) => x.id !== created.id)]);
        setActiveTab("queue");
        setDrawerOpen(true);
        return true;
      } catch (err) {
        setDrawerOpen(true);
        if (err instanceof BridgeApiError) {
          if (err.status === 401) {
            setConnState("online_unpaired");
            setPairingOpen(true);
            return false;
          }
          setBannerError(err.explanation);
        } else {
          const msg = err instanceof Error ? err.message : "Could not reach local bridge";
          const isTimeout = msg.toLowerCase().includes("timed out");
          if (!isTimeout) {
            setConnState("offline");
          }
          setBannerError({
            code: isTimeout ? "ERR_BRIDGE_TIMEOUT" : "ERR_BRIDGE_OFFLINE",
            message: msg,
            component: "Local Bridge Connection",
            possible_cause: isTimeout
              ? "The local extractor took too long to respond."
              : `SocialDL Rust Bridge did not respond on 127.0.0.1:${client.getPort()}.`,
            remediation: isTimeout
              ? "Retry in a few seconds or verify your yt-dlp version in Tools."
              : "Verify `socialdl` is running in your System Tray, then retry.",
            retry_recommended: true,
          });
        }
        return false;
      }
    },
    [client, ensurePairedAndReady],
  );

  const handleFetchInspection = useCallback(
    (url: string) => client.inspectMedia(url),
    [client],
  );

  const handleOpenInspector = useCallback(
    async (targetUrl: string, mode: DownloadMode = "auto") => {
      if (!targetUrl.trim()) return;
      if (!(await ensurePairedAndReady())) return;
      setBannerError(null);
      setInspection(null);
      setInspectLoading(true);
      setInspectOpen(true);
      try {
        const result = await client.inspectMedia(targetUrl.trim(), mode);
        setInspection(result);
      } catch (err) {
        setInspectOpen(false);
        setDrawerOpen(true);
        if (err instanceof BridgeApiError) {
          if (err.status === 401) {
            setConnState("online_unpaired");
            setPairingOpen(true);
          } else {
            setBannerError(err.explanation);
          }
        } else {
          const msg = err instanceof Error ? err.message : "Media inspection failed";
          const isTimeout = msg.toLowerCase().includes("timed out");
          if (!isTimeout) {
            setConnState("offline");
          }
          setBannerError({
            code: isTimeout ? "ERR_INSPECT_TIMEOUT" : "ERR_BRIDGE_OFFLINE",
            message: msg,
            component: "Media Inspector",
            possible_cause: isTimeout
              ? "The extractor timed out (cold starts or rate-limited posts may take longer)."
              : `SocialDL Rust Bridge did not respond on 127.0.0.1:${client.getPort()}.`,
            remediation: isTimeout
              ? "Retry inspection (cached dependencies will respond faster) or import cookies.txt in Settings for X/Twitter."
              : "Ensure `socialdl` is running in your System Tray and retry.",
            retry_recommended: true,
          });
        }
      } finally {
        setInspectLoading(false);
      }
    },
    [client, ensurePairedAndReady],
  );

  const mediaActionsRef = useRef({ handleSubmitDownload, handleOpenInspector });
  mediaActionsRef.current = { handleSubmitDownload, handleOpenInspector };

  const setOverlayPosition = useCallback((next: OverlayCornerPref) => {
    setOverlayCorner(next);
    void client.setStoredOverlayCorner(next);
  }, [client]);

  // Contextual DOM detector + SPA navigation + keyboard shortcut Alt+Shift+D
  useEffect(() => {
    const cleanupDetector = startContextualMediaDetector({
      onQuickDownload: (postUrl, gallery) => {
        void mediaActionsRef.current.handleSubmitDownload(postUrl, defaultDownloadPreferences(gallery ? "gallery" : "auto"));
      },
      onInspect: (postUrl, gallery) => {
        void mediaActionsRef.current.handleOpenInspector(postUrl, gallery ? "gallery" : "auto");
      },
      onUrlChanged: () => {
        const detected = resolveCurrentPageMediaUrl();
        setCurrentPageMediaUrl(detected);
        if (detected) setQuickUrl(detected);
      },
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.repeat && e.altKey && e.shiftKey && e.code === "KeyD") {
        e.preventDefault();
        setDrawerOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    const unregisterMenu = gmRegisterMenu("Open SocialDL (Alt+Shift+D)", () => setDrawerOpen(true));

    return () => {
      cleanupDetector();
      unregisterMenu();
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  const activeDownloadCount = tasks.filter(
    (x) => !["completed", "failed", "cancelled", "interrupted"].includes(x.state),
  ).length;

  const availableToolUpdates = updates.filter((u) => u.update_available);

  const cycleTheme = async () => {
    const next =
      themePref === "system" ? "dark" : themePref === "dark" ? "light" : "system";
    setThemePref(next);
    await client.setStoredTheme(next);
  };

  const handleInstallOrUpdateTool = async (toolName: string) => {
    setInstallingTool(toolName);
    setBannerError(null);
    try {
      await client.installDependency(toolName);
      const res = await client.checkDependencyUpdates();
      setDependencies(res.dependencies);
      setUpdates(res.updates);
    } catch (err) {
      if (err instanceof BridgeApiError) setBannerError(err.explanation);
    } finally {
      setInstallingTool(null);
      setDepProgress((prev) => {
        const copy = { ...prev };
        delete copy[toolName];
        return copy;
      });
    }
  };

  const handleCheckUpdates = async () => {
    setCheckingUpdates(true);
    try {
      const res = await client.checkDependencyUpdates();
      setDependencies(res.dependencies);
      setUpdates(res.updates);
    } catch (err) {
      if (err instanceof BridgeApiError) setBannerError(err.explanation);
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleBulkSubmit = async () => {
    const lines = bulkText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
    if (lines.length === 0) return;
    if (!(await ensurePairedAndReady())) return;
    setBulkSummaryMsg(null);
    setBannerError(null);
    try {
      const res = await client.createBulkDownload({
        items: lines.map((url) => ({ url })),
        global_preferences: defaultDownloadPreferences(bulkMode),
        skip_duplicates: true,
      });
      setBulkSummaryMsg(
        `Queued ${res.accepted.length} item(s). Skipped ${res.skipped_duplicates.length} duplicate(s), rejected ${res.rejected.length}.`,
      );
      const refreshed = await client.listDownloads();
      setTasks(refreshed);
    } catch (err) {
      if (err instanceof BridgeApiError) setBannerError(err.explanation);
    }
  };

  const handleImportTxt = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        setBulkText((prev) =>
          prev ? `${prev}\n${reader.result}` : (reader.result as string),
        );
      }
    };
    reader.readAsText(file);
  };

  const handleExportBulkTxt = () => {
    const urls =
      bulkText.trim() || tasks.map((task) => task.canonical_url).join("\n");
    if (!urls) return;
    const blob = new Blob([urls], { type: "text/plain;charset=utf-8" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "socialdl-urls.txt";
    a.click();
    URL.revokeObjectURL(a.href);
  };

  const handleSaveSettings = async () => {
    if (!settings) return;
    try {
      const saved = await client.patchSettings(settings);
      setSettings(saved);
      setSettingsSavedMsg(true);
      window.setTimeout(() => setSettingsSavedMsg(false), 2000);
    } catch (err) {
      if (err instanceof BridgeApiError) setBannerError(err.explanation);
    }
  };

  const handleLoadDiagnostics = useCallback(async () => {
    if (connState !== "online_paired") return;
    try {
      const rep = await client.getDiagnostics();
      setDiagnostics(rep);
      setAutostartEnabled(rep.autostart_enabled);
    } catch {
      // Ignored
    }
  }, [client, connState]);

  const handleExportDiagnostics = () => {
    if (!diagnostics) return;
    const blob = new Blob([JSON.stringify(diagnostics, null, 2)], {
      type: "application/json",
    });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = `socialdl-diagnostics-${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(a.href);
  };

  // IMPORTANT: No `transform` on `#socialdl-root` so fixed children keep true viewport max z-index!
  return (
    <div
      id="socialdl-root"
      data-theme={resolvedTheme}
      className={`${resolvedTheme} pointer-events-none font-sans`}
    >
      {/* IDM / MisterDownloadManager-style Draggable Video Hover Download Pill */}
      <VideoCornerOverlay
        corner={overlayCorner}
        sizePref={overlaySize}
        onSetCorner={setOverlayPosition}
        connState={connState}
        onOpenPairing={() => setPairingOpen(true)}
        onQuickDownload={(url, prefs, fallbackUrl) =>
          handleSubmitDownload(url, prefs, undefined, fallbackUrl)
        }
        onFetchInspection={handleFetchInspection}
        onInspect={(url, mode) => void handleOpenInspector(url, mode)}
        t={t}
      />

      {/* Compact launcher; always accessible from the manager menu or Alt+Shift+D. */}
      {launcher === "compact" && !drawerOpen && (
        <button
          type="button"
          title={`${t.appName} 0.4.10 · Alt+Shift+D`}
          aria-label={`${t.appName} · Alt+Shift+D`}
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            setDrawerOpen(true);
          }}
          style={{ position: "fixed", top: "84px", right: "8px", zIndex: 2147483643 }}
          className="pointer-events-auto flex h-8 w-8 cursor-pointer items-center justify-center rounded-full border border-white/20 bg-zinc-950/85 text-white opacity-55 transition-opacity hover:opacity-100 focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-blue-400"
        >
          <Download className="h-4 w-4" />
          {activeDownloadCount > 0 && (
            <span className="absolute -right-1 -top-1 rounded-full bg-blue-600 px-1 text-[10px] text-white">{activeDownloadCount}</span>
          )}
        </button>
      )}

      {/* Main Slide-Over Workspace Drawer (100% Shadow-DOM Native Click & Keyboard Safe) */}
      <SdlDrawer
        isOpen={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        header={
          <div className="flex flex-col gap-2.5">
            <div className="flex items-center justify-between pr-9">
              <div className="flex items-center gap-2">
                <h2 className="text-base font-semibold text-foreground">{t.appName}</h2>
                {connState === "online_paired" ? (
                  <SdlChip color="success">{t.bridgeOnline}</SdlChip>
                ) : connState === "online_unpaired" ? (
                  <SdlChip color="warning">{t.bridgeUnpaired}</SdlChip>
                ) : (
                  <SdlChip color="danger">{t.bridgeOffline}</SdlChip>
                )}
              </div>

              <div className="flex items-center gap-1">
                {connState === "online_paired" && (
                  <SdlButton
                    size="xs"
                    variant="ghost"
                    title="Open Downloads Folder"
                    aria-label="Open Downloads Folder"
                    onClick={() => void client.openDownloadsFolder()}
                  >
                    <FolderOpen className="h-4 w-4" />
                  </SdlButton>
                )}
                <SdlButton
                  size="xs"
                  variant="ghost"
                  title="Switch Theme"
                  aria-label="Switch Theme"
                  onClick={() => void cycleTheme()}
                >
                  {resolvedTheme === "dark" ? (
                    <Moon className="h-4 w-4" />
                  ) : (
                    <Sun className="h-4 w-4" />
                  )}
                </SdlButton>
                <SdlButton
                  size="xs"
                  variant="ghost"
                  title="Refresh Bridge Status"
                  aria-label="Refresh Bridge Status"
                  onClick={() => void refreshBridgeData()}
                >
                  <RefreshCw className="h-4 w-4" />
                </SdlButton>
              </div>
            </div>

            {/* Pairing Callout when Unpaired */}
            {connState === "online_unpaired" && (
              <div className="flex items-center justify-between gap-2 rounded-xl border border-warning/30 bg-warning/10 px-3 py-2 text-xs">
                <span className="text-foreground">
                  Local Bridge detected on port {client.getPort()}. Pair to unlock API.
                </span>
                <SdlButton
                  size="xs"
                  variant="primary"
                  onClick={() => setPairingOpen(true)}
                >
                  <KeyRound className="h-3.5 w-3.5" />
                  {t.pairBridge}
                </SdlButton>
              </div>
            )}

            {/* Offline Callout */}
            {connState === "offline" && (
              <div className="flex items-center justify-between gap-2 rounded-xl border border-danger/30 bg-danger/10 px-3 py-2 text-xs">
                <span className="text-foreground">
                  Start <code className="font-mono">socialdl</code> locally (port{" "}
                  {client.getPort()}) to connect.
                </span>
                <SdlButton
                  size="xs"
                  variant="secondary"
                  onClick={() => void refreshBridgeData()}
                >
                  Retry
                </SdlButton>
              </div>
            )}

            {/* Dependency Update Notification Banner */}
            {connState === "online_paired" && availableToolUpdates.length > 0 && (
              <div className="flex items-center justify-between gap-2 rounded-xl border border-accent/30 bg-accent/10 px-3 py-2 text-xs">
                <div className="flex items-center gap-1.5 text-foreground">
                  <ArrowUpCircle className="h-4 w-4 shrink-0 text-accent" />
                  <span>
                    Updates ready:{" "}
                    <strong>{availableToolUpdates.map((u) => u.tool).join(", ")}</strong>
                  </span>
                </div>
                <SdlButton
                  size="xs"
                  variant="primary"
                  disabled={installingTool !== null}
                  onClick={() =>
                    void (async () => {
                      setInstallingTool("all");
                      try {
                        await client.updateDependencies("all");
                        await handleCheckUpdates();
                      } finally {
                        setInstallingTool(null);
                      }
                    })()
                  }
                >
                  {t.depsUpdateAll}
                </SdlButton>
              </div>
            )}

            {/* Structured Error Explanation Banner */}
            {bannerError && (
              <div
                role="alert"
                className="flex flex-col gap-1 rounded-xl border border-danger/30 bg-danger/10 p-2.5 text-xs"
              >
                <div className="flex items-center justify-between font-semibold text-danger">
                  <span>
                    [{bannerError.code}] {bannerError.component}
                  </span>
                  <button
                    type="button"
                    onClick={() => setBannerError(null)}
                    className="cursor-pointer text-muted hover:text-foreground"
                  >
                    ✕
                  </button>
                </div>
                <p className="text-foreground">{bannerError.message}</p>
                <p className="text-muted">
                  <strong>Fix:</strong> {bannerError.remediation}
                </p>
              </div>
            )}

            {/* Cobalt.tools-inspired Quick URL & Mode Omnibox */}
            <div className="flex flex-col gap-2 rounded-xl border border-border bg-surface p-2.5 shadow-surface">
              <div className="flex gap-1.5">
                <input
                  type="url"
                  value={quickUrl}
                  onChange={(e) => setQuickUrl(e.target.value)}
                  placeholder={t.quickUrlPlaceholder}
                  className="min-w-0 flex-1 rounded-lg border border-border bg-surface-secondary px-2.5 py-1.5 text-xs text-foreground placeholder:text-muted focus:border-accent focus:outline-2 focus:outline-accent/30"
                />
                {currentPageMediaUrl && quickUrl !== currentPageMediaUrl && (
                  <SdlButton
                    size="xs"
                    variant="tertiary"
                    onClick={() => setQuickUrl(currentPageMediaUrl)}
                  >
                    Page
                  </SdlButton>
                )}
              </div>

              <div className="flex flex-wrap items-center justify-between gap-1.5">
                <div className="flex gap-1">
                  {(["auto", "audio", "video_mute"] as DownloadMode[]).map((m) => (
                    <SdlButton
                      key={m}
                      size="xs"
                      variant={quickMode === m ? "secondary" : "ghost"}
                      onClick={() => setQuickMode(m)}
                    >
                      {m === "auto"
                        ? t.modeAuto
                        : m === "audio"
                          ? t.modeAudio
                          : t.modeMute}
                    </SdlButton>
                  ))}
                </div>

                <div className="flex gap-1.5">
                  <SdlButton
                    size="xs"
                    variant="secondary"
                    disabled={!quickUrl.trim()}
                    onClick={() => void handleOpenInspector(quickUrl)}
                  >
                    <Search className="h-3.5 w-3.5" />
                    {t.inspectMedia}
                  </SdlButton>
                  <SdlButton
                    size="xs"
                    variant="primary"
                    disabled={!quickUrl.trim()}
                    onClick={() =>
                      void handleSubmitDownload(
                        quickUrl.trim(),
                        defaultDownloadPreferences(quickMode),
                      )
                    }
                  >
                    <Download className="h-3.5 w-3.5" />
                    {t.downloadNow}
                  </SdlButton>
                </div>
              </div>
            </div>
          </div>
        }
        footer={
          <div className="flex items-center justify-between text-[11px] text-muted">
            <span>100% Local · Zero Telemetry</span>
            <span>{t.shortcutHint}</span>
          </div>
        }
      >
        {/* Navigation Tabs */}
        <div
          role="tablist"
          aria-label="SocialDL Workspace"
          className="grid grid-cols-6 gap-1 rounded-xl border border-border bg-surface-secondary p-1 text-[11px]"
        >
          {(
            [
              ["queue", `${t.tabQueue} (${tasks.length})`],
              ["bulk", t.tabBulk],
              ["history", t.tabHistory],
              ["deps", t.tabDependencies],
              ["settings", t.tabSettings],
              ["diagnostics", t.tabDiagnostics],
            ] as Array<[WorkspaceTabId, string]>
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={activeTab === id}
              onClick={() => {
                setActiveTab(id);
                if (id === "diagnostics" || id === "settings") {
                  void handleLoadDiagnostics();
                }
              }}
              className={`cursor-pointer truncate rounded-lg px-1.5 py-1.5 font-medium transition-colors ${
                activeTab === id
                  ? "bg-surface text-foreground shadow-xs"
                  : "text-muted hover:text-foreground"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        {/* TAB 1: DOWNLOAD QUEUE */}
        {activeTab === "queue" && (
          <div className="flex flex-col gap-3 pt-3">
            {tasks.length > 0 && (
              <div className="flex flex-wrap items-center justify-between gap-1.5">
                <SdlButton
                  size="xs"
                  variant="secondary"
                  onClick={() =>
                    void (queuePaused
                      ? client.resumeQueue().then(() => setQueuePaused(false))
                      : client.pauseQueue().then(() => setQueuePaused(true)))
                  }
                >
                  {queuePaused ? (
                    <>
                      <Play className="h-3.5 w-3.5" />
                      {t.resumeQueue}
                    </>
                  ) : (
                    <>
                      <Pause className="h-3.5 w-3.5" />
                      {t.pauseQueue}
                    </>
                  )}
                </SdlButton>
                <div className="flex flex-wrap gap-1">
                  <SdlButton
                    size="xs"
                    variant="tertiary"
                    onClick={() =>
                      void client.retryFailed().then(() => refreshBridgeData())
                    }
                  >
                    {t.retryFailed}
                  </SdlButton>
                  <SdlButton
                    size="xs"
                    variant="danger-soft"
                    onClick={() =>
                      void client.clearFailed().then(() => refreshBridgeData())
                    }
                  >
                    {t.clearFailed}
                  </SdlButton>
                  <SdlButton
                    size="xs"
                    variant="tertiary"
                    onClick={() =>
                      void client.clearCompleted().then(() => refreshBridgeData())
                    }
                  >
                    {t.clearCompleted}
                  </SdlButton>
                </div>
              </div>
            )}

            {tasks.length === 0 ? (
              <SdlCard className="flex flex-col items-center gap-2 p-6 text-center">
                <FileDown className="h-7 w-7 text-muted" />
                <p className="text-sm font-medium text-foreground">{t.queueEmptyTitle}</p>
                <p className="text-xs text-muted">{t.queueEmptyDesc}</p>
              </SdlCard>
            ) : (
              <div className="flex flex-col gap-2.5">
                {tasks.map((task) => {
                  const isTerminal = ["completed", "failed", "cancelled"].includes(
                    task.state,
                  );
                  return (
                    <SdlCard key={task.id} className="flex flex-col gap-2 p-3">
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-1.5">
                            <SdlChip
                              color={
                                task.state === "completed"
                                  ? "success"
                                  : task.state === "failed"
                                    ? "danger"
                                    : task.state === "cancelled" ||
                                        task.state === "interrupted"
                                      ? "warning"
                                      : "accent"
                              }
                            >
                              {task.state}
                            </SdlChip>
                            <span className="text-[11px] font-medium text-muted">
                              {task.platform_name} · {task.preferences.mode}
                            </span>
                          </div>
                          <p className="mt-1 truncate text-xs font-semibold text-foreground">
                            {task.title ?? task.canonical_url}
                          </p>
                        </div>
                      </div>

                      {!isTerminal && (
                        <div className="flex flex-col gap-1">
                          <SdlProgressBar
                            value={task.progress.percent}
                            label={task.progress.stage_label}
                            rightLabel={`${task.progress.percent.toFixed(1)}%`}
                          />
                          <div className="flex justify-between font-mono text-[10px] tabular-nums text-muted">
                            <span>
                              {formatBytes(task.progress.downloaded_bytes)}
                              {task.progress.total_bytes
                                ? ` / ${formatBytes(task.progress.total_bytes)}`
                                : ""}
                            </span>
                            <span>
                              {formatSpeed(task.progress.speed_bps)}
                              {task.progress.eta_seconds
                                ? ` · ETA ${task.progress.eta_seconds}s`
                                : ""}
                            </span>
                          </div>
                        </div>
                      )}

                      {task.error && (
                        <div className="rounded-lg bg-danger/10 p-2 text-[11px] text-foreground">
                          <div className="font-semibold text-danger">
                            {task.error.message}
                          </div>
                          <div className="text-muted">{task.error.remediation}</div>
                        </div>
                      )}

                      <div className="flex items-center justify-end gap-1.5 pt-1">
                        {task.resolved_direct_url && (
                          <SdlButton
                            size="xs"
                            variant="ghost"
                            onClick={() =>
                              window.open(
                                task.resolved_direct_url!,
                                "_blank",
                                "noopener,noreferrer",
                              )
                            }
                          >
                            Raw URL
                          </SdlButton>
                        )}
                        {task.state === "completed" && (
                          <>
                            <SdlButton
                              size="xs"
                              variant="secondary"
                              onClick={() =>
                                void client.openDownload(task.id, false).catch((err) => {
                                  if (err instanceof BridgeApiError) setBannerError(err.explanation);
                                })
                              }
                            >
                              {t.openFile}
                            </SdlButton>
                            <SdlButton
                              size="xs"
                              variant="tertiary"
                              onClick={() =>
                                void client.openDownload(task.id, true).catch((err) => {
                                  if (err instanceof BridgeApiError) setBannerError(err.explanation);
                                })
                              }
                            >
                              {t.openFolder}
                            </SdlButton>
                          </>
                        )}
                        {["failed", "cancelled", "interrupted"].includes(task.state) && (
                          <SdlButton
                            size="xs"
                            variant="secondary"
                            onClick={() =>
                              void client
                                .retryDownload(task.id)
                                .then(() => refreshBridgeData())
                            }
                          >
                            {t.retry}
                          </SdlButton>
                        )}
                        {(isTerminal || task.state === "interrupted") && (
                          <SdlButton
                            size="xs"
                            variant="ghost"
                            title={t.removeItem}
                            aria-label={t.removeItem}
                            onClick={() =>
                              void client
                                .deleteDownload(task.id)
                                .then(() =>
                                  setTasks((prev) => prev.filter((x) => x.id !== task.id)),
                                )
                                .catch((err) => {
                                  if (err instanceof BridgeApiError) {
                                    setBannerError(err.explanation);
                                  }
                                })
                            }
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </SdlButton>
                        )}
                        {!isTerminal && task.state !== "interrupted" && (
                          <SdlButton
                            size="xs"
                            variant="danger-soft"
                            onClick={() =>
                              void client
                                .cancelDownload(task.id)
                                .then(() => refreshBridgeData())
                            }
                          >
                            <XCircle className="h-3.5 w-3.5" />
                            {t.cancel}
                          </SdlButton>
                        )}
                      </div>
                    </SdlCard>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* TAB 2: BULK DOWNLOADER */}
        {activeTab === "bulk" && (
          <div className="flex flex-col gap-3 pt-3">
            <SdlCard className="flex flex-col gap-3 p-3">
              <div>
                <h4 className="flex items-center gap-1.5 text-sm font-semibold text-foreground">
                  <Layers className="h-4 w-4 text-accent" />
                  {t.bulkTitle}
                </h4>
                <p className="mt-0.5 text-xs text-muted">{t.bulkDescription}</p>
              </div>

              <textarea
                rows={7}
                value={bulkText}
                onChange={(e) => setBulkText(e.target.value)}
                placeholder={t.bulkPlaceholder}
                className="w-full rounded-xl border border-border bg-surface-secondary p-2.5 font-mono text-xs text-foreground placeholder:text-muted focus:border-accent focus:outline-2 focus:outline-accent/30"
              />

              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <select
                  value={bulkMode}
                  onChange={(e) => setBulkMode(e.target.value as DownloadMode)}
                  className="rounded-lg border border-border bg-surface-secondary px-2.5 py-1.5 text-foreground"
                >
                  <option value="auto">{t.modeAuto}</option>
                  <option value="audio">{t.modeAudio}</option>
                  <option value="video_mute">{t.modeMute}</option>
                  <option value="gallery">Gallery / Original Images</option>
                </select>

                <div className="flex gap-1.5">
                  <input
                    ref={fileInputRef}
                    type="file"
                    accept=".txt"
                    className="hidden"
                    onChange={handleImportTxt}
                  />
                  <SdlButton
                    size="xs"
                    variant="secondary"
                    onClick={() => fileInputRef.current?.click()}
                  >
                    <Upload className="h-3.5 w-3.5" />
                    {t.importTxt}
                  </SdlButton>
                  <SdlButton
                    size="xs"
                    variant="tertiary"
                    onClick={handleExportBulkTxt}
                  >
                    {t.exportList}
                  </SdlButton>
                </div>
              </div>

              {bulkSummaryMsg && (
                <div className="rounded-lg bg-surface-tertiary px-2.5 py-1.5 text-xs text-foreground">
                  {bulkSummaryMsg}
                </div>
              )}

              <SdlButton
                variant="primary"
                disabled={!bulkText.trim()}
                onClick={() => void handleBulkSubmit()}
              >
                <Download className="h-3.5 w-3.5" />
                {t.submitBatch}
              </SdlButton>
            </SdlCard>
          </div>
        )}

        {/* TAB 3: PERSISTENT HISTORY */}
        {activeTab === "history" && (
          <div className="flex flex-col gap-3 pt-3">
            {history.length > 0 && (
              <div className="flex justify-end">
                <SdlButton
                  size="xs"
                  variant="danger-soft"
                  onClick={() => void client.clearHistory().then(() => setHistory([]))}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  {t.clearHistory}
                </SdlButton>
              </div>
            )}
            {history.length === 0 ? (
              <SdlCard className="flex flex-col items-center gap-2 p-6 text-center">
                <History className="h-6 w-6 text-muted" />
                <p className="text-xs text-muted">{t.historyEmpty}</p>
              </SdlCard>
            ) : (
              <div className="flex flex-col gap-2">
                {history.map((h) => (
                  <SdlCard key={h.id} className="flex flex-col gap-1.5 p-2.5 text-xs">
                    <div className="flex items-start justify-between gap-2">
                      <span className="truncate font-medium text-foreground">
                        {h.title}
                      </span>
                      <span className="shrink-0 font-mono tabular-nums text-muted">
                        {formatBytes(h.filesize_bytes)}
                      </span>
                    </div>
                    <div className="flex items-center justify-between gap-2 text-[11px] text-muted">
                      <span>
                        {h.platform_id} · {h.mode} · {h.engine} ·{" "}
                        {new Date(h.completed_at).toLocaleDateString()}
                      </span>
                      <div className="flex items-center gap-1">
                        {h.output_files.length > 0 && (
                          <>
                            <SdlButton
                              size="xs"
                              variant="ghost"
                              onClick={() =>
                                void client.openHistoryItem(h.id, false).catch((err) => {
                                  if (err instanceof BridgeApiError) {
                                    setBannerError(err.explanation);
                                  }
                                })
                              }
                            >
                              {t.openFile}
                            </SdlButton>
                            <SdlButton
                              size="xs"
                              variant="ghost"
                              onClick={() =>
                                void client.openHistoryItem(h.id, true).catch((err) => {
                                  if (err instanceof BridgeApiError) {
                                    setBannerError(err.explanation);
                                  }
                                })
                              }
                            >
                              {t.openFolder}
                            </SdlButton>
                          </>
                        )}
                        <SdlButton
                          size="xs"
                          variant="danger-soft"
                          title={t.removeItem}
                          aria-label={t.removeItem}
                          onClick={() =>
                            void client
                              .deleteHistoryItem(h.id)
                              .then(() =>
                                setHistory((prev) => prev.filter((x) => x.id !== h.id)),
                              )
                              .catch((err) => {
                                if (err instanceof BridgeApiError) {
                                  setBannerError(err.explanation);
                                }
                              })
                          }
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </SdlButton>
                      </div>
                    </div>
                  </SdlCard>
                ))}
              </div>
            )}
          </div>
        )}

        {/* TAB 4: DEPENDENCY MANAGER & AUTO-UPDATER */}
        {activeTab === "deps" && (
          <div className="flex flex-col gap-3 pt-3">
            <div className="flex items-center justify-between">
              <span className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                <Wrench className="h-4 w-4 text-accent" />
                {t.depsTitle}
              </span>
              <SdlButton
                size="xs"
                variant="secondary"
                disabled={checkingUpdates || connState !== "online_paired"}
                onClick={() => void handleCheckUpdates()}
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${checkingUpdates ? "animate-spin" : ""}`}
                />
                {t.depsCheckUpdates}
              </SdlButton>
            </div>

            {settings && (
              <SdlCard className="p-3 text-xs">
                <SdlSwitch
                  checked={settings.dependencies.auto_update_managed}
                  onChange={(checked) => {
                    const next = {
                      ...settings,
                      dependencies: {
                        ...settings.dependencies,
                        auto_update_managed: checked,
                      },
                    };
                    setSettings(next);
                    void client.patchSettings(next);
                  }}
                  label={t.depsAutoUpdateLabel}
                />
              </SdlCard>
            )}

            <div className="flex flex-col gap-2">
              {dependencies.map((dep) => {
                const liveProg = depProgress[dep.name];
                const upd = updates.find((u) => u.tool === dep.name);
                const hasUpdate = Boolean(dep.update_available || upd?.update_available);
                const latestVer = dep.update_available ?? upd?.latest_version;

                return (
                  <SdlCard key={dep.name} className="flex flex-col gap-2 p-3 text-xs">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="font-semibold text-foreground">{dep.name}</span>
                        {dep.available ? (
                          <SdlChip color="success">
                            {dep.version ?? t.depsInstalled}
                          </SdlChip>
                        ) : (
                          <SdlChip color={dep.required ? "danger" : "warning"}>
                            {t.depsMissing}
                          </SdlChip>
                        )}
                        {hasUpdate && latestVer && (
                          <SdlChip color="accent">v{latestVer} available</SdlChip>
                        )}
                      </div>

                      {dep.name !== "ffprobe" && (
                        <SdlButton
                          size="xs"
                          variant={!dep.available || hasUpdate ? "primary" : "tertiary"}
                          disabled={installingTool !== null}
                          onClick={() => void handleInstallOrUpdateTool(dep.name)}
                        >
                          {installingTool === dep.name
                            ? "Working..."
                            : !dep.available
                              ? t.depsInstall
                              : hasUpdate
                                ? t.depsUpdate
                                : "Reinstall Portable"}
                        </SdlButton>
                      )}
                    </div>

                    {dep.selected_path && (
                      <code className="truncate rounded bg-surface-tertiary px-2 py-1 font-mono text-[10px] text-muted">
                        {dep.selected_path} ({dep.source})
                      </code>
                    )}
                    {dep.notes && <p className="text-[11px] text-muted">{dep.notes}</p>}

                    {liveProg && (
                      <SdlProgressBar
                        value={liveProg.percent ?? 40}
                        label={liveProg.stage}
                        rightLabel={
                          liveProg.percent !== null
                            ? `${Math.round(liveProg.percent)}%`
                            : undefined
                        }
                      />
                    )}
                  </SdlCard>
                );
              })}
            </div>
          </div>
        )}

        {/* TAB 5: SETTINGS */}
        {activeTab === "settings" && (
          <div className="flex flex-col gap-3 pt-3">
            <SdlCard className="flex flex-col gap-3 p-3 text-xs">
              <div className="flex items-center gap-1.5 font-semibold text-foreground">
                <Settings className="h-4 w-4 text-accent" />
                <span>Userscript & Local Bridge Preferences</span>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <label className="flex flex-col gap-1">
                  <span className="text-muted">{t.settingsLanguage}</span>
                  <select
                    value={locale}
                    onChange={(e) => {
                      const next = e.target.value as SupportedLocale;
                      setLocale(next);
                      void client.setStoredLocale(next);
                    }}
                    className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground"
                  >
                    <option value="en-US">English (en-US)</option>
                    <option value="pt-BR">Português (pt-BR)</option>
                  </select>
                </label>

                <label className="flex flex-col gap-1">
                  <span className="text-muted">{t.settingsTheme}</span>
                  <select
                    value={themePref}
                    onChange={(e) => {
                      const next = e.target.value as "system" | "light" | "dark";
                      setThemePref(next);
                      void client.setStoredTheme(next);
                    }}
                    className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground"
                  >
                    <option value="system">System Automatic</option>
                    <option value="dark">Dark</option>
                    <option value="light">Light</option>
                  </select>
                </label>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <label className="flex flex-col gap-1">
                  <span className="text-muted">{t.settingsOverlayCorner}</span>
                  <select
                    value={overlayCorner}
                    onChange={(e) => {
                      const next = e.target.value as OverlayCornerPref;
                      setOverlayCorner(next);
                      void client.setStoredOverlayCorner(next);
                    }}
                    className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground"
                  >
                    <option value="top-right">{t.cornerTopRight}</option>
                    <option value="top-left">{t.cornerTopLeft}</option>
                    <option value="disabled">{t.cornerDisabled}</option>
                  </select>
                </label>

                <label className="flex flex-col gap-1">
                  <span className="text-muted">{t.settingsOverlaySize}</span>
                  <select
                    value={overlaySize}
                    onChange={(e) => {
                      const next = e.target.value as OverlaySizePref;
                      setOverlaySize(next);
                      void client.setStoredOverlaySize(next);
                    }}
                    className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground"
                  >
                    <option value="auto">{t.overlaySizeAuto}</option>
                    <option value="compact">{t.overlaySizeCompact}</option>
                    <option value="full">{t.overlaySizeFull}</option>
                  </select>
                </label>
              </div>

              <label className="flex flex-col gap-1">
                <span className="text-muted">{t.settingsLauncher}</span>
                <select value={launcher} onChange={(e) => {
                  const next = e.target.value as LauncherPref;
                  setLauncher(next);
                  void client.setStoredLauncher(next);
                }} className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground">
                  <option value="compact">{t.launcherCompact}</option>
                  <option value="hidden">{t.launcherHidden}</option>
                </select>
                <span className="text-muted">{t.launcherHint}</span>
              </label>

              {settings && (
                <>
                  <label className="flex flex-col gap-1">
                    <span className="text-muted">Local Downloads Directory</span>
                    <input
                      type="text"
                      value={settings.paths.download_dir}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          paths: { ...settings.paths, download_dir: e.target.value },
                        })
                      }
                      className="rounded-lg border border-border bg-surface-secondary px-2.5 py-1.5 font-mono text-xs text-foreground focus:border-accent focus:outline-2 focus:outline-accent/30"
                    />
                  </label>

                  <div className="grid grid-cols-2 gap-2">
                    <label className="flex flex-col gap-1">
                      <span className="text-muted">Folder Organization</span>
                      <select
                        value={settings.paths.organization}
                        onChange={(e) =>
                          setSettings({
                            ...settings,
                            paths: {
                              ...settings.paths,
                              organization: e.target
                                .value as AppConfig["paths"]["organization"],
                            },
                          })
                        }
                        className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground"
                      >
                        <option value="by_platform_and_author">Platform / Author</option>
                        <option value="by_platform">By Platform</option>
                        <option value="by_media_type">By Media Type</option>
                        <option value="by_date">By Date</option>
                        <option value="flat_global">Single Global Folder</option>
                      </select>
                    </label>

                    <label className="flex flex-col gap-1">
                      <span className="text-muted">{t.settingsMaxConcurrent}</span>
                      <select
                        value={settings.queue.max_concurrent_downloads}
                        onChange={(e) =>
                          setSettings({
                            ...settings,
                            queue: {
                              ...settings.queue,
                              max_concurrent_downloads: Number(e.target.value),
                            },
                          })
                        }
                        className="rounded-lg border border-border bg-surface-secondary px-2 py-1.5 text-foreground"
                      >
                        {[1, 2, 3, 4, 6].map((n) => (
                          <option key={n} value={n}>
                            {n} simultaneous
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>

                  <div className="flex flex-col gap-2 rounded-xl border border-border/70 bg-surface-secondary/60 p-2.5">
                    <label className="flex flex-col gap-1">
                      <span className="text-muted">
                        Authorized Social Cookie Source (for age-restricted / private media)
                      </span>
                      <select
                        value={
                          settings.auth.cookie_policy === "cookie_file"
                            ? "cookie_file"
                            : settings.auth.cookie_policy === "browser_profile"
                              ? (settings.auth.browser_source ?? "none")
                              : "none"
                        }
                        onChange={(e) => {
                          const val = e.target.value;
                          setCookiesStatusMsg(null);
                          setSettings({
                            ...settings,
                            auth:
                              val === "none"
                                ? {
                                    ...settings.auth,
                                    cookie_policy: "none",
                                    browser_source: null,
                                  }
                                : val === "cookie_file"
                                  ? {
                                      ...settings.auth,
                                      cookie_policy: "cookie_file",
                                    }
                                  : {
                                      ...settings.auth,
                                      cookie_policy: "browser_profile",
                                      browser_source:
                                        val as AppConfig["auth"]["browser_source"],
                                    },
                          });
                        }}
                        className="rounded-lg border border-border bg-surface px-2 py-1.5 text-foreground"
                      >
                        <option value="none">Disabled (Public media only)</option>
                        <option value="cookie_file">
                          Netscape cookies.txt File (Best for Brave/Chrome & Age-Restricted TikTok)
                        </option>
                        <option value="firefox">Firefox Profile Cookies</option>
                        <option value="brave">Brave Profile Cookies (Linux/macOS or closed Windows)</option>
                        <option value="chrome">Chrome Profile Cookies (Linux/macOS or closed Windows)</option>
                        <option value="edge">Edge Profile Cookies</option>
                        <option value="vivaldi">Vivaldi Profile Cookies</option>
                      </select>
                    </label>

                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <input
                        ref={cookiesFileInputRef}
                        type="file"
                        accept=".txt"
                        className="hidden"
                        onChange={(e) => {
                          const file = e.target.files?.[0];
                          if (!file) return;
                          const reader = new FileReader();
                          reader.onload = () => {
                            if (typeof reader.result === "string") {
                              void client
                                .importCookiesTxt(reader.result)
                                .then((res) => {
                                  setSettings(res.settings);
                                  setCookiesStatusMsg(
                                    `Imported ${res.entries} cookie entries successfully.`,
                                  );
                                })
                                .catch((err) => {
                                  if (err instanceof BridgeApiError) {
                                    setBannerError(err.explanation);
                                  }
                                });
                            }
                          };
                          reader.readAsText(file);
                          e.target.value = "";
                        }}
                      />
                      <span className="truncate text-[11px] text-muted">
                        {settings.auth.cookie_file_path
                          ? `Active file: ${settings.auth.cookie_file_path}`
                          : "Export cookies.txt locally to unlock age-restricted posts."}
                      </span>
                      <SdlButton
                        size="xs"
                        variant="secondary"
                        onClick={() => cookiesFileInputRef.current?.click()}
                      >
                        <Upload className="h-3.5 w-3.5" />
                        Import cookies.txt
                      </SdlButton>
                    </div>
                    {cookiesStatusMsg && (
                      <span className="text-[11px] font-medium text-success">
                        {cookiesStatusMsg}
                      </span>
                    )}
                  </div>

                  <SdlSwitch
                    checked={autostartEnabled}
                    onChange={(next) => {
                      setAutostartEnabled(next);
                      void client
                        .setAutostart(next)
                        .then((r) => setAutostartEnabled(r.autostart_enabled))
                        .catch((err) => {
                          setAutostartEnabled(!next);
                          if (err instanceof BridgeApiError) setBannerError(err.explanation);
                        });
                    }}
                    label="Start SocialDL Bridge automatically in System Tray at OS login"
                  />

                  <SdlSwitch
                    checked={settings.queue.prevent_duplicates}
                    onChange={(v) =>
                      setSettings({
                        ...settings,
                        queue: { ...settings.queue, prevent_duplicates: v },
                      })
                    }
                    label={t.settingsPreventDuplicates}
                  />

                  <SdlSwitch
                    checked={settings.ui.private_mode}
                    onChange={(v) =>
                      setSettings({
                        ...settings,
                        ui: { ...settings.ui, private_mode: v },
                      })
                    }
                    label={t.settingsPrivateMode}
                  />

                  <div className="flex items-center justify-between pt-2">
                    <SdlButton
                      size="xs"
                      variant="danger-soft"
                      onClick={() =>
                        void client.unpair().then(() => setConnState("online_unpaired"))
                      }
                    >
                      {t.settingsRevokeToken}
                    </SdlButton>

                    <SdlButton
                      size="xs"
                      variant="primary"
                      onClick={() => void handleSaveSettings()}
                    >
                      {settingsSavedMsg ? t.settingsSaved : t.settingsSave}
                    </SdlButton>
                  </div>
                </>
              )}
            </SdlCard>
          </div>
        )}

        {/* TAB 6: DIAGNOSTICS / DOCTOR */}
        {activeTab === "diagnostics" && (
          <div className="flex flex-col gap-3 pt-3">
            <SdlCard className="flex flex-col gap-2.5 p-3 text-xs">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-1.5 font-semibold text-foreground">
                  <Stethoscope className="h-4 w-4 text-accent" />
                  System & Security Diagnostics
                </span>
                <SdlButton
                  size="xs"
                  variant="secondary"
                  disabled={!diagnostics}
                  onClick={handleExportDiagnostics}
                >
                  {t.diagnosticsExport}
                </SdlButton>
              </div>

              {!diagnostics ? (
                <p className="text-muted">
                  Connect and pair with your local Rust Bridge to run diagnostics.
                </p>
              ) : (
                <div className="flex flex-col gap-1.5 font-mono text-[11px]">
                  <div className="flex justify-between">
                    <span className="text-muted">Bridge / Protocol:</span>
                    <span>
                      v{diagnostics.bridge_version} (proto {diagnostics.protocol_version})
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">OS / Arch:</span>
                    <span>
                      {diagnostics.os} / {diagnostics.arch}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">Loopback Endpoint:</span>
                    <span>{diagnostics.listen_address}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">Portable Mode:</span>
                    <span>{diagnostics.portable_mode ? "Yes" : "Standard"}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-muted">Download Dir Writable:</span>
                    <span className="flex items-center gap-1">
                      {diagnostics.download_dir_writable ? (
                        <>
                          <CheckCircle2 className="h-3.5 w-3.5 text-success" /> Writable
                        </>
                      ) : (
                        <>
                          <AlertTriangle className="h-3.5 w-3.5 text-danger" /> Read-only
                        </>
                      )}
                    </span>
                  </div>
                </div>
              )}
            </SdlCard>
          </div>
        )}
      </SdlDrawer>

      {/* Pairing Modal */}
      <PairingModal
        isOpen={pairingOpen}
        onOpenChange={setPairingOpen}
        port={client.getPort()}
        onChangePort={(p) => client.setPort(p)}
        onPairSubmit={async (code) => {
          await client.pair(code);
          await refreshBridgeData();
        }}
        t={t}
      />

      {/* Media Inspection & Direct Stream URL Modal */}
      <InspectionModal
        isOpen={inspectOpen}
        onOpenChange={setInspectOpen}
        inspection={inspection}
        loading={inspectLoading}
        onSubmitDownload={(url, prefs, titleHint) => handleSubmitDownload(url, prefs, titleHint)}
        t={t}
      />
    </div>
  );
}
