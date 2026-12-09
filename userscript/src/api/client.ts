import { gmDelete, gmGet, gmHttpRequest, gmSet, hasPrivilegedGmXhr } from "../core/gm";
import type {
  AppConfig,
  BridgeEvent,
  DependencyInfo,
  DiagnosticReport,
  DownloadPreferences,
  DownloadMode,
  DownloadTask,
  ErrorExplanation,
  HistoryRecord,
  MediaInspection,
  UpdateCheckSummary,
} from "./types";

const STORAGE_TOKEN_KEY = "socialdl_bridge_token_v1";
const STORAGE_PORT_KEY = "socialdl_bridge_port_v1";
const STORAGE_THEME_KEY = "socialdl_ui_theme_v1";
const STORAGE_LANG_KEY = "socialdl_ui_lang_v1";
const STORAGE_CORNER_KEY = "socialdl_overlay_corner_v1";
const STORAGE_OVERLAY_SIZE_KEY = "socialdl_overlay_size_v1";
const STORAGE_DOCK_TOP_KEY = "socialdl_dock_top_px_v1";
const STORAGE_LAUNCHER_KEY = "socialdl_launcher_v1";
export type LauncherPref = "compact" | "hidden";

export type OverlayCornerPref = "top-right" | "top-left" | "disabled";
export type OverlaySizePref = "auto" | "compact" | "full";

export class BridgeApiError extends Error {
  public readonly explanation: ErrorExplanation;
  public readonly status: number;

  constructor(status: number, explanation: ErrorExplanation) {
    super(explanation.message);
    this.status = status;
    this.explanation = explanation;
  }
}

const INSPECT_CACHE_TTL_MS = 5 * 60_000;

export class LocalBridgeClient {
  private port = 9847;
  private token: string | null = null;
  private sseAbort: AbortController | null = null;
  private inspectCache = new Map<string, { ts: number; data: MediaInspection }>();
  private inspectInFlight = new Map<string, Promise<MediaInspection>>();

  async init(): Promise<void> {
    this.port = await gmGet<number>(STORAGE_PORT_KEY, 9847);
    this.token = await gmGet<string | null>(STORAGE_TOKEN_KEY, null);
  }

  getPort(): number {
    return this.port;
  }

  hasToken(): boolean {
    return Boolean(this.token && this.token.startsWith("sdl_"));
  }

  async setPort(newPort: number): Promise<void> {
    const safePort = Math.max(1024, Math.min(65535, Math.floor(newPort)));
    if (safePort !== this.port) {
      this.inspectCache.clear();
      this.inspectInFlight.clear();
      this.stopSse();
    }
    this.port = safePort;
    await gmSet(STORAGE_PORT_KEY, safePort);
  }

  async getStoredTheme(): Promise<"system" | "light" | "dark"> {
    return gmGet<"system" | "light" | "dark">(STORAGE_THEME_KEY, "system");
  }

  async setStoredTheme(theme: "system" | "light" | "dark"): Promise<void> {
    await gmSet(STORAGE_THEME_KEY, theme);
  }

  async getStoredLocale(): Promise<"en-US" | "pt-BR"> {
    return gmGet<"en-US" | "pt-BR">(STORAGE_LANG_KEY, "en-US");
  }

  async setStoredLocale(locale: "en-US" | "pt-BR"): Promise<void> {
    await gmSet(STORAGE_LANG_KEY, locale);
  }

  async getStoredOverlayCorner(): Promise<OverlayCornerPref> {
    return gmGet<OverlayCornerPref>(STORAGE_CORNER_KEY, "top-right");
  }

  async setStoredOverlayCorner(corner: OverlayCornerPref): Promise<void> {
    await gmSet(STORAGE_CORNER_KEY, corner);
  }

  async getStoredOverlaySize(): Promise<OverlaySizePref> {
    return gmGet<OverlaySizePref>(STORAGE_OVERLAY_SIZE_KEY, "auto");
  }

  async setStoredOverlaySize(size: OverlaySizePref): Promise<void> {
    await gmSet(STORAGE_OVERLAY_SIZE_KEY, size);
  }

  async getStoredDockTop(): Promise<number> {
    return gmGet<number>(STORAGE_DOCK_TOP_KEY, 84);
  }

