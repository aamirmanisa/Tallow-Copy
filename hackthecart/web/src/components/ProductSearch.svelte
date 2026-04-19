<script lang="ts">
  import { onMount } from 'svelte';

  const API_BASE = (import.meta as any).env?.PUBLIC_API_BASE || '';

  let query = '';
  let zip = '';
  let loading = false;
  let searched = false;
  let results: any = null;
  let error = '';

  // Popular searches for quick chips
  const POPULAR = [
    'coke 12 pack',
    'whole milk gallon',
    'eggs 12 ct',
    'bread white',
    'chicken breast',
    'bananas',
    'rice 5 lb',
    'butter unsalted',
  ];

  onMount(() => {
    // Read ZIP from localStorage
    zip = localStorage.getItem('htc_zip') || '';

    // Read query params
    const params = new URLSearchParams(window.location.search);
    const urlQ = params.get('q');
    const urlZip = params.get('zip');
    if (urlQ) query = urlQ;
    if (urlZip) zip = urlZip;

    // Auto-search if params present
    if (query && zip) {
      search();
    }

    // Listen for ZIP changes from ZipPrompt
    window.addEventListener('htc:zip-changed', ((e: CustomEvent) => {
      zip = e.detail.zip;
    }) as EventListener);
  });

  async function search() {
    if (!query.trim()) return;
    if (!zip || zip.length !== 5) {
      error = 'Please enter a 5-digit ZIP code.';
      return;
    }
    error = '';
    loading = true;
    searched = true;

    // Update URL
    const url = new URL(window.location.href);
    url.searchParams.set('q', query);
    url.searchParams.set('zip', zip);
    window.history.replaceState({}, '', url.toString());

    try {
      const resp = await fetch(
        `${API_BASE}/api/v1/product-search?q=${encodeURIComponent(query)}&zip=${encodeURIComponent(zip)}&limit=5`
      );
      if (!resp.ok) throw new Error(`API returned ${resp.status}`);
      results = await resp.json();
    } catch (e: any) {
      error = e.message || 'Search failed';
      results = null;
    } finally {
      loading = false;
    }
  }

  function quickSearch(term: string) {
    query = term;
    if (zip) search();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') search();
  }

  function formatPrice(cents: number): string {
    return `$${(cents / 100).toFixed(2)}`;
  }

  // Find the widest price bar for relative scaling
  function maxPriceCents(): number {
    if (!results?.stores) return 100;
    let max = 0;
    for (const s of results.stores) {
      for (const p of s.products) {
        if (p.price_cents > max) max = p.price_cents;
      }
    }
    return max || 100;
  }
</script>

