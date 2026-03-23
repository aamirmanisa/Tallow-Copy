/**
 * NoiseTexture -- SVG feTurbulence noise overlay for tactile card surfaces.
 *
 * Renders an inline SVG with fractal noise at the given opacity (default 3.5%).
 * Absolute positioned, pointer-events-none, full width/height.
 * Place inside a `relative overflow-hidden` container.
 */
export function NoiseTexture({ opacity = 0.035 }: { opacity?: number }) {
  return (
    <svg
      className="absolute inset-0 w-full h-full pointer-events-none"
      style={{ opacity }}
      aria-hidden="true"
    >
      <filter id="noise">
        <feTurbulence
          type="fractalNoise"
          baseFrequency="0.65"
          numOctaves={3}
          stitchTiles="stitch"
        />
      </filter>
      <rect width="100%" height="100%" filter="url(#noise)" />
    </svg>
  );
}
