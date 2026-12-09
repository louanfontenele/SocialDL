export interface PlatformAdapterSpec {
  id: string;
  name: string;
  matchHost: (host: string) => boolean;
  /** CSS selector for individual post or player action containers */
  containerSelector?: string;
  /** Resolves canonical post URL from a matched DOM container */
  resolvePostUrl?: (container: Element) => string | null;
  /** Checks whether current window.location.href is a downloadable media page */
  isMediaPageUrl: (url: URL) => boolean;
}

const AD_MEDIA_HOST_RE =
  /(?:^|\.)(?:doubleclick\.net|googlesyndication\.com|googleadservices\.com|imasdk\.googleapis\.com|2mdn\.net)$/i;

export const PLATFORM_ADAPTERS: PlatformAdapterSpec[] = [
  {
    id: "youtube",
    name: "YouTube",
    matchHost: (h) => h === "youtube.com" || h.endsWith(".youtube.com") || h === "youtu.be",
    containerSelector:
      "ytd-watch-metadata #top-level-buttons-computed, ytd-reel-player-overlay-renderer #actions",
    resolvePostUrl: (el) => resolveYouTubeUrlFromScope(el) ?? resolveCurrentPageMediaUrl(),
    isMediaPageUrl: (u) =>
      u.hostname === "youtu.be" ||
      (u.pathname.startsWith("/watch") && u.searchParams.has("v")) ||
      u.pathname.startsWith("/shorts/") ||
      u.pathname.startsWith("/live/"),
  },
  {
    id: "instagram",
    name: "Instagram",
    matchHost: (h) => h === "instagram.com" || h.endsWith(".instagram.com"),
    containerSelector: "article section",
    resolvePostUrl: (el) => resolveInstagramUrlFromScope(el) ?? resolveCurrentPageMediaUrl(),
    isMediaPageUrl: (u) => /\/(p|reel|reels|stories|tv)\//.test(u.pathname),
  },
  {
    id: "x_twitter",
    name: "X / Twitter",
    matchHost: (h) =>
      h === "x.com" || h.endsWith(".x.com") || h === "twitter.com" || h.endsWith(".twitter.com"),
    containerSelector: 'article[data-testid="tweet"] div[role="group"]',
    resolvePostUrl: (el) => resolveTwitterUrlFromScope(el) ?? resolveCurrentPageMediaUrl(),
    isMediaPageUrl: (u) => /\/status\/\d+/.test(u.pathname),
  },
  {
    id: "tiktok",
    name: "TikTok",
    matchHost: (h) => h === "tiktok.com" || h.endsWith(".tiktok.com"),
    containerSelector:
      '[data-e2e="browse-video"], [data-e2e="recommend-list-item-container"] section',
    resolvePostUrl: (el) => resolveTikTokUrlFromScope(el) ?? resolveCurrentPageMediaUrl(),
    isMediaPageUrl: (u) =>
      /\/(?:video|photo)\/\d+/.test(u.pathname) || u.hostname === "vm.tiktok.com",
  },
  {
    id: "reddit",
    name: "Reddit",
    matchHost: (h) => h === "reddit.com" || h.endsWith(".reddit.com") || h === "redd.it",
    containerSelector: "shreddit-post, [data-testid='post-container']",
    resolvePostUrl: (el) => resolveRedditUrlFromScope(el) ?? resolveCurrentPageMediaUrl(),
    isMediaPageUrl: (u) => u.pathname.includes("/comments/") || u.pathname.includes("/gallery/"),
  },
  {
    id: "facebook",
    name: "Facebook",
    matchHost: (h) => h === "facebook.com" || h.endsWith(".facebook.com") || h === "fb.watch",
    isMediaPageUrl: (u) =>
      u.hostname === "fb.watch" ||
      /\/(reel|watch|videos|photo|posts)\b/.test(u.pathname) ||
      u.searchParams.has("v"),
  },
  {
    id: "pinterest",
    name: "Pinterest",
    matchHost: (h) => h === "pinterest.com" || h.endsWith(".pinterest.com") || h === "pin.it",
    isMediaPageUrl: (u) => u.pathname.startsWith("/pin/") || u.hostname === "pin.it",
  },
  {
    id: "threads",
    name: "Threads",
    matchHost: (h) =>
      h === "threads.net" ||
      h.endsWith(".threads.net") ||
      h === "threads.com" ||
      h.endsWith(".threads.com"),
    isMediaPageUrl: (u) => u.pathname.includes("/post/"),
  },
  {
    id: "bluesky",
    name: "Bluesky",
    matchHost: (h) => h === "bsky.app",
    isMediaPageUrl: (u) => /\/profile\/[^/]+\/post\/[^/]+/.test(u.pathname),
  },
  {
    id: "tumblr",
    name: "Tumblr",
    matchHost: (h) => h === "tumblr.com" || h.endsWith(".tumblr.com"),
    isMediaPageUrl: (u) =>
      /\/post\/\d+/.test(u.pathname) || u.pathname.split("/").filter(Boolean).length >= 2,
  },
  {
    id: "twitch",
    name: "Twitch",
    matchHost: (h) => h === "twitch.tv" || h.endsWith(".twitch.tv"),
    isMediaPageUrl: (u) =>
      u.hostname === "clips.twitch.tv" ||
      u.pathname.startsWith("/videos/") ||
      u.pathname.includes("/clip/"),
  },
  {
    id: "vimeo",
    name: "Vimeo",
    matchHost: (h) => h === "vimeo.com" || h.endsWith(".vimeo.com"),
    isMediaPageUrl: (u) => /\/\d+/.test(u.pathname),
  },
  {
    id: "dailymotion",
    name: "Dailymotion",
    matchHost: (h) => h === "dailymotion.com" || h.endsWith(".dailymotion.com") || h === "dai.ly",
    isMediaPageUrl: (u) => u.hostname === "dai.ly" || u.pathname.startsWith("/video/"),
  },
  {
    id: "soundcloud",
    name: "SoundCloud",
    matchHost: (h) => h === "soundcloud.com" || h.endsWith(".soundcloud.com"),
    isMediaPageUrl: (u) => u.pathname.split("/").filter(Boolean).length >= 2,
  },
  {
    id: "bandcamp",
    name: "Bandcamp",
    matchHost: (h) => h === "bandcamp.com" || h.endsWith(".bandcamp.com"),
    isMediaPageUrl: (u) => u.pathname.startsWith("/track/") || u.pathname.startsWith("/album/"),
  },
  {
    id: "vk",
    name: "VK",
    matchHost: (h) => h === "vk.com" || h.endsWith(".vk.com") || h === "vkvideo.ru",
    isMediaPageUrl: (u) => /video|wall|clip|photo/.test(u.pathname + u.search),
  },
  {
    id: "flickr",
    name: "Flickr",
    matchHost: (h) => h === "flickr.com" || h.endsWith(".flickr.com"),
    isMediaPageUrl: (u) => u.pathname.startsWith("/photos/"),
  },
  {
    id: "snapchat",
    name: "Snapchat",
    matchHost: (h) => h === "snapchat.com" || h.endsWith(".snapchat.com"),
    isMediaPageUrl: (u) => u.pathname.startsWith("/spotlight/") || u.pathname.startsWith("/p/"),
  },
  {
    id: "bilibili",
    name: "Bilibili",
    matchHost: (h) => h === "bilibili.com" || h.endsWith(".bilibili.com"),
    isMediaPageUrl: (u) => u.pathname.startsWith("/video/"),
  },
];

