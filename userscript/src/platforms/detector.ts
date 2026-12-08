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

export const PLATFORM_ADAPTERS: PlatformAdapterSpec[] = [
  {
    id: "youtube",
    name: "YouTube",
    matchHost: (h) => h === "youtube.com" || h.endsWith(".youtube.com") || h === "youtu.be",
    containerSelector:
      "ytd-watch-metadata #top-level-buttons-computed, ytd-reel-player-overlay-renderer #actions",
    resolvePostUrl: () => window.location.href,
    isMediaPageUrl: (u) =>
      u.hostname === "youtu.be" ||
      u.pathname.startsWith("/watch") ||
      u.pathname.startsWith("/shorts/") ||
      u.pathname.startsWith("/live/"),
  },
  {
    id: "instagram",
    name: "Instagram",
    matchHost: (h) => h === "instagram.com" || h.endsWith(".instagram.com"),
    containerSelector: "article section",
    resolvePostUrl: (el) => {
      const article = el.closest("article");
      const link = article?.querySelector<HTMLAnchorElement>(
        'a[href*="/p/"], a[href*="/reel/"], a[href*="/reels/"]',
      );
      if (link?.href) return link.href;
      return /\/(p|reel|reels|stories)\//.test(window.location.pathname)
        ? window.location.href
        : null;
    },
    isMediaPageUrl: (u) => /\/(p|reel|reels|stories|tv)\//.test(u.pathname),
  },
  {
    id: "x_twitter",
    name: "X / Twitter",
    matchHost: (h) =>
      h === "x.com" || h.endsWith(".x.com") || h === "twitter.com" || h.endsWith(".twitter.com"),
    containerSelector: 'article[data-testid="tweet"] div[role="group"]',
    resolvePostUrl: (el) => {
      const tweet = el.closest('article[data-testid="tweet"]');
      if (!tweet) return null;
      const hasMedia = tweet.querySelector(
        '[data-testid="tweetPhoto"], [data-testid="videoPlayer"], video',
      );
      if (!hasMedia && !window.location.pathname.includes("/status/")) return null;
      const statusLink = tweet.querySelector<HTMLAnchorElement>('a[href*="/status/"]');
      if (statusLink?.href) {
        const m = statusLink.href.match(/https:\/\/[^/]+\/[^/]+\/status\/\d+/);
        return m ? m[0] : statusLink.href;
      }
      return window.location.pathname.includes("/status/") ? window.location.href : null;
    },
    isMediaPageUrl: (u) => /\/status\/\d+/.test(u.pathname),
  },
  {
    id: "tiktok",
    name: "TikTok",
    matchHost: (h) => h === "tiktok.com" || h.endsWith(".tiktok.com"),
    containerSelector:
      '[data-e2e="browse-video"], [data-e2e="recommend-list-item-container"] section',
    resolvePostUrl: (el) => {
      const item = el.closest('[data-e2e="recommend-list-item-container"]');
      const link = item?.querySelector<HTMLAnchorElement>(
        'a[href*="/video/"], a[href*="/photo/"]',
      );
      if (link?.href) return link.href;
      return /\/(video|photo)\/\d+/.test(window.location.pathname) ? window.location.href : null;
    },
    isMediaPageUrl: (u) => /\/(video|photo)\/\d+/.test(u.pathname) || u.hostname === "vm.tiktok.com",
  },
  {
    id: "reddit",
    name: "Reddit",
    matchHost: (h) => h === "reddit.com" || h.endsWith(".reddit.com") || h === "redd.it",
    containerSelector: "shreddit-post, [data-testid='post-container']",
    resolvePostUrl: (el) => {
      const permalink = el.getAttribute("permalink") || el.getAttribute("content-href");
      if (permalink) {
        return permalink.startsWith("http")
          ? permalink
          : `${window.location.origin}${permalink}`;
      }
      const link = el.querySelector<HTMLAnchorElement>('a[href*="/comments/"]');
      return link?.href ?? (window.location.pathname.includes("/comments/") ? window.location.href : null);
    },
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
    isMediaPageUrl: (u) => /\/post\/\d+/.test(u.pathname) || u.pathname.split("/").filter(Boolean).length >= 2,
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
  onQuickDownload: (url: string) => void;
  onInspect: (url: string) => void;
  onUrlChanged: (newUrl: string) => void;
}): () => void {
  const adapter = detectPlatformForHost(window.location.hostname);
  const processedElements = new WeakSet<Element>();
  let debounceTimer: number | null = null;
  let lastHref = window.location.href;

  const scanCandidateRoot = (root: ParentNode) => {
    if (!adapter?.containerSelector || !adapter.resolvePostUrl) return;
    let matches: NodeListOf<Element>;
    try {
      matches = root.querySelectorAll(adapter.containerSelector);
    } catch {
      return;
    }

    for (const container of matches) {
      if (processedElements.has(container)) continue;
      if (container.querySelector("[data-socialdl-contextual='1']")) {
        processedElements.add(container);
        continue;
      }

      const postUrl = adapter.resolvePostUrl(container);
      if (!postUrl) continue;

      processedElements.add(container);

      const host = document.createElement("span");
      host.setAttribute("data-socialdl-contextual", "1");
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
        callbacks.onQuickDownload(freshUrl);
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
        callbacks.onInspect(freshUrl);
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
      callbacks.onUrlChanged(lastHref);
    }
    if (debounceTimer !== null) return;
    debounceTimer = window.setTimeout(() => {
      debounceTimer = null;
      scanCandidateRoot(document);
    }, 350);
  };

  scanCandidateRoot(document);

  const observer = new MutationObserver((mutations) => {
    for (const m of mutations) {
      if (m.addedNodes.length > 0) {
        scheduleScan();
        break;
      }
    }
  });

  if (document.body) {
    observer.observe(document.body, { childList: true, subtree: true });
  }

  window.addEventListener("popstate", scheduleScan);
  window.addEventListener("yt-navigate-finish", scheduleScan);
  const urlPoll = window.setInterval(() => {
    if (window.location.href !== lastHref) {
      scheduleScan();
    }
  }, 1200);

  return () => {
    observer.disconnect();
    window.removeEventListener("popstate", scheduleScan);
    window.removeEventListener("yt-navigate-finish", scheduleScan);
    window.clearInterval(urlPoll);
    if (debounceTimer !== null) window.clearTimeout(debounceTimer);
  };
}


