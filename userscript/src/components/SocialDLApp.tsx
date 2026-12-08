import {
  Button,
  Card,
  Chip,
  Drawer,
  Input,
  Label,
  ProgressBar,
  Switch,
  Tabs,
  TextField,
} from "@heroui/react";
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
import { gmNotify } from "../core/gm";
import { TRANSLATIONS, type SupportedLocale } from "../i18n/translations";
import {
  resolveCurrentPageMediaUrl,
  startContextualMediaDetector,
} from "../platforms/detector";
import { InspectionModal } from "./InspectionModal";
import { PairingModal } from "./PairingModal";
import { VideoCornerOverlay } from "./VideoCornerOverlay";

interface SocialDLAppProps {
  client: LocalBridgeClient;
}

type BridgeConnectionState = "checking" | "online_paired" | "online_unpaired" | "offline";

export function SocialDLApp({ client }: SocialDLAppProps) {
  const [portalContainer, setPortalContainer] = useState<HTMLElement | null>(null);
  const setPortalRef = useCallback((node: HTMLDivElement | null) => {
    setPortalContainer(node);
  }, []);

  const [themePref, setThemePref] = useState<"system" | "light" | "dark">("system");
  const [systemDark, setSystemDark] = useState(
    () => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true,
  );
  const resolvedTheme = themePref === "system" ? (systemDark ? "dark" : "light") : themePref;

  const [locale, setLocale] = useState<SupportedLocale>("en-US");
  const [overlayCorner, setOverlayCorner] = useState<OverlayCornerPref>("top-right");
  const t = TRANSLATIONS[locale];

  const [connState, setConnState] = useState<BridgeConnectionState>("checking");
  const [drawerOpen, setDrawerOpen] = useState(false);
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
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const sseConnectedRef = useRef(false);

  // Sync system dark mode listener
  useEffect(() => {
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!mq) return;
    const handler = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", handler);
    return () => mq.removeEventListener("change", handler);
  }, []);

  const refreshBridgeData = useCallback(async () => {
    const health = await client.checkHealth();
    if (!health.online) {
      setConnState("offline");
      return;
    }
    if (!client.hasToken()) {
      setConnState("online_unpaired");
      return;
    }
    try {
      const [caps, dlList, histList, cfg] = await Promise.all([
        client.getCapabilities(),
        client.listDownloads(),
        client.listHistory(),
        client.getSettings(),
      ]);
      setConnState("online_paired");
      setQueuePaused(caps.queue_paused);
      setDependencies(caps.dependencies);
      setUpdates(caps.updates);
      setTasks(dlList);
      setHistory(histList);
      setSettings(cfg);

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
      if (err instanceof BridgeApiError && err.status === 401) {
        setConnState("online_unpaired");
      } else {
        setConnState("offline");
      }
    }
  }, [client]);

  // Initial load of saved preferences & bridge connection
  useEffect(() => {
    void (async () => {
      await client.init();
      const [savedTheme, savedLang, savedCorner] = await Promise.all([
        client.getStoredTheme(),
        client.getStoredLocale(),
        client.getStoredOverlayCorner(),
      ]);
      setThemePref(savedTheme);
      setLocale(savedLang);
      setOverlayCorner(savedCorner);
      await refreshBridgeData();
    })();
    return () => client.stopSse();
  }, [client, refreshBridgeData]);

  // Idle-zero adaptive polling fallback: ONLY polls when tasks are actively running AND SSE is unavailable
  useEffect(() => {
    const hasActiveTasks =
      tasks.some(
        (x) =>
          !["completed", "failed", "cancelled", "interrupted"].includes(x.state),
      ) || installingTool !== null;

    if (!hasActiveTasks || sseConnectedRef.current || connState !== "online_paired") {
      return;
    }

    const timer = window.setInterval(() => {
      void client.listDownloads().then(setTasks).catch(() => {});
    }, 1300);

    return () => window.clearInterval(timer);
  }, [tasks, installingTool, connState, client]);

  const ensurePairedAndReady = useCallback(async (): Promise<boolean> => {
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
    return true;
  }, [client]);

  const handleSubmitDownload = useCallback(
    async (targetUrl: string, prefs: DownloadPreferences, titleHint?: string) => {
      if (!(await ensurePairedAndReady())) return;
      setBannerError(null);
      try {
        const created = await client.createDownload({
          url: targetUrl,
          preferences: prefs,
          title_hint: titleHint,
        });
        setTasks((prev) => [created, ...prev.filter((x) => x.id !== created.id)]);
        setDrawerOpen(true);
      } catch (err) {
        setDrawerOpen(true);
        if (err instanceof BridgeApiError) {
          if (err.status === 401) {
            setPairingOpen(true);
            return;
          }
          setBannerError(err.explanation);
        }
      }
    },
    [client, ensurePairedAndReady],
  );

  const handleOpenInspector = useCallback(
    async (targetUrl: string) => {
      if (!targetUrl.trim()) return;
      if (!(await ensurePairedAndReady())) return;
      setBannerError(null);
      setInspection(null);
      setInspectLoading(true);
      setInspectOpen(true);
      try {
        const result = await client.inspectMedia(targetUrl.trim());
        setInspection(result);
      } catch (err) {
        setInspectOpen(false);
        setDrawerOpen(true);
        if (err instanceof BridgeApiError) {
          setBannerError(err.explanation);
        }
      } finally {
        setInspectLoading(false);
      }
    },
    [client, ensurePairedAndReady],
  );

  // Contextual DOM detector + SPA navigation + keyboard shortcut Alt+Shift+D
  useEffect(() => {
    const cleanupDetector = startContextualMediaDetector({
      onQuickDownload: (postUrl) => {
        void handleSubmitDownload(postUrl, defaultDownloadPreferences("auto"));
      },
      onInspect: (postUrl) => {
        void handleOpenInspector(postUrl);
      },
      onUrlChanged: () => {
        const detected = resolveCurrentPageMediaUrl();
        setCurrentPageMediaUrl(detected);
        if (detected) setQuickUrl(detected);
      },
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.altKey && e.shiftKey && e.code === "KeyD") {
        e.preventDefault();
        setDrawerOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      cleanupDetector();
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [handleSubmitDownload, handleOpenInspector]);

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
        setBulkText((prev) => (prev ? `${prev}\n${reader.result}` : (reader.result as string)));
      }
    };
    reader.readAsText(file);
  };

  const handleExportBulkTxt = () => {
    const urls =
      bulkText.trim() ||
      tasks.map((task) => task.canonical_url).join("\n");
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

  const handleLoadDiagnostics = async () => {
    if (connState !== "online_paired") return;
    try {
      const rep = await client.getDiagnostics();
      setDiagnostics(rep);
    } catch {
      // Ignored
    }
  };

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

  return (
    <div
      id="socialdl-root"
      ref={setPortalRef}
      data-theme={resolvedTheme}
      className={`${resolvedTheme} relative`}
      style={{ transform: "translateZ(0)" }}
    >
      {/* Modern Top-Right / Top-Left Video & Media Hover Overlay Pill */}
      <VideoCornerOverlay
        corner={overlayCorner}
        onToggleCorner={() => {
          const next: OverlayCornerPref =
            overlayCorner === "top-right" ? "top-left" : "top-right";
          setOverlayCorner(next);
          void client.setStoredOverlayCorner(next);
        }}
        onQuickDownload={(url, prefs) => handleSubmitDownload(url, prefs)}
        onInspect={(url) => void handleOpenInspector(url)}
        t={t}
      />

      {/* Floating Fallback Action Pill (bottom-right, unobtrusive, always available if platform layout changes) */}
      <div className="fixed right-4 bottom-4 z-[2147483640] flex items-center gap-1.5 rounded-full border border-border bg-surface/95 p-1.5 text-foreground shadow-overlay backdrop-blur-md">
        {currentPageMediaUrl && (
          <Button
            size="sm"
            variant="primary"
            className="rounded-full px-3 text-xs"
            onPress={() =>
              void handleSubmitDownload(
                currentPageMediaUrl,
                defaultDownloadPreferences("auto"),
              )
            }
          >
            <Download className="mr-1 h-3.5 w-3.5" />
            {t.downloadNow}
          </Button>
        )}

        <Button
          size="sm"
          variant="secondary"
          className="rounded-full px-3 text-xs"
          onPress={() => {
            const detected = resolveCurrentPageMediaUrl();
            if (detected) setQuickUrl(detected);
            setDrawerOpen(true);
            void refreshBridgeData();
          }}
        >
          <span
            aria-hidden="true"
            className={`mr-1.5 inline-block h-2 w-2 rounded-full ${
              connState === "online_paired"
                ? "bg-success"
                : connState === "online_unpaired"
                  ? "bg-warning"
                  : "bg-danger"
            }`}
          />
          <span>{t.appName}</span>
          {activeDownloadCount > 0 && (
            <span className="ml-1.5 rounded-full bg-accent px-1.5 py-0.5 font-mono text-[10px] text-accent-foreground tabular-nums">
              {activeDownloadCount}
            </span>
          )}
        </Button>
      </div>

      {/* Main Slide-Over HeroUI v3 Drawer */}
      {portalContainer && (
        <Drawer.Backdrop
          isOpen={drawerOpen}
          onOpenChange={setDrawerOpen}
          UNSTABLE_portalContainer={portalContainer}
        >
          <Drawer.Content placement="right">
            <Drawer.Dialog className="flex h-full w-full max-w-md flex-col border-l border-border bg-background text-foreground shadow-overlay">
              <Drawer.CloseTrigger />

              {/* Drawer Header */}
              <Drawer.Header className="flex flex-col gap-2.5 border-b border-separator pb-3">
                <div className="flex items-center justify-between pr-7">
                  <div className="flex items-center gap-2">
                    <Drawer.Heading className="text-base font-semibold text-foreground">
                      {t.appName}
                    </Drawer.Heading>
                    {connState === "online_paired" ? (
                      <Chip color="success" size="sm" variant="soft">
                        {t.bridgeOnline}
                      </Chip>
                    ) : connState === "online_unpaired" ? (
                      <Chip color="warning" size="sm" variant="soft">
                        {t.bridgeUnpaired}
                      </Chip>
                    ) : (
                      <Chip color="danger" size="sm" variant="soft">
                        {t.bridgeOffline}
                      </Chip>
                    )}
                  </div>

                  <div className="flex items-center gap-1">
                    {connState === "online_paired" && (
                      <Button
                        size="sm"
                        variant="ghost"
                        aria-label="Open Downloads Folder"
                        onPress={() => void client.openDownloadsFolder()}
                      >
                        <FolderOpen className="h-4 w-4" />
                      </Button>
                    )}
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label="Switch Theme"
                      onPress={() => void cycleTheme()}
                    >
                      {resolvedTheme === "dark" ? (
                        <Moon className="h-4 w-4" />
                      ) : (
                        <Sun className="h-4 w-4" />
                      )}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label="Refresh Bridge Status"
                      onPress={() => void refreshBridgeData()}
                    >
                      <RefreshCw className="h-4 w-4" />
                    </Button>
                  </div>
                </div>

                {/* Pairing Callout when Unpaired */}
                {connState === "online_unpaired" && (
                  <div className="flex items-center justify-between rounded-xl border border-warning/30 bg-warning/10 px-3 py-2 text-xs">
                    <span className="text-foreground">Local Bridge detected. Pair to unlock API.</span>
                    <Button size="sm" variant="primary" onPress={() => setPairingOpen(true)}>
                      <KeyRound className="mr-1 h-3.5 w-3.5" />
                      {t.pairBridge}
                    </Button>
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
                    <Button
                      size="sm"
                      variant="primary"
                      isDisabled={installingTool !== null}
                      onPress={() =>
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
                    </Button>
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
                        className="text-muted hover:text-foreground"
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
                <div className="flex flex-col gap-2 rounded-xl bg-surface p-2.5 shadow-surface">
                  <div className="flex gap-1.5">
                    <input
                      type="url"
                      value={quickUrl}
                      onChange={(e) => setQuickUrl(e.target.value)}
                      placeholder={t.quickUrlPlaceholder}
                      className="min-w-0 flex-1 rounded-lg border border-border bg-field px-2.5 py-1.5 text-xs text-foreground placeholder:text-muted focus:outline-2 focus:outline-accent"
                    />
                    {currentPageMediaUrl && quickUrl !== currentPageMediaUrl && (
                      <Button
                        size="sm"
                        variant="tertiary"
                        onPress={() => setQuickUrl(currentPageMediaUrl)}
                      >
                        Page
                      </Button>
                    )}
                  </div>

                  <div className="flex items-center justify-between gap-1.5">
                    <div className="flex gap-1">
                      {(["auto", "audio", "video_mute"] as DownloadMode[]).map((m) => (
                        <Button
                          key={m}
                          size="sm"
                          variant={quickMode === m ? "secondary" : "ghost"}
                          className="px-2 text-[11px]"
                          onPress={() => setQuickMode(m)}
                        >
                          {m === "auto"
                            ? t.modeAuto
                            : m === "audio"
                              ? t.modeAudio
                              : t.modeMute}
                        </Button>
                      ))}
                    </div>

                    <div className="flex gap-1.5">
                      <Button
                        size="sm"
                        variant="secondary"
                        isDisabled={!quickUrl.trim()}
                        onPress={() => void handleOpenInspector(quickUrl)}
                      >
                        <Search className="mr-1 h-3.5 w-3.5" />
                        {t.inspectMedia}
                      </Button>
                      <Button
                        size="sm"
                        variant="primary"
                        isDisabled={!quickUrl.trim()}
                        onPress={() =>
                          void handleSubmitDownload(
                            quickUrl.trim(),
                            defaultDownloadPreferences(quickMode),
                          )
                        }
                      >
                        <Download className="mr-1 h-3.5 w-3.5" />
                        {t.downloadNow}
                      </Button>
                    </div>
                  </div>
                </div>
              </Drawer.Header>

              {/* Drawer Body with Navigation Tabs */}
              <Drawer.Body className="flex-1 overflow-y-auto px-4 py-3">
                <Tabs
                  className="w-full"
                  onSelectionChange={(key) => {
                    if (key === "diagnostics") void handleLoadDiagnostics();
                  }}
                >
                  <Tabs.ListContainer>
                    <Tabs.List aria-label="SocialDL Workspace">
                      <Tabs.Tab id="queue">
                        {t.tabQueue} ({tasks.length})
                        <Tabs.Indicator />
                      </Tabs.Tab>
                      <Tabs.Tab id="bulk">
                        {t.tabBulk}
                        <Tabs.Indicator />
                      </Tabs.Tab>
                      <Tabs.Tab id="history">
                        {t.tabHistory}
                        <Tabs.Indicator />
                      </Tabs.Tab>
                      <Tabs.Tab id="deps">
                        {t.tabDependencies}
                        <Tabs.Indicator />
                      </Tabs.Tab>
                      <Tabs.Tab id="settings">
                        {t.tabSettings}
                        <Tabs.Indicator />
                      </Tabs.Tab>
                      <Tabs.Tab id="diagnostics">
                        {t.tabDiagnostics}
                        <Tabs.Indicator />
                      </Tabs.Tab>
                    </Tabs.List>
                  </Tabs.ListContainer>

                  {/* TAB 1: DOWNLOAD QUEUE */}
                  <Tabs.Panel id="queue" className="flex flex-col gap-3 pt-3">
                    {tasks.length > 0 && (
                      <div className="flex flex-wrap items-center justify-between gap-1.5">
                        <Button
                          size="sm"
                          variant="secondary"
                          onPress={() =>
                            void (queuePaused
                              ? client.resumeQueue().then(() => setQueuePaused(false))
                              : client.pauseQueue().then(() => setQueuePaused(true)))
                          }
                        >
                          {queuePaused ? (
                            <>
                              <Play className="mr-1 h-3.5 w-3.5" />
                              {t.resumeQueue}
                            </>
                          ) : (
                            <>
                              <Pause className="mr-1 h-3.5 w-3.5" />
                              {t.pauseQueue}
                            </>
                          )}
                        </Button>
                        <div className="flex gap-1">
                          <Button
                            size="sm"
                            variant="tertiary"
                            onPress={() =>
                              void client.retryFailed().then(() => refreshBridgeData())
                            }
                          >
                            {t.retryFailed}
                          </Button>
                          <Button
                            size="sm"
                            variant="tertiary"
                            onPress={() =>
                              void client.clearCompleted().then(() => refreshBridgeData())
                            }
                          >
                            {t.clearCompleted}
                          </Button>
                        </div>
                      </div>
                    )}

                    {tasks.length === 0 ? (
                      <Card variant="default" className="flex flex-col items-center gap-2 p-6 text-center">
                        <FileDown className="h-7 w-7 text-muted" />
                        <p className="text-sm font-medium text-foreground">{t.queueEmptyTitle}</p>
                        <p className="text-xs text-muted">{t.queueEmptyDesc}</p>
                      </Card>
                    ) : (
                      <div className="flex flex-col gap-2.5">
                        {tasks.map((task) => {
                          const isTerminal = ["completed", "failed", "cancelled"].includes(
                            task.state,
                          );
                          return (
                            <Card key={task.id} variant="default" className="flex flex-col gap-2 p-3">
                              <div className="flex items-start justify-between gap-2">
                                <div className="min-w-0 flex-1">
                                  <div className="flex flex-wrap items-center gap-1.5">
                                    <Chip
                                      size="sm"
                                      variant="soft"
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
                                    </Chip>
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
                                  <ProgressBar
                                    aria-label="Download progress"
                                    value={task.progress.percent}
                                    className="w-full"
                                  >
                                    <div className="flex justify-between text-[11px] text-muted">
                                      <span>{task.progress.stage_label}</span>
                                      <span className="font-mono tabular-nums">
                                        {task.progress.percent.toFixed(1)}%
                                      </span>
                                    </div>
                                    <ProgressBar.Track>
                                      <ProgressBar.Fill />
                                    </ProgressBar.Track>
                                  </ProgressBar>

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
                                  <Button
                                    size="sm"
                                    variant="ghost"
                                    onPress={() =>
                                      window.open(
                                        task.resolved_direct_url!,
                                        "_blank",
                                        "noopener,noreferrer",
                                      )
                                    }
                                  >
                                    Raw URL
                                  </Button>
                                )}
                                {task.state === "completed" && (
                                  <>
                                    <Button
                                      size="sm"
                                      variant="secondary"
                                      onPress={() => void client.openDownload(task.id, false)}
                                    >
                                      {t.openFile}
                                    </Button>
                                    <Button
                                      size="sm"
                                      variant="tertiary"
                                      onPress={() => void client.openDownload(task.id, true)}
                                    >
                                      {t.openFolder}
                                    </Button>
                                  </>
                                )}
                                {["failed", "cancelled", "interrupted"].includes(task.state) && (
                                  <Button
                                    size="sm"
                                    variant="secondary"
                                    onPress={() =>
                                      void client
                                        .retryDownload(task.id)
                                        .then(() => refreshBridgeData())
                                    }
                                  >
                                    {t.retry}
                                  </Button>
                                )}
                                {!isTerminal && (
                                  <Button
                                    size="sm"
                                    variant="danger-soft"
                                    onPress={() =>
                                      void client
                                        .cancelDownload(task.id)
                                        .then(() => refreshBridgeData())
                                    }
                                  >
                                    <XCircle className="mr-1 h-3.5 w-3.5" />
                                    {t.cancel}
                                  </Button>
                                )}
                              </div>
                            </Card>
                          );
                        })}
                      </div>
                    )}
                  </Tabs.Panel>

                  {/* TAB 2: BULK DOWNLOADER */}
                  <Tabs.Panel id="bulk" className="flex flex-col gap-3 pt-3">
                    <Card variant="default" className="flex flex-col gap-3 p-3">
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
                        className="w-full rounded-xl border border-border bg-field p-2.5 font-mono text-xs text-foreground placeholder:text-muted focus:outline-2 focus:outline-accent"
                      />

                      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                        <select
                          value={bulkMode}
                          onChange={(e) => setBulkMode(e.target.value as DownloadMode)}
                          className="rounded-lg border border-border bg-field px-2.5 py-1.5 text-foreground"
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
                          <Button
                            size="sm"
                            variant="secondary"
                            onPress={() => fileInputRef.current?.click()}
                          >
                            <Upload className="mr-1 h-3.5 w-3.5" />
                            {t.importTxt}
                          </Button>
                          <Button size="sm" variant="tertiary" onPress={handleExportBulkTxt}>
                            {t.exportList}
                          </Button>
                        </div>
                      </div>

                      {bulkSummaryMsg && (
                        <div className="rounded-lg bg-surface-tertiary px-2.5 py-1.5 text-xs text-foreground">
                          {bulkSummaryMsg}
                        </div>
                      )}

                      <Button
                        size="sm"
                        variant="primary"
                        isDisabled={!bulkText.trim()}
                        onPress={() => void handleBulkSubmit()}
                      >
                        <Download className="mr-1.5 h-3.5 w-3.5" />
                        {t.submitBatch}
                      </Button>
                    </Card>
                  </Tabs.Panel>

                  {/* TAB 3: PERSISTENT HISTORY */}
                  <Tabs.Panel id="history" className="flex flex-col gap-3 pt-3">
                    {history.length > 0 && (
                      <div className="flex justify-end">
                        <Button
                          size="sm"
                          variant="danger-soft"
                          onPress={() =>
                            void client.clearHistory().then(() => setHistory([]))
                          }
                        >
                          <Trash2 className="mr-1 h-3.5 w-3.5" />
                          {t.clearHistory}
                        </Button>
                      </div>
                    )}
                    {history.length === 0 ? (
                      <Card variant="default" className="flex flex-col items-center gap-2 p-6 text-center">
                        <History className="h-6 w-6 text-muted" />
                        <p className="text-xs text-muted">{t.historyEmpty}</p>
                      </Card>
                    ) : (
                      <div className="flex flex-col gap-2">
                        {history.map((h) => (
                          <Card key={h.id} variant="default" className="flex flex-col gap-1 p-2.5 text-xs">
                            <div className="flex items-center justify-between gap-2">
                              <span className="truncate font-medium text-foreground">
                                {h.title}
                              </span>
                              <span className="shrink-0 font-mono tabular-nums text-muted">
                                {formatBytes(h.filesize_bytes)}
                              </span>
                            </div>
                            <div className="flex items-center justify-between text-[11px] text-muted">
                              <span>
                                {h.platform_id} · {h.mode} · {h.engine}
                              </span>
                              <span>{new Date(h.completed_at).toLocaleDateString()}</span>
                            </div>
                          </Card>
                        ))}
                      </div>
                    )}
                  </Tabs.Panel>

                  {/* TAB 4: DEPENDENCY MANAGER & AUTO-UPDATER */}
                  <Tabs.Panel id="deps" className="flex flex-col gap-3 pt-3">
                    <div className="flex items-center justify-between">
                      <span className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                        <Wrench className="h-4 w-4 text-accent" />
                        {t.depsTitle}
                      </span>
                      <Button
                        size="sm"
                        variant="secondary"
                        isDisabled={checkingUpdates}
                        onPress={() => void handleCheckUpdates()}
                      >
                        <RefreshCw
                          className={`mr-1 h-3.5 w-3.5 ${checkingUpdates ? "animate-spin" : ""}`}
                        />
                        {t.depsCheckUpdates}
                      </Button>
                    </div>

                    {settings && (
                      <Card variant="default" className="p-3 text-xs">
                        <Switch
                          isSelected={settings.dependencies.auto_update_managed}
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
                        >
                          <Switch.Content>
                            <Switch.Control>
                              <Switch.Thumb />
                            </Switch.Control>
                            {t.depsAutoUpdateLabel}
                          </Switch.Content>
                        </Switch>
                      </Card>
                    )}

                    <div className="flex flex-col gap-2">
                      {dependencies.map((dep) => {
                        const liveProg = depProgress[dep.name];
                        const upd = updates.find((u) => u.tool === dep.name);
                        const hasUpdate = Boolean(dep.update_available || upd?.update_available);
                        const latestVer = dep.update_available ?? upd?.latest_version;

                        return (
                          <Card key={dep.name} variant="default" className="flex flex-col gap-2 p-3 text-xs">
                            <div className="flex items-center justify-between">
                              <div className="flex items-center gap-2">
                                <span className="font-semibold text-foreground">{dep.name}</span>
                                {dep.available ? (
                                  <Chip color="success" size="sm" variant="soft">
                                    {dep.version ?? t.depsInstalled}
                                  </Chip>
                                ) : (
                                  <Chip
                                    color={dep.required ? "danger" : "warning"}
                                    size="sm"
                                    variant="soft"
                                  >
                                    {t.depsMissing}
                                  </Chip>
                                )}
                                {hasUpdate && latestVer && (
                                  <Chip color="accent" size="sm" variant="soft">
                                    v{latestVer} available
                                  </Chip>
                                )}
                              </div>

                              {dep.name !== "ffprobe" && (
                                <Button
                                  size="sm"
                                  variant={!dep.available || hasUpdate ? "primary" : "tertiary"}
                                  isDisabled={installingTool !== null}
                                  onPress={() => void handleInstallOrUpdateTool(dep.name)}
                                >
                                  {installingTool === dep.name
                                    ? "Working..."
                                    : !dep.available
                                      ? t.depsInstall
                                      : hasUpdate
                                        ? t.depsUpdate
                                        : "Reinstall Portable"}
                                </Button>
                              )}
                            </div>

                            {dep.selected_path && (
                              <code className="truncate rounded bg-surface-tertiary px-2 py-1 font-mono text-[10px] text-muted">
                                {dep.selected_path} ({dep.source})
                              </code>
                            )}
                            {dep.notes && <p className="text-[11px] text-muted">{dep.notes}</p>}

                            {liveProg && (
                              <ProgressBar
                                aria-label={`${dep.name} install progress`}
                                value={liveProg.percent ?? 40}
                                className="w-full"
                              >
                                <div className="flex justify-between text-[10px] text-muted">
                                  <span>{liveProg.stage}</span>
                                  {liveProg.percent !== null && (
                                    <span>{Math.round(liveProg.percent)}%</span>
                                  )}
                                </div>
                                <ProgressBar.Track>
                                  <ProgressBar.Fill />
                                </ProgressBar.Track>
                              </ProgressBar>
                            )}
                          </Card>
                        );
                      })}
                    </div>
                  </Tabs.Panel>

                  {/* TAB 5: SETTINGS */}
                  <Tabs.Panel id="settings" className="flex flex-col gap-3 pt-3">
                    <Card variant="default" className="flex flex-col gap-3 p-3 text-xs">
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
                            className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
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
                            className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
                          >
                            <option value="system">System Automatic</option>
                            <option value="dark">Dark</option>
                            <option value="light">Light</option>
                          </select>
                        </label>
                      </div>

                      <label className="flex flex-col gap-1">
                        <span className="text-muted">{t.settingsOverlayCorner}</span>
                        <select
                          value={overlayCorner}
                          onChange={(e) => {
                            const next = e.target.value as OverlayCornerPref;
                            setOverlayCorner(next);
                            void client.setStoredOverlayCorner(next);
                          }}
                          className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
                        >
                          <option value="top-right">{t.cornerTopRight}</option>
                          <option value="top-left">{t.cornerTopLeft}</option>
                          <option value="disabled">{t.cornerDisabled}</option>
                        </select>
                      </label>

                      {settings && (
                        <>
                          <TextField
                            className="w-full"
                            value={settings.paths.download_dir}
                            onChange={(val) =>
                              setSettings({
                                ...settings,
                                paths: { ...settings.paths, download_dir: val },
                              })
                            }
                          >
                            <Label className="text-xs text-muted">Local Downloads Directory</Label>
                            <Input className="font-mono text-xs" />
                          </TextField>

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
                                className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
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
                                className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
                              >
                                {[1, 2, 3, 4, 6].map((n) => (
                                  <option key={n} value={n}>
                                    {n} simultaneous
                                  </option>
                                ))}
                              </select>
                            </label>
                          </div>

                          <label className="flex flex-col gap-1">
                            <span className="text-muted">
                              Authorized Social Cookie Source (for your own private/high-res media)
                            </span>
                            <select
                              value={
                                settings.auth.cookie_policy === "browser_profile"
                                  ? (settings.auth.browser_source ?? "none")
                                  : "none"
                              }
                              onChange={(e) => {
                                const val = e.target.value;
                                setSettings({
                                  ...settings,
                                  auth:
                                    val === "none"
                                      ? { ...settings.auth, cookie_policy: "none", browser_source: null }
                                      : {
                                          ...settings.auth,
                                          cookie_policy: "browser_profile",
                                          browser_source:
                                            val as AppConfig["auth"]["browser_source"],
                                        },
                                });
                              }}
                              className="rounded-lg border border-border bg-field px-2 py-1.5 text-foreground"
                            >
                              <option value="none">Disabled (Public media only)</option>
                              <option value="firefox">Firefox Profile Cookies</option>
                              <option value="chrome">Chrome Profile Cookies</option>
                              <option value="brave">Brave Profile Cookies</option>
                              <option value="edge">Edge Profile Cookies</option>
                              <option value="vivaldi">Vivaldi Profile Cookies</option>
                            </select>
                          </label>

                          <Switch
                            isSelected={settings.queue.prevent_duplicates}
                            onChange={(v) =>
                              setSettings({
                                ...settings,
                                queue: { ...settings.queue, prevent_duplicates: v },
                              })
                            }
                          >
                            <Switch.Content>
                              <Switch.Control>
                                <Switch.Thumb />
                              </Switch.Control>
                              {t.settingsPreventDuplicates}
                            </Switch.Content>
                          </Switch>

                          <Switch
                            isSelected={settings.ui.private_mode}
                            onChange={(v) =>
                              setSettings({
                                ...settings,
                                ui: { ...settings.ui, private_mode: v },
                              })
                            }
                          >
                            <Switch.Content>
                              <Switch.Control>
                                <Switch.Thumb />
                              </Switch.Control>
                              {t.settingsPrivateMode}
                            </Switch.Content>
                          </Switch>

                          <div className="flex items-center justify-between pt-2">
                            <Button
                              size="sm"
                              variant="danger-soft"
                              onPress={() =>
                                void client.unpair().then(() => setConnState("online_unpaired"))
                              }
                            >
                              {t.settingsRevokeToken}
                            </Button>

                            <Button
                              size="sm"
                              variant="primary"
                              onPress={() => void handleSaveSettings()}
                            >
                              {settingsSavedMsg ? t.settingsSaved : t.settingsSave}
                            </Button>
                          </div>
                        </>
                      )}
                    </Card>
                  </Tabs.Panel>

                  {/* TAB 6: DIAGNOSTICS / DOCTOR */}
                  <Tabs.Panel id="diagnostics" className="flex flex-col gap-3 pt-3">
                    <Card variant="default" className="flex flex-col gap-2.5 p-3 text-xs">
                      <div className="flex items-center justify-between">
                        <span className="flex items-center gap-1.5 font-semibold text-foreground">
                          <Stethoscope className="h-4 w-4 text-accent" />
                          System & Security Diagnostics
                        </span>
                        <Button
                          size="sm"
                          variant="secondary"
                          isDisabled={!diagnostics}
                          onPress={handleExportDiagnostics}
                        >
                          {t.diagnosticsExport}
                        </Button>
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
                    </Card>
                  </Tabs.Panel>
                </Tabs>
              </Drawer.Body>

              <Drawer.Footer className="flex items-center justify-between border-t border-separator px-4 py-2 text-[11px] text-muted">
                <span>100% Local · Zero Telemetry</span>
                <span>{t.shortcutHint}</span>
              </Drawer.Footer>
            </Drawer.Dialog>
          </Drawer.Content>
        </Drawer.Backdrop>
      )}

      {/* Pairing Modal */}
      <PairingModal
        isOpen={pairingOpen}
        onOpenChange={setPairingOpen}
        portalContainer={portalContainer}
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
        portalContainer={portalContainer}
        inspection={inspection}
        loading={inspectLoading}
        onSubmitDownload={handleSubmitDownload}
        t={t}
      />
    </div>
  );
}
