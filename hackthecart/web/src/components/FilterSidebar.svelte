<script lang="ts">
  import StoreMultiSelect from './filters/StoreMultiSelect.svelte';
  import BrandMultiSelect from './filters/BrandMultiSelect.svelte';
  import PriceRangeSlider from './filters/PriceRangeSlider.svelte';
  import DistanceSelector from './filters/DistanceSelector.svelte';
  import CategoryTree from './filters/CategoryTree.svelte';
  import DietaryChips from './filters/DietaryChips.svelte';
  import AllergenExclude from './filters/AllergenExclude.svelte';
  import PackTypeToggle from './filters/PackTypeToggle.svelte';
  import ProgramFilters from './filters/ProgramFilters.svelte';
  import NutritionSliders from './filters/NutritionSliders.svelte';

  interface FilterState {
    stores: string[];
    brands: string[];
    categories: string[];
    min_price: number | null;
    max_price: number | null;
    on_sale: boolean;
    in_stock: boolean;
    radius_mi: number;
    zip: string;
    dietary: {
      vegan: boolean;
      vegetarian: boolean;
      gluten_free: boolean;
      dairy_free: boolean;
      kosher: boolean;
      halal: boolean;
      organic: boolean;
      non_gmo: boolean;
    };
    exclude_allergens: string[];
    pack_type: 'all' | 'single' | 'multi' | 'bulk';
    programs: {
      snap: boolean;
      wic: boolean;
    };
    nutrition: {
      max_calories: number | null;
      min_protein_g: number | null;
      max_sugar_g: number | null;
      max_sodium_mg: number | null;
      nutri_score: string | null;
      max_nova: number | null;
    };
  }

  interface Facets {
    brand: Record<string, number>;
    category: Record<string, number>;
    available_chains: Record<string, number>;
    [key: string]: Record<string, number>;
  }

  interface Props {
    state: FilterState;
    facets: Facets;
    onchange: (state: FilterState) => void;
    onclear: () => void;
  }

  let { state = $bindable(), facets, onchange, onclear }: Props = $props();

  let expandedSections = $state<Set<string>>(new Set([
    'stores', 'price', 'sale', 'dietary'
  ]));

  function toggleSection(key: string) {
    if (expandedSections.has(key)) {
      expandedSections.delete(key);
    } else {
      expandedSections.add(key);
    }
    expandedSections = new Set(expandedSections);
  }

  function notify() {
    onchange(state);
  }
</script>

<aside class="filter-sidebar">
  <header>
    <h2>Filters</h2>
    <button class="clear-btn" onclick={onclear}>Clear all</button>
  </header>

  <section class="quick-toggles">
    <label class="toggle">
      <input type="checkbox" bind:checked={state.on_sale} onchange={notify} />
      <span>On Sale</span>
    </label>
    <label class="toggle">
      <input type="checkbox" bind:checked={state.in_stock} onchange={notify} />
      <span>In Stock Only</span>
    </label>
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('distance')}>
      <span>Distance</span>
      <span class="caret">{expandedSections.has('distance') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('distance')}
      <div class="section-body">
        <DistanceSelector bind:zip={state.zip} bind:radius={state.radius_mi} {onchange} />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('stores')}>
      <span>Stores</span>
      <span class="caret">{expandedSections.has('stores') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('stores')}
      <div class="section-body">
        <StoreMultiSelect
          bind:selected={state.stores}
          facets={facets.available_chains ?? {}}
          {onchange}
        />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('price')}>
      <span>Price Range</span>
      <span class="caret">{expandedSections.has('price') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('price')}
      <div class="section-body">
        <PriceRangeSlider
          bind:min={state.min_price}
          bind:max={state.max_price}
          {onchange}
        />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('category')}>
      <span>Category</span>
      <span class="caret">{expandedSections.has('category') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('category')}
      <div class="section-body">
        <CategoryTree
          bind:selected={state.categories}
          facets={facets.category ?? {}}
          {onchange}
        />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('brand')}>
      <span>Brand</span>
      <span class="caret">{expandedSections.has('brand') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('brand')}
      <div class="section-body">
        <BrandMultiSelect
          bind:selected={state.brands}
          facets={facets.brand ?? {}}
          {onchange}
        />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('dietary')}>
      <span>Dietary</span>
      <span class="caret">{expandedSections.has('dietary') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('dietary')}
      <div class="section-body">
        <DietaryChips bind:state={state.dietary} {onchange} />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('allergens')}>
      <span>Exclude Allergens</span>
      <span class="caret">{expandedSections.has('allergens') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('allergens')}
      <div class="section-body">
        <AllergenExclude bind:excluded={state.exclude_allergens} {onchange} />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('pack')}>
      <span>Pack Size</span>
      <span class="caret">{expandedSections.has('pack') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('pack')}
      <div class="section-body">
        <PackTypeToggle bind:value={state.pack_type} {onchange} />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('programs')}>
      <span>Programs</span>
      <span class="caret">{expandedSections.has('programs') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('programs')}
      <div class="section-body">
        <ProgramFilters bind:state={state.programs} {onchange} />
      </div>
    {/if}
  </section>

  <section class="section">
    <button class="section-header" onclick={() => toggleSection('nutrition')}>
      <span>Nutrition</span>
      <span class="caret">{expandedSections.has('nutrition') ? '▾' : '▸'}</span>
    </button>
    {#if expandedSections.has('nutrition')}
      <div class="section-body">
        <NutritionSliders bind:state={state.nutrition} {onchange} />
      </div>
    {/if}
  </section>
</aside>

<style>
  .filter-sidebar {
    width: 280px;
    background: var(--surface, #131316);
    border: 1px solid var(--border, #26262d);
    border-radius: 12px;
    padding: 16px;
    position: sticky;
    top: 80px;
    max-height: calc(100vh - 100px);
    overflow-y: auto;
    font-family: Inter, sans-serif;
    color: var(--text, #e8e8ec);
    font-feature-settings: 'cv11', 'ss01';
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border);
  }

  h2 {
    font-size: 16px;
    font-weight: 600;
    margin: 0;
  }

  .clear-btn {
    background: transparent;
    border: none;
    color: var(--accent, #38bdf8);
    font-size: 13px;
    cursor: pointer;
    padding: 4px 8px;
  }

  .quick-toggles {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 0;
    margin-bottom: 8px;
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    font-size: 14px;
  }

  .section {
    border-top: 1px solid var(--border);
    padding: 12px 0;
  }

  .section-header {
    width: 100%;
    display: flex;
    justify-content: space-between;
    background: transparent;
    border: none;
    color: var(--text);
    font-size: 14px;
    font-weight: 500;
    padding: 4px 0;
    cursor: pointer;
    text-align: left;
  }

  .caret {
    color: var(--text-dim);
    font-size: 12px;
  }

  .section-body {
    margin-top: 10px;
  }
</style>
