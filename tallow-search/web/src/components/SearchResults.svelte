<script lang="ts">
  import { onMount } from 'svelte';
  import { search, nearbyStores } from '../lib/api';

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
  let snapStoreCount = $state(0);
  let userZip = $state('');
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
    'kroger': '#0058A3',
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

  function getStoreSlug(name: string): string {
    const key = name.toLowerCase().trim();
    if (key === 'h-e-b' || key === 'heb') return 'heb';
    if (key === 'whole foods') return 'wholefoods';
    if (key === 'trader joes') return 'traderjoes';
    if (key === 'amazon fresh') return 'amazonfresh';
    return key;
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
    const semanticScore = r.semantic_score ?? null;
    const isSemanticMatch = semanticScore != null && semanticScore > 0;

    return { store, title, desc, price, unit, category, isSnap, isOrganic, isBestPrice, vendor, hasDirectApi, noAntiBot, semanticScore, isSemanticMatch, raw: r };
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
        results = [];
        total = 0;
        storeCount = 0;
      }
    } finally {
      loading = false;
      loadingMore = false;
    }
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
    // Load nearby SNAP store count from saved ZIP
    const savedZip = typeof window !== 'undefined' ? localStorage.getItem('tallow_zip') : null;
    if (savedZip) {
      userZip = savedZip;
      nearbyStores(savedZip, 10).then(res => {
        snapStoreCount = res.total;
      }).catch(() => {});
    }
    window.addEventListener('scroll', handleScroll, { passive: true });
    return () => window.removeEventListener('scroll', handleScroll);
  });
</script>

