<script lang="ts">
  import { onMount } from 'svelte';
  import FilterSidebar from './FilterSidebar.svelte';
  import FilterPills from './FilterPills.svelte';
  import SortDropdown from './SortDropdown.svelte';
  import MobileFilterBar from './MobileFilterBar.svelte';
  import MobileStickyBar from './MobileStickyBar.svelte';
  import MobileFilterSheet from './MobileFilterSheet.svelte';
  import MobileSortSheet from './MobileSortSheet.svelte';
  import {
    type FilterState,
    DEFAULT_STATE,
    parseFilterState,
    serializeFilterState,
    pushFilterState,
    replaceFilterState,
    activeFilterCount,
    filterPills,
    saveDefaults,
  } from '../lib/filterState';

  interface SearchResult {
    id: number;
    name: string;
    brand: string | null;
    image_url: string | null;
    current_min_price_cents: number | null;
    current_min_unit_price_cents: number | null;
    unit_price_unit: string | null;
    available_chains: string[];
    store_count: number;
    is_on_sale: boolean;
    nutri_score: string | null;
    vegan: boolean | null;
    gluten_free: boolean | null;
    organic: boolean | null;
    snap_eligible: boolean | null;
  }

  interface FacetCounts {
    [group: string]: Record<string, number>;
  }

  interface Props {
    initialQuery: string;
    initialParams: string;
  }

  let { initialQuery, initialParams }: Props = $props();

  let state = $state<FilterState>(DEFAULT_STATE);
  let results = $state<SearchResult[]>([]);
  let facets = $state<FacetCounts>({});
  let total = $state(0);
  let loading = $state(false);
  let error = $state<string | null>(null);

  let mobileFilterOpen = $state(false);
  let mobileSortOpen = $state(false);

  let filterCount = $derived(activeFilterCount(state));
  let pills = $derived(filterPills(state));

  onMount(async () => {
    state = parseFilterState(new URL(window.location.href));
    if (initialQuery && !state.q) state.q = initialQuery;

    window.addEventListener('popstate', () => {
      state = parseFilterState(new URL(window.location.href));
      fetchResults();
    });

    await fetchResults();
  });

  let fetchTimeout: ReturnType<typeof setTimeout> | null = null;

  async function fetchResults(immediate = false) {
    if (fetchTimeout) clearTimeout(fetchTimeout);

    const run = async () => {
      loading = true;
      error = null;

      try {
        const params = new URLSearchParams();
        if (state.q) params.set('q', state.q);
        if (state.snap) params.set('snap_only', 'true');
        if (state.sort === 'price_asc') params.set('sort', 'price_asc');
        if (state.sort === 'price_desc') params.set('sort', 'price_desc');
        const res = await fetch(`/api/v1/search?${params}`);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const data = await res.json();

        results = (data.groups ?? []).map((g: any) => ({
          id: g.equivalence_group_id,
          name: g.name,
          brand: null,
          image_url: g.image_url || null,
          current_min_price_cents: g.price_range?.min_cents ?? null,
          current_min_unit_price_cents: null,
          unit_price_unit: null,
          available_chains: [],
          store_count: g.store_breakdown?.length ?? 0,
          is_on_sale: false,
          nutri_score: null,
          vegan: null,
          gluten_free: null,
          organic: null,
          snap_eligible: g.snap_eligible ?? null,
        }));
        facets = {};
        total = data.total_estimated ?? 0;
      } catch (e) {
        error = e instanceof Error ? e.message : 'Search failed';
      } finally {
        loading = false;
      }
    };

    if (immediate) {
      await run();
    } else {
      fetchTimeout = setTimeout(run, 150);
    }
  }

  function onFilterChange(newState: FilterState) {
    state = { ...newState, page: 1 };
    pushFilterState(state);

    saveDefaults({
      zip: state.zip,
      radius_mi: state.radius_mi,
      dietary: {
        vegan: state.vegan,
        vegetarian: state.vegetarian,
        gluten_free: state.gluten_free,
        dairy_free: state.dairy_free,
        kosher: state.kosher,
        halal: state.halal,
        organic: state.organic,
        non_gmo: state.non_gmo,
      },
      exclude_allergens: state.exclude_allergens,
    });

    fetchResults();
  }

  function onSortChange(sort: string) {
    state = { ...state, sort, page: 1 };
    pushFilterState(state);
    fetchResults(true);
  }

  function onClearAll() {
    state = { ...DEFAULT_STATE, q: state.q, zip: state.zip, radius_mi: state.radius_mi };
    pushFilterState(state);
    fetchResults(true);
  }

  function removeFilter(pill: { remove: (s: FilterState) => FilterState }) {
    state = { ...pill.remove(state), page: 1 };
    pushFilterState(state);
    fetchResults(true);
  }

  function handleSearch(e: Event) {
    e.preventDefault();
    pushFilterState(state);
    fetchResults(true);
  }

  let quickFilters = $derived([
    { key: 'sale', label: 'On Sale', active: state.on_sale,
      onclick: () => { state.on_sale = !state.on_sale; onFilterChange(state); } },
    { key: 'stock', label: 'In Stock', active: state.in_stock,
      onclick: () => { state.in_stock = !state.in_stock; onFilterChange(state); } },
    { key: 'snap', label: 'SNAP', active: state.snap,
      onclick: () => { state.snap = !state.snap; onFilterChange(state); } },
    { key: 'vegan', label: 'Vegan', active: state.vegan,
      onclick: () => { state.vegan = !state.vegan; onFilterChange(state); } },
    { key: 'gf', label: 'Gluten Free', active: state.gluten_free,
      onclick: () => { state.gluten_free = !state.gluten_free; onFilterChange(state); } },
    { key: 'organic', label: 'Organic', active: state.organic,
      onclick: () => { state.organic = !state.organic; onFilterChange(state); } },
  ]);

  function formatPrice(cents: number | null): string {
    if (cents == null) return '—';
    return `$${(cents / 100).toFixed(2)}`;
  }

  const sortLabels: Record<string, string> = {
    best_value: 'Best Value',
    price_asc: 'Price ↑',
    unit_price_asc: 'Unit Price ↑',
    distance: 'Nearest',
    discount: 'Discount',
    protein_value: '$/g Protein',
    snap_stretcher: 'SNAP Stretcher',
  };
