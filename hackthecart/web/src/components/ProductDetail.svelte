<script lang="ts">
  import { onMount } from 'svelte';

  let slug = '';
  let product: any = null;
  let prices: any[] = [];
  let loading = true;
  let error: string | null = null;

  function formatPrice(cents: number): string {
    return `$${(cents / 100).toFixed(2)}`;
  }

  onMount(async () => {
    // Get product ID from URL: /product/3/ or /product/organic-eggs-dozen/
    const parts = window.location.pathname.replace(/\/$/, '').split('/');
    slug = parts[parts.length - 1] || '';

    try {
      // Fetch all products and find by ID
      const res = await fetch(`/api/v1/search?q=*`);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = await res.json();
      const groups = data.groups || [];

      // Try exact ID match first, then name-based slug match
      product = groups.find((g: any) => g.equivalence_group_id === slug)
        || groups.find((g: any) => g.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').includes(slug))
        || null;

      if (!product) {
        error = 'Product not found';
      }
    } catch (e: any) {
      error = e.message || 'Failed to load product';
    } finally {
      loading = false;
    }
  });
</script>

<div class="product-page">
  {#if loading}
    <div class="loading">
      <div class="skeleton-title"></div>
      <div class="skeleton-price"></div>
      <div class="skeleton-grid">
        {#each Array(4) as _}
          <div class="skeleton-card"></div>
        {/each}
      </div>
    </div>
  {:else if error}
    <div class="error-state">
      <h2>Product not found</h2>
      <p>{error}</p>
      <a href="/search" class="back-link">← Back to search</a>
    </div>
  {:else if product}
    <nav class="breadcrumb">
      <a href="/">Home</a> / <a href="/search">Products</a> / <span>{product.name}</span>
    </nav>

    <header class="product-header">
      <div class="header-content">
        {#if product.image_url}
          <img src={product.image_url} alt={product.name} class="product-img" />
        {:else}
          <div class="product-img-placeholder">🛒</div>
        {/if}
        <div>
          <div class="category">{product.category_path?.replace('.', ' › ') || ''}</div>
          <h1>{product.name}</h1>
          <div class="price-range">
            {formatPrice(product.price_range.min_cents)}
            {#if product.price_range.max_cents > product.price_range.min_cents}
              – {formatPrice(product.price_range.max_cents)}
            {/if}
          </div>
          <div class="badges">
            {#if product.snap_eligible}
              <span class="badge snap">SNAP Eligible</span>
            {/if}
            {#each product.dietary_tags || [] as tag}
              <span class="badge dietary">{tag}</span>
            {/each}
          </div>
        </div>
      </div>
    </header>

    <section class="info-section">
      <h2>Price Comparison</h2>
      <p class="subtitle">Cheapest price: <strong>{formatPrice(product.price_range.min_cents)}</strong> ·
        Most expensive: <strong>{formatPrice(product.price_range.max_cents)}</strong> ·
        You save <strong>{formatPrice(product.price_range.max_cents - product.price_range.min_cents)}</strong> by shopping smart
      </p>
    </section>

    <div class="cta-row">
      <a href="/search?q={encodeURIComponent(product.name)}" class="btn">Find similar products</a>
      <a href="/stores" class="btn-outline">Browse all stores</a>
    </div>
  {/if}
</div>

<style>
  .product-page {
    max-width: 900px;
    margin: 0 auto;
    padding: 24px 16px;
  }

  .breadcrumb {
    font-size: 12px;
    font-family: var(--sans);
    color: var(--ink-50);
    margin-bottom: 24px;
  }
  .breadcrumb a {
    color: var(--ink-50);
    text-decoration: none;
  }
  .breadcrumb a:hover {
    color: var(--teal);
  }
  .breadcrumb span {
    color: var(--ink);
  }

  .product-header {
    margin-bottom: 32px;
  }
  .header-content {
    display: flex;
    gap: 24px;
    align-items: flex-start;
  }
  .product-img {
    width: 200px;
    height: 200px;
    object-fit: contain;
    background: var(--ink-04);
    border-radius: 12px;
    border: 1px solid var(--ink-08);
  }
  .product-img-placeholder {
    width: 200px;
    height: 200px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 64px;
    background: var(--ink-04);
    border-radius: 12px;
    border: 1px solid var(--ink-08);
    opacity: 0.3;
  }

  .category {
    font-size: 12px;
    font-family: var(--sans);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-50);
    margin-bottom: 8px;
  }

  h1 {
    font-size: 28px;
    font-family: var(--serif);
    font-weight: 400;
    color: var(--ink);
    margin: 0 0 12px;
  }

  .price-range {
    font-size: 32px;
    font-weight: 700;
    font-family: var(--mono);
    color: var(--teal);
    margin-bottom: 16px;
  }

  .badges {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .badge {
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 11px;
    font-family: var(--sans);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .badge.snap {
    background: var(--green);
    color: #fff;
  }
  .badge.dietary {
    background: var(--ink-04);
    color: var(--ink-50);
    border: 1px solid var(--ink-08);
  }

  .info-section {
    background: #fff;
    border: 1px solid var(--ink-08);
    border-radius: 12px;
    padding: 24px;
    margin-bottom: 24px;
  }
  .info-section h2 {
    font-size: 18px;
    font-family: var(--serif);
    font-weight: 400;
    color: var(--ink);
    margin: 0 0 8px;
  }
  .subtitle {
    font-size: 14px;
    font-family: var(--sans);
    color: var(--ink-50);
    margin: 0;
  }
  .subtitle strong {
    color: var(--ink);
  }

  .cta-row {
    display: flex;
    gap: 12px;
    margin-top: 24px;
  }
  .btn {
    display: inline-block;
    padding: 12px 24px;
    background: var(--teal);
    color: #fff;
    font-family: var(--sans);
    font-weight: 600;
    font-size: 14px;
    border-radius: 8px;
    text-decoration: none;
  }
  .btn:hover {
    opacity: 0.9;
  }
  .btn-outline {
    display: inline-block;
    padding: 12px 24px;
    border: 1px solid var(--ink-08);
    color: var(--ink);
    font-family: var(--sans);
    font-weight: 600;
    font-size: 14px;
    border-radius: 8px;
    text-decoration: none;
  }
  .btn-outline:hover {
    border-color: var(--teal);
    color: var(--teal);
  }

  .loading {
    padding: 40px 0;
  }
  .skeleton-title {
    height: 32px;
    width: 60%;
    background: var(--ink-04);
    border-radius: 8px;
    margin-bottom: 16px;
  }
  .skeleton-price {
    height: 40px;
    width: 30%;
    background: var(--ink-04);
    border-radius: 8px;
    margin-bottom: 32px;
  }
  .skeleton-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 16px;
  }
  .skeleton-card {
    height: 120px;
    background: var(--ink-04);
    border-radius: 12px;
  }

  .error-state {
    text-align: center;
    padding: 60px 20px;
    font-family: var(--sans);
    color: var(--ink-50);
  }
  .error-state h2 {
    font-family: var(--serif);
    color: var(--ink);
    margin-bottom: 8px;
  }
  .back-link {
    display: inline-block;
    margin-top: 16px;
    color: var(--teal);
    text-decoration: none;
  }

  @media (max-width: 640px) {
    .header-content {
      flex-direction: column;
      align-items: center;
      text-align: center;
    }
    .badges {
      justify-content: center;
    }
    .cta-row {
      flex-direction: column;
    }
  }
</style>
