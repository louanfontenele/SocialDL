/* Cross-Userscript-Manager Compatibility Layer (Violentmonkey, Tampermonkey, Greasemonkey 4+, Dev/Test Fallback) */

interface GmXhrDetails {
  method: "GET" | "POST" | "PATCH" | "DELETE" | "OPTIONS";
  url: string;
  headers?: Record<string, string>;
  data?: string;
  timeout?: number;
  onload?: (resp: GmXhrResponse) => void;
  onerror?: (err: unknown) => void;
  ontimeout?: () => void;
}

interface GmXhrResponse {
  status: number;
  statusText: string;
  responseText: string;
  responseHeaders?: string;
}

declare const GM_xmlhttpRequest: ((details: GmXhrDetails) => { abort?: () => void }) | undefined;
declare const GM_getValue: (<T>(key: string, defaultValue?: T) => T) | undefined;
declare const GM_setValue: ((key: string, value: unknown) => void) | undefined;
declare const GM_deleteValue: ((key: string) => void) | undefined;
declare const GM_registerMenuCommand: ((caption: string, callback: () => void) => number | string) | undefined;
declare const GM_unregisterMenuCommand: ((id: number | string) => void) | undefined;
declare const GM_notification:
  | ((details: { text: string; title?: string; timeout?: number }) => void)
  | undefined;

declare const GM:
  | {
      xmlHttpRequest?: (details: GmXhrDetails) => { abort?: () => void };
      getValue?: <T>(key: string, defaultValue?: T) => Promise<T>;
      setValue?: (key: string, value: unknown) => Promise<void>;
      deleteValue?: (key: string) => Promise<void>;
      registerMenuCommand?: (caption: string, callback: () => void) => number | string | Promise<number | string>;
      unregisterMenuCommand?: (id: number | string) => void | Promise<void>;
      notification?: (details: { text: string; title?: string; timeout?: number }) => void;
    }
  | undefined;

const memoryFallbackStore = new Map<string, unknown>();

/**
 * Reads a value from isolated Userscript manager storage.
 * Never reads or stores credentials in the host page's DOM or window.localStorage.
 */
export async function gmGet<T>(key: string, fallback: T): Promise<T> {
  try {
    if (typeof GM !== "undefined" && typeof GM?.getValue === "function") {
      const val = await GM.getValue<T>(key, fallback);
      return val === undefined ? fallback : val;
    }
    if (typeof GM_getValue === "function") {
      const val = GM_getValue<T>(key, fallback);
      return val === undefined ? fallback : val;
    }
  } catch {
    // Fallback to isolated in-memory closure map in test/sandboxed environments
  }
  return (memoryFallbackStore.get(key) as T | undefined) ?? fallback;
}

/**
 * Persists a value into isolated Userscript manager storage.
 */
export async function gmSet(key: string, value: unknown): Promise<void> {
  memoryFallbackStore.set(key, value);
  try {
    if (typeof GM !== "undefined" && typeof GM?.setValue === "function") {
      await GM.setValue(key, value);
      return;
    }
    if (typeof GM_setValue === "function") {
      GM_setValue(key, value);
    }
  } catch {
    // Kept in isolated closure memory
  }
}

export async function gmDelete(key: string): Promise<void> {
  memoryFallbackStore.delete(key);
  try {
    if (typeof GM !== "undefined" && typeof GM?.deleteValue === "function") {
      await GM.deleteValue(key);
      return;
    }
    if (typeof GM_deleteValue === "function") {
      GM_deleteValue(key);
    }
  } catch {
    // Ignored
  }
}

export interface HttpResponsePayload {
  status: number;
  ok: boolean;
  text: string;
  json<T>(): T;
}

export function hasPrivilegedGmXhr(): boolean {
  return (
    typeof GM_xmlhttpRequest === "function" ||
    (typeof GM !== "undefined" && typeof GM?.xmlHttpRequest === "function")
  );
}

/**
 * Performs an HTTP request to the local loopback Rust Bridge using privileged Userscript XHR
 * when available (bypassing HTTPS->HTTP mixed-content / PNA restrictions on Chromium & Gecko),
 * falling back cleanly to `fetch` in unit tests.
 */
export function gmHttpRequest(options: {
  method: "GET" | "POST" | "PATCH" | "DELETE";
  url: string;
  headers?: Record<string, string>;
  body?: unknown;
  timeoutMs?: number;
}): Promise<HttpResponsePayload> {
  const serializedBody =
    options.body === undefined
      ? undefined
      : typeof options.body === "string"
        ? options.body
        : JSON.stringify(options.body);

  const headers: Record<string, string> = {
    "X-SocialDL-Client": "userscript/0.4.9",
    ...(serializedBody ? { "Content-Type": "application/json" } : {}),
    ...(options.headers ?? {}),
  };

  const xhrFn =
    typeof GM_xmlhttpRequest === "function"
      ? GM_xmlhttpRequest
      : typeof GM !== "undefined" && typeof GM?.xmlHttpRequest === "function"
        ? GM.xmlHttpRequest.bind(GM)
        : undefined;

  if (xhrFn) {
    return new Promise<HttpResponsePayload>((resolve, reject) => {
      xhrFn({
        method: options.method,
        url: options.url,
        headers,
        data: serializedBody,
        timeout: options.timeoutMs ?? 60_000,
        onload: (resp) => {
          const text = resp.responseText ?? "";
          resolve({
            status: resp.status,
            ok: resp.status >= 200 && resp.status < 300,
            text,
            json: <T>() => JSON.parse(text) as T,
          });
        },
        onerror: () => reject(new Error("Local Rust Bridge is unreachable on loopback")),
        ontimeout: () => reject(new Error("Request to Local Rust Bridge timed out")),
      });
    });
  }

  return fetch(options.url, {
    method: options.method,
    headers,
    body: serializedBody,
  }).then(async (resp) => {
    const text = await resp.text();
    return {
      status: resp.status,
      ok: resp.ok,
      text,
      json: <T>() => JSON.parse(text) as T,
    };
  });
}

export function gmNotify(title: string, text: string): void {
  try {
    if (typeof GM_notification === "function") {
      GM_notification({ title, text, timeout: 4000 });
      return;
    }
    if (typeof GM !== "undefined" && typeof GM?.notification === "function") {
      GM.notification({ title, text, timeout: 4000 });
    }
  } catch {
    // Silent fallback when notifications permission is disabled
  }
}

/** Keep the workspace reachable even when the launcher is hidden. */
export function gmRegisterMenu(caption: string, callback: () => void): () => void {
  let disposed = false;
  let cleanup = () => {};
  try {
    if (typeof GM_registerMenuCommand === "function") {
      const id = GM_registerMenuCommand(caption, callback);
      cleanup = () => { if (typeof GM_unregisterMenuCommand === "function") GM_unregisterMenuCommand(id); };
    } else if (typeof GM !== "undefined" && typeof GM.registerMenuCommand === "function") {
      const manager = GM;
      void Promise.resolve(GM.registerMenuCommand(caption, callback)).then((id) => {
        cleanup = () => { void manager.unregisterMenuCommand?.(id); };
        if (disposed) cleanup();
      }).catch(() => {});
    }
  } catch {
    // Keyboard shortcut remains available.
  }
  return () => { disposed = true; cleanup(); };
}
