<script lang="ts">
  import { onMount } from 'svelte';

  interface Additive {
    code: string | null;
    name: string | null;
  }

  interface Ingredients {
    product_id: number;
    ingredients_text: string | null;
    allergens: string[] | null;
    dietary_flags: {
      vegan: boolean | null;
      vegetarian: boolean | null;
      gluten_free: boolean | null;
      dairy_free: boolean | null;
      nut_free: boolean | null;
      kosher: boolean | null;
      halal: boolean | null;
    } | null;
    certifications: string[] | null;
    additives: Additive[] | null;
    palm_oil: {
      contains: boolean | null;
      sustainable: boolean | null;
    } | null;
    source: string;
  }

  interface Props {
    productId: number;
  }

  let { productId }: Props = $props();
  let data = $state<Ingredients | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let additivesOpen = $state(false);

  onMount(async () => {
    try {
      const res = await fetch(`/api/v1/products/${productId}/ingredients`);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      data = await res.json();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to load ingredients';
    } finally {
      loading = false;
    }
  });

  const flagLabels: Record<string, string> = {
    vegan: 'Vegan',
    vegetarian: 'Vegetarian',
    gluten_free: 'Gluten Free',
    dairy_free: 'Dairy Free',
    nut_free: 'Nut Free',
    kosher: 'Kosher',
    halal: 'Halal',
  };
</script>