export function detectPlatformForHost(hostname: string): PlatformAdapterSpec | null {
  const lower = hostname.toLowerCase();
  return PLATFORM_ADAPTERS.find((p) => p.matchHost(lower)) ?? null;
}

export function resolveCurrentPageMediaUrl(): string | null {
  try {
    const parsed = new URL(window.location.href);
    const adapter = detectPlatformForHost(parsed.hostname);
    if (!adapter) return null;
    return adapter.isMediaPageUrl(parsed) ? parsed.toString() : null;
  } catch {
    return null;
  }
}

const SINGLE_POST_CARD_SELECTOR =
  'article, [role="article"], [data-testid="tweet"], shreddit-post, [data-e2e="recommend-list-item-container"], [data-e2e="browse-video"], [data-testid="post-container"], [data-testid^="feedItem-by-"]';

/**
 * Walks up from an element through parent elements (piercing Shadow DOM hosts) up to 36 levels
 * (React Native Web on X and Comet/Relay on Instagram/Facebook nest `<video>` 18-26 levels deep!),
 * evaluating explicit single-post roots (`article`, `[data-testid="tweet"]`) before stopping so
 * adjacent feed items never steal each other's post URL.
 */
function walkNearestPostScope(
  startEl: Element,
  extractor: (scope: Element) => string | null,
): string | null {
  let node: Element | null = startEl;
  for (let depth = 0; node && depth < 36; depth++) {
    if (node === document.body || node === document.documentElement) break;
    if (depth > 0 && node.getAttribute("role") === "feed") break;

    const isPostRoot = node.matches?.(SINGLE_POST_CARD_SELECTOR) ?? false;

    // Stop if this wrapper already spans multiple distinct post cards or TikTok xgwrappers
    if (!isPostRoot && depth > 1 && spansMultipleFeedPosts(node)) {
      break;
    }

    const resolved = extractor(node);
    if (resolved) return resolved;

    // Once we have evaluated an explicit single-post `<article>` / tweet root, do not climb into outer feed lists
    if (isPostRoot) {
      break;
    }

    if (node.parentElement) {
      node = node.parentElement;
    } else {
      const root = node.getRootNode();
      node = root instanceof ShadowRoot ? root.host : null;
    }
  }
  return null;
}

function spansMultipleFeedPosts(container: Element): boolean {
  if (container.querySelectorAll('article, [data-testid="tweet"], shreddit-post').length > 1) {
    return true;
  }
  if (container.querySelectorAll('[id^="xgwrapper-"]').length > 1) {
    return true;
  }
  // For div-only feeds without `<article>` (e.g. Facebook Watch / TikTok), check if multiple videos
  // sit outside a common post card
  if (!container.closest(SINGLE_POST_CARD_SELECTOR)) {
    const vids = container.querySelectorAll("video");
    if (vids.length > 1) {
      let visibleCount = 0;
      for (const v of vids) {
        const r = v.getBoundingClientRect();
        if (r.width >= 100 && r.height >= 100) {
          visibleCount++;
          if (visibleCount > 1) return true;
        }
      }
    }
  }
  return false;
}

function extractTikTokXgWrapperId(scope: Element): string | null {
  if (scope.id?.startsWith("xgwrapper-")) {
    const m = scope.id.match(/^xgwrapper-\d+-(\d{15,})$/);
    if (m?.[1]) return m[1];
  }
  const child = scope.querySelector('[id^="xgwrapper-"]');
  if (child?.id) {
    const m = child.id.match(/^xgwrapper-\d+-(\d{15,})$/);
    if (m?.[1]) return m[1];
  }
  return null;
}

function extractTikTokAuthorHandle(scope: Element): string | null {
  for (const a of scope.querySelectorAll<HTMLAnchorElement>('a[href*="/@"]')) {
    try {
      const u = new URL(a.href, window.location.origin);
      const m = u.pathname.match(/^\/@([A-Za-z0-9_.]{2,40})\/?$/);
      if (m?.[1]) return m[1];
    } catch {
      // Ignore invalid href
    }
  }
  return null;
}