<div class="ps-root">
  <!-- Inputs -->
  <div class="ps-inputs">
    <div class="ps-field ps-field--zip">
      <label class="ps-label" for="ps-zip">ZIP CODE</label>
      <input
        id="ps-zip"
        type="text"
        inputmode="numeric"
        maxlength="5"
        pattern="[0-9]{5}"
        placeholder="77406"
        bind:value={zip}
        on:keydown={handleKeydown}
        class="ps-input ps-input--zip"
      />
    </div>
    <div class="ps-field ps-field--query">
      <label class="ps-label" for="ps-query">PRODUCT</label>
      <input
        id="ps-query"
        type="text"
        placeholder="coke 12 pack, whole milk, eggs..."
        bind:value={query}
        on:keydown={handleKeydown}
        class="ps-input"
      />
    </div>
    <button class="ps-btn" on:click={search} disabled={loading}>
      {loading ? 'Searching...' : 'Compare Prices'}
    </button>
  </div>

  <!-- Quick searches -->
  {#if !searched}
    <div class="ps-chips">
      {#each POPULAR as term}
        <button class="ps-chip" on:click={() => quickSearch(term)}>{term}</button>
      {/each}
    </div>
  {/if}

  <!-- Error -->
  {#if error}
    <div class="ps-error">{error}</div>
  {/if}

  <!-- Loading -->
  {#if loading}
    <div class="ps-loading">
      <div class="ps-spinner"></div>
      <span>Comparing prices across stores...</span>
    </div>
  {/if}

  <!-- Results -->
  {#if results && !loading}
    <!-- Best price banner -->
    {#if results.best_price}
      <div class="ps-best">
        <div class="ps-best-label">BEST PRICE</div>
        <div class="ps-best-body">
          <span class="ps-best-store">{results.best_price.store}</span>
          <span class="ps-best-price">{results.best_price.price}</span>
          {#if results.best_price.savings}
            <span class="ps-best-savings">{results.best_price.savings}</span>
          {/if}
        </div>
      </div>
    {/if}

    <!-- Price comparison bar chart -->
    {#if results.stores.length > 1}
      <div class="ps-chart">
        <div class="ps-chart-label">PRICE COMPARISON</div>
        {#each results.stores as store}
          {@const cheapest = store.products[0]}
          {#if cheapest}
            {@const pct = (cheapest.price_cents / maxPriceCents()) * 100}
            <div class="ps-bar-row">
              <span class="ps-bar-store" style="color: {store.store_color}">{store.store}</span>
              <div class="ps-bar-track">
                <div
                  class="ps-bar-fill"
                  class:ps-bar-fill--best={results.best_price && store.store_id === results.best_price.store_id}
                  style="width: {pct}%; background: {store.store_color}"
                ></div>
              </div>
              <span class="ps-bar-price">{cheapest.price}</span>
            </div>
          {/if}
        {/each}
      </div>
    {/if}

    <!-- Per-store results -->
    <div class="ps-stores">
      {#each results.stores as store, idx}
        <div class="ps-store" style="border-left-color: {store.store_color}">
          <div class="ps-store-header">
            <span class="ps-store-name" style="color: {store.store_color}">{store.store}</span>
            <span class="ps-store-count">{store.products.length} result{store.products.length === 1 ? '' : 's'}</span>
            {#if results.best_price && store.store_id === results.best_price.store_id}
              <span class="ps-store-best-badge">CHEAPEST</span>
            {/if}
          </div>
          <div class="ps-products">
            {#each store.products as product}
              <div class="ps-product">
                {#if product.image_url}
                  <img class="ps-product-img" src={product.image_url} alt={product.title} loading="lazy" />
                {/if}
                <div class="ps-product-info">
                  <div class="ps-product-title">{product.title}</div>
                  {#if product.unit_price}
                    <div class="ps-product-unit">{product.unit_price}</div>
                  {/if}
                </div>
                <div class="ps-product-price" class:ps-product-price--best={
                  results.best_price && store.store_id === results.best_price.store_id && product.price_cents === results.best_price.price_cents
                }>
                  {product.price}
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/each}
    </div>

    <!-- No results -->
    {#if results.stores.length === 0}
      <div class="ps-empty">
        <p>No products found for "{results.query}" near ZIP {results.zip}.</p>
        <p>Try a different search term or ZIP code.</p>
      </div>
    {/if}
  {/if}
</div>

<style>
  .ps-root {
    max-width: min(800px, 95vw);
    margin: 0 auto;
    padding: 0 16px;
  }

  /* ── Inputs ── */
  .ps-inputs {
    display: flex;
    gap: 12px;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .ps-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
    min-width: 120px;
  }
  .ps-field--zip { flex: 0 0 110px; min-width: 110px; }
  .ps-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.12em;
    color: var(--ink-30, #9e9487);
    font-family: var(--sans, system-ui);
  }
  .ps-input {
    padding: 10px 14px;
    border: 1px solid var(--ink-15, #cec6b9);
    background: var(--ink-04, #f3efe8);
    font-family: var(--sans, system-ui);
    font-size: 15px;
    color: var(--ink, #1a1714);
    outline: none;
    transition: border-color 150ms;
    border-radius: 9999px !important;
  }
  .ps-input:focus { border-color: var(--teal, #0d7377); box-shadow: 0 0 0 3px rgba(13,115,119,0.1); }
  .ps-input--zip { font-family: var(--mono, monospace); font-weight: 600; text-align: center; letter-spacing: 0.1em; }
  .ps-btn {
    padding: 10px 20px;
    background: var(--teal, #0d7377);
    color: #fff;
    border: none;
    font-family: var(--sans, system-ui);
    font-size: 13px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    cursor: pointer;
    transition: background 120ms;
    white-space: nowrap;
    border-radius: 9999px;
  }
  .ps-btn:hover { background: var(--teal-dark, #065456); }
  .ps-btn:disabled { opacity: 0.6; cursor: not-allowed; }

  /* ── Chips ── */
  .ps-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 16px;
  }
  .ps-chip {
    padding: 5px 12px;
    font-size: 12px;
    font-weight: 500;
    background: transparent;
    border: 1px solid var(--ink-15, #cec6b9);
    color: var(--ink-50, #6b6358);
    cursor: pointer;
    transition: all 120ms;
    font-family: var(--sans, system-ui);
    border-radius: 9999px;
  }
  .ps-chip:hover { background: var(--teal-light, #e6f5f5); border-color: var(--teal, #0d7377); color: var(--teal, #0d7377); }

  /* ── Error ── */
  .ps-error {
    margin-top: 16px;
    padding: 10px 16px;
    background: var(--red-light, #fdf0ec);
    border-left: 3px solid var(--red, #c4381a);
    color: var(--red, #c4381a);
    font-size: 14px;
    font-weight: 500;
    border-radius: 0;
  }

  /* ── Loading ── */
  .ps-loading {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 24px;
    color: var(--ink-50, #6b6358);
    font-size: 14px;
  }
  .ps-spinner {
    width: 20px; height: 20px;
    border: 2px solid var(--ink-08, #e8e2d8);
    border-top-color: var(--teal, #0d7377);
    border-radius: 50%;
    animation: spin 0.6s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }

  /* ── Best price banner ── */
  .ps-best {
    margin-top: 24px;
    border: 2px solid var(--green, #1a8a42);
    background: var(--green-light, #e8f5ec);
  }
  .ps-best-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--green, #1a8a42);
    padding: 6px 14px 0;
  }
  .ps-best-body {
    padding: 6px 14px 10px;
    display: flex;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }
  .ps-best-store {
    font-family: var(--serif, Georgia);
    font-size: 20px;
    font-weight: 400;
    color: var(--ink, #1a1714);
  }
  .ps-best-price {
    font-family: var(--mono, monospace);
    font-size: 24px;
    font-weight: 700;
    color: var(--green, #1a8a42);
    font-variant-numeric: tabular-nums;
  }
  .ps-best-savings {
    font-size: 13px;
    color: var(--green, #1a8a42);
    font-weight: 500;
  }

  /* ── Price comparison bar chart ── */
  .ps-chart {
    margin-top: 20px;
    border: 1px solid var(--ink-15, #cec6b9);
    padding: 14px;
  }
  .ps-chart-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--ink-30, #9e9487);
    margin-bottom: 12px;
  }
  .ps-bar-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }
  .ps-bar-row:last-child { margin-bottom: 0; }
  .ps-bar-store {
    width: 90px;
    font-size: 12px;
    font-weight: 600;
    text-align: right;
    flex-shrink: 0;
    white-space: nowrap;
  }
  .ps-bar-track {
    flex: 1;
    height: 22px;
    background: var(--ink-04, #f3efe8);
    position: relative;
    overflow: hidden;
  }
  .ps-bar-fill {
    height: 100%;
    transition: width 400ms ease;
    min-width: 2px;
  }
  .ps-bar-fill--best {
    box-shadow: inset 0 0 0 2px rgba(255,255,255,0.3);
  }
  .ps-bar-price {
    width: 60px;
    font-family: var(--mono, monospace);
    font-size: 13px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--ink, #1a1714);
    flex-shrink: 0;
  }

  /* ── Per-store results ── */
  .ps-stores {
    margin-top: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .ps-store {
    border: 1px solid var(--ink-15, #cec6b9);
    border-left: 4px solid;
  }
  .ps-store-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--ink-08, #e8e2d8);
  }
  .ps-store-name {
    font-family: var(--serif, Georgia);
    font-size: 17px;
    font-weight: 400;
  }
  .ps-store-count {
    font-size: 12px;
    color: var(--ink-30, #9e9487);
  }
  .ps-store-best-badge {
    margin-left: auto;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    background: var(--green, #1a8a42);
    color: #fff;
    padding: 2px 8px;
  }
  .ps-products {
    display: flex;
    flex-direction: column;
  }
  .ps-product {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--ink-08, #e8e2d8);
    transition: background 80ms;
  }
  .ps-product:last-child { border-bottom: none; }
  .ps-product:hover { background: var(--ink-04, #f3efe8); }
  .ps-product-img {
    width: 40px;
    height: 40px;
    object-fit: contain;
    flex-shrink: 0;
    border-radius: 4px;
  }
  .ps-product-info {
    flex: 1;
    min-width: 0;
  }
  .ps-product-title {
    font-size: 14px;
    font-weight: 500;
    color: var(--ink, #1a1714);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ps-product-unit {
    font-size: 12px;
    color: var(--ink-30, #9e9487);
    font-family: var(--mono, monospace);
  }
  .ps-product-price {
    font-family: var(--mono, monospace);
    font-size: 16px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--ink, #1a1714);
    flex-shrink: 0;
  }
  .ps-product-price--best {
    color: var(--green, #1a8a42);
  }

  /* ── Empty state ── */
  .ps-empty {
    margin-top: 24px;
    padding: 24px;
    text-align: center;
    color: var(--ink-50, #6b6358);
    border: 1px dashed var(--ink-15, #cec6b9);
  }
  .ps-empty p { margin-bottom: 6px; }

  /* ── Responsive ── */
  @media (max-width: 600px) {
    .ps-inputs { flex-direction: column; }
    .ps-field--zip { flex: 1 1 100%; }
    .ps-bar-store { width: 70px; font-size: 11px; }
    .ps-bar-price { width: 50px; font-size: 12px; }
  }
</style>
