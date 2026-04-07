<script lang="ts">
  import StoreMultiSelect from './filters/StoreMultiSelect.svelte';
  import BrandMultiSelect from './filters/BrandMultiSelect.svelte';
  import PriceRangeSlider from './filters/PriceRangeSlider.svelte';
  import DistanceSelector from './filters/DistanceSelector.svelte';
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
    dietary: Record<string, boolean>;
    exclude_allergens: string[];
    pack_type: string;
    programs: Record<string, boolean>;
    nutrition: Record<string, any>;
  }

  interface Props {
    open: boolean;
    state: FilterState;
    facets: Record<string, Record<string, number>>;
    resultCount: number;
    onclose: () => void;
    onchange: (state: FilterState) => void;
    onclear: () => void;
    onapply: () => void;
  }

  let {
    open = $bindable(false),
    state = $bindable(),
    facets,
    resultCount,
    onclose,
    onchange,
    onclear,
    onapply
  }: Props = $props();

  let sheetElement: HTMLDivElement;

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) onclose();
  }

  function notify() {
    onchange(state);
  }
</script>

{#if open}
  <div
    class="backdrop"
    onclick={handleBackdropClick}
    role="dialog"
    aria-modal="true"
    aria-label="Filters"
  >
    <div class="sheet" bind:this={sheetElement}>
      <div class="sheet-handle"></div>

      <header>
        <button class="close-btn" onclick={onclose} aria-label="Close filters">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <line x1="6" y1="6" x2="18" y2="18" />
            <line x1="18" y1="6" x2="6" y2="18" />
          </svg>
        </button>
        <h2>Filters</h2>
        <button class="clear-btn" onclick={onclear}>Clear</button>
      </header>

      <div class="sheet-body">
        <section class="section quick">
          <label class="row-toggle">
            <span>On Sale</span>
            <input type="checkbox" bind:checked={state.on_sale} onchange={notify} />
          </label>
          <label class="row-toggle">
            <span>In Stock Only</span>
            <input type="checkbox" bind:checked={state.in_stock} onchange={notify} />
          </label>
        </section>

        <section class="section">
          <h3>Distance</h3>
          <DistanceSelector bind:zip={state.zip} bind:radius={state.radius_mi} onchange={notify} />
        </section>

        <section class="section">
          <h3>Stores</h3>
          <StoreMultiSelect
            bind:selected={state.stores}
            facets={facets.available_chains ?? {}}
            onchange={notify}
          />
        </section>

        <section class="section">
          <h3>Price Range</h3>
          <PriceRangeSlider
            bind:min={state.min_price}
            bind:max={state.max_price}
            onchange={notify}
          />
        </section>

        <section class="section">
          <h3>Brand</h3>
          <BrandMultiSelect
            bind:selected={state.brands}
            facets={facets.brand ?? {}}
            onchange={notify}
          />
        </section>

        <section class="section">
          <h3>Dietary</h3>
          <DietaryChips bind:state={state.dietary} onchange={notify} />
        </section>

        <section class="section">
          <h3>Exclude Allergens</h3>
          <AllergenExclude bind:excluded={state.exclude_allergens} onchange={notify} />
        </section>

        <section class="section">
          <h3>Pack Size</h3>
          <PackTypeToggle bind:value={state.pack_type} onchange={notify} />
        </section>

        <section class="section">
          <h3>Programs</h3>
          <ProgramFilters bind:state={state.programs} onchange={notify} />
        </section>

        <section class="section">
          <h3>Nutrition</h3>
          <NutritionSliders bind:state={state.nutrition} onchange={notify} />
        </section>
      </div>

      <footer class="sheet-footer">
        <button class="apply-btn" onclick={onapply}>
          Show {resultCount.toLocaleString()} results
        </button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.7);
    backdrop-filter: blur(4px);
    z-index: 200;
    display: flex;
    align-items: flex-end;
    animation: fadeIn 0.2s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .sheet {
    background: var(--bg, #0a0a0b);
    border-top: 1px solid var(--border, #26262d);
    border-top-left-radius: 20px;
    border-top-right-radius: 20px;
    width: 100%;
    max-height: 85vh;
    display: flex;
    flex-direction: column;
    font-family: Inter, sans-serif;
    color: var(--text, #e8e8ec);
    animation: slideUp 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes slideUp {
    from { transform: translateY(100%); }
    to { transform: translateY(0); }
  }

  .sheet-handle {
    width: 40px;
    height: 4px;
    background: var(--border, #26262d);
    border-radius: 999px;
    margin: 12px auto 0;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px;
    border-bottom: 1px solid var(--border);
  }

  h2 {
    font-size: 18px;
    font-weight: 600;
    margin: 0;
  }

  .close-btn, .clear-btn {
    background: transparent;
    border: none;
    color: var(--text);
    cursor: pointer;
    padding: 8px;
  }

  .close-btn svg {
    width: 20px;
    height: 20px;
  }

  .clear-btn {
    color: var(--accent, #38bdf8);
    font-size: 14px;
  }

  .sheet-body {
    overflow-y: auto;
    flex: 1;
    padding: 16px;
    -webkit-overflow-scrolling: touch;
  }

  .section {
    padding: 16px 0;
    border-bottom: 1px solid var(--border);
  }

  .section:last-child {
    border-bottom: none;
  }

  .section.quick {
    padding-top: 0;
  }

  .section h3 {
    font-size: 14px;
    font-weight: 600;
    margin: 0 0 12px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-dim, #8b8b95);
  }

  .row-toggle {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 12px 0;
    cursor: pointer;
  }

  .sheet-footer {
    padding: 16px;
    padding-bottom: calc(16px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--border);
    background: var(--surface, #131316);
  }

  .apply-btn {
    width: 100%;
    background: var(--accent, #38bdf8);
    color: #001825;
    border: none;
    padding: 16px;
    border-radius: 12px;
    font-family: inherit;
    font-size: 16px;
    font-weight: 600;
    cursor: pointer;
  }

  .apply-btn:active {
    transform: scale(0.98);
  }
</style>
