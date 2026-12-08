import { describe, expect, it } from "vitest";
import { formatBytes, formatDuration, formatSpeed } from "../src/core/formatters";
import { gmDelete, gmGet, gmSet } from "../src/core/gm";
import { TRANSLATIONS } from "../src/i18n/translations";
import { prepareShadowDomStyles } from "../src/core/shadowStyles";
import {
  detectHoveredMediaAtPoint,
  detectPlatformForHost,
  extractBestImageAssetUrl,
  getVideoQualityHint,
  startContextualMediaDetector,
} from "../src/platforms/detector";

describe("SocialDL Userscript Core & Platform Adapters", () => {
  it("detects authorized social platforms and rejects spoofed domains", () => {
    expect(detectPlatformForHost("www.youtube.com")?.id).toBe("youtube");
    expect(detectPlatformForHost("youtu.be")?.id).toBe("youtube");
    expect(detectPlatformForHost("x.com")?.id).toBe("x_twitter");
    expect(detectPlatformForHost("www.instagram.com")?.id).toBe("instagram");
    expect(detectPlatformForHost("www.tiktok.com")?.id).toBe("tiktok");
    expect(detectPlatformForHost("old.reddit.com")?.id).toBe("reddit");
    expect(detectPlatformForHost("bsky.app")?.id).toBe("bluesky");
    expect(detectPlatformForHost("artist.bandcamp.com")?.id).toBe("bandcamp");

    expect(detectPlatformForHost("youtube.com.evil.example")).toBeNull();
    expect(detectPlatformForHost("notyoutube.com")).toBeNull();
    expect(detectPlatformForHost("example.com")).toBeNull();
  });

  it("formats exact vs estimated file sizes and media durations accurately", () => {
    expect(formatBytes(1048576, false)).toBe("1.0 MB");
    expect(formatBytes(1048576, true)).toBe("~1.0 MB");
    expect(formatBytes(null)).toBe("Unknown size");
    expect(formatSpeed(2097152)).toBe("2.0 MB/s");
    expect(formatDuration(125)).toBe("2:05");
    expect(formatDuration(3665)).toBe("1:01:05");
  });

  it("extracts @property blocks, converts rem to 16px-anchored px, and scopes :root to :host", () => {
    const css = `@property --tw-rotate-x { syntax: "*"; inherits: false; }\n:root { --background: white; font-size: 0.75rem; height: 2rem; }`;
    const { propertyRules, shadowCss } = prepareShadowDomStyles(css);
    expect(propertyRules).toContain("@property --tw-rotate-x");
    expect(shadowCss).not.toContain("@property");
    expect(shadowCss).toContain("font-size: 16px !important");
    expect(shadowCss).toContain("font-size: 12px; height: 32px;");
    expect(shadowCss).toContain(":host, :root { --background: white;");
  });

  it("keeps credentials isolated from host page localStorage and DOM", async () => {
    window.localStorage.clear();
    await gmSet("socialdl_secret_test", "sdl_test_token");
    expect(await gmGet("socialdl_secret_test", null)).toBe("sdl_test_token");
    expect(window.localStorage.getItem("socialdl_secret_test")).toBeNull();
    await gmDelete("socialdl_secret_test");
    expect(await gmGet("socialdl_secret_test", null)).toBeNull();
  });

  it("maintains full i18n parity between en-US and pt-BR", () => {
    const enKeys = Object.keys(TRANSLATIONS["en-US"]).sort();
    const ptKeys = Object.keys(TRANSLATIONS["pt-BR"]).sort();
    expect(enKeys).toEqual(ptKeys);
  });

  it("injects Shadow DOM contextual buttons without creating duplicates", () => {
    Object.defineProperty(window, "location", {
      value: new URL("https://x.com/testuser/status/1234567890"),
      writable: true,
    });

    document.body.innerHTML = `
      <article data-testid="tweet">
        <div data-testid="tweetPhoto"></div>
        <a href="https://x.com/testuser/status/1234567890"><time>now</time></a>
        <div role="group"></div>
      </article>
    `;

    const stop = startContextualMediaDetector({
      onQuickDownload: () => {},
      onInspect: () => {},
      onUrlChanged: () => {},
    });

    const injected = document.querySelectorAll("[data-socialdl-contextual='1']");
    expect(injected.length).toBe(1);
    expect(injected[0].shadowRoot).not.toBeNull();

    stop();
  });

  it("detects hovered <video> elements even beneath transparent click-shield overlays", () => {
    Object.defineProperty(window, "innerWidth", { value: 1280, writable: true });
    Object.defineProperty(window, "innerHeight", { value: 800, writable: true });
    Object.defineProperty(window, "location", {
      value: new URL("https://www.instagram.com/reels/ABC123xyz/"),
      writable: true,
    });

    document.body.innerHTML = `
      <article>
        <a href="https://www.instagram.com/reel/ABC123xyz/">Permalink</a>
        <div id="reel-wrap">
          <video id="target-vid"></video>
          <div id="transparent-shield"></div>
        </div>
      </article>
    `;

    const vid = document.getElementById("target-vid")!;
    vid.getBoundingClientRect = () =>
      ({
        left: 200,
        top: 100,
        right: 600,
        bottom: 700,
        width: 400,
        height: 600,
        x: 200,
        y: 100,
        toJSON: () => ({}),
      }) as DOMRect;

    const shield = document.getElementById("transparent-shield")!;
    const hit = detectHoveredMediaAtPoint(350, 250, shield);
    expect(hit).not.toBeNull();
    expect(hit?.kind).toBe("video");
    expect(hit?.postUrl).toBe("https://www.instagram.com/reel/ABC123xyz/");

    // Coordinates outside the video bounding box must return null
    expect(detectHoveredMediaAtPoint(50, 50, document.body)).toBeNull();
  });

  it("detects TikTok For You feed opacity:0 canvas-rendered videos and xgwrapper IDs accurately", () => {
    Object.defineProperty(window, "innerWidth", { value: 1440, writable: true });
    Object.defineProperty(window, "innerHeight", { value: 900, writable: true });
    Object.defineProperty(window, "location", {
      value: new URL("https://www.tiktok.com/foryou"),
      writable: true,
    });

    document.body.innerHTML = `
      <div role="feed">
        <div class="feed-item-1">
          <div id="xgwrapper-0-7481234567890123456">
            <video id="tt-vid-1" style="opacity: 0"></video>
            <canvas id="tt-canvas-1" style="opacity: 1"></canvas>
          </div>
        </div>
        <div class="feed-item-2">
          <div id="xgwrapper-0-7489999999999999999">
            <video id="tt-vid-2"></video>
          </div>
        </div>
      </div>
    `;

    const box1 = {
      left: 400,
      top: 80,
      right: 820,
      bottom: 820,
      width: 420,
      height: 740,
      x: 400,
      y: 80,
      toJSON: () => ({}),
    } as DOMRect;

    const xg1 = document.getElementById("xgwrapper-0-7481234567890123456")!;
    const vid1 = document.getElementById("tt-vid-1") as HTMLVideoElement;
    const canvas1 = document.getElementById("tt-canvas-1")!;
    xg1.getBoundingClientRect = () => box1;
    vid1.getBoundingClientRect = () => box1;
    canvas1.getBoundingClientRect = () => box1;
    Object.defineProperty(vid1, "videoWidth", { value: 1080 });
    Object.defineProperty(vid1, "videoHeight", { value: 1920 });

    expect(getVideoQualityHint(vid1)).toBe("1080p");

    const hit = detectHoveredMediaAtPoint(550, 300, canvas1);
    expect(hit).not.toBeNull();
    expect(hit?.postUrl).toBe("https://www.tiktok.com/@_/video/7481234567890123456");
    expect(hit?.qualityHint).toBe("1080p");
  });

  it("detects hovered post images and upgrades X/Twitter CDN URLs to name=orig", () => {
    Object.defineProperty(window, "innerWidth", { value: 1440, writable: true });
    Object.defineProperty(window, "innerHeight", { value: 900, writable: true });
    Object.defineProperty(window, "location", {
      value: new URL("https://x.com/home"),
      writable: true,
    });

    document.body.innerHTML = `
      <article data-testid="tweet">
        <a href="https://x.com/artist_handle/status/987654321012345678"><time>1h</time></a>
        <div data-testid="tweetPhoto">
          <img id="tweet-img" src="https://pbs.twimg.com/media/GaBcDeFgHiJkLmN?format=jpg&name=large" />
        </div>
      </article>
    `;

    const img = document.getElementById("tweet-img") as HTMLImageElement;
    const rect = {
      left: 300,
      top: 120,
      right: 800,
      bottom: 620,
      width: 500,
      height: 500,
      x: 300,
      y: 120,
      toJSON: () => ({}),
    } as DOMRect;
    img.getBoundingClientRect = () => rect;

    expect(extractBestImageAssetUrl(img)).toBe(
      "https://pbs.twimg.com/media/GaBcDeFgHiJkLmN?format=jpg&name=orig",
    );

    const hit = detectHoveredMediaAtPoint(450, 300, img);
    expect(hit).not.toBeNull();
    expect(hit?.kind).toBe("image");
    expect(hit?.postUrl).toBe("https://x.com/artist_handle/status/987654321012345678");
    expect(hit?.directMediaUrl).toBe(
      "https://pbs.twimg.com/media/GaBcDeFgHiJkLmN?format=jpg&name=orig",
    );
  });
});
