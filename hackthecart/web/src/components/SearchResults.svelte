<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { thumbnail } from '../lib/image';

  // Search is proxied through the HackTheCart API — never call Typesense directly
  // from the browser (would leak the search API key into the bundle).
  const API_BASE = (import.meta as any).env?.PUBLIC_API_BASE || '';
  const PER_PAGE = 24;

  type Hit = {
    document: {
      id: string;
      name: string;
      brand: string;
      category: string;
      size: string;
      image_url?: string;
      current_min_price_cents: number;
      current_max_price_cents: number;
      store_count: number;
      is_on_sale: boolean;
      snap_eligible: boolean;
      nutri_score?: string;
      tags: string[];
    };
    highlights: { field: string; snippet: string }[];
    text_match: number;
  };

  type FacetCount = {
    field_name: string;
    counts: { value: string; count: number }[];
  };

  let q = '';
  let hits: Hit[] = [];
  let facets: FacetCount[] = [];
  let found = 0;
  let page = 1;
  let loading = false;
  let loadingMore = false;
  let error: string | null = null;
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;

  // Filters
  let selectedBrands = new Set<string>();
  let selectedCategories = new Set<string>();
  let onSaleOnly = false;
  let snapOnly = false;
  let priceMin = 0;
  let priceMax = 100000; // cents
  let sortBy: 'relevance' | 'price_asc' | 'price_desc' | 'popularity' = 'relevance';

  // URL state sync
  function readUrl() {
    if (typeof window === 'undefined') return;
    const u = new URL(window.location.href);
    q = u.searchParams.get('q') || '';
    sortBy = (u.searchParams.get('sort') as any) || 'relevance';
    onSaleOnly = u.searchParams.get('sale') === '1';
    snapOnly = u.searchParams.get('snap') === '1';
    const b = u.searchParams.get('brand');
    if (b) selectedBrands = new Set(b.split('|'));
    const c = u.searchParams.get('cat');
    if (c) selectedCategories = new Set(c.split('|'));
  }

  function writeUrl() {
    if (typeof window === 'undefined') return;
    const u = new URL(window.location.href);
    if (q) u.searchParams.set('q', q); else u.searchParams.delete('q');
    if (sortBy !== 'relevance') u.searchParams.set('sort', sortBy); else u.searchParams.delete('sort');
    if (onSaleOnly) u.searchParams.set('sale', '1'); else u.searchParams.delete('sale');
    if (snapOnly) u.searchParams.set('snap', '1'); else u.searchParams.delete('snap');
    if (selectedBrands.size) u.searchParams.set('brand', Array.from(selectedBrands).join('|'));
    else u.searchParams.delete('brand');
    if (selectedCategories.size) u.searchParams.set('cat', Array.from(selectedCategories).join('|'));
    else u.searchParams.delete('cat');
    window.history.replaceState({}, '', u.toString());
  }

  function buildFilter(): string {
    const parts: string[] = [];
    if (selectedBrands.size) parts.push(`brand:=[${Array.from(selectedBrands).map(b => `\`${b}\``).join(',')}]`);
    if (selectedCategories.size) parts.push(`category:=[${Array.from(selectedCategories).map(c => `\`${c}\``).join(',')}]`);
    if (onSaleOnly) parts.push('is_on_sale:=true');
    if (snapOnly) parts.push('snap_eligible:=true');
    if (priceMin > 0 || priceMax < 100000) parts.push(`current_min_price_cents:=[${priceMin}..${priceMax}]`);
    return parts.join(' && ');
  }

  function buildSort(): string {
    switch (sortBy) {
      case 'price_asc': return 'current_min_price_cents:asc';
      case 'price_desc': return 'current_min_price_cents:desc';
      case 'popularity': return 'popularity_score:desc';
      default: return '_text_match:desc,popularity_score:desc';
    }
  }

  async function runSearch(reset = true) {
    if (reset) {
      page = 1;
      hits = [];
      loading = true;
    } else {
      loadingMore = true;
    }
    error = null;
    try {
      const params = new URLSearchParams({
        q: q || '*',
        limit: String(PER_PAGE),
      });

      const url = `${API_BASE}/api/v1/products/search?${params}`;
      const resp = await fetch(url, { headers: { Accept: 'application/json' } });
      if (!resp.ok) throw new Error(`search failed: ${resp.status}`);
      const data = await resp.json();
      // Backend currently returns ProductSearchResult[]; adapt to the
      // richer shape this view expects so the template still renders.
      const rawHits: Array<{ id: string; name: string; score: number }> = Array.isArray(data)
        ? data
        : (data.hits ?? []);
      const newHits: Hit[] = rawHits.map((r) => ({
        document: {
          id: r.id,
          name: r.name,
          brand: '',
          category: '',
          size: '',
          image_url: undefined,
          current_min_price_cents: 0,
          current_max_price_cents: 0,
          store_count: 0,
          is_on_sale: false,
          snap_eligible: false,
          nutri_score: undefined,
          tags: [],
        },
        highlights: [],
        text_match: r.score ?? 0,
      }));
      found = data.found ?? newHits.length;
      facets = data.facet_counts ?? [];
      hits = reset ? newHits : [...hits, ...newHits];
    } catch (e: any) {
      error = e.message ?? String(e);
    } finally {
      loading = false;
      loadingMore = false;
    }
  }

  function debouncedSearch() {
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      writeUrl();
      runSearch(true);
    }, 200);
  }

  function toggleBrand(b: string) {
    if (selectedBrands.has(b)) selectedBrands.delete(b);
    else selectedBrands.add(b);
    selectedBrands = selectedBrands;
    writeUrl();
    runSearch(true);
  }

  function toggleCategory(c: string) {
    if (selectedCategories.has(c)) selectedCategories.delete(c);
    else selectedCategories.add(c);
    selectedCategories = selectedCategories;
    writeUrl();
    runSearch(true);
  }

  function onScroll() {
    if (loading || loadingMore) return;
    if (hits.length >= found) return;
    const nearBottom = window.innerHeight + window.scrollY >= document.body.offsetHeight - 800;
    if (nearBottom) {
      page += 1;
      runSearch(false);
    }
  }

  function formatPrice(cents: number): string {
    return `$${(cents / 100).toFixed(2)}`;
  }

  function getFacet(field: string): { value: string; count: number }[] {
    return facets.find(f => f.field_name === field)?.counts ?? [];
  }

  onMount(() => {
    readUrl();
    runSearch(true);
    window.addEventListener('scroll', onScroll, { passive: true });
  });

  onDestroy(() => {
    if (typeof window !== 'undefined') window.removeEventListener('scroll', onScroll);
    if (debounceTimer) clearTimeout(debounceTimer);
  });

  $: suggestions = ['milk', 'eggs', 'bread', 'chicken breast', 'bananas', 'coffee'];
</script>

<div class="search-layout">
  <header class="search-header">
    <input
      type="search"
      bind:value={q}
      on:input={debouncedSearch}
      placeholder="Search products, brands, UPCs..."
      class="search-input"
      aria-label="Search products"
    />
    <select bind:value={sortBy} on:change={() => { writeUrl(); runSearch(true); }} class="sort-select">
      <option value="relevance">Relevance</option>
      <option value="price_asc">Price: Low to High</option>
      <option value="price_desc">Price: High to Low</option>
      <option value="popularity">Popularity</option>
    </select>
  </header>

  <div class="search-body">
    <aside class="facets">
      <h3>Filters</h3>

      <label class="check">
        <input type="checkbox" bind:checked={onSaleOnly} on:change={() => { writeUrl(); runSearch(true); }} />
        On sale only
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={snapOnly} on:change={() => { writeUrl(); runSearch(true); }} />
        SNAP eligible
      </label>

      <fieldset>
        <legend>Brand</legend>
        {#each getFacet('brand').slice(0, 15) as f}
          <label class="check">
            <input
              type="checkbox"
              checked={selectedBrands.has(f.value)}
              on:change={() => toggleBrand(f.value)}
            />
            {f.value} <span class="count">({f.count})</span>
          </label>
        {/each}
      </fieldset>

      <fieldset>
        <legend>Category</legend>
        {#each getFacet('category').slice(0, 15) as f}
          <label class="check">
            <input
              type="checkbox"
              checked={selectedCategories.has(f.value)}
              on:change={() => toggleCategory(f.value)}
            />
            {f.value} <span class="count">({f.count})</span>
          </label>
        {/each}
      </fieldset>

      <fieldset>
        <legend>Price range</legend>
        <div class="price-range">
          <input type="number" min="0" bind:value={priceMin} on:change={() => runSearch(true)} />
          <span>—</span>
          <input type="number" min="0" bind:value={priceMax} on:change={() => runSearch(true)} />
          <small>(cents)</small>
        </div>
      </fieldset>
    </aside>

    <main class="results">
      {#if loading}
        <div class="grid">
          {#each Array(8) as _}
            <div class="skeleton-card">
              <div class="skeleton-img"></div>
              <div class="skeleton-line"></div>
              <div class="skeleton-line short"></div>
            </div>
          {/each}
        </div>
      {:else if error}
        <div class="empty">
          <h2>Search error</h2>
          <p>{error}</p>
        </div>
      {:else if hits.length === 0}
        <div class="empty">
          <h2>No results found</h2>
          <p>Try one of these searches:</p>
          <ul class="suggestions">
            {#each suggestions as s}
              <li><button on:click={() => { q = s; writeUrl(); runSearch(true); }}>{s}</button></li>
            {/each}
          </ul>
        </div>
      {:else}
        <p class="found">{found.toLocaleString()} products</p>
        <div class="grid">
          {#each hits as h (h.document.id)}
            <article class="card">
              {#if h.document.image_url}
                <img src={thumbnail(h.document.image_url, 240)} alt={h.document.name} loading="lazy" />
              {:else}
                <div class="no-img"></div>
              {/if}
              <h4>{h.document.name}</h4>
              <p class="brand">{h.document.brand} · {h.document.size}</p>
              <p class="price">
                {formatPrice(h.document.current_min_price_cents)}
                {#if h.document.current_max_price_cents > h.document.current_min_price_cents}
                  – {formatPrice(h.document.current_max_price_cents)}
                {/if}
              </p>
              <p class="meta">
                {h.document.store_count} stores
                {#if h.document.is_on_sale}<span class="badge sale">SALE</span>{/if}
                {#if h.document.snap_eligible}<span class="badge snap">SNAP</span>{/if}
              </p>
            </article>
          {/each}
        </div>
        {#if loadingMore}
          <p class="loading-more">Loading more…</p>
        {/if}
      {/if}
    </main>
  </div>
</div>

<style>
  .search-layout { max-width: 1400px; margin: 0 auto; padding: 1rem; }
  .search-header { display: flex; gap: 0.5rem; margin-bottom: 1rem; }
  .search-input { flex: 1; padding: 0.75rem 1rem; font-size: 1rem; border: 1px solid #ddd; border-radius: 8px; }
  .sort-select { padding: 0.75rem; border-radius: 8px; border: 1px solid #ddd; }
  .search-body { display: grid; grid-template-columns: 240px 1fr; gap: 1.5rem; }
  .facets h3 { margin-top: 0; }
  .facets fieldset { border: none; padding: 0; margin: 1rem 0; }
  .facets legend { font-weight: 600; margin-bottom: 0.5rem; }
  .check { display: block; font-size: 0.9rem; padding: 0.2rem 0; }
  .count { color: #888; font-size: 0.8rem; }
  .price-range { display: flex; align-items: center; gap: 0.25rem; }
  .price-range input { width: 70px; padding: 0.25rem; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 1rem; }
  .card { border: 1px solid #eee; border-radius: 8px; padding: 0.75rem; background: #fff; }
  .card img, .no-img { width: 100%; aspect-ratio: 1; object-fit: contain; background: #f5f5f5; border-radius: 4px; }
  .card h4 { margin: 0.5rem 0 0.25rem; font-size: 0.95rem; }
  .brand { color: #666; font-size: 0.8rem; margin: 0; }
  .price { font-weight: 700; font-size: 1.1rem; margin: 0.25rem 0; }
  .meta { font-size: 0.8rem; color: #666; margin: 0; }
  .badge { display: inline-block; padding: 0.1rem 0.4rem; border-radius: 4px; font-size: 0.7rem; margin-left: 0.25rem; font-weight: 600; }
  .badge.sale { background: #fee; color: #c00; }
  .badge.snap { background: #efe; color: #060; }
  .skeleton-card { border: 1px solid #eee; border-radius: 8px; padding: 0.75rem; }
  .skeleton-img { width: 100%; aspect-ratio: 1; background: linear-gradient(90deg, #f0f0f0, #e0e0e0, #f0f0f0); background-size: 200% 100%; animation: shimmer 1.5s infinite; border-radius: 4px; }
  .skeleton-line { height: 12px; background: #eee; margin-top: 0.5rem; border-radius: 4px; }
  .skeleton-line.short { width: 60%; }
  @keyframes shimmer { 0% { background-position: 200% 0; } 100% { background-position: -200% 0; } }
  .empty { text-align: center; padding: 3rem; color: #666; }
  .suggestions { list-style: none; padding: 0; display: flex; flex-wrap: wrap; gap: 0.5rem; justify-content: center; }
  .suggestions button { padding: 0.5rem 1rem; border: 1px solid #ddd; background: #fff; border-radius: 999px; cursor: pointer; }
  .found { color: #666; margin-bottom: 0.5rem; }
  .loading-more { text-align: center; padding: 1rem; color: #888; }
</style>