  async setStoredDockTop(topPx: number): Promise<void> {
    await gmSet(STORAGE_DOCK_TOP_KEY, Math.max(16, Math.min(2000, Math.round(topPx))));
  }

  async getStoredLauncher(): Promise<LauncherPref> {
    return gmGet<LauncherPref>(STORAGE_LAUNCHER_KEY, "compact");
  }

  async setStoredLauncher(value: LauncherPref): Promise<void> {
    await gmSet(STORAGE_LAUNCHER_KEY, value);
  }

  private baseUrl(): string {
    return `http://127.0.0.1:${this.port}`;
  }

  private async request<T>(
    method: "GET" | "POST" | "PATCH" | "DELETE",
    path: string,
    body?: unknown,
    authenticated = true,
    timeoutMs = 60_000,
  ): Promise<T> {
    const headers: Record<string, string> = {};
    const requestToken = this.token;
    if (authenticated) {
      if (!this.token) {
        throw new BridgeApiError(401, {
          code: "ERR_UNAUTHORIZED",
          message: "Browser Userscript is not paired with your local Rust Bridge yet.",
          component: "Userscript Auth Client",
          possible_cause: "First run or revoked pairing token.",
          remediation: "Click 'Pair Bridge' and enter the one-time code from `socialdl pair`.",
          retry_recommended: false,
        });
      }
      headers.Authorization = `Bearer ${this.token}`;
    }

    const resp = await gmHttpRequest({
      method,
      url: `${this.baseUrl()}${path}`,
      headers,
      body,
      timeoutMs,
    });

    if (!resp.ok) {
      if (resp.status === 401 && authenticated && this.token === requestToken) {
        const storedToken = await gmGet<string | null>(STORAGE_TOKEN_KEY, null);
        if (this.token === requestToken) {
          this.token = storedToken !== requestToken ? storedToken : null;
          this.inspectCache.clear();
          if (storedToken === requestToken) await gmDelete(STORAGE_TOKEN_KEY);
        }
      }
      try {
        const parsed = resp.json<{ error: ErrorExplanation }>();
        if (parsed?.error) {
          throw new BridgeApiError(resp.status, parsed.error);
        }
      } catch (e) {
        if (e instanceof BridgeApiError) throw e;
      }
      throw new BridgeApiError(resp.status, {
        code: `HTTP_${resp.status}`,
        message: `Local Bridge returned HTTP ${resp.status}`,
        component: "Local Bridge API",
        possible_cause: resp.text || "Unexpected HTTP response",
        remediation: "Verify SocialDL Bridge is running and up to date.",
        retry_recommended: true,
      });
    }

    return resp.json<T>();
  }

  async checkHealth(): Promise<{
    online: boolean;
    version?: string;
    protocolVersion?: string;
  }> {
    for (let attempt = 0; attempt < 2; attempt++) {
      try {
        const data = await this.request<{
          status: string;
          bridge_version: string;
          protocol_version: string;
        }>("GET", "/api/v1/health", undefined, false, 5000);
        return {
          online: data.status === "ok",
          version: data.bridge_version,
          protocolVersion: data.protocol_version,
        };
      } catch {
        if (attempt === 0) {
          await new Promise((r) => window.setTimeout(r, 250));
        }
      }
    }
    return { online: false };
  }

  async pair(code: string): Promise<void> {
    const isBrave = "brave" in navigator;
    const browserHint = isBrave
      ? "Brave"
      : navigator.userAgent.includes("Firefox")
        ? "Firefox"
        : navigator.userAgent.includes("Edg/")
          ? "Edge"
          : "Chromium";

    const res = await this.request<{
      token: string;
      client_id: string;
      client_name: string;
    }>(
      "POST",
      "/api/v1/pairing",
      {
        code: code.trim(),
        client_name: `SocialDL Userscript (${browserHint})`,
        browser_hint: browserHint,
      },
      false,
      10_000,
    );

    this.inspectCache.clear();
    this.inspectInFlight.clear();
    this.token = res.token;
    await gmSet(STORAGE_TOKEN_KEY, res.token);
  }