<section class="results-section">
  {#if loading}
    <div class="loading-state">
      <div class="loading-spinner"></div>
      <p class="loading-text">Searching encrypted index...</p>
    </div>
  {:else if error && results.length === 0}
    <div class="error-state">
      <p class="error-text">Search unavailable. Please try again.</p>
    </div>
  {:else}
    <!-- Results meta -->
    <div class="results-meta">
      <span class="results-meta-item"><strong>{total.toLocaleString()}</strong> results</span>
      {#if storeCount > 0}
        <span class="results-meta-item">across <strong>{storeCount}</strong> stores</span>
      {/if}
      <span class="results-meta-item"><strong>{elapsed}ms</strong></span>
      {#if snapStoreCount > 0 && userZip}
        <span class="results-meta-item"><strong>{snapStoreCount}</strong> stores near {userZip}</span>
      {/if}
      <span class="results-meta-item"><strong>ML-KEM-768</strong> encrypted</span>
    </div>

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

    <!-- Result cards -->
    {#each displayResults as item, i (item.raw.id)}
      <article
        class="result-card"
        data-store={getStoreSlug(item.store)}
        style="--store-color: {getStoreColor(item.store)}"
      >
        <div class="card-body">
          <div class="card-content">
            <span class="result-store">{item.store}</span>
            <h3 class="result-title">{item.title}</h3>
            {#if item.desc}
              <p class="result-desc">{item.desc}</p>
            {/if}
            <div class="result-tags">
              {#if item.isBestPrice}
                <span class="tag tag-green">Best price</span>
              {/if}
              {#if item.isSnap}
                <span class="tag tag-green">SNAP</span>
              {/if}
              {#if item.isOrganic}
                <span class="tag tag-ink">Organic</span>
              {/if}
              {#if item.vendor}
                <span class="tag tag-amber">{item.vendor}</span>
              {/if}
              {#if item.hasDirectApi}
                <span class="tag tag-green">Direct API</span>
              {/if}
              {#if item.noAntiBot}
                <span class="tag tag-green">No anti-bot</span>
              {/if}
              {#if item.isSemanticMatch}
                <span class="tag tag-semantic" title="Matched via semantic similarity ({(item.semanticScore * 100).toFixed(0)}%)">Semantic match</span>
              {/if}
            </div>
          </div>
          <div class="card-price-col">
            {#if item.price > 0}
              <div class="result-price {getPriceClass(item.price, allPrices)}">
                ${item.price.toFixed(2)}
              </div>
              {#if item.unit}
                <div class="result-unit">{item.unit}</div>
              {/if}
            {/if}
            <div class="result-encrypted">
              <svg viewBox="0 0 16 16" fill="currentColor" width="10" height="10"><path d="M8 1a4 4 0 00-4 4v2H3a1 1 0 00-1 1v6a1 1 0 001 1h10a1 1 0 001-1V8a1 1 0 00-1-1h-1V5a4 4 0 00-4-4zm2 6H6V5a2 2 0 114 0v2z"/></svg>
              5-LAYER ENCRYPTED
            </div>
          </div>
        </div>
      </article>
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
</section>

<style>
  /* ── RESULTS SECTION (editorial layout) ── */
  .results-section {
    max-width: 900px;
    margin: 0 auto;
    padding: 0 clamp(24px, 5vw, 48px) 120px;
    min-height: calc(100vh - 200px);
  }

  /* ── RESULTS META ── */
  .results-meta {
    display: flex;
    align-items: center;
    gap: 32px;
    margin-bottom: 48px;
    padding-bottom: 24px;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .results-meta-item {
    font-family: var(--mono);
    font-size: 12px;
    font-weight: 300;
    color: var(--text-3);
  }

  .results-meta-item strong {
    font-weight: 500;
    color: var(--text-2);
  }

  /* ── FILTER BAR ── */
  .filter-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 48px;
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
    font-size: 10px;
    font-weight: 400;
    font-family: var(--mono);
    color: var(--text-3);
    background: transparent;
    border: 0.5px solid var(--border-subtle);
    border-radius: 100px;
    cursor: pointer;
    transition: all 0.3s;
    letter-spacing: 0.02em;
  }

  .filter-pill:hover {
    border-color: var(--border);
    color: var(--text-2);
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
    font-size: 10px;
    font-family: var(--mono);
    font-weight: 300;
    color: var(--text-3);
    background: transparent;
    border: 0.5px solid var(--border-subtle);
    border-radius: 100px;
    outline: none;
    cursor: pointer;
    letter-spacing: 0.02em;
    -webkit-appearance: none;
    appearance: none;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10' viewBox='0 0 24 24' fill='none' stroke='%2386868B' stroke-width='2'%3E%3Cpolyline points='6 9 12 15 18 9'/%3E%3C/svg%3E");
    background-repeat: no-repeat;
    background-position: right 8px center;
    transition: all 0.3s;
  }

  .sort-select:hover {
    border-color: var(--border);
    color: var(--text-2);
  }

  /* ── RESULT CARD (editorial) ── */
  .result-card {
    background: transparent;
    padding: 32px;
    padding-left: 32px;
    border-bottom: 0.5px solid var(--border-subtle);
    border-left: 3px solid var(--store-color, var(--border));
    position: relative;
    cursor: pointer;
    transition: background 0.4s;
  }

  .result-card:hover {
    background: var(--faint);
  }

  .result-card:last-of-type {
    border-bottom: none;
  }

  .card-body {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 24px;
    align-items: start;
  }

  .card-content {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  /* ── STORE NAME ── */
  .result-store {
    font-family: var(--sans);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-3);
  }

  /* ── PRODUCT TITLE ── */
  .result-title {
    font-family: var(--serif);
    font-size: 28px;
    line-height: 1.15;
    letter-spacing: -0.02em;
    color: var(--text);
    margin: 0;
  }

  /* ── DESCRIPTION ── */
  .result-desc {
    font-family: var(--sans);
    font-size: 15px;
    font-weight: 300;
    line-height: 1.7;
    color: var(--text-2);
    max-width: 56ch;
    margin: 0;
  }

  /* ── TAGS ── */
  .result-tags {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 4px;
  }

  .tag {
    font-family: var(--mono);
    font-size: 10px;
    font-weight: 300;
    padding: 4px 10px;
    border-radius: 100px;
    letter-spacing: 0.02em;
  }

  .tag-green {
    color: var(--green);
    border: 0.5px solid var(--green);
    background: transparent;
  }

  .tag-ink {
    color: var(--text-3);
    border: 0.5px solid var(--border);
    background: transparent;
  }

  .tag-amber {
    color: var(--amber);
    border: 0.5px solid var(--amber);
    background: transparent;
  }

  .tag-semantic {
    color: #7C3AED;
    border: 0.5px solid #7C3AED;
    background: transparent;
  }

  /* ── PRICE COLUMN ── */
  .card-price-col {
    text-align: right;
    padding-top: 20px;
  }

  .result-price {
    font-family: var(--mono);
    font-size: 32px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.02em;
    line-height: 1;
  }

  .result-unit {
    font-family: var(--mono);
    font-size: 13px;
    font-weight: 300;
    color: var(--text-3);
    margin-top: 4px;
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

  /* ── ENCRYPTED BADGE ── */
  .result-encrypted {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    margin-top: 12px;
    font-size: 9px;
    font-family: var(--mono);
    font-weight: 400;
    letter-spacing: 0.05em;
    color: var(--text-3);
  }

  .result-encrypted svg {
    width: 10px;
    height: 10px;
    opacity: 0.5;
  }

  /* ── LOADING / ERROR / EMPTY ── */
  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 160px 24px;
    gap: 16px;
  }

  .loading-text {
    font-size: 11px;
    font-family: var(--mono);
    font-weight: 300;
    color: var(--text-3);
    letter-spacing: 0.05em;
  }

  .loading-spinner {
    width: 20px;
    height: 20px;
    border: 1.5px solid var(--border-subtle);
    border-top-color: var(--text-3);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .loading-spinner.small {
    width: 14px;
    height: 14px;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .loading-more {
    display: flex;
    justify-content: center;
    padding: 48px 0;
  }

  .error-state {
    text-align: center;
    padding: 160px 24px;
  }

  .error-text {
    font-size: 13px;
    color: var(--red);
    font-family: var(--mono);
    font-weight: 300;
  }

  .empty-state {
    text-align: center;
    padding: 80px 24px;
    font-size: 14px;
    font-weight: 300;
    color: var(--text-3);
  }

  /* ── RESPONSIVE ── */
  @media (max-width: 768px) {
    .results-section {
      padding: 0 24px 80px;
    }

    .results-meta {
      flex-wrap: wrap;
      gap: 16px;
    }

    .result-card {
      padding: 24px;
      padding-left: 24px;
    }

    .result-title {
      font-size: 22px;
    }

    .result-price {
      font-size: 24px;
    }
  }

  @media (max-width: 640px) {
    .card-body {
      grid-template-columns: 1fr;
      gap: 16px;
    }

    .card-price-col {
      text-align: left;
      padding-top: 0;
    }

    .result-encrypted {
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