{#if loading}
  <div class="card">
    <div class="skel-line title"></div>
    <div class="skel-line"></div>
    <div class="skel-line"></div>
    <div class="skel-line short"></div>
  </div>
{:else if error}
  <div class="card error">
    <p>Ingredients unavailable</p>
    <small>{error}</small>
  </div>
{:else if data}
  <div class="card">
    <h3 class="heading">Ingredients</h3>

    {#if data.ingredients_text}
      <div class="ingredients-text">{data.ingredients_text}</div>
    {:else}
      <div class="muted">No ingredients text available.</div>
    {/if}

    {#if data.allergens && data.allergens.length > 0}
      <div class="section">
        <div class="section-label">Contains</div>
        <div class="pills">
          {#each data.allergens as allergen}
            <span class="pill allergen">{allergen}</span>
          {/each}
        </div>
      </div>
    {/if}

    {#if data.dietary_flags}
      {@const activeFlags = Object.entries(data.dietary_flags).filter(([, v]) => v === true)}
      {#if activeFlags.length > 0}
        <div class="section">
          <div class="section-label">Dietary</div>
          <div class="pills">
            {#each activeFlags as [key]}
              <span class="pill dietary">✓ {flagLabels[key] ?? key}</span>
            {/each}
          </div>
        </div>
      {/if}
    {/if}

    {#if data.certifications && data.certifications.length > 0}
      <div class="section">
        <div class="section-label">Certifications</div>
        <div class="pills">
          {#each data.certifications as cert}
            <span class="pill cert">{cert}</span>
          {/each}
        </div>
      </div>
    {/if}

    {#if data.palm_oil?.contains}
      <div
        class="palm-oil"
        class:warn={data.palm_oil.sustainable !== true}
        class:ok={data.palm_oil.sustainable === true}
      >
        {#if data.palm_oil.sustainable === true}
          ✓ Contains sustainable palm oil (RSPO certified)
        {:else}
          ⚠ Contains palm oil{data.palm_oil.sustainable === false ? ' (non-sustainable)' : ''}
        {/if}
      </div>
    {/if}

    {#if data.additives && data.additives.length > 0}
      <div class="section">
        <button type="button" class="collapse" onclick={() => (additivesOpen = !additivesOpen)}>
          <span>Additives ({data.additives.length})</span>
          <span class="chev" class:open={additivesOpen}>▸</span>
        </button>
        {#if additivesOpen}
          <ul class="additives-list">
            {#each data.additives as add}
              <li>
                {#if add.code}<span class="ecode">{add.code}</span>{/if}
                {#if add.name}<span>{add.name}</span>{/if}
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}

    <div class="source">Source: {data.source}</div>
  </div>
{/if}

<style>
  .card {
    background: #0a0a0b;
    color: #e5e7eb;
    border: 1px solid rgba(56, 189, 248, 0.15);
    border-radius: 12px;
    padding: 16px 18px;
    font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
    font-size: 14px;
    line-height: 1.5;
    max-width: 520px;
  }

  .heading {
    margin: 0 0 10px;
    font-size: 16px;
    font-weight: 700;
    color: #38bdf8;
    letter-spacing: 0.3px;
    text-transform: uppercase;
  }

  .ingredients-text {
    max-height: 180px;
    overflow-y: auto;
    padding: 10px 12px;
    background: rgba(255, 255, 255, 0.02);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 6px;
    font-size: 13px;
    color: #d1d5db;
    white-space: pre-wrap;
    scrollbar-width: thin;
    scrollbar-color: #38bdf8 transparent;
  }

  .ingredients-text::-webkit-scrollbar { width: 6px; }
  .ingredients-text::-webkit-scrollbar-thumb { background: #38bdf8; border-radius: 3px; }

  .muted { color: #6b7280; font-style: italic; }

  .section { margin-top: 14px; }

  .section-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: #9ca3af;
    margin-bottom: 6px;
  }

  .pills { display: flex; flex-wrap: wrap; gap: 6px; }

  .pill {
    display: inline-block;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
  }

  .pill.allergen {
    background: rgba(239, 68, 68, 0.15);
    color: #fca5a5;
    border: 1px solid rgba(239, 68, 68, 0.4);
  }

  .pill.dietary {
    background: rgba(34, 197, 94, 0.15);
    color: #86efac;
    border: 1px solid rgba(34, 197, 94, 0.4);
  }

  .pill.cert {
    background: rgba(56, 189, 248, 0.12);
    color: #7dd3fc;
    border: 1px solid rgba(56, 189, 248, 0.35);
  }

  .palm-oil {
    margin-top: 14px;
    padding: 8px 12px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 600;
  }

  .palm-oil.warn {
    background: rgba(234, 179, 8, 0.12);
    color: #fde047;
    border: 1px solid rgba(234, 179, 8, 0.4);
  }

  .palm-oil.ok {
    background: rgba(34, 197, 94, 0.12);
    color: #86efac;
    border: 1px solid rgba(34, 197, 94, 0.4);
  }

  .collapse {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 6px;
    color: #e5e7eb;
    padding: 8px 12px;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    text-align: left;
  }

  .collapse:hover { border-color: rgba(56, 189, 248, 0.4); }

  .chev {
    display: inline-block;
    transition: transform 0.15s ease;
    color: #38bdf8;
  }
  .chev.open { transform: rotate(90deg); }

  .additives-list {
    list-style: none;
    padding: 8px 0 0;
    margin: 0;
    font-size: 12px;
  }

  .additives-list li {
    padding: 4px 12px;
    display: flex;
    gap: 8px;
    align-items: baseline;
    color: #d1d5db;
  }

  .ecode {
    font-family: ui-monospace, 'SF Mono', Menlo, monospace;
    font-weight: 700;
    color: #38bdf8;
    min-width: 42px;
  }

  .source {
    margin-top: 14px;
    padding-top: 10px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    font-size: 10px;
    color: #6b7280;
    font-style: italic;
    text-align: right;
  }

  .skel-line {
    height: 14px;
    background: linear-gradient(90deg, #18181b, #27272a, #18181b);
    background-size: 200% 100%;
    animation: skel 1.5s infinite;
    border-radius: 4px;
    margin: 8px 0;
  }
  .skel-line.title { height: 18px; width: 40%; }
  .skel-line.short { width: 60%; }

  @keyframes skel {
    0% { background-position: 200% 0; }
    100% { background-position: -200% 0; }
  }

  .error { color: #9ca3af; text-align: center; padding: 20px; }
</style>