  async unpair(): Promise<void> {
    try {
      if (this.token) {
        await this.request("POST", "/api/v1/auth/revoke", {});
      }
    } catch {
      // Ignore network errors while clearing local token
    }
    this.token = null;
    await gmDelete(STORAGE_TOKEN_KEY);
    this.stopSse();
  }

  async getCapabilities(): Promise<{
    version: string;
    queue_paused: boolean;
    active_tasks: number;
    queued_tasks: number;
    auto_update_managed: boolean;
    dependencies: DependencyInfo[];
    updates: UpdateCheckSummary[];
  }> {
    return this.request("GET", "/api/v1/capabilities");
  }

  async inspectMedia(url: string, mode: DownloadMode = "auto"): Promise<MediaInspection> {
    const target = url.trim();
    const key = `${mode}|${target}`;
    const cached = this.inspectCache.get(key);
    if (cached && Date.now() - cached.ts < INSPECT_CACHE_TTL_MS) {
      return cached.data;
    }

    const pending = this.inspectInFlight.get(key);
    if (pending) {
      return pending;
    }

    const promise = this.request<MediaInspection>(
      "POST",
      "/api/v1/media/inspect",
      { url: target, mode },
      true,
      100_000,
    )
      .then((data) => {
        if (this.inspectCache.size >= 50) {
          const oldestKey = this.inspectCache.keys().next().value;
          if (oldestKey) this.inspectCache.delete(oldestKey);
        }
        this.inspectCache.set(key, { ts: Date.now(), data });
        return data;
      })
      .finally(() => {
        this.inspectInFlight.delete(key);
      });

    this.inspectInFlight.set(key, promise);
    return promise;
  }

  async createDownload(payload: {
    url: string;
    preferences: DownloadPreferences;
    priority?: number;
    allow_duplicate?: boolean;
    title_hint?: string;
    fallback_media_url?: string;
  }): Promise<DownloadTask> {
    return this.request("POST", "/api/v1/downloads", payload);
  }

  async createBulkDownload(payload: {
    items: Array<{ url: string; preferences?: DownloadPreferences }>;
    global_preferences: DownloadPreferences;
    skip_duplicates: boolean;
  }): Promise<{
    accepted: DownloadTask[];
    skipped_duplicates: string[];
    rejected: Array<{ url: string; reason: string }>;
  }> {
    return this.request("POST", "/api/v1/downloads/bulk", payload);
  }

  async listDownloads(): Promise<DownloadTask[]> {
    return this.request("GET", "/api/v1/downloads");
  }

  async deleteDownload(id: string): Promise<{ deleted: boolean }> {
    return this.request("DELETE", `/api/v1/downloads/${id}`);
  }

  async cancelDownload(id: string): Promise<DownloadTask> {
    return this.request("POST", `/api/v1/downloads/${id}/cancel`, {});
  }

  async retryDownload(id: string): Promise<DownloadTask> {
    return this.request("POST", `/api/v1/downloads/${id}/retry`, {});
  }

  async openDownload(id: string, revealInFolder: boolean): Promise<void> {
    await this.request("POST", `/api/v1/downloads/${id}/open`, {
      reveal_in_folder: revealInFolder,
    });
  }

  async cancelAll(): Promise<void> {
    await this.request("POST", "/api/v1/downloads/cancel-all", {});
  }

  async retryFailed(): Promise<void> {
    await this.request("POST", "/api/v1/downloads/retry-failed", {});
  }

  async clearCompleted(): Promise<void> {
    await this.request("POST", "/api/v1/downloads/clear-completed", {});
  }

  async clearFailed(): Promise<void> {
    await this.request("POST", "/api/v1/downloads/clear-failed", {});
  }

  async pauseQueue(): Promise<void> {
    await this.request("POST", "/api/v1/queue/pause", {});
  }

  async resumeQueue(): Promise<void> {
    await this.request("POST", "/api/v1/queue/resume", {});
  }

  async listHistory(): Promise<HistoryRecord[]> {
    return this.request("GET", "/api/v1/history?limit=150");
  }

  async deleteHistoryItem(id: string): Promise<{ deleted: boolean }> {
    return this.request("DELETE", `/api/v1/history/${id}`);
  }

