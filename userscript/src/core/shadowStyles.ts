/**
 * Splits `@property` declarations (which browsers require at the document root to type-register
 * Tailwind CSS v4 custom properties) from component & theme styles, and rewrites `:root` to
 * `:host, :root` so HeroUI v3 OKLCH semantic tokens work inside Shadow DOM with zero CSS leakage.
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

  const shadowCss = stripped.replace(/:root\b/g, ":host, :root");
  return {
    propertyRules: propertyBlocks.join("\n"),
    shadowCss,
  };
}