function resolveTikTokUrlFromScope(startEl: Element): string | null {
  // Direct ancestor check for TikTok's xgplayer wrapper (`xgwrapper-0-7481234567890123456`)
  const directXg = startEl.closest?.('[id^="xgwrapper-"]');
  if (directXg?.id) {
    const m = directXg.id.match(/^xgwrapper-\d+-(\d{15,})$/);
    if (m?.[1]) {
      const vidId = m[1];
      const withAuthor = walkNearestPostScope(directXg, (scope) => {
        for (const a of scope.querySelectorAll<HTMLAnchorElement>(
          'a[href*="/video/"], a[href*="/photo/"]',
        )) {
          if (a.href.includes(vidId)) {
            const clean = a.href.match(
              /https?:\/\/(?:www\.|m\.)?tiktok\.com\/@[^/?#]+\/(?:video|photo)\/\d+/i,
            );
            return clean ? clean[0] : a.href.split("?")[0]!;
          }
        }
        const author = extractTikTokAuthorHandle(scope);
        if (author) {
          return `https://www.tiktok.com/@${author}/video/${vidId}`;
        }
        return null;
      });
      return withAuthor ?? `https://www.tiktok.com/@_/video/${vidId}`;
    }
  }

  const fromWalk = walkNearestPostScope(startEl, (scope) => {
    for (const a of scope.querySelectorAll<HTMLAnchorElement>(
      'a[href*="/video/"], a[href*="/photo/"]',
    )) {
      const m = a.href.match(
        /https?:\/\/(?:www\.|m\.)?tiktok\.com\/@[^/?#]+\/(?:video|photo)\/\d+/i,
      );
      if (m) return m[0];
    }

    const xgId = extractTikTokXgWrapperId(scope);
    if (xgId) {
      const author = extractTikTokAuthorHandle(scope);
      return author
        ? `https://www.tiktok.com/@${author}/video/${xgId}`
        : `https://www.tiktok.com/@_/video/${xgId}`;
    }

    return null;
  });

  if (fromWalk) return fromWalk;

  if (/\/(?:video|photo)\/\d+/.test(window.location.pathname)) {
    return window.location.href.split("?")[0]!;
  }
  return null;
}

function parseYouTubeVideoRef(href: string): { id: string; isShort: boolean } | null {
  try {
    const u = new URL(href, window.location.origin);
    if (u.hostname === "youtu.be") {
      const id = u.pathname.slice(1).split("/")[0];
      return id && /^[\w-]{11}$/.test(id) ? { id, isShort: false } : null;
    }
    const shortsMatch = u.pathname.match(/^\/shorts\/([\w-]{11})/);
    if (shortsMatch?.[1]) return { id: shortsMatch[1], isShort: true };
    const liveMatch = u.pathname.match(/^\/live\/([\w-]{11})/);
    if (liveMatch?.[1]) return { id: liveMatch[1], isShort: false };
    if (u.pathname === "/watch") {
      const v = u.searchParams.get("v");
      if (v && /^[\w-]{11}$/.test(v)) return { id: v, isShort: false };
    }
  } catch {
    // Ignore malformed hrefs
  }
  return null;
}

function resolveYouTubeUrlFromScope(startEl: Element): string | null {
  // 1. Shorts active reel item
  const reelRenderer = startEl.closest("ytd-reel-video-renderer");
  if (reelRenderer) {
    const shortLink = reelRenderer.querySelector<HTMLAnchorElement>('a[href*="/shorts/"]');
    const parsed = shortLink ? parseYouTubeVideoRef(shortLink.href) : null;
    if (parsed) return `https://www.youtube.com/shorts/${parsed.id}`;
    if (window.location.pathname.startsWith("/shorts/")) {
      return window.location.href.split("?")[0]!;
    }
  }

  // 2. Main watch page player
  if (startEl.closest("#movie_player, #ytd-player, ytd-watch-flexy")) {
    const flexyId = document
      .querySelector("ytd-watch-flexy")
      ?.getAttribute("video-id");
    if (flexyId && /^[\w-]{11}$/.test(flexyId)) {
      return `https://www.youtube.com/watch?v=${flexyId}`;
    }
    const current = resolveCurrentPageMediaUrl();
    if (current) return current;
  }

  // 3. Feed / inline hover preview card
  return walkNearestPostScope(startEl, (scope) => {
    const foundIds = new Map<string, boolean>();
    for (const a of scope.querySelectorAll<HTMLAnchorElement>(
      'a[href*="/watch"], a[href*="/shorts/"]',
    )) {
      const ref = parseYouTubeVideoRef(a.href);
      if (ref) foundIds.set(ref.id, ref.isShort);
      if (foundIds.size > 1) return null;
    }
    if (foundIds.size === 1) {
      const [[id, isShort]] = Array.from(foundIds.entries());
      return isShort
        ? `https://www.youtube.com/shorts/${id}`
        : `https://www.youtube.com/watch?v=${id}`;
    }
    return null;
  });
}

function resolveInstagramUrlFromScope(startEl: Element): string | null {
  const extractFromNode = (scope: Element): string | null => {
    for (const a of scope.querySelectorAll<HTMLAnchorElement>(
      'a[href*="/p/"], a[href*="/reel/"], a[href*="/reels/"], a[href*="/tv/"]',
    )) {
      try {
        const u = new URL(a.href, window.location.origin);
        const m = u.pathname.match(/\/(p|tv|reels?)\/(?!audio\/)([\w-]{5,})/);
        if (m?.[1] && m[2]) {
          const kind = m[1] === "reels" ? "reel" : m[1];
          return `https://www.instagram.com/${kind}/${m[2]}/`;
        }
      } catch {
        // Ignore invalid URL
      }
    }
    return null;
  };

  // Fast infinite-depth native C++ `.closest("article")` lookup for Instagram feed posts & reels
  const article = startEl.closest("article");
  if (article) {
    const fromArticle = extractFromNode(article);
    if (fromArticle) return fromArticle;
  }

  return walkNearestPostScope(startEl, extractFromNode);
}

function resolveTwitterUrlFromScope(startEl: Element): string | null {
  const fromWalk = walkNearestPostScope(startEl, (scope) => {
    // Prefer the tweet's own timestamp anchor so quoted tweets do not collide
    for (const timeEl of scope.querySelectorAll("time")) {
      const parentAnchor = timeEl.closest("a");
      if (parentAnchor?.href) {
        const m = parentAnchor.href.match(
          /https?:\/\/(?:[\w.]+\.)?(?:x|twitter)\.com\/([A-Za-z0-9_]+)\/status\/(\d+)/i,
        );
        if (m?.[1] && m[2]) return `https://x.com/${m[1]}/status/${m[2]}`;
      }
    }
    for (const a of scope.querySelectorAll<HTMLAnchorElement>('a[href*="/status/"]')) {
      const m = a.href.match(
        /https?:\/\/(?:[\w.]+\.)?(?:x|twitter)\.com\/([A-Za-z0-9_]+)\/status\/(\d+)/i,
      );
      if (m?.[1] && m[2]) return `https://x.com/${m[1]}/status/${m[2]}`;
    }
    return null;
  });
  if (fromWalk) return fromWalk;

  // Infinite-depth native `.closest` fallback for deeply nested X/Twitter HLS video players
  const tweetArticle = startEl.closest('article[data-testid="tweet"]');
  if (tweetArticle) {
    for (const timeEl of tweetArticle.querySelectorAll("time")) {
      const a = timeEl.closest("a");
      const m = a?.href.match(
        /https?:\/\/(?:[\w.]+\.)?(?:x|twitter)\.com\/([A-Za-z0-9_]+)\/status\/(\d+)/i,
      );
      if (m?.[1] && m[2]) return `https://x.com/${m[1]}/status/${m[2]}`;
    }
  }
  return null;
}

function resolveFacebookUrlFromScope(startEl: Element): string | null {
  return walkNearestPostScope(startEl, (scope) => {
    const directVidId =
      scope.getAttribute("data-video-id") ??
      scope.querySelector("[data-video-id]")?.getAttribute("data-video-id");
    if (directVidId && /^\d{8,}$/.test(directVidId)) {
      return `https://www.facebook.com/reel/${directVidId}/`;
    }

    for (const a of scope.querySelectorAll<HTMLAnchorElement>("a[href]")) {
      try {
        const u = new URL(a.href, window.location.origin);
        if (u.hostname === "fb.watch" && u.pathname.length > 1) {
          return `https://fb.watch${u.pathname}`;
        }
        if (
          /\/(?:reel|videos|photo)\/\d+/.test(u.pathname) ||
          /\/[^/]+\/videos\/(?:[^/]+\/)?\d+/.test(u.pathname) ||
          (u.pathname.startsWith("/photo") && u.searchParams.has("fbid"))
        ) {
          return u.searchParams.has("fbid")
            ? `https://www.facebook.com/photo/?fbid=${u.searchParams.get("fbid")}`
            : `https://www.facebook.com${u.pathname}`;
        }
        if (u.pathname.startsWith("/watch") && u.searchParams.get("v")) {
          return `https://www.facebook.com/watch/?v=${u.searchParams.get("v")}`;
        }
      } catch {
        // Ignore malformed anchor
      }
    }
    return null;
  });
}

function resolveRedditUrlFromScope(startEl: Element): string | null {
  const shreddit = startEl.closest("shreddit-post");
  if (shreddit) {
    const permalink =
      shreddit.getAttribute("permalink") || shreddit.getAttribute("content-href");
    if (permalink) {
      return permalink.startsWith("http")
        ? permalink
        : `${window.location.origin}${permalink}`;
    }
  }
  return walkNearestPostScope(startEl, (scope) => {
    const permalink =
      scope.getAttribute("permalink") || scope.getAttribute("data-permalink");
    if (permalink) {
      return permalink.startsWith("http")
        ? permalink
        : `${window.location.origin}${permalink}`;
    }
    const link = scope.querySelector<HTMLAnchorElement>('a[href*="/comments/"]');
    if (link?.href) return link.href.split("?")[0]!;
    return null;
  });
}

const CONTEXTUAL_PILL_CSS = `
:host {
  display: inline-flex;
  align-items: center;
  vertical-align: middle;
  margin-left: 6px;
  z-index: 20;
  font-family: ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
}
.sdl-pill {
  display: inline-flex;
  align-items: center;
  border-radius: 9999px;
  background: rgba(24, 24, 27, 0.88);
  border: 1px solid rgba(255, 255, 255, 0.14);
  color: #fafafa;
  font-size: 12px;
  font-weight: 500;
  line-height: 1;
  overflow: hidden;
  backdrop-filter: blur(8px);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
}
.sdl-btn {
  appearance: none;
  background: transparent;
  border: none;
  color: inherit;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 6px 10px;
  font: inherit;
  transition: background 120ms ease;
}
.sdl-btn:hover {
  background: rgba(59, 130, 246, 0.28);
}
.sdl-btn:focus-visible {
  outline: 2px solid #3b82f6;
  outline-offset: -2px;
}
.sdl-sep {
  width: 1px;
  height: 14px;
  background: rgba(255, 255, 255, 0.15);
}
`;

/**
 * Attaches a debounced, WeakSet-cached MutationObserver + SPA history watcher to inject
 * non-duplicate contextual download/inspect pills without full-page scanning jank.
 */
export function startContextualMediaDetector(callbacks: {
  onQuickDownload: (url: string, gallery?: boolean) => void;
  onInspect: (url: string, gallery?: boolean) => void;
  onUrlChanged: (newUrl: string) => void;
}): () => void {
  const adapter = detectPlatformForHost(window.location.hostname);
  const insertedHosts = new Set<HTMLElement>();
  const pendingRoots = new Set<Element>();
  let fullScanPending = false;
  let debounceTimer: number | null = null;
  let lastHref = window.location.href;

  const scanCandidateRoot = (root: ParentNode) => {
    // Skip inline action-bar pills on TikTok because our floating IDM-style video corner button handles TikTok cleanly without shifting action icons
    if (!adapter?.containerSelector || !adapter.resolvePostUrl || adapter.id === "tiktok") {
      return;
    }
    const selector = adapter.containerSelector;
    const matches = new Set<Element>();
    try {
      if (root instanceof Element) {
        if (!root.isConnected || root.closest("[data-socialdl-contextual='1'], #socialdl-shadow-host")) return;
        const closest = root.closest(selector);
        if (closest) matches.add(closest);
      }
      for (const match of root.querySelectorAll(selector)) matches.add(match);
    } catch {
      return;
    }

    for (const container of matches) {
      // Check live DOM rather than a permanent WeakSet: virtualized feeds can remove our buttons.
      const postCard = container.closest(SINGLE_POST_CARD_SELECTOR);
      if (postCard?.querySelector("[data-socialdl-contextual='1']")) continue;
      if (container.querySelector("[data-socialdl-contextual='1']")) continue;
      if (adapter.id === "reddit" && container.nextElementSibling?.matches("[data-socialdl-contextual='1']")) continue;
      const postUrl = adapter.resolvePostUrl(container);
      if (!postUrl) continue;

      const host = document.createElement("span");
      host.setAttribute("data-socialdl-contextual", "1");
      insertedHosts.add(host);
      const shadow = host.attachShadow({ mode: "open" });

      const style = document.createElement("style");
      style.textContent = CONTEXTUAL_PILL_CSS;

      const wrap = document.createElement("div");
      wrap.className = "sdl-pill";

      const dlBtn = document.createElement("button");
      dlBtn.type = "button";
      dlBtn.className = "sdl-btn";
      dlBtn.title = "Quick Download via SocialDL";
      dlBtn.setAttribute("aria-label", "Quick Download via SocialDL");
      dlBtn.innerHTML = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/></svg><span>DL</span>`;
      dlBtn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        const freshUrl = adapter.resolvePostUrl?.(container) ?? postUrl;
        const image = (postCard ?? container).querySelector("img");
        callbacks.onQuickDownload(freshUrl, Boolean(image && detectMultiImageGalleryContext(image)));
      });

      const sep = document.createElement("span");
      sep.className = "sdl-sep";

      const inspectBtn = document.createElement("button");
      inspectBtn.type = "button";
      inspectBtn.className = "sdl-btn";
      inspectBtn.title = "Inspect streams & original URLs";
      inspectBtn.setAttribute("aria-label", "Inspect streams and original URLs");
      inspectBtn.innerHTML = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>`;
      inspectBtn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        const freshUrl = adapter.resolvePostUrl?.(container) ?? postUrl;
        const image = (postCard ?? container).querySelector("img");
        callbacks.onInspect(freshUrl, Boolean(image && detectMultiImageGalleryContext(image)));
      });

      wrap.append(dlBtn, sep, inspectBtn);
      shadow.append(style, wrap);

      if (adapter.id === "reddit" && container.tagName.toLowerCase() === "shreddit-post") {
        container.insertAdjacentElement("afterend", host);
      } else {
        container.appendChild(host);
      }
    }
  };

  const scheduleScan = () => {
    if (window.location.href !== lastHref) {
      lastHref = window.location.href;
      fullScanPending = true;
      callbacks.onUrlChanged(lastHref);
    }
    if (document.hidden || debounceTimer !== null) return;
    debounceTimer = window.setTimeout(() => {
      debounceTimer = null;
      for (const host of insertedHosts) {
        if (!host.isConnected) insertedHosts.delete(host);
      }
      if (fullScanPending) scanCandidateRoot(document);
      else for (const root of pendingRoots) scanCandidateRoot(root);
      pendingRoots.clear();
      fullScanPending = false;
    }, 350);
  };

  scanCandidateRoot(document);

  const observer = new MutationObserver((mutations) => {
    if (!adapter?.containerSelector || adapter.id === "tiktok") return;
    for (const mutation of mutations) {
      for (const node of mutation.addedNodes) {
        if (!(node instanceof Element) || node.matches("[data-socialdl-contextual='1'], #socialdl-shadow-host")) continue;
        pendingRoots.add(node);
        if (pendingRoots.size > 128) {
          pendingRoots.clear();
          fullScanPending = true;
          break;
        }
      }
      if (fullScanPending) break;
    }
    if (pendingRoots.size || fullScanPending) scheduleScan();
  });

  if (document.body) {
    observer.observe(document.body, { childList: true, subtree: true });
  }

  document.addEventListener("visibilitychange", scheduleScan);
  window.addEventListener("popstate", scheduleScan);
  window.addEventListener("yt-navigate-finish", scheduleScan);
  const urlPoll = window.setInterval(() => {
    if (!document.hidden && window.location.href !== lastHref) {
      scheduleScan();
    }
  }, 1000);

  return () => {
    observer.disconnect();
    document.removeEventListener("visibilitychange", scheduleScan);
    for (const host of insertedHosts) host.remove();
    insertedHosts.clear();
    window.removeEventListener("popstate", scheduleScan);
    window.removeEventListener("yt-navigate-finish", scheduleScan);
    window.clearInterval(urlPoll);
    if (debounceTimer !== null) window.clearTimeout(debounceTimer);
  };
}

