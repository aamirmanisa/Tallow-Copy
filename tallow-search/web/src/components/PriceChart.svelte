<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { getPriceHistory } from '../lib/api';

  interface PricePoint {
    store: string;
    date: string;
    price: number;
  }

  let { productUrl = '', data = [] as PricePoint[] } = $props();

  let chartEl: HTMLDivElement;
  let chart: any;
  let seriesMap: Record<string, any> = {};
  let loading = $state(true);
  let range = $state('30d');
  let priceDelta = $state<{ value: number; days: number } | null>(null);
  let observer: ResizeObserver | null = null;
  let themeListener: (() => void) | null = null;

  const storeColors: Record<string, string> = {
    'heb': '#E31837',
    'walmart': '#0071CE',
    'kroger': '#003B73',
    'target': '#CC0000',
    'costco': '#E31837',
    'amazon': '#FF9900',
    'aldi': '#00568E',
    'wholeFoods': '#00674B',
  };

  const ranges: { label: string; key: string; days: number }[] = [
    { label: '7D', key: '7d', days: 7 },
    { label: '30D', key: '30d', days: 30 },
    { label: '90D', key: '90d', days: 90 },
    { label: '1Y', key: '1y', days: 365 },
  ];

  function filterDataByRange(points: PricePoint[], days: number): PricePoint[] {
    const cutoff = new Date();
    cutoff.setDate(cutoff.getDate() - days);
    const cutoffStr = cutoff.toISOString().slice(0, 10);
    return points.filter(p => p.date >= cutoffStr);
  }

  function computeDelta(points: PricePoint[]): { value: number; days: number } | null {
    if (points.length < 2) return null;
    const sorted = [...points].sort((a, b) => a.date.localeCompare(b.date));
    const latest = sorted[sorted.length - 1];
    // Find the price ~30 days ago
    const cutoff = new Date();
    cutoff.setDate(cutoff.getDate() - 30);
    const cutoffStr = cutoff.toISOString().slice(0, 10);
    const older = sorted.filter(p => p.date <= cutoffStr);
    if (older.length === 0) return null;
    const ref = older[older.length - 1];
    return { value: +(latest.price - ref.price).toFixed(2), days: 30 };
  }

  function isDarkMode(): boolean {
    return document.documentElement.getAttribute('data-theme') === 'dark';
  }

  async function buildChart() {
    if (!chartEl) return;

    // Clean up previous chart
    if (chart) {
      chart.remove();
      chart = null;
    }
    if (observer) {
      observer.disconnect();
      observer = null;
    }

    const { createChart, LineSeries } = await import('lightweight-charts');

    const dark = isDarkMode();
    const selectedRange = ranges.find(r => r.key === range)!;
    const filtered = filterDataByRange(data, selectedRange.days);

    chart = createChart(chartEl, {
      width: chartEl.clientWidth,
      height: 220,
      layout: {
        background: { type: 'solid', color: 'transparent' },
        textColor: dark ? 'rgba(255,255,255,0.5)' : '#86868B',
        fontFamily: "'JetBrains Mono', monospace",
        fontSize: 11,
      },
      grid: {
        vertLines: { visible: false },
        horzLines: { color: dark ? 'rgba(255,255,255,0.04)' : 'rgba(0,0,0,0.04)' },
      },
      timeScale: { borderVisible: false, timeVisible: false },
      rightPriceScale: { borderVisible: false },
      crosshair: {
        vertLine: { labelVisible: false },
        horzLine: { labelVisible: true },
      },
    });

    // Group data by store
    const byStore: Record<string, { time: string; value: number }[]> = {};
    for (const point of filtered) {
      if (!byStore[point.store]) byStore[point.store] = [];
      byStore[point.store].push({ time: point.date, value: point.price });
    }

    seriesMap = {};
    for (const [store, points] of Object.entries(byStore)) {
      const sorted = points.sort((a, b) => a.time.localeCompare(b.time));
      const series = chart.addSeries(LineSeries, {
        color: storeColors[store] || '#86868B',
        lineWidth: 2,
        priceFormat: { type: 'price', precision: 2, minMove: 0.01 },
      });
      series.setData(sorted);
      seriesMap[store] = series;
    }

    chart.timeScale().fitContent();

    // Compute delta
    priceDelta = computeDelta(filtered);

    // Responsive
    observer = new ResizeObserver(() => {
      if (chart) chart.applyOptions({ width: chartEl.clientWidth });
    });
    observer.observe(chartEl);

    loading = false;
  }

  async function selectRange(key: string) {
    range = key;
    loading = true;
    await fetchData();
    buildChart();
  }

  async function fetchData() {
    if (productUrl && data.length === 0) {
      try {
        const selectedRange = ranges.find(r => r.key === range)!;
        const resp = await getPriceHistory(productUrl, selectedRange.days);
        data = resp.points.map(p => ({
          store: p.store || 'unknown',
          date: p.date,
          price: p.price,
        }));
      } catch (e) {
        console.warn('Failed to fetch price history:', e);
      }
    }
  }

  onMount(async () => {
    await fetchData();
    buildChart();

    // Watch for theme changes
    const mutationObserver = new MutationObserver((mutations) => {
      for (const m of mutations) {
        if (m.attributeName === 'data-theme') {
          loading = true;
          buildChart();
        }
      }
    });
    mutationObserver.observe(document.documentElement, { attributes: true });
    themeListener = () => mutationObserver.disconnect();
  });

  onDestroy(() => {
    if (chart) chart.remove();
    if (observer) observer.disconnect();
    if (themeListener) themeListener();
  });