  async openHistoryItem(id: string, revealInFolder: boolean): Promise<void> {
    await this.request("POST", `/api/v1/history/${id}/open`, {
      reveal_in_folder: revealInFolder,
    });
  }

  async clearHistory(): Promise<void> {
    await this.request("DELETE", "/api/v1/history");
  }

  async listDependencies(): Promise<DependencyInfo[]> {
    return this.request("GET", "/api/v1/dependencies");
  }

  async checkDependencyUpdates(): Promise<{
    dependencies: DependencyInfo[];
    updates: UpdateCheckSummary[];
  }> {
    return this.request("POST", "/api/v1/dependencies/check", {}, true, 45_000);
  }

  async installDependency(tool: string): Promise<{
    tool: string;
    version: string;
    installed_path: string;
    sha256_verified: boolean;
  }> {
    return this.request("POST", "/api/v1/dependencies/install", { tool }, true, 300_000);
  }

  async updateDependencies(tool = "all"): Promise<void> {
    await this.request("POST", "/api/v1/dependencies/update", { tool }, true, 300_000);
  }

  async getSettings(): Promise<AppConfig> {
    return this.request("GET", "/api/v1/settings");
  }

  async patchSettings(updated: AppConfig): Promise<AppConfig> {
    return this.request("PATCH", "/api/v1/settings", updated);
  }

  async importCookiesTxt(cookiesTxt: string): Promise<{
    saved: boolean;
    entries: number;
    cookie_file_path: string;
    settings: AppConfig;
  }> {
    return this.request("POST", "/api/v1/settings/cookies", { cookies_txt: cookiesTxt });
  }

  async setAutostart(enabled: boolean): Promise<{ autostart_enabled: boolean }> {
    return this.request("POST", "/api/v1/system/autostart", { enabled });
  }

  async getDiagnostics(): Promise<DiagnosticReport> {
    return this.request("GET", "/api/v1/diagnostics");
  }

  async openDownloadsFolder(): Promise<void> {
    await this.request("POST", "/api/v1/system/open-downloads", {});
  }

  /**
   * Attempts authenticated Server-Sent Events streaming via ReadableStream.
   * Returns `false` if blocked by browser mixed-content/CSP so the caller can switch
   * seamlessly to idle-zero adaptive GM_xmlhttpRequest polling.
   */
  async connectSseStream(onEvent: (evt: BridgeEvent) => void): Promise<boolean> {
    if (!this.token) return false;
    // When running inside Violentmonkey / Tampermonkey (especially in Brave where Brave Shields
    // blocks page-context `window.fetch` to 127.0.0.1), rely on privileged GM_xmlhttpRequest
    // adaptive polling so zero ERR_BLOCKED_BY_CLIENT errors ever occur.
    if (hasPrivilegedGmXhr()) {
      return false;
    }
    this.stopSse();

    const controller = new AbortController();
    this.sseAbort = controller;

    try {
      const resp = await fetch(`${this.baseUrl()}/api/v1/events`, {
        method: "GET",
        headers: {
          Authorization: `Bearer ${this.token}`,
          "X-SocialDL-Client": "userscript/0.4.9",
        },
        signal: controller.signal,
      });

      if (!resp.ok || !resp.body) {
        return false;
      }

      const reader = resp.body.getReader();
      const decoder = new TextDecoder();
      let buffer = "";

      void (async () => {
        try {
          while (!controller.signal.aborted) {
            const { value, done } = await reader.read();
            if (done) break;
            buffer += decoder.decode(value, { stream: true });
            const chunks = buffer.split("\n\n");
            buffer = chunks.pop() ?? "";

            for (const block of chunks) {
              const dataLine = block
                .split("\n")
                .find((line) => line.startsWith("data:"));
              if (dataLine) {
                const rawJson = dataLine.slice(5).trim();
                try {
                  const parsed = JSON.parse(rawJson) as BridgeEvent;
                  onEvent(parsed);
                } catch {
                  // Ignore keep-alive comments
                }
              }
            }
          }
        } catch {
          // Stream closed
        }
      })();

      return true;
    } catch {
      return false;
    }
  }

  stopSse(): void {
    if (this.sseAbort) {
      this.sseAbort.abort();
      this.sseAbort = null;
    }
  }
}