export interface HoveredMediaTarget {
  element: Element;
  videoElement?: HTMLVideoElement;
  kind: "video" | "image" | "media";
  isGallery?: boolean;
  directMediaUrl?: string;
  postUrl: string;
  rect: DOMRect;
  qualityHint?: string;
}

const POST_LINK_SELECTORS = [
  'a[href*="/watch?v="]',
  'a[href*="/shorts/"]',
  'a[href*="/status/"]',
  'a[href*="/reel/"]',
  'a[href*="/reels/"]',
  'a[href*="/p/"]',
  'a[href*="/video/"]',
  'a[href*="/photo/"]',
  'a[href*="/comments/"]',
  'a[href*="/pin/"]',
  'a[href*="/post/"]',
  'a[href*="/clip/"]',
  'a[href*="/videos/"]',
].join(", ");

/**
 * Resolves the canonical social post permalink associated with a specific `<video>`, player,
 * or high-resolution image element in multi-post feeds and single-post watch pages.
 */
export function resolvePostUrlFromMediaElement(mediaEl: Element): string | null {
  const adapter = detectPlatformForHost(window.location.hostname);
  if (!adapter) return null;

  switch (adapter.id) {
    case "tiktok":
      return resolveTikTokUrlFromScope(mediaEl) ?? resolveCurrentPageMediaUrl();
    case "youtube":
      return resolveYouTubeUrlFromScope(mediaEl) ?? resolveCurrentPageMediaUrl();
    case "instagram":
      return resolveInstagramUrlFromScope(mediaEl) ?? resolveCurrentPageMediaUrl();
    case "x_twitter":
      return resolveTwitterUrlFromScope(mediaEl) ?? resolveCurrentPageMediaUrl();
    case "facebook":
      return resolveFacebookUrlFromScope(mediaEl) ?? resolveCurrentPageMediaUrl();
    case "reddit":
      return resolveRedditUrlFromScope(mediaEl) ?? resolveCurrentPageMediaUrl();
    default: {
      const fromScope = walkNearestPostScope(mediaEl, (scope) => {
        if (adapter.resolvePostUrl) {
          const viaAdapter = adapter.resolvePostUrl(scope);
          if (viaAdapter) return viaAdapter;
        }
        const link = scope.querySelector<HTMLAnchorElement>(POST_LINK_SELECTORS);
        if (!link) return null;
        try {
          const target = new URL(link.href);
          return adapter.matchHost(target.hostname) && adapter.isMediaPageUrl(target) ? target.href : null;
        } catch {
          return null;
        }
      });
      return fromScope ?? resolveCurrentPageMediaUrl();
    }
  }
}

