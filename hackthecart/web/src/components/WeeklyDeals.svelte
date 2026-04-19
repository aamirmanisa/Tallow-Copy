<script lang="ts">
  import { onMount } from 'svelte';

  const API_BASE = (import.meta as any).env?.PUBLIC_API_BASE || '';

  export let query: string = '';
  export let zip: string = '';

  interface Deal {
    store: string;
    product: string;
    sale_price: string | null;
    original_price: string | null;
    discount: string | null;
    valid_from: string | null;
    valid_to: string | null;
    image_url: string | null;
    flyer_name: string | null;
    description: string | null;
  }

  let deals: Deal[] = [];
  let loading = false;
  let error = '';
  let searched = false;

  // Group deals by store
  $: grouped = groupByStore(deals);

  function groupByStore(items: Deal[]): Map<string, Deal[]> {
    const map = new Map<string, Deal[]>();
    for (const d of items) {
      const key = d.store || 'Unknown';
      if (!map.has(key)) map.set(key, []);
      map.get(key)!.push(d);
    }
    // Sort groups by number of deals descending
    return new Map([...map.entries()].sort((a, b) => b[1].length - a[1].length));
  }

  function discountPct(d: Deal): number {
    if (!d.discount) return 0;
    const m = d.discount.match(/(\d+)%/);
    return m ? parseInt(m[1], 10) : 0;
  }

  function formatDate(iso: string | null): string {
    if (!iso) return '';
    try {
      return new Date(iso).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
    } catch { return iso; }
  }

  async function fetchDeals() {
    if (!query.trim()) return;
    loading = true;
    error = '';
    searched = true;
    try {
      const params = new URLSearchParams({ q: query });
      if (zip) params.set('postal_code', zip);
      const resp = await fetch(`${API_BASE}/api/v1/flipp/search?${params}`);
      const data = await resp.json();
      if (data.error) {
        error = data.error;
        deals = [];
      } else {
        deals = data.deals || [];
      }
    } catch (e: any) {
      error = e.message || 'Network error';
      deals = [];
    } finally {
      loading = false;
    }
  }

  // Auto-fetch if query provided via prop
  onMount(() => {
    if (query.trim()) fetchDeals();
  });

  // Re-fetch when query changes externally
  $: if (query && searched) fetchDeals();
</script>

