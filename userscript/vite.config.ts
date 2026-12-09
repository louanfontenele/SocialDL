import fs from "node:fs";
import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

const USERSCRIPT_HEADER = `// ==UserScript==
// @name         SocialDL - Universal Local Media Downloader
// @namespace    https://github.com/louanfontenele/SocialDL
// @version      0.4.10
// @description  Local-first, privacy-respecting social media downloader powered by your local Rust Bridge, yt-dlp, gallery-dl, and FFmpeg.
// @author       Louan Fontenele
// @license      MIT
// @homepageURL  https://github.com/louanfontenele/SocialDL
// @supportURL   https://github.com/louanfontenele/SocialDL/issues
// @downloadURL  https://raw.githubusercontent.com/louanfontenele/SocialDL/main/userscript/dist/SocialDL.user.js
// @updateURL    https://raw.githubusercontent.com/louanfontenele/SocialDL/main/userscript/dist/SocialDL.user.js
// @match        https://*.youtube.com/*
// @match        https://youtu.be/*
// @match        https://*.instagram.com/*
// @match        https://*.facebook.com/*
// @match        https://fb.watch/*
// @match        https://x.com/*
// @match        https://*.x.com/*
// @match        https://twitter.com/*
// @match        https://*.twitter.com/*
// @match        https://*.tiktok.com/*
// @match        https://*.reddit.com/*
// @match        https://redd.it/*
// @match        https://*.pinterest.com/*
// @match        https://pin.it/*
// @match        https://*.threads.net/*
// @match        https://*.threads.com/*
// @match        https://bsky.app/*
// @match        https://*.tumblr.com/*
// @match        https://*.twitch.tv/*
// @match        https://vimeo.com/*
// @match        https://*.vimeo.com/*
// @match        https://*.dailymotion.com/*
// @match        https://dai.ly/*
// @match        https://vk.com/*
// @match        https://*.vk.com/*
// @match        https://vkvideo.ru/*
// @match        https://*.flickr.com/*
// @match        https://*.snapchat.com/*
// @match        https://*.bilibili.com/*
// @match        https://*.soundcloud.com/*
// @match        https://soundcloud.com/*
// @match        https://*.bandcamp.com/*
// @match        https://bandcamp.com/*
// @connect      127.0.0.1
// @connect      localhost
// @grant        GM_xmlhttpRequest
// @grant        GM.xmlHttpRequest
// @grant        GM_getValue
// @grant        GM.getValue
// @grant        GM_setValue
// @grant        GM.setValue
// @grant        GM_deleteValue
// @grant        GM.deleteValue
// @grant        GM_notification
// @grant        GM.notification
// @grant        GM_registerMenuCommand
// @grant        GM_unregisterMenuCommand
// @grant        GM.registerMenuCommand
// @grant        GM.unregisterMenuCommand
// @run-at       document-idle
// @noframes
// ==/UserScript==
`;

function userscriptMetadataBannerPlugin(): Plugin {
  return {
    name: "socialdl-userscript-banner",
    apply: "build",
    writeBundle(options) {
      const outDir = options.dir ?? path.resolve("dist");
      const target = path.join(outDir, "SocialDL.user.js");
      if (fs.existsSync(target)) {
        const body = fs.readFileSync(target, "utf8");
        if (!body.startsWith("// ==UserScript==")) {
          fs.writeFileSync(target, `${USERSCRIPT_HEADER}\n${body}`, "utf8");
        }
      }
    },
  };
}

export default defineConfig({
  plugins: [tailwindcss(), react(), userscriptMetadataBannerPlugin()],
  define: {
    "process.env.NODE_ENV": JSON.stringify("production"),
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    minify: true,
    cssCodeSplit: false,
    lib: {
      entry: "src/main.tsx",
      name: "SocialDLUserscript",
      formats: ["iife"],
      fileName: () => "SocialDL.user.js",
    },
    rollupOptions: {
      output: {
        inlineDynamicImports: true,
      },
    },
  },
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.ts", "tests/**/*.test.tsx"],
  },
});