function makeDomRect(left: number, top: number, right: number, bottom: number): DOMRect {
  const width = Math.max(0, right - left);
  const height = Math.max(0, bottom - top);
  return {
    left,
    top,
    right: left + width,
    bottom: top + height,
    width,
    height,
    x: left,
    y: top,
    toJSON: () => ({ left, top, right: left + width, bottom: top + height, width, height }),
  } as DOMRect;
}

/**
 * Returns the visible bounding box of a media element clipped against any `overflow: hidden|clip`
 * ancestors (such as X/Twitter `[data-testid="tweetPhoto"]` or `[data-testid="videoPlayer"]`,
 * which often center-crop taller `<img>`/`<video>` elements using negative offsets).
 */
export function getVisibleElementRect(el: Element): DOMRect {
  const raw = el.getBoundingClientRect();
  if (raw.width <= 0 || raw.height <= 0) return raw;

  let left = raw.left;
  let top = raw.top;
  let right = raw.right;
  let bottom = raw.bottom;

  let cur: Element | null = el.parentElement;
  for (let depth = 0; cur && cur !== document.body && cur !== document.documentElement && depth < 8; depth++) {
    const style = window.getComputedStyle(cur);
    const clipsX = style.overflow === "hidden" || style.overflow === "clip" || style.overflowX === "hidden" || style.overflowX === "clip";
    const clipsY = style.overflow === "hidden" || style.overflow === "clip" || style.overflowY === "hidden" || style.overflowY === "clip";
    const isMediaCropContainer = cur.matches?.('[data-testid="tweetPhoto"], [data-testid="videoPlayer"], [data-test-id="pin-visual-wrapper"]') ?? false;

    if (clipsX || clipsY || isMediaCropContainer) {
      const cr = cur.getBoundingClientRect();
      if (cr.width > 0 && cr.height > 0) {
        if (clipsX || isMediaCropContainer) {
          left = Math.max(left, cr.left);
          right = Math.min(right, cr.right);
        }
        if (clipsY || isMediaCropContainer) {
          top = Math.max(top, cr.top);
          bottom = Math.min(bottom, cr.bottom);
        }
      }
    }
    cur = cur.parentElement;
  }

  if (right <= left || bottom <= top) {
    return makeDomRect(left, top, left, top);
  }
  return makeDomRect(left, top, right, bottom);
}

