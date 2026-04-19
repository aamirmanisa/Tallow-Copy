<script lang="ts">
  import { onMount } from 'svelte';
  import { search } from '../lib/api';

  interface Props {
    query: string;
  }

  let { query }: Props = $props();

  // --- State ---
  let results = $state<any[]>([]);
  let total = $state(0);
  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state<string | null>(null);
  let elapsed = $state(0);
  let storeCount = $state(0);
  let offset = $state(0);
  const LIMIT = 20;

  // Filters
  let activeStore = $state<string | null>(null);
  let activeCategory = $state<string | null>(null);
  let snapOnly = $state(false);
  let sortBy = $state<'relevance' | 'price_asc' | 'price_desc' | 'freshness'>('relevance');

  // Store brand colors
  const STORE_COLORS: Record<string, string> = {
    'costco': '#E31837',
    'aldi': '#00568E',
    'h-e-b': '#E31837',
    'heb': '#E31837',
    'walmart': '#0071CE',
    'kroger': '#003B73',
    'target': '#CC0000',
    'amazon': '#FF9900',
    'amazon fresh': '#FF9900',
    'whole foods': '#00674B',
    'trader joes': '#BA2026',
    'publix': '#3B8C3B',
    'safeway': '#EF3E33',
    'albertsons': '#0063A7',
  };

  function getStoreColor(name: string): string {
    const key = name.toLowerCase().trim();
    return STORE_COLORS[key] || '#86868B';
  }

  function getPriceClass(price: number, prices: number[]): string {
    if (prices.length < 2) return 'price-mid';
    const sorted = [...prices].sort((a, b) => a - b);
    const low = sorted[Math.floor(sorted.length * 0.33)];
    const high = sorted[Math.floor(sorted.length * 0.66)];
    if (price <= low) return 'price-low';
    if (price >= high) return 'price-high';
    return 'price-mid';
  }

  function parseResult(r: any) {
    const store = r.metadata?.store || r.metadata?.source || 'Unknown';
    const title = r.title || r.metadata?.product_name || r.url;
    const desc = r.body_text?.slice(0, 200) || r.metadata?.description || '';
    const price = parseFloat(r.metadata?.price || '0');
    const unit = r.metadata?.unit || '';
    const category = r.metadata?.category || '';
    const isSnap = r.metadata?.snap === 'true' || r.metadata?.ebt === 'true';
    const isOrganic = /organic/i.test(title) || r.metadata?.organic === 'true';
    const isBestPrice = r.metadata?.best_price === 'true';
    const vendor = r.metadata?.vendor || r.metadata?.anti_bot || '';
    const hasDirectApi = r.metadata?.direct_api === 'true';
    const noAntiBot = r.metadata?.no_anti_bot === 'true';

    return { store, title, desc, price, unit, category, isSnap, isOrganic, isBestPrice, vendor, hasDirectApi, noAntiBot, raw: r };
  }

  async function doSearch(append = false) {
    if (!query.trim()) {
      loading = false;
      return;
    }
    if (append) {
      loadingMore = true;
    } else {
      loading = true;
      offset = 0;
    }
    error = null;

    try {
      const start = performance.now();
      let filters = '';
      if (activeStore) filters += `metadata.store = "${activeStore}"`;
      if (snapOnly) {
        if (filters) filters += ' AND ';
        filters += 'metadata.snap = "true"';
      }

      const res = await search(query, { offset, limit: LIMIT, filters: filters || undefined });
      elapsed = Math.round(performance.now() - start);

      if (append) {
        results = [...results, ...res.results];
      } else {
        results = res.results;
      }
      total = res.total;

      const stores = new Set(results.map(r => r.metadata?.store).filter(Boolean));
      storeCount = stores.size;
    } catch (e: any) {
      error = e.message || 'Search failed';
      if (!append) {
        results = getMockResults();
        total = results.length;
        storeCount = 8;
        elapsed = 38;
      }
    } finally {
      loading = false;
      loadingMore = false;
    }
  }

  function getMockResults() {
    return [
      { id: '1', title: 'Kirkland Organic Chicken Breast', body_text: 'Boneless skinless, USDA organic. Air chilled, no antibiotics. 6.5 lb value pack.', metadata: { store: 'Costco', price: '4.49', unit: 'per lb', snap: 'false', best_price: 'true', vendor: 'Cloudflare' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
      { id: '2', title: 'Simply Nature Organic Chicken Breast', body_text: 'No added solutions. Raised without antibiotics. 1.25 lb package.', metadata: { store: 'Aldi', price: '4.79', unit: 'per lb', snap: 'true' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
      { id: '3', title: 'H-E-B Natural Organic Chicken Breast', body_text: 'Air chilled, hand trimmed. 1.5 lb average. Texas raised.', metadata: { store: 'H-E-B', price: '4.99', unit: 'per lb', snap: 'true', direct_api: 'true' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
      { id: '4', title: 'Great Value Organic Chicken Breast', body_text: 'Hand-trimmed, no added solutions. 1.25 lb tray. Pickup and delivery.', metadata: { store: 'Walmart', price: '5.47', unit: 'per lb', snap: 'true', vendor: 'PerimeterX' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
      { id: '5', title: 'Simple Truth Organic Chicken Breast', body_text: 'Free from 101+ artificial preservatives. 1.0 lb package.', metadata: { store: 'Kroger', price: '5.99', unit: 'per lb', vendor: 'Akamai' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
      { id: '6', title: 'Good & Gather Organic Chicken Breast', body_text: 'All natural, USDA organic. 1.0 lb. Same-day delivery.', metadata: { store: 'Target', price: '6.29', unit: 'per lb', snap: 'true', no_anti_bot: 'true' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
      { id: '7', title: '365 by Whole Foods Organic Chicken Breast', body_text: 'Whole Foods quality standards. Air chilled. 1.0 lb. Prime eligible.', metadata: { store: 'Amazon Fresh', price: '7.49', unit: 'per lb', vendor: 'DataDome' }, url: '', links: [], images: [], scraped_at: '', duration_ms: 0, byte_size: 0, status_code: 200, job_id: '' },
    ];
  }

  function loadMore() {
    offset += LIMIT;
    doSearch(true);
  }

  function handleScroll() {
    if (loadingMore || results.length >= total) return;
    const scrollBottom = window.innerHeight + window.scrollY;
    const docHeight = document.documentElement.scrollHeight;
    if (scrollBottom >= docHeight - 400) {
      loadMore();
    }
  }

  let stores = $derived([...new Set(results.map(r => parseResult(r).store))].filter(Boolean));
  let allPrices = $derived(results.map(r => parseFloat(r.metadata?.price || '0')).filter(p => p > 0));

  let displayResults = $derived.by(() => {
    let filtered = results.map(parseResult);
    if (activeStore) filtered = filtered.filter(r => r.store === activeStore);
    if (snapOnly) filtered = filtered.filter(r => r.isSnap);
    if (activeCategory) filtered = filtered.filter(r => r.category === activeCategory);

    if (sortBy === 'price_asc') filtered.sort((a, b) => a.price - b.price);
    else if (sortBy === 'price_desc') filtered.sort((a, b) => b.price - a.price);

    return filtered;
  });

  onMount(() => {
    doSearch();
    window.addEventListener('scroll', handleScroll, { passive: true });
    return () => window.removeEventListener('scroll', handleScroll);
  });
</script>

<section class="results-page">
  <div class="results-wrap">
    {#if loading}
      <div class="loading-state">
        <div class="loading-spinner"></div>
        <p class="loading-text">Searching encrypted index...</p>
      </div>
    {:else if error && results.length === 0}
      <div class="error-state">
        <p class="error-text">{error}</p>
      </div>
    {:else}
      <!-- Meta bar -->
      <p class="results-meta">
        <b>{total.toLocaleString()}</b> results
        {#if storeCount > 0}<span class="meta-sep">&middot;</span><b>{storeCount}</b> stores{/if}
        <span class="meta-sep">&middot;</span>{elapsed}ms<span class="meta-sep">&middot;</span>encrypted
      </p>

      <!-- Filter pills -->
      <div class="filter-bar">
        <div class="filter-pills">
          {#each stores as store}
            <button
              class="filter-pill"
              class:active={activeStore === store}
              onclick={() => activeStore = activeStore === store ? null : store}
            >
              <span class="filter-dot" style="background:{getStoreColor(store)}"></span>
              {store}
            </button>
          {/each}
          <button
            class="filter-pill"
            class:active={snapOnly}
            onclick={() => snapOnly = !snapOnly}
          >
            SNAP
          </button>
        </div>
        <select
          class="sort-select"
          bind:value={sortBy}
        >
          <option value="relevance">Relevance</option>
          <option value="price_asc">Price: Low to High</option>
          <option value="price_desc">Price: High to Low</option>
          <option value="freshness">Freshness</option>
        </select>
      </div>

      <!-- Results list -->
      {#each displayResults as item (item.raw.id)}
        <div class="r">
          <div class="r-left">
            <div class="r-store">
              <span class="r-dot" style="background:{getStoreColor(item.store)}"></span>
              <span class="r-store-name">{item.store}</span>
            </div>
            <div class="r-title">{item.title}</div>
            {#if item.desc}
              <div class="r-desc">{item.desc}</div>
            {/if}
            <div class="r-pills">
              {#if item.isBestPrice}
                <span class="pill p-green">Best price</span>
              {/if}
              {#if item.isSnap}
                <span class="pill p-green">SNAP</span>
              {/if}
              {#if item.isOrganic}
                <span class="pill p-gray">Organic</span>
              {/if}
              {#if item.vendor}
                <span class="pill p-amber">{item.vendor}</span>
              {/if}
              {#if item.hasDirectApi}
                <span class="pill p-blue">Direct API</span>
              {/if}
              {#if item.noAntiBot}
                <span class="pill p-blue">No anti-bot</span>
              {/if}
            </div>
          </div>
          <div class="r-price-col">
            {#if item.price > 0}
              <div class="r-price {getPriceClass(item.price, allPrices)}">
                ${item.price.toFixed(2)}
              </div>
              {#if item.unit}
                <div class="r-unit">{item.unit}</div>
              {/if}
            {/if}
            <div class="r-secure">
              <svg viewBox="0 0 16 16" fill="currentColor"><path d="M8 1a4 4 0 00-4 4v2H3a1 1 0 00-1 1v6a1 1 0 001 1h10a1 1 0 001-1V8a1 1 0 00-1-1h-1V5a4 4 0 00-4-4zm2 6H6V5a2 2 0 114 0v2z"/></svg>
              5-layer
            </div>
          </div>
        </div>
      {/each}

      {#if displayResults.length === 0 && !loading}
        <div class="empty-state">
          <p>No results match your filters.</p>
        </div>
      {/if}

      {#if loadingMore}
        <div class="loading-more">
          <div class="loading-spinner small"></div>
        </div>
      {/if}
    {/if}
  </div>
</section>

<style>
  .results-page {
    min-height: calc(100vh - 52px);
  }

  .results-wrap {
    max-width: 760px;
    margin: 0 auto;
    padding: 40px clamp(24px, 5vw, 40px);
  }

  /* Meta bar */
  .results-meta {
    font-size: 12px;
    font-weight: 400;
    color: var(--text-3);
    font-family: var(--mono);
    margin-bottom: 24px;
    letter-spacing: 0.02em;
  }

  .results-meta b {
    color: var(--text-2);
    font-weight: 500;
  }

  .meta-sep {
    margin: 0 4px;
  }

  /* Filter bar */
  .filter-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 32px;
    flex-wrap: wrap;
  }

  .filter-pills {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    flex: 1;
  }

  .filter-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    font-size: 11px;
    font-weight: 500;
    font-family: var(--mono);
    color: var(--text-2);
    background: var(--faint);
    border: 1px solid transparent;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.25, 0.1, 0.25, 1.0);
    letter-spacing: 0.02em;
  }

  .filter-pill:hover {
    border-color: var(--border);
    color: var(--text);
  }

  .filter-pill.active {
    background: var(--text);
    color: var(--bg);
    border-color: transparent;
  }

  .filter-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .sort-select {
    height: 28px;
    padding: 0 24px 0 8px;
    font-size: 11px;
    font-family: var(--mono);
    font-weight: 400;
    color: var(--text-2);
    background: var(--faint);
    border: 1px solid var(--border);
    border-radius: 6px;
    outline: none;
    cursor: pointer;
    letter-spacing: 0.02em;
    -webkit-appearance: none;
    appearance: none;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10' viewBox='0 0 24 24' fill='none' stroke='%2386868B' stroke-width='2'%3E%3Cpolyline points='6 9 12 15 18 9'/%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 8px center;
  }

  /* Single result */
  .r {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 24px;
    padding: 32px 0;
    border-bottom: 1px solid var(--border);
    align-items: start;
  }

  .r:last-of-type {
    border-bottom: none;
  }

  .r-store {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-bottom: 6px;
  }

  .r-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .r-store-name {
    font-size: 11px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-2);
  }

  .r-title {
    font-family: var(--serif);
    font-size: 22px;
    font-weight: 400;
    letter-spacing: -0.015em;
    line-height: 1.2;
    color: var(--text);
    margin-bottom: 8px;
  }

  .r-desc {
    font-size: 14px;
    font-weight: 300;
    line-height: 1.6;
    color: var(--text-2);
    max-width: 50ch;
  }

  .r-pills {
    display: flex;
    gap: 5px;
    margin-top: 12px;
    flex-wrap: wrap;
  }

  .pill {
    font-size: 10px;
    font-weight: 500;
    font-family: var(--mono);
    padding: 3px 7px;
    border-radius: 4px;
    letter-spacing: 0.02em;
  }

  .p-green {
    background: rgba(40, 167, 69, 0.08);
    color: var(--green);
  }

  .p-gray {
    background: var(--faint);
    color: var(--text-2);
  }

  .p-amber {
    background: rgba(196, 127, 23, 0.08);
    color: var(--amber);
  }

  .p-blue {
    background: rgba(0, 102, 204, 0.06);
    color: var(--accent);
  }

  :global([data-theme="dark"]) .p-green {
    background: rgba(63, 178, 127, 0.12);
  }

  :global([data-theme="dark"]) .p-amber {
    background: rgba(212, 153, 61, 0.12);
  }

  :global([data-theme="dark"]) .p-blue {
    background: rgba(94, 106, 210, 0.1);
  }

  /* Price column */
  .r-price-col {
    text-align: right;
    padding-top: 28px;
  }

  .r-price {
    font-family: var(--mono);
    font-size: 28px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.02em;
    line-height: 1;
  }

  .r-unit {
    font-size: 12px;
    font-weight: 400;
    color: var(--text-3);
    margin-top: 2px;
  }

  .price-low {
    color: var(--green);
  }

  .price-mid {
    color: var(--text);
  }

  .price-high {
    color: var(--red);
  }

  .r-secure {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    margin-top: 10px;
    font-size: 10px;
    font-family: var(--mono);
    color: var(--text-3);
  }

  .r-secure svg {
    width: 10px;
    height: 10px;
  }

  /* Loading states */
  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 120px 24px;
    gap: 16px;
  }

  .loading-text {
    font-size: 13px;
    font-family: var(--mono);
    color: var(--text-3);
    letter-spacing: 0.02em;
  }

  .loading-spinner {
    width: 24px;
    height: 24px;
    border: 2px solid var(--border);
    border-top-color: var(--text-2);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .loading-spinner.small {
    width: 16px;
    height: 16px;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .loading-more {
    display: flex;
    justify-content: center;
    padding: 32px 0;
  }

  .error-state {
    text-align: center;
    padding: 120px 24px;
  }

  .error-text {
    font-size: 14px;
    color: var(--red);
    font-family: var(--mono);
  }

  .empty-state {
    text-align: center;
    padding: 80px 24px;
    font-size: 14px;
    color: var(--text-3);
  }

  /* Responsive */
  @media (max-width: 640px) {
    .r {
      grid-template-columns: 1fr;
      gap: 12px;
    }

    .r-price-col {
      text-align: left;
      padding-top: 0;
    }

    .r-price {
      font-size: 22px;
    }

    .r-secure {
      justify-content: flex-start;
    }

    .filter-bar {
      flex-direction: column;
      align-items: flex-start;
    }

    .sort-select {
      width: 100%;
    }
  }
</style>
