<script lang="ts">
  import { onMount } from 'svelte';

  let slug = '';
  let product: any = null;
  let nutrition: any = null;
  let ingredients: any = null;
  let loading = true;
  let error: string | null = null;

  function formatPrice(cents: number): string {
    return `$${(cents / 100).toFixed(2)}`;
  }

  onMount(async () => {
    const parts = window.location.pathname.replace(/\/$/, '').split('/');
    slug = parts[parts.length - 1] || '';

    try {
      // Strategy 1: Search by equivalence_group_id filter
      let res = await fetch(`/api/v1/search?q=*&limit=200&filter=equivalence_group_id="${slug}"`);
      if (res.ok) {
        const data = await res.json();
        product = (data.groups || []).find((g: any) => g.equivalence_group_id === slug) || null;
      }

      // Strategy 2: Search by name derived from slug
      if (!product) {
        let searchQuery = slug.replace(/-/g, ' ');
        if (slug.startsWith('kr-')) searchQuery = slug.replace('kr-', '').replace(/^0+/, '');
        res = await fetch(`/api/v1/search?q=${encodeURIComponent(searchQuery)}&limit=50`);
        if (res.ok) {
          const data = await res.json();
          const groups = data.groups || [];
          product = groups.find((g: any) => g.equivalence_group_id === slug)
            || groups.find((g: any) => {
              const s = g.name.toLowerCase().replace(/[^a-z0-9]+/g, '-');
              return s.includes(slug.substring(0, 15)) || slug.includes(s.substring(0, 15));
            }) || null;
        }
      }

      // Strategy 3: Wildcard search (last resort)
      if (!product) {
        res = await fetch(`/api/v1/search?q=*&limit=200`);
        if (res.ok) {
          const data = await res.json();
          product = (data.groups || []).find((g: any) => g.equivalence_group_id === slug) || null;
        }
      }

      if (!product) {
        error = 'Product not found';
      } else {
        // Fetch nutrition + ingredients — try multiple ID strategies
        const pid = product.equivalence_group_id;
        const upc = pid.replace(/^kr-/, ''); // kr-0001111040101 → 0001111040101
        const numId = pid.replace(/\D/g, '').substring(0, 6) || '1';

        // Strategy 1: Try UPC-based product lookup
        let productId = numId;
        try {
          const prodRes = await fetch(`/api/v1/products/search?q=${encodeURIComponent(product.name)}&limit=1`);
          if (prodRes.ok) {
            const prodData = await prodRes.json();
            if (prodData.length > 0) productId = prodData[0].id;
          }
        } catch(e) {}

        // Strategy 2: Try multiple IDs for nutrition
        const tryIds = [productId, numId, upc.substring(0, 6)].filter(Boolean);
        for (const tryId of tryIds) {
          if (nutrition) break;
          const [nutrRes, ingrRes] = await Promise.all([
            fetch(`/api/v1/products/${tryId}/nutrition`).catch(() => null),
            fetch(`/api/v1/products/${tryId}/ingredients`).catch(() => null),
          ]);
          if (nutrRes?.ok) {
            const n = await nutrRes.json();
            if (n?.macros?.calories > 0) nutrition = n;
          }
          if (ingrRes?.ok) {
            const ing = await ingrRes.json();
            if (ing?.ingredients_text && ing.ingredients_text.length > 5 && ing.ingredients_text !== 'See product label.') {
              ingredients = ing;
            }
          }
        }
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
    </div>
  {:else if error}
    <div class="error-state">
      <h2>Product not found</h2>
      <p>{error}</p>
      <a href="/search" class="back-link">Back to search</a>
    </div>
  {:else if product}
    <nav class="breadcrumb">
      <a href="/">Home</a> / <a href="/search">Products</a> / <span>{product.name}</span>
    </nav>

    <!-- PRODUCT HEADER -->
    <header class="product-header">
      <div class="header-content">
        {#if product.image_url}
          <img src={product.image_url} alt={product.name} class="product-img" />
        {:else}
          <div class="product-img-placeholder"></div>
        {/if}
        <div class="header-info">
          <div class="category-tag">{product.category_path?.replace(/\./g, ' > ') || 'Grocery'}</div>
          <h1>{product.name}</h1>
          {#if product.brand}<p class="brand">by {product.brand}</p>{/if}
          <div class="price-range">
            {formatPrice(product.price_range?.min_cents || 0)}
            {#if (product.price_range?.max_cents || 0) > (product.price_range?.min_cents || 0)}
              <span class="price-dash">–</span> {formatPrice(product.price_range.max_cents)}
            {/if}
          </div>
          <div class="badges">
            {#if product.snap_eligible}
              <span class="badge snap">SNAP</span>
            {/if}
            {#each product.dietary_tags || [] as tag}
              <span class="badge tag">{tag}</span>
            {/each}
          </div>
        </div>
      </div>
    </header>

    <!-- STORE PRICE COMPARISON -->
    {#if product.store_breakdown?.length > 0}
      <section class="section">
        <h2>Price at each store</h2>
        <p class="section-sub">
          Save <strong>{formatPrice((product.price_range?.max_cents || 0) - (product.price_range?.min_cents || 0))}</strong> by choosing the cheapest store
        </p>
        <div class="store-grid">
          {#each product.store_breakdown.sort((a, b) => a.price_cents - b.price_cents) as store, i}
            <div class="store-row" class:cheapest={i === 0}>
              <div class="store-name">
                {store.store_name}
                {#if i === 0}<span class="cheapest-badge">CHEAPEST</span>{/if}
                {#if store.on_sale}<span class="sale-badge">SALE</span>{/if}
              </div>
              <div class="store-price">{formatPrice(store.price_cents)}</div>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <!-- NUTRITION FACTS -->
    {#if nutrition?.macros?.calories > 0}
      <section class="section">
        <h2>Nutrition Facts</h2>
        {#if nutrition.serving_size?.text}
          <p class="section-sub">Serving size: {nutrition.serving_size.text}</p>
        {/if}
        <div class="nutrition-grid">
          <div class="nutr-item nutr-big">
            <span class="nutr-val">{nutrition.macros.calories}</span>
            <span class="nutr-label">Calories</span>
          </div>
          <div class="nutr-item">
            <span class="nutr-val">{nutrition.macros.total_fat_g || 0}g</span>
            <span class="nutr-label">Total Fat</span>
          </div>
          <div class="nutr-item">
            <span class="nutr-val">{nutrition.macros.sodium_mg || 0}mg</span>
            <span class="nutr-label">Sodium</span>
          </div>
          <div class="nutr-item">
            <span class="nutr-val">{nutrition.macros.total_carbs_g || 0}g</span>
            <span class="nutr-label">Total Carbs</span>
          </div>
          <div class="nutr-item">
            <span class="nutr-val">{nutrition.macros.fiber_g || 0}g</span>
            <span class="nutr-label">Fiber</span>
          </div>
          <div class="nutr-item">
            <span class="nutr-val">{nutrition.macros.sugar_g || 0}g</span>
            <span class="nutr-label">Sugars</span>
          </div>
          <div class="nutr-item nutr-big">
            <span class="nutr-val">{nutrition.macros.protein_g || 0}g</span>
            <span class="nutr-label">Protein</span>
          </div>
        </div>
      </section>
    {/if}

    <!-- INGREDIENTS -->
    {#if ingredients?.ingredients_text && ingredients.ingredients_text.length > 10 && ingredients.ingredients_text !== 'See product label.'}
      <section class="section">
        <h2>Ingredients</h2>
        <p class="ingredients-text">{ingredients.ingredients_text}</p>
        {#if ingredients.allergens?.length > 0}
          <div class="allergens">
            <strong>Contains:</strong>
            {#each ingredients.allergens as allergen}
              <span class="allergen-tag">{allergen}</span>
            {/each}
          </div>
        {/if}
      </section>
    {/if}

    <!-- CTA -->
    <div class="cta-row">
      <a href="/search?q={encodeURIComponent(product.name)}" class="btn">Find similar products</a>
      <a href="/recipe" class="btn-outline">Use in recipe</a>
    </div>
  {/if}
</div>

<style>
  .product-page { max-width: 900px; margin: 0 auto; padding: 24px 16px; }
  .breadcrumb { font-size: 12px; font-family: var(--sans); color: var(--ink-50); margin-bottom: 24px; }
  .breadcrumb a { color: var(--ink-50); text-decoration: none; }
  .breadcrumb a:hover { color: var(--teal); }
  .breadcrumb span { color: var(--ink); }

  .product-header { margin-bottom: 32px; }
  .header-content { display: flex; gap: 24px; align-items: flex-start; }
  .product-img { width: 240px; height: 240px; object-fit: contain; background: #fff; border-radius: 12px; border: 1px solid var(--ink-08); }
  .product-img-placeholder { width: 240px; height: 240px; background: var(--ink-04); border-radius: 12px; }
  .header-info { flex: 1; }
  .category-tag { font-family: var(--sans); font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-30); margin-bottom: 8px; }
  h1 { font-family: var(--serif); font-size: 28px; font-weight: 400; color: var(--ink); margin: 0 0 4px; line-height: 1.2; }
  .brand { font-family: var(--sans); font-size: 14px; color: var(--ink-50); margin: 0 0 12px; }
  .price-range { font-family: var(--mono); font-size: 32px; font-weight: 800; color: var(--green); margin-bottom: 12px; }
  .price-dash { color: var(--ink-30); margin: 0 4px; font-weight: 400; }
  .badges { display: flex; gap: 6px; flex-wrap: wrap; }
  .badge { font-family: var(--sans); font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 3px; text-transform: uppercase; letter-spacing: 0.04em; }
  .badge.snap { background: var(--green); color: #fff; }
  .badge.tag { background: var(--teal-light); color: var(--teal); }

  .section { background: #fff; border: 1px solid var(--ink-08); border-radius: 8px; padding: 24px; margin-bottom: 20px; }
  .section h2 { font-family: var(--serif); font-size: 20px; font-weight: 400; color: var(--ink); margin: 0 0 4px; }
  .section-sub { font-family: var(--sans); font-size: 13px; color: var(--ink-50); margin: 0 0 16px; }

  .store-grid { display: flex; flex-direction: column; gap: 0; }
  .store-row { display: flex; justify-content: space-between; align-items: center; padding: 12px 16px; border-bottom: 1px solid var(--ink-08); }
  .store-row:last-child { border-bottom: none; }
  .store-row.cheapest { background: var(--green-light); border-radius: 6px; margin-bottom: 4px; }
  .store-name { font-family: var(--sans); font-size: 15px; color: var(--ink); display: flex; align-items: center; gap: 8px; }
  .cheapest-badge { font-size: 10px; font-weight: 700; background: var(--green); color: #fff; padding: 2px 6px; border-radius: 3px; text-transform: uppercase; letter-spacing: 0.04em; }
  .sale-badge { font-size: 10px; font-weight: 700; background: var(--red); color: #fff; padding: 2px 6px; border-radius: 3px; text-transform: uppercase; }
  .store-price { font-family: var(--mono); font-size: 18px; font-weight: 700; color: var(--ink); }
  .store-row.cheapest .store-price { color: var(--green); }

  .nutrition-grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; }
  .nutr-item { text-align: center; padding: 12px 8px; background: var(--ink-04); border-radius: 6px; }
  .nutr-item.nutr-big { background: var(--teal-light); }
  .nutr-val { display: block; font-family: var(--mono); font-size: 20px; font-weight: 700; color: var(--ink); }
  .nutr-label { display: block; font-family: var(--sans); font-size: 11px; color: var(--ink-50); text-transform: uppercase; letter-spacing: 0.04em; margin-top: 4px; }

  .ingredients-text { font-family: var(--sans); font-size: 14px; color: var(--ink-75); line-height: 1.6; }
  .allergens { margin-top: 12px; font-family: var(--sans); font-size: 13px; }
  .allergen-tag { display: inline-block; background: var(--red-light); color: var(--red); padding: 2px 8px; border-radius: 3px; margin: 2px 4px; font-weight: 600; font-size: 12px; }

  .cta-row { display: flex; gap: 12px; margin-top: 24px; }
  .btn { padding: 12px 24px; background: var(--teal); color: #fff; font-family: var(--sans); font-size: 14px; font-weight: 600; border-radius: 6px; text-decoration: none; }
  .btn:hover { background: var(--teal-dark); }
  .btn-outline { padding: 12px 24px; background: transparent; color: var(--teal); font-family: var(--sans); font-size: 14px; font-weight: 600; border: 2px solid var(--teal); border-radius: 6px; text-decoration: none; }

  .loading { padding: 60px 0; }
  .skeleton-title { width: 60%; height: 32px; background: var(--ink-08); border-radius: 4px; margin-bottom: 16px; }
  .skeleton-price { width: 30%; height: 40px; background: var(--ink-08); border-radius: 4px; }
  .error-state { text-align: center; padding: 60px 0; }
  .error-state h2 { font-family: var(--serif); color: var(--ink); }
  .back-link { color: var(--teal); text-decoration: none; font-family: var(--sans); }

  @media (max-width: 600px) {
    .header-content { flex-direction: column; }
    .product-img { width: 100%; height: auto; max-height: 300px; }
    .nutrition-grid { grid-template-columns: repeat(2, 1fr); }
    .price-range { font-size: 24px; }
    h1 { font-size: 22px; }
  }
</style>