function isUsableMediaRect(rect: DOMRect, minWidth: number, minHeight: number): boolean {
  if (rect.width < minWidth || rect.height < minHeight) return false;
  return (
    rect.bottom > 44 &&
    rect.top < window.innerHeight - 44 &&
    rect.right > 56 &&
    rect.left < window.innerWidth - 56
  );
}

/**
 * Collects all `<video>` elements in the document AND inside open Shadow Roots of custom
 * web-component players (such as Reddit's `shreddit-player`).
 */
export function collectAllDocumentVideos(
  root: Document | ShadowRoot = document,
  depth = 0,
): HTMLVideoElement[] {
  const result: HTMLVideoElement[] = Array.from(root.querySelectorAll("video"));
  if (depth >= 5) return result;

  for (const el of root.querySelectorAll("*")) {
    if (el.id === "socialdl-shadow-host") continue;
    if (el.localName.includes("-") && el.shadowRoot) {
      result.push(...collectAllDocumentVideos(el.shadowRoot, depth + 1));
    }
  }
  return result;
}

/**
 * On Chromium / Brave, TikTok often draws video frames onto a sibling sharpening `<canvas>`
 * while setting `<video>` to `opacity: 0`. Checking whether a visible `<canvas>` covers the
 * transparent `<video>` ensures TikTok's canvas-rendered player is always detected.
 */
let cachedVideos: HTMLVideoElement[] = [];
let videosCachedAt = -Infinity;

function getDocumentVideos(useCache: boolean): HTMLVideoElement[] {
  if (!useCache) return collectAllDocumentVideos();
  const now = performance.now();
  if (now - videosCachedAt >= 250) {
    cachedVideos = collectAllDocumentVideos();
    videosCachedAt = now;
  }
  return cachedVideos.filter((video) => video.isConnected);
}

function isPaintedOverByCanvas(video: HTMLVideoElement, videoRect: DOMRect): boolean {
  let parent = video.parentElement;
  for (let i = 0; i < 4 && parent; i++, parent = parent.parentElement) {
    const parentBox = parent.getBoundingClientRect();
    if (
      parentBox.width > videoRect.width * 1.75 ||
      parentBox.height > videoRect.height * 1.75
    ) {
      break;
    }
    for (const canvas of parent.querySelectorAll("canvas")) {
      const cs = window.getComputedStyle(canvas);
      if (
        cs.display === "none" ||
        cs.visibility === "hidden" ||
        Number(cs.opacity) <= 0.05
      ) {
        continue;
      }
      const cr = canvas.getBoundingClientRect();
      if (cr.width >= videoRect.width * 0.5 && cr.height >= videoRect.height * 0.5) {
        return true;
      }
    }
  }
  return false;
}

function isAdVideoSource(video: HTMLVideoElement): boolean {
  const src = video.currentSrc || video.src;
  if (!src || src.startsWith("blob:")) return false;
  try {
    const host = new URL(src, window.location.href).hostname;
    return AD_MEDIA_HOST_RE.test(host);
  } catch {
    return false;
  }
}

function isInsideKnownVideoWrapper(video: HTMLVideoElement): boolean {
  const wrapper = video.closest(
    '[data-testid="videoPlayer"], [data-testid="videoComponent"], [id^="xgwrapper-"], [data-e2e="feed-video"], [data-e2e="browse-video"], #movie_player',
  );
  if (!wrapper) return false;
  const ws = window.getComputedStyle(wrapper);
  return ws.display !== "none" && ws.visibility !== "hidden";
}

function isEligibleVideoElement(video: HTMLVideoElement, rect: DOMRect): boolean {
  if (!isUsableMediaRect(rect, 120, 90)) return false;
  const style = window.getComputedStyle(video);
  if (style.display === "none" || style.visibility === "hidden") return false;
  const opacity = Number(style.opacity || "1");
  if (
    opacity <= 0.05 &&
    !isPaintedOverByCanvas(video, rect) &&
    !isInsideKnownVideoWrapper(video)
  ) {
    return false;
  }
  if (isAdVideoSource(video)) return false;
  return true;
}

export function getVideoQualityHint(video: HTMLVideoElement): string | undefined {
  const w = video.videoWidth || 0;
  const h = video.videoHeight || 0;
  if (w === 0 || h === 0) return undefined;
  const shortSide = Math.min(w, h);
  return `${shortSide}p`;
}

function resolveVisualPlayerFrame(video: HTMLVideoElement, rawVideoRect: DOMRect): {
  frameEl: Element;
  frameRect: DOMRect;
} {
  const videoRect = getVisibleElementRect(video);
  const effectiveVideoRect =
    videoRect.width > 0 && videoRect.height > 0 ? videoRect : rawVideoRect;

  const playerFrame = video.closest(
    '#movie_player, [data-testid="videoPlayer"], [data-e2e="browse-video"], [data-e2e="feed-video"], [id^="xgwrapper-"], shreddit-player',
  );
  if (playerFrame) {
    const r = getVisibleElementRect(playerFrame);
    // When a player wrapper (`#movie_player` in Theater Mode, or `[data-testid="videoPlayer"]`
    // around a narrower portrait video on X/Twitter) is significantly wider or taller than the
    // actual `<video>` frame, anchor directly to `<video>` so the corner pill & compact mode fit tightly.
    if (
      (r.width > effectiveVideoRect.width * 1.12 ||
        r.height > effectiveVideoRect.height * 1.12) &&
      isUsableMediaRect(effectiveVideoRect, 120, 90)
    ) {
      return { frameEl: video, frameRect: effectiveVideoRect };
    }
    if (isUsableMediaRect(r, 120, 90)) {
      return { frameEl: playerFrame, frameRect: r };
    }
  }
  return { frameEl: video, frameRect: effectiveVideoRect };
}