</script>

<div class="price-chart-wrap">
  <!-- Range buttons -->
  <div class="range-bar">
    {#each ranges as r}
      <button
        class="range-btn"
        class:active={range === r.key}
        onclick={() => selectRange(r.key)}
      >
        {r.label}
      </button>
    {/each}
  </div>

  <!-- Chart -->
  <div class="chart-container" class:loading>
    {#if loading}
      <div class="skeleton"></div>
    {/if}
    <div bind:this={chartEl} class="chart-el" style:opacity={loading ? '0' : '1'}></div>
  </div>

  <!-- Price delta -->
  {#if priceDelta}
    <div class="delta" class:delta-up={priceDelta.value > 0} class:delta-down={priceDelta.value < 0}>
      <span class="delta-arrow">
        {priceDelta.value > 0 ? '\u2191' : priceDelta.value < 0 ? '\u2193' : '\u2014'}
      </span>
      <span class="delta-value">
        {priceDelta.value > 0 ? '+' : ''}{priceDelta.value < 0 ? '\u2212' : ''}${Math.abs(priceDelta.value).toFixed(2)}
      </span>
      <span class="delta-label">vs {priceDelta.days}d ago</span>
    </div>
  {/if}
</div>

<style>
  .price-chart-wrap {
    width: 100%;
  }

  .range-bar {
    display: flex;
    gap: 4px;
    margin-bottom: 12px;
  }

  .range-btn {
    height: 26px;
    padding: 0 10px;
    font-size: 11px;
    font-weight: 500;
    font-family: var(--mono);
    letter-spacing: 0.02em;
    color: var(--text-2);
    background: none;
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s var(--ease);
  }

  .range-btn:hover {
    color: var(--text);
    border-color: var(--text-3);
  }

  .range-btn.active {
    color: var(--text);
    background: var(--faint);
    border-color: var(--text-3);
  }

  .chart-container {
    position: relative;
    width: 100%;
    min-height: 220px;
  }

  .chart-el {
    width: 100%;
    min-height: 220px;
    transition: opacity 0.3s ease;
  }

  .skeleton {
    position: absolute;
    inset: 0;
    border-radius: 12px;
    background: linear-gradient(
      90deg,
      var(--faint) 25%,
      var(--bg-surface) 50%,
      var(--faint) 75%
    );
    background-size: 200% 100%;
    animation: shimmer 1.5s infinite;
  }

  @keyframes shimmer {
    0% { background-position: 200% 0; }
    100% { background-position: -200% 0; }
  }

  .delta {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    font-family: var(--mono);
    font-size: 12px;
    font-weight: 500;
    color: var(--text-2);
  }

  .delta-up {
    color: var(--red);
  }

  .delta-down {
    color: var(--green);
  }

  .delta-arrow {
    font-size: 14px;
  }

  .delta-label {
    font-weight: 400;
    color: var(--text-3);
    font-size: 11px;
  }
</style>
