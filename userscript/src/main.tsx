import React from "react";
import { createRoot } from "react-dom/client";
import { LocalBridgeClient } from "./api/client";
import { SocialDLApp } from "./components/SocialDLApp";
import { prepareShadowDomStyles } from "./core/shadowStyles";
import compiledStyles from "./styles/app.css?inline";

const HOST_ELEMENT_ID = "socialdl-shadow-host";
const PROPERTY_STYLE_ID = "socialdl-css-properties";

export function mountSocialDLUserscript(): void {
  if (typeof document === "undefined" || !document.body) return;
  if (document.getElementById(HOST_ELEMENT_ID)) return;

  // Ensure CSS.escape exists across all browser sandboxes for React Aria
  if (typeof window !== "undefined") {
    window.CSS = window.CSS || ({} as typeof window.CSS);
    if (typeof window.CSS.escape !== "function") {
      window.CSS.escape = (val: string) => val.replace(/([^\w-])/g, "\\$1");
    }
  }

  const { propertyRules, shadowCss } = prepareShadowDomStyles(compiledStyles);

  if (propertyRules && !document.getElementById(PROPERTY_STYLE_ID)) {
    const propStyle = document.createElement("style");
    propStyle.id = PROPERTY_STYLE_ID;
    propStyle.textContent = propertyRules;
    document.head.appendChild(propStyle);
  }

  const host = document.createElement("div");
  host.id = HOST_ELEMENT_ID;
  host.style.all = "initial";
  document.body.appendChild(host);

  const shadowRoot = host.attachShadow({ mode: "open" });

  const styleEl = document.createElement("style");
  styleEl.textContent = shadowCss;
  shadowRoot.appendChild(styleEl);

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