const VIDEO_ONLY_PLATFORM_IDS = new Set([
  "youtube",
  "twitch",
  "vimeo",
  "dailymotion",
  "bilibili",
  "soundcloud",
  "bandcamp",
]);

/**
 * Extracts the highest-resolution HTTPS CDN URL from a post `<img>` (`srcset` max descriptor or `src`)
 * and upgrades platform resize parameters (e.g. X `name=orig`, Pinterest `/originals/`).
 */
export function extractBestImageAssetUrl(img: HTMLImageElement): string | undefined {
  let bestUrl = "";
  let bestScore = -1;

  const srcset = img.getAttribute("srcset");
  if (srcset) {
    for (const part of srcset.split(",")) {
      const tokens = part.trim().split(/\s+/);
      const urlCandidate = tokens[0];
      if (!urlCandidate) continue;
      const desc = tokens[1] ?? "1x";
      let score = 1;
      if (desc.endsWith("w")) {
        score = Number.parseFloat(desc.slice(0, -1)) || 1;
      } else if (desc.endsWith("x")) {
        score = (Number.parseFloat(desc.slice(0, -1)) || 1) * 1000;
      }
      if (score > bestScore) {
        bestScore = score;
        bestUrl = urlCandidate;
      }
    }
  }

  if (!bestUrl) {
    bestUrl = img.currentSrc || img.src || "";
  }
  if (!bestUrl.startsWith("https://")) return undefined;

  try {
    const parsed = new URL(bestUrl);
    // Upgrade X / Twitter `pbs.twimg.com/media/...` to uncompressed original resolution (`name=orig`)
    if (parsed.hostname === "pbs.twimg.com" && parsed.pathname.startsWith("/media/")) {
      parsed.searchParams.set("name", "orig");
      return parsed.toString();
    }
    return parsed.toString();
  } catch {
    return undefined;
  }
}

function isDecorativeOrAvatarImage(img: HTMLImageElement, rect: DOMRect): boolean {
  if (!isUsableMediaRect(rect, 180, 180)) return true;
  if (img.closest("header, nav, [role='navigation'], [role='banner']")) return true;
  // Filter circular user avatars
  if (Math.abs(rect.width - rect.height) < 16 && rect.width < 260) {
    const br = window.getComputedStyle(img).borderRadius;
    if (br === "50%" || br === "9999px" || Number.parseFloat(br) >= rect.width * 0.4) {
      return true;
    }
  }
  const src = (img.currentSrc || img.src || "").toLowerCase();
  if (
    src.includes("profile_images/") ||
    src.includes("avatar") ||
    src.includes("emoji") ||
    src.endsWith(".svg")
  ) {
    return true;
  }
  return false;
}

