import React from "react";
import { createRoot } from "react-dom/client";
import { LocalBridgeClient } from "./api/client";
import { SocialDLApp } from "./components/SocialDLApp";
import { prepareShadowDomStyles } from "./core/shadowStyles";
import compiledStyles from "./styles/app.css?inline";

const HOST_ELEMENT_ID = "socialdl-shadow-host";
const PROPERTY_STYLE_ID = "socialdl-css-properties";

export function mountSocialDLUserscript(): void {
  if (typeof document === "undefined") return;
  const mountRoot = document.documentElement ?? document.body;
  if (!mountRoot) return;
  if (document.getElementById(HOST_ELEMENT_ID)) return;

  if (typeof window !== "undefined") {
    window.CSS = window.CSS || ({} as typeof window.CSS);
    if (typeof window.CSS.escape !== "function") {
      window.CSS.escape = (val: string) => val.replace(/([^\w-])/g, "\\$1");
    }
  }

  const { propertyRules, shadowCss } = prepareShadowDomStyles(compiledStyles);

  if (propertyRules && document.head && !document.getElementById(PROPERTY_STYLE_ID)) {
    try {
      const propStyle = document.createElement("style");
      propStyle.id = PROPERTY_STYLE_ID;
      propStyle.textContent = propertyRules;
      document.head.appendChild(propStyle);
    } catch {
      // Ignore strict CSP block on document.head; Shadow DOM stylesheet remains isolated
    }
  }

  const host = document.createElement("div");
  host.id = HOST_ELEMENT_ID;
  host.style.cssText = [
    "all: initial !important",
    "position: fixed !important",
    "top: 0 !important",
    "left: 0 !important",
    "width: 0 !important",
    "height: 0 !important",
    "overflow: visible !important",
    "z-index: 2147483647 !important",
    "pointer-events: none !important",
    "display: block !important",
  ].join("; ");
  mountRoot.appendChild(host);

  const shadowRoot = host.attachShadow({ mode: "open" });

  // Prefer Constructable Stylesheets (`adoptedStyleSheets`) so strict site CSPs never block UI styles
  let adopted = false;
  if ("adoptedStyleSheets" in shadowRoot && typeof CSSStyleSheet !== "undefined") {
    try {
      const sheet = new CSSStyleSheet();
      if (typeof sheet.replaceSync === "function") {
        sheet.replaceSync(shadowCss);
        shadowRoot.adoptedStyleSheets = [sheet];
        adopted = true;
      }
    } catch {
      adopted = false;
    }
  }

  if (!adopted) {
    const styleEl = document.createElement("style");
    styleEl.textContent = shadowCss;
    shadowRoot.appendChild(styleEl);
  }

  const appMount = document.createElement("div");
  shadowRoot.appendChild(appMount);

  const client = new LocalBridgeClient();
  createRoot(appMount).render(
    <React.StrictMode>
      <SocialDLApp client={client} />
    </React.StrictMode>,
  );
}

if (typeof window !== "undefined") {
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mountSocialDLUserscript, { once: true });
  } else {
    mountSocialDLUserscript();
  }
}