<section class="weekly-deals">
  <div class="wd-header">
    <h2>Weekly Circular Deals</h2>
    <p class="wd-subtitle">Sale prices from 2,000+ store flyers via Flipp</p>
  </div>

  <div class="wd-search">
    <input
      type="text"
      bind:value={query}
      placeholder="Search weekly deals (e.g. coke 12 pack)"
      class="wd-input"
      on:keydown={(e) => e.key === 'Enter' && fetchDeals()}
    />
    <input
      type="text"
      bind:value={zip}
      placeholder="ZIP"
      class="wd-zip"
      maxlength="5"
      on:keydown={(e) => e.key === 'Enter' && fetchDeals()}
    />
    <button class="wd-btn" on:click={fetchDeals} disabled={loading}>
      {loading ? 'Searching...' : 'Find Deals'}
    </button>
  </div>

  {#if error}
    <p class="wd-error">{error}</p>
  {/if}

  {#if loading}
    <div class="wd-loading">
      <div class="wd-spinner"></div>
      <span>Checking weekly circulars...</span>
    </div>
  {:else if searched && deals.length === 0 && !error}
    <p class="wd-empty">No weekly deals found for "{query}". Try a different search.</p>
  {:else if deals.length > 0}
    <p class="wd-count">{deals.length} deal{deals.length !== 1 ? 's' : ''} found across {grouped.size} store{grouped.size !== 1 ? 's' : ''}</p>

    {#each [...grouped.entries()] as [storeName, storeDeals]}
      <div class="wd-store-group">
        <h3 class="wd-store-name">{storeName} <span class="wd-store-count">({storeDeals.length})</span></h3>
        <div class="wd-cards">
          {#each storeDeals as deal}
            <div class="wd-card" class:wd-hot={discountPct(deal) >= 30}>
              {#if deal.image_url}
                <img src={deal.image_url} alt={deal.product} class="wd-card-img" loading="lazy" />
              {/if}
              <div class="wd-card-body">
                <p class="wd-product">{deal.product}</p>
                {#if deal.description}
                  <p class="wd-desc">{deal.description}</p>
                {/if}
                <div class="wd-prices">
                  {#if deal.sale_price}
                    <span class="wd-sale">{deal.sale_price}</span>
                  {/if}
                  {#if deal.original_price}
                    <span class="wd-original">{deal.original_price}</span>
                  {/if}
                  {#if deal.discount}
                    <span class="wd-badge" class:wd-badge-hot={discountPct(deal) >= 30}>
                      {deal.discount}
                    </span>
                  {/if}
                </div>
                <div class="wd-meta">
                  {#if deal.valid_from || deal.valid_to}
                    <span class="wd-dates">
                      {formatDate(deal.valid_from)}{deal.valid_from && deal.valid_to ? ' – ' : ''}{formatDate(deal.valid_to)}
                    </span>
                  {/if}
                  {#if deal.flyer_name}
                    <span class="wd-flyer">{deal.flyer_name}</span>
                  {/if}
                </div>
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/each}
  {/if}
</section>

<style>
  .weekly-deals {
    max-width: 1280px;
    margin: 0 auto;
    padding: 32px 24px;
  }
  .wd-header {
    margin-bottom: 20px;
  }
  .wd-header h2 {
    font-family: var(--serif);
    font-size: 24px;
    font-weight: 400;
    color: var(--ink);
    letter-spacing: -0.01em;
    margin: 0;
  }
  .wd-subtitle {
    font-family: var(--sans);
    font-size: 14px;
    color: var(--ink-50);
    margin: 4px 0 0;
  }
  .wd-search {
    display: flex;
    gap: 8px;
    margin-bottom: 20px;
    flex-wrap: wrap;
  }
  .wd-input {
    flex: 1;
    min-width: 200px;
    padding: 10px 14px;
    border: 1px solid var(--ink-08);
    border-radius: 8px;
    font-family: var(--sans);
    font-size: 15px;
    color: var(--ink);
    background: #fff;
    outline: none;
    transition: border-color 0.15s;
  }
  .wd-input:focus { border-color: var(--teal); }
  .wd-zip {
    width: 80px;
    padding: 10px 12px;
    border: 1px solid var(--ink-08);
    border-radius: 8px;
    font-family: var(--sans);
    font-size: 15px;
    color: var(--ink);
    text-align: center;
    outline: none;
  }
  .wd-zip:focus { border-color: var(--teal); }
  .wd-btn {
    padding: 10px 20px;
    background: var(--teal);
    color: #fff;
    border: none;
    border-radius: 8px;
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: opacity 0.15s;
  }
  .wd-btn:hover { opacity: 0.9; }
  .wd-btn:disabled { opacity: 0.5; cursor: not-allowed; }

  .wd-error {
    color: #c0392b;
    font-family: var(--sans);
    font-size: 14px;
    padding: 12px 16px;
    background: #fdecea;
    border-radius: 8px;
    margin-bottom: 16px;
  }
  .wd-loading {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: var(--sans);
    font-size: 14px;
    color: var(--ink-50);
    padding: 24px 0;
  }
  .wd-spinner {
    width: 20px; height: 20px;
    border: 2px solid var(--ink-08);
    border-top-color: var(--teal);
    border-radius: 50%;
    animation: wd-spin 0.6s linear infinite;
  }
  @keyframes wd-spin { to { transform: rotate(360deg); } }

  .wd-empty {
    font-family: var(--sans);
    font-size: 14px;
    color: var(--ink-30);
    padding: 24px 0;
  }
  .wd-count {
    font-family: var(--sans);
    font-size: 13px;
    color: var(--ink-50);
    margin-bottom: 20px;
  }

  .wd-store-group {
    margin-bottom: 28px;
  }
  .wd-store-name {
    font-family: var(--sans);
    font-size: 16px;
    font-weight: 700;
    color: var(--ink);
    margin: 0 0 12px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--ink-08);
  }
  .wd-store-count {
    font-weight: 400;
    color: var(--ink-30);
    font-size: 14px;
  }
  .wd-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 12px;
  }

  .wd-card {
    display: flex;
    gap: 12px;
    padding: 12px;
    background: #fff;
    border: 1px solid var(--ink-08);
    border-radius: 10px;
    transition: box-shadow 0.15s, border-color 0.15s;
  }
  .wd-card:hover { border-color: var(--ink-12, #ddd); box-shadow: 0 2px 8px rgba(0,0,0,0.04); }
  .wd-card.wd-hot { border-left: 3px solid #27ae60; }

  .wd-card-img {
    width: 72px;
    height: 72px;
    object-fit: contain;
    border-radius: 6px;
    background: var(--ink-04, #f5f5f5);
    flex-shrink: 0;
  }
  .wd-card-body {
    flex: 1;
    min-width: 0;
  }
  .wd-product {
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 600;
    color: var(--ink);
    margin: 0 0 4px;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .wd-desc {
    font-family: var(--sans);
    font-size: 12px;
    color: var(--ink-50);
    margin: 0 0 6px;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 1;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .wd-prices {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    margin-bottom: 4px;
  }
  .wd-sale {
    font-family: var(--sans);
    font-size: 16px;
    font-weight: 700;
    color: var(--ink);
  }
  .wd-original {
    font-family: var(--sans);
    font-size: 13px;
    color: var(--ink-30);
    text-decoration: line-through;
  }
  .wd-badge {
    font-family: var(--sans);
    font-size: 11px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--teal-light, #e6f5f5);
    color: var(--teal, #0d7377);
  }
  .wd-badge-hot {
    background: #27ae60;
    color: #fff;
  }
  .wd-meta {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .wd-dates, .wd-flyer {
    font-family: var(--sans);
    font-size: 11px;
    color: var(--ink-30);
  }

  @media (max-width: 600px) {
    .weekly-deals { padding: 20px 12px; }
    .wd-cards { grid-template-columns: 1fr; }
    .wd-card-img { width: 56px; height: 56px; }
  }
</style>