/** Gallery detection is scoped to a single post, never the entire feed. */
export function detectMultiImageGalleryContext(img: Element): boolean {
  const explicitGallery = img.closest(
    'shreddit-gallery, [aria-roledescription="carousel"], [data-testid="carousel"], [data-e2e="photo-mode"]',
  );
  if (explicitGallery) return true;
  const scope = img.closest(SINGLE_POST_CARD_SELECTOR);
  if (!scope) return false;
  if (scope.querySelectorAll('[data-testid="tweetPhoto"]').length > 1) return true;
  if (scope.querySelector('shreddit-gallery, [aria-roledescription="carousel"], [data-e2e="photo-mode"]')) return true;

  // Hidden carousel slides often have zero layout size. Use intrinsic dimensions as well.
  const assets = new Set<string>();
  for (const candidate of scope.querySelectorAll("img")) {
    const src = candidate.currentSrc || candidate.src;
    if (!src || /profile_images\/|avatar|emoji|\.svg(?:[?#]|$)/i.test(src)) continue;
    if (candidate.closest('header, nav, [role="navigation"], [role="banner"]')) continue;
    const rect = candidate.getBoundingClientRect();
    const width = Math.max(rect.width, candidate.naturalWidth, candidate.width);
    const height = Math.max(rect.height, candidate.naturalHeight, candidate.height);
    if (width < 160 || height < 160) continue;
    const asset = extractBestImageAssetUrl(candidate) ?? src;
    assets.add(asset);
    if (assets.size > 1) return true;
  }
  return Boolean(scope.querySelector(
    'button[aria-label*="Next slide" i], button[aria-label*="Next photo" i], button[aria-label="Next" i], button[aria-label*="Próximo" i], button[aria-label*="Go to next" i], [class*="swiper-pagination"]',
  ));
}

/**
 * Finds the active `<video>` or player/media element under pointer coordinates `(clientX, clientY)`,
 * piercing transparent click-shield overlays and TikTok canvas wrappers.
 */
export function detectHoveredMediaAtPoint(
  clientX: number,
  clientY: number,
  eventTarget: EventTarget | null,
  useCache = false,
): HoveredMediaTarget | null {
  if (typeof document !== "undefined" && document.fullscreenElement) {
    return null;
  }

  const videos = getDocumentVideos(useCache);
  let bestVideo: { video: HTMLVideoElement; rect: DOMRect; area: number } | null = null;

  for (const vid of videos) {
    const rect = getVisibleElementRect(vid);
    if (!isEligibleVideoElement(vid, rect)) continue;

    if (
      clientX >= rect.left - 4 &&
      clientX <= rect.right + 4 &&
      clientY >= rect.top - 4 &&
      clientY <= rect.bottom + 4
    ) {
      const area = rect.width * rect.height;
      if (!bestVideo || area < bestVideo.area) {
        bestVideo = { video: vid, rect, area };
      }
    }
  }

  if (bestVideo) {
    const { frameEl, frameRect } = resolveVisualPlayerFrame(bestVideo.video, bestVideo.rect);
    const postUrl =
      resolvePostUrlFromMediaElement(bestVideo.video) ??
      resolvePostUrlFromMediaElement(frameEl);
    if (postUrl) {
      return {
        element: frameEl,
        videoElement: bestVideo.video,
        kind: "video",
        postUrl,
        rect: frameRect,
        qualityHint: getVideoQualityHint(bestVideo.video),
      };
    }
  }

  // 2. High-resolution post images & photo carousels (Instagram, X/Twitter, Pinterest, Reddit, Facebook, TikTok Photo, Bluesky, Threads, Tumblr, Flickr)
  const adapter = detectPlatformForHost(window.location.hostname);
  if (adapter && !VIDEO_ONLY_PLATFORM_IDS.has(adapter.id)) {
    const hitElements: Element[] =
      typeof document.elementsFromPoint === "function"
        ? document.elementsFromPoint(clientX, clientY)
        : eventTarget instanceof Element
          ? [eventTarget]
          : [];

    for (const hit of hitElements) {
      if (hit.id === "socialdl-shadow-host") continue;

      let candidateImg: HTMLImageElement | null = null;
      if (hit instanceof HTMLImageElement) {
        candidateImg = hit;
      } else {
        // Pierce transparent overlay divs (e.g. Instagram `_aagw`, Pinterest pin shield, X tweetPhoto)
        const mediaWrap = hit.closest(
          '[data-testid="tweetPhoto"], shreddit-gallery, [data-testid="post-media-container"], [data-test-id="pin-visual-wrapper"], article',
        );
        if (mediaWrap) {
          for (const img of mediaWrap.querySelectorAll("img")) {
            const r = getVisibleElementRect(img);
            if (
              clientX >= r.left - 4 &&
              clientX <= r.right + 4 &&
              clientY >= r.top - 4 &&
              clientY <= r.bottom + 4 &&
              !isDecorativeOrAvatarImage(img, r)
            ) {
              candidateImg = img;
              break;
            }
          }
        }
      }

      if (candidateImg) {
        const imgRect = getVisibleElementRect(candidateImg);
        if (isDecorativeOrAvatarImage(candidateImg, imgRect)) continue;
        // Skip if this image is a poster/cover thumbnail inside an active video wrapper
        if (
          candidateImg.closest(
            '[data-testid="videoPlayer"], [data-testid="videoComponent"], [id^="xgwrapper-"], [data-e2e="feed-video"], #movie_player',
          )
        ) {
          continue;
        }

        // Also check if a `<video>` inside the same post card overlaps >50% of this image (Instagram/TikTok/X video cover poster!)
        const cardScope = candidateImg.closest(SINGLE_POST_CARD_SELECTOR);
        if (cardScope) {
          let overlappingVideo: HTMLVideoElement | null = null;
          for (const v of cardScope.querySelectorAll("video")) {
            const vr = v.getBoundingClientRect();
            const ix = Math.max(0, Math.min(imgRect.right, vr.right) - Math.max(imgRect.left, vr.left));
            const iy = Math.max(0, Math.min(imgRect.bottom, vr.bottom) - Math.max(imgRect.top, vr.top));
            if (ix * iy > imgRect.width * imgRect.height * 0.5) {
              overlappingVideo = v;
              break;
            }
          }
          if (overlappingVideo) {
            const vr = overlappingVideo.getBoundingClientRect();
            const { frameEl, frameRect } = resolveVisualPlayerFrame(overlappingVideo, vr);
            const vidPostUrl =
              resolvePostUrlFromMediaElement(overlappingVideo) ??
              resolvePostUrlFromMediaElement(frameEl);
            if (vidPostUrl) {
              return {
                element: frameEl,
                videoElement: overlappingVideo,
                kind: "video",
                postUrl: vidPostUrl,
                rect: frameRect,
                qualityHint: getVideoQualityHint(overlappingVideo),
              };
            }
            continue;
          }
        }

        const postUrl = resolvePostUrlFromMediaElement(candidateImg);
        if (postUrl) {
          const isGallery =
            detectMultiImageGalleryContext(candidateImg) ||
            (detectPlatformForHost(window.location.hostname)?.id === "tiktok" && postUrl.includes("/photo/")) ||
            postUrl.includes("/gallery/");
          const nativeDim =
            candidateImg.naturalWidth > 0 && candidateImg.naturalHeight > 0
              ? `${candidateImg.naturalWidth}x${candidateImg.naturalHeight}`
              : undefined;
          return {
            element: candidateImg,
            kind: "image",
            isGallery,
            directMediaUrl: extractBestImageAssetUrl(candidateImg),
            postUrl,
            rect: imgRect,
            qualityHint: nativeDim,
          };
        }
      }
    }
  }

  return null;
}

/**
 * Finds the primary actively playing (or dominant centered) video in the viewport.
 * Crucial for vertical scroll feeds like TikTok For You, YouTube Shorts, and Instagram Reels
 * where users scroll with mouse wheel / arrow keys without moving the cursor.
 */
export function detectActiveViewportVideo(useCache = false): HoveredMediaTarget | null {
  if (typeof document !== "undefined" && document.fullscreenElement) {
    return null;
  }

  const videos = getDocumentVideos(useCache);
  const vpCenterX = window.innerWidth / 2;
  const vpCenterY = window.innerHeight / 2;

  let best: { video: HTMLVideoElement; rect: DOMRect; score: number } | null = null;

  for (const vid of videos) {
    const rect = getVisibleElementRect(vid);
    if (!isEligibleVideoElement(vid, rect)) continue;

    // Calculate visible intersection with viewport
    const visLeft = Math.max(0, rect.left);
    const visRight = Math.min(window.innerWidth, rect.right);
    const visTop = Math.max(0, rect.top);
    const visBottom = Math.min(window.innerHeight, rect.bottom);
    const visW = Math.max(0, visRight - visLeft);
    const visH = Math.max(0, visBottom - visTop);
    const visRatio = (visW * visH) / Math.max(1, rect.width * rect.height);
    if (visRatio < 0.55) continue;

    const isPlaying = !vid.paused && !vid.ended;
    const centerX = rect.left + rect.width / 2;
    const centerY = rect.top + rect.height / 2;
    const distFromCenter = Math.hypot(centerX - vpCenterX, centerY - vpCenterY);

    // Playing videos close to viewport center win
    const score = (isPlaying ? 10_000 : 2_000) + visRatio * 1_000 - distFromCenter;
    if (!best || score > best.score) {
      best = { video: vid, rect, score };
    }
  }

  if (!best) return null;

  const { frameEl, frameRect } = resolveVisualPlayerFrame(best.video, best.rect);
  const postUrl =
    resolvePostUrlFromMediaElement(best.video) ??
    resolvePostUrlFromMediaElement(frameEl);
  if (!postUrl) return null;

  return {
    element: frameEl,
    videoElement: best.video,
    kind: "video",
    postUrl,
    rect: frameRect,
    qualityHint: getVideoQualityHint(best.video),
  };
}
