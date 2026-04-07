<script lang="ts">
  import { onMount, onDestroy } from 'svelte';

  interface PricePoint { timestamp: number; price_cents: number; }

  let { data = [], title = '' }: { data?: PricePoint[]; title?: string } = $props();

  let chartEl: HTMLDivElement;
  let uplot: any = null;
  let resizeObserver: ResizeObserver | null = null;

  async function buildChart() {
    if (!chartEl || !data || data.length === 0) return;
    const uPlotMod: any = await import('uplot');
    await import('uplot/dist/uPlot.min.css').catch(() => {});
    const uPlot = uPlotMod.default || uPlotMod;

    const sorted = [...data].sort((a, b) => a.timestamp - b.timestamp);
    const xs = sorted.map((d) => Math.floor(d.timestamp / 1000));
    const ys = sorted.map((d) => d.price_cents / 100);

    const opts = {
      title,
      width: chartEl.clientWidth || 600,
      height: 300,
      scales: {
        x: { time: true },
        y: {
          range: (_u: any, min: number, max: number) => {
            const pad = (max - min) * 0.1 || 1;
            return [Math.max(0, min - pad), max + pad];
          },
        },
      },
      series: [
        {},
        {
          label: 'Price',
          stroke: '#38bdf8',
          width: 2,
          fill: 'rgba(56, 189, 248, 0.12)',
          points: { show: true, size: 4, stroke: '#38bdf8', fill: '#0a0a0b' },
          value: (_u: any, v: number) => (v == null ? '—' : `$${v.toFixed(2)}`),
        },
      ],
      axes: [
        {
          stroke: '#8b8b95',
          grid: { stroke: '#26262d', width: 1 },
          ticks: { stroke: '#26262d' },
        },
        {
          stroke: '#8b8b95',
          grid: { stroke: '#26262d', width: 1 },
          ticks: { stroke: '#26262d' },
          values: (_u: any, splits: number[]) => splits.map((s) => `$${s.toFixed(2)}`),
        },
      ],
    };

    if (uplot) { uplot.destroy(); uplot = null; }
    uplot = new uPlot(opts, [xs, ys] as any, chartEl);

    if (typeof ResizeObserver !== 'undefined') {
      resizeObserver = new ResizeObserver(() => {
        if (uplot) uplot.setSize({ width: chartEl.clientWidth, height: 300 });
      });
      resizeObserver.observe(chartEl);
    }
  }

  onMount(buildChart);

  onDestroy(() => {
    if (resizeObserver) resizeObserver.disconnect();
    if (uplot) { uplot.destroy(); uplot = null; }
  });
</script>

<div bind:this={chartEl} class="price-chart"></div>

<style>
  .price-chart { width: 100%; min-height: 300px; }
  :global(.uplot) { font-family: Inter, system-ui, sans-serif; }
  :global(.uplot .u-title) { color: #fafafa; font-weight: 600; }
  :global(.uplot .u-legend) { color: #a1a1aa; }
</style>