</script>

<div class="search-shell">
  <div class="search-bar">
    <form onsubmit={handleSearch}>
      <svg class="search-icon" viewBox="0 0 20 20" fill="currentColor">
        <path fill-rule="evenodd" d="M9 3.5a5.5 5.5 0 100 11 5.5 5.5 0 000-11zM2 9a7 7 0 1112.452 4.391l3.328 3.329a.75.75 0 11-1.06 1.06l-3.329-3.328A7 7 0 012 9z" clip-rule="evenodd"/>
      </svg>
      <input
        type="search"
        placeholder="Search products..."
        bind:value={state.q}
      />
    </form>
    {#if state.zip}
      <div class="zip">📍 {state.zip}</div>
    {/if}
  </div>

  <div class="mobile-only">
    <MobileFilterBar filters={quickFilters} />
  </div>

  {#if pills.length > 0}
    <div class="pills-row">
      <FilterPills
        pills={pills.map(p => ({
          key: p.key,
          label: p.label,
          onremove: () => removeFilter(p)
        }))}
        onclearall={onClearAll}
      />
    </div>
  {/if}

  <div class="layout">
    <div class="desktop-only">
      <FilterSidebar
        bind:state
        {facets}
        onchange={onFilterChange}
        onclear={onClearAll}
      />
    </div>

    <div class="results">
      <header class="results-header">
        <div class="count">
          {#if loading}
            Loading...
          {:else}
            <strong>{total.toLocaleString()}</strong> results
            {#if state.q}for <strong>"{state.q}"</strong>{/if}
          {/if}
        </div>
        <div class="desktop-only">
          <SortDropdown value={state.sort} onchange={onSortChange} />
        </div>
      </header>

      {#if error}
        <div class="error">
          Error: {error}
        </div>
      {:else if results.length === 0 && !loading}
        <div class="empty">
          <p>No results found</p>
          <button onclick={onClearAll}>Clear filters</button>
        </div>
      {:else}
        <div class="grid">
          {#each results as product (product.id)}
            <a href="/product/{product.id}" class="card">
              <div class="card-image">
                {#if product.image_url}
                  <img src={product.image_url} alt={product.name} loading="lazy" />
                {:else}
                  <div class="placeholder">🛒</div>
                {/if}
                {#if product.is_on_sale}
                  <span class="badge sale">SALE</span>
                {/if}
                {#if product.snap_eligible}
                  <span class="badge snap">SNAP</span>
                {/if}
              </div>
              <div class="card-body">
                {#if product.brand}
                  <div class="brand">{product.brand}</div>
                {/if}
                <div class="name">{product.name}</div>
                <div class="price-row">
                  <span class="price">{formatPrice(product.current_min_price_cents)}</span>
                  {#if product.current_min_unit_price_cents != null && product.unit_price_unit}
                    <span class="unit-price">
                      {formatPrice(product.current_min_unit_price_cents)}/{product.unit_price_unit}
                    </span>
                  {/if}
                </div>
                <div class="meta">
                  {#if product.store_count > 0}
                    <span>{product.store_count} store{product.store_count === 1 ? '' : 's'}</span>
                  {/if}
                  {#if product.nutri_score}
                    <span class="nutri nutri-{product.nutri_score.toLowerCase()}">{product.nutri_score}</span>
                  {/if}
                </div>
              </div>
            </a>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="mobile-only">
    <MobileStickyBar
      activeFilterCount={filterCount}
      currentSort={sortLabels[state.sort] ?? 'Sort'}
      onopenfilter={() => { mobileFilterOpen = true; }}
      onopensort={() => { mobileSortOpen = true; }}
    />
  </div>

  <MobileFilterSheet
    bind:open={mobileFilterOpen}
    bind:state
    {facets}
    resultCount={total}
    onclose={() => { mobileFilterOpen = false; }}
    onchange={(s) => { state = s; fetchResults(); }}
    onclear={onClearAll}
    onapply={() => { mobileFilterOpen = false; pushFilterState(state); }}
  />

  <MobileSortSheet
    bind:open={mobileSortOpen}
    bind:value={state.sort}
    onclose={() => { mobileSortOpen = false; }}
    onchange={onSortChange}
  />
</div>

<style>
  .search-shell {
    max-width: 1440px;
    margin: 0 auto;
    padding: 16px;
    font-family: Inter, sans-serif;
    color: var(--text, #e8e8ec);
    font-feature-settings: 'cv11', 'ss01';
  }

  .search-bar {
    display: flex;
    align-items: center;
    gap: 16px;
    background: var(--surface, #131316);
    border: 1px solid var(--border, #26262d);
    border-radius: 12px;
    padding: 12px 16px;
    margin-bottom: 16px;
  }

  .search-bar form {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .search-icon {
    width: 18px;
    height: 18px;
    color: var(--text-dim, #8b8b95);
    flex-shrink: 0;
  }

  .search-bar input {
    flex: 1;
    background: transparent;
    border: none;
    color: var(--text);
    font-family: inherit;
    font-size: 15px;
    outline: none;
  }

  .zip {
    font-size: 13px;
    color: var(--text-dim);
    white-space: nowrap;
  }

  .pills-row {
    margin-bottom: 16px;
  }

  .layout {
    display: grid;
    grid-template-columns: 280px 1fr;
    gap: 24px;
    align-items: start;
  }

  @media (max-width: 767px) {
    .layout {
      grid-template-columns: 1fr;
    }
    .desktop-only { display: none; }
  }

  @media (min-width: 768px) {
    .mobile-only { display: none; }
  }

  .results {
    min-width: 0;
  }

  .results-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
  }

  .count {
    font-size: 14px;
    color: var(--text-dim);
  }

  .count strong {
    color: var(--text);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 16px;
  }

  @media (max-width: 640px) {
    .grid { grid-template-columns: repeat(2, 1fr); gap: 12px; }
  }

  .card {
    background: var(--surface, #131316);
    border: 1px solid var(--border, #26262d);
    border-radius: 12px;
    overflow: hidden;
    text-decoration: none;
    color: inherit;
    transition: all 0.15s;
  }

  .card:hover {
    border-color: var(--accent, #38bdf8);
    transform: translateY(-2px);
  }

  .card-image {
    aspect-ratio: 1;
    background: var(--surface-2, #1a1a1f);
    display: flex;
    align-items: center;
    justify-content: center;
    position: relative;
    overflow: hidden;
  }

  .card-image img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .placeholder {
    font-size: 48px;
    opacity: 0.3;
  }

  .badge {
    position: absolute;
    top: 8px;
    font-size: 10px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 4px;
    letter-spacing: 0.04em;
  }

  .badge.sale {
    left: 8px;
    background: #f87171;
    color: white;
  }

  .badge.snap {
    right: 8px;
    background: #4ade80;
    color: #052e16;
  }

  .card-body {
    padding: 12px;
  }

  .brand {
    font-size: 11px;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin-bottom: 4px;
  }

  .name {
    font-size: 14px;
    font-weight: 500;
    line-height: 1.3;
    margin-bottom: 8px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .price-row {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 8px;
  }

  .price {
    font-size: 18px;
    font-weight: 600;
  }

  .unit-price {
    font-size: 11px;
    color: var(--text-dim);
  }

  .meta {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11px;
    color: var(--text-dim);
  }

  .nutri {
    width: 20px;
    height: 20px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    color: white;
  }

  .nutri-a { background: #038141; }
  .nutri-b { background: #85bb2f; color: black; }
  .nutri-c { background: #fecb02; color: black; }
  .nutri-d { background: #ee8100; }
  .nutri-e { background: #e63e11; }

  .error, .empty {
    text-align: center;
    padding: 60px 20px;
    color: var(--text-dim);
  }

  .empty button {
    margin-top: 16px;
    background: var(--accent);
    color: #001825;
    border: none;
    padding: 12px 24px;
    border-radius: 8px;
    font-family: inherit;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
</style>