export interface HoveredMediaTarget {
  element: Element;
  kind: "video" | "media";
  postUrl: string;
  rect: DOMRect;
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

  // 1. Reddit custom element attributes
  const shreddit = mediaEl.closest("shreddit-post");
  if (shreddit) {
    const permalink = shreddit.getAttribute("permalink") || shreddit.getAttribute("content-href");
    if (permalink) {
      return permalink.startsWith("http")
        ? permalink
        : `${window.location.origin}${permalink}`;
    }
  }

  // 2. YouTube watch / shorts / feed card containers
  if (adapter.id === "youtube") {
    const ytCard = mediaEl.closest(
      "ytd-rich-item-renderer, ytd-video-renderer, ytd-compact-video-renderer, ytd-grid-video-renderer, ytd-reel-item-renderer",
    );
    const thumbLink = ytCard?.querySelector<HTMLAnchorElement>(
      'a#thumbnail[href*="/watch"], a[href*="/shorts/"]',
    );
    if (thumbLink?.href) return thumbLink.href;
    return resolveCurrentPageMediaUrl();
  }

  // 3. Walk up to enclosing post container (`article`, tweet, feed card) and find its canonical permalink
  const card = mediaEl.closest(
    'article, [data-testid="tweet"], [data-e2e="recommend-list-item-container"], [data-testid="post-container"], [role="article"]',
  );
  if (card) {
    if (adapter.resolvePostUrl) {
      const viaAdapter = adapter.resolvePostUrl(card);
      if (viaAdapter) return viaAdapter;
    }
    const link = card.querySelector<HTMLAnchorElement>(POST_LINK_SELECTORS);
    if (link?.href) {
      if (adapter.id === "x_twitter") {
        const m = link.href.match(/https:\/\/[^/]+\/[^/]+\/status\/\d+/);
        if (m) return m[0];
      }
      return link.href;
    }
  }

