/**
 * OKLCH Accent Color System
 *
 * A single accent hue (0-360) drives the entire branded color palette.
 * Default: 192 (cyan teal, oklch(0.72 0.19 192) ~ #06B6D4).
 *
 * The applyAccentHue function pre-computes all 10 accent shade CSS vars
 * on document.documentElement to avoid the Pitfall 1 issue where
 * var() inside OKLCH channel positions fails in some browsers.
 */

export const DEFAULT_ACCENT_HUE = 192;

/** Lightness and chroma values for each shade in the accent palette. */
export const OKLCH_SHADES: readonly { shade: number; L: number; C: number }[] = [
  { shade: 50, L: 0.97, C: 0.02 },
  { shade: 100, L: 0.93, C: 0.04 },
  { shade: 200, L: 0.86, C: 0.08 },
  { shade: 300, L: 0.78, C: 0.12 },
  { shade: 400, L: 0.72, C: 0.16 },
  { shade: 500, L: 0.72, C: 0.19 }, // Primary accent
  { shade: 600, L: 0.6, C: 0.18 },
  { shade: 700, L: 0.5, C: 0.16 },
  { shade: 800, L: 0.4, C: 0.12 },
  { shade: 900, L: 0.3, C: 0.08 },
] as const;

/**
 * Apply an accent hue to the document, pre-computing all OKLCH accent
 * shade CSS variables and the sidebar gradient.
 */
export function applyAccentHue(hue: number): void {
  const el = document.documentElement.style;

  // Set the raw hue var (used by surface-active and sidebar-gradient)
  el.setProperty("--accent-hue", String(hue));

  // Pre-compute each accent shade as a full oklch() string
  for (const { shade, L, C } of OKLCH_SHADES) {
    el.setProperty(`--accent-${shade}`, `oklch(${L} ${C} ${hue})`);
  }

  // Sidebar gradient (Arc-style: accent-tinted at top, fading to base)
  el.setProperty(
    "--sidebar-gradient",
    `linear-gradient(180deg, oklch(0.12 0.04 ${hue}) 0%, oklch(0.08 0.01 270) 100%)`
  );

  // Surface active state with accent influence
  el.setProperty("--surface-active", `oklch(0.18 0.010 ${hue} / 0.15)`);
}
