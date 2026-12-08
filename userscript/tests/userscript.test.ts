import { describe, expect, it } from "vitest";
import { formatBytes, formatDuration, formatSpeed } from "../src/core/formatters";
import { gmDelete, gmGet, gmSet } from "../src/core/gm";
import { TRANSLATIONS } from "../src/i18n/translations";
import { prepareShadowDomStyles } from "../src/core/shadowStyles";
import {
  detectHoveredMediaAtPoint,
  detectPlatformForHost,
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

  it("extracts @property blocks and scopes :root to :host for Shadow DOM isolation", () => {
    const css = `@property --tw-rotate-x { syntax: "*"; inherits: false; }\n:root { --background: white; }`;
    const { propertyRules, shadowCss } = prepareShadowDomStyles(css);
    expect(propertyRules).toContain("@property --tw-rotate-x");
    expect(shadowCss).not.toContain("@property");
    expect(shadowCss).toContain(":host, :root { --background: white; }");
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
        <a href="https://x.com/testuser/status/1234567890">time</a>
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
});