  // 4. Fallback to current page URL if the current route is itself a valid media page
  return resolveCurrentPageMediaUrl();
}

function isUsableMediaRect(rect: DOMRect, minWidth: number, minHeight: number): boolean {
  if (rect.width < minWidth || rect.height < minHeight) return false;
  // Ensure at least part of the top area of the video is within the visible viewport
  return (
    rect.bottom > 48 &&
    rect.top < window.innerHeight - 48 &&
    rect.right > 64 &&
    rect.left < window.innerWidth - 64
  );
}

/**
 * Finds the active `<video>` or player/media element under pointer coordinates `(clientX, clientY)`,
 * piercing transparent click-shield overlays used by YouTube, Instagram Reels, TikTok, X, and Reddit.
 */
export function detectHoveredMediaAtPoint(
  clientX: number,
  clientY: number,
  eventTarget: EventTarget | null,
): HoveredMediaTarget | null {
  if (typeof document !== "undefined" && document.fullscreenElement) {
    return null;
  }

  // 1. Check all `<video>` elements (including inside open shadow roots of custom players like shreddit-player)
  const videos: Element[] = Array.from(document.querySelectorAll("video"));
  for (const customPlayer of document.querySelectorAll("shreddit-player")) {
    const innerVid = customPlayer.shadowRoot?.querySelector("video");
    if (innerVid) videos.push(innerVid);
    else videos.push(customPlayer);
  }

  let bestVideo: { el: Element; rect: DOMRect; area: number } | null = null;
  for (const vid of videos) {
    const rect = vid.getBoundingClientRect();
    if (!isUsableMediaRect(rect, 150, 110)) continue;
    if (
      clientX >= rect.left &&
      clientX <= rect.right &&
      clientY >= rect.top &&
      clientY <= rect.bottom
    ) {
      const area = rect.width * rect.height;
      if (!bestVideo || area < bestVideo.area) {
        bestVideo = { el: vid, rect, area };
      }
    }
  }

  if (bestVideo) {
    // Prefer the visual player container rect if the video sits inside #movie_player or similar letterboxed frame
    const playerFrame = bestVideo.el.closest(
      "#movie_player, [data-testid='videoPlayer'], [data-e2e='browse-video'], shreddit-player",
    );
    const finalEl = playerFrame ?? bestVideo.el;
    const finalRect = finalEl.getBoundingClientRect();
    const postUrl = resolvePostUrlFromMediaElement(finalEl);
    if (postUrl) {
      return {
        element: finalEl,
        kind: "video",
        postUrl,
        rect: isUsableMediaRect(finalRect, 150, 110) ? finalRect : bestVideo.rect,
      };
    }
  }

  // 2. Check high-resolution post images / carousels when hovering directly over an article/tweet photo
  if (eventTarget instanceof Element) {
    const photoContainer = eventTarget.closest(
      '[data-testid="tweetPhoto"], article img, shreddit-gallery, [data-testid="post-media-container"]',
    );
    if (photoContainer) {
      const rect = photoContainer.getBoundingClientRect();
      if (isUsableMediaRect(rect, 240, 200)) {
        const postUrl = resolvePostUrlFromMediaElement(photoContainer);
        if (postUrl) {
          return {
            element: photoContainer,
            kind: "media",
            postUrl,
            rect,
          };
        }
      }
    }
  }

  return null;
}
