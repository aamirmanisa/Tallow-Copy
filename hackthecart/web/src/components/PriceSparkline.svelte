<script lang="ts">
  interface PricePoint { timestamp: number; price_cents: number; }

  let {
    data = [],
    width = 120,
    height = 36,
    stroke = '#38bdf8',
    fill = 'rgba(56, 189, 248, 0.15)',
  }: {
    data?: PricePoint[];
    width?: number;
    height?: number;
    stroke?: string;
    fill?: string;
  } = $props();

  const path = $derived.by(() => {
    if (!data || data.length === 0) return { line: '', area: '', trend: 0 };
    const sorted = [...data].sort((a, b) => a.timestamp - b.timestamp);
    const xs = sorted.map((d) => d.timestamp);
    const ys = sorted.map((d) => d.price_cents);
    const xMin = xs[0];
    const xMax = xs[xs.length - 1] || xMin + 1;
    const yMin = Math.min(...ys);
    const yMax = Math.max(...ys);
    const yRange = yMax - yMin || 1;
    const xRange = xMax - xMin || 1;
    const pad = 2;
    const w = width - pad * 2;
    const h = height - pad * 2;

    const points = sorted.map((d) => {
      const x = pad + ((d.timestamp - xMin) / xRange) * w;
      const y = pad + h - ((d.price_cents - yMin) / yRange) * h;
      return [x, y] as [number, number];
    });

    const line = points.map((p, i) => `${i === 0 ? 'M' : 'L'}${p[0].toFixed(1)},${p[1].toFixed(1)}`).join(' ');
    const area = `${line} L${points[points.length - 1][0].toFixed(1)},${(height - pad).toFixed(1)} L${points[0][0].toFixed(1)},${(height - pad).toFixed(1)} Z`;
    const trend = ys[ys.length - 1] - ys[0];
    return { line, area, trend };
  });

  const trendStroke = $derived(path.trend > 0 ? '#f87171' : path.trend < 0 ? '#4ade80' : stroke);
  const trendFill = $derived(
    path.trend > 0 ? 'rgba(248, 113, 113, 0.15)' : path.trend < 0 ? 'rgba(74, 222, 128, 0.15)' : fill
  );
</script>

{#if data && data.length > 0}
  <svg {width} {height} viewBox="0 0 {width} {height}" class="sparkline" role="img" aria-label="Price trend">
    <path d={path.area} fill={trendFill} stroke="none" />
    <path d={path.line} fill="none" stroke={trendStroke} stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" />
  </svg>
{:else}
  <span class="empty">—</span>
{/if}

<style>
  .sparkline { display: inline-block; vertical-align: middle; }
  .empty { color: #52525b; font-size: 0.75rem; }
</style>
