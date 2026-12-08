/**
 * Splits `@property` declarations (which browsers require at the document root to type-register
 * Tailwind CSS v4 custom properties) from component & theme styles, rewrites `:root` to
 * `:host, :root`, and converts `rem` units to `16px`-anchored `px` values so host sites like
 * YouTube (`html { font-size: 10px }`) never shrink SocialDL's Shadow DOM interface.
 */
export function prepareShadowDomStyles(rawCss: string): {
  propertyRules: string;
  shadowCss: string;
} {
  const propertyBlocks: string[] = [];
  const stripped = rawCss.replace(/@property\s+--[\w-]+\s*\{[^}]*\}/g, (match) => {
    propertyBlocks.push(match);
    return "";
  });

  const pxNormalized = stripped.replace(/(-?\d*\.?\d+)rem\b/g, (_full, numStr: string) => {
    const px = Number((Number.parseFloat(numStr) * 16).toFixed(3));
    return `${px}px`;
  });

  const hostBaseReset =
    ":host { font-size: 16px !important; line-height: 1.5; -webkit-text-size-adjust: 100%; }\n";
  const shadowCss = `${hostBaseReset}${pxNormalized.replace(/:root\b/g, ":host, :root")}`;

  return {
    propertyRules: propertyBlocks.join("\n"),
    shadowCss,
  };
}
