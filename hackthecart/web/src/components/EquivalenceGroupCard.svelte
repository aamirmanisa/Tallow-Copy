<!--
  EquivalenceGroupCard — the central SERP primitive (W4-T1).

  Represents ONE equivalence group (e.g. "Large White Eggs, 12ct")
  across all 12 Houston stores. Shows:
  - Name + brand count
  - Cheapest store + distance
  - Price-per-unit + price-per-g-protein
  - SNAP badge
  - Trending delta (7d)
  - Aisle location if known
  - First 4 store chips with +N overflow
  - Freshness indicator with optional "prime this" action

  Matches the `GroupResult` response shape from `routes::search::search`
  (hackthecart/api/src/routes/search.rs).
-->
<script lang="ts">
  import { t, formatRelativeTime, type Locale } from '../lib/i18n';

  interface PriceRange {
    min_cents: number;
    max_cents: number;
  }

  interface StoreBreakdown {
    store_id: string;
    store_name: string;
    price_cents: number;
    on_sale: boolean;
  }

  interface AisleLocation {
    store_id: string;
    aisle: string;
    note?: string;
  }

  interface Props {
    equivalence_group_id: string;
    name: string;
    category_path?: string;
    brand_count: number;
    price_range: PriceRange;
    price_per_unit_cents?: number | null;
    unit_label?: string;
    price_per_g_protein_cents?: number | null;
    snap_eligible: boolean;
    /** State codes where this product is SNAP-restricted (e.g., ['TX'] for SB 379 candy/drinks). */
    snap_restricted_states?: string[];
    dietary_tags?: string[];
    image_url?: string | null;
    store_breakdown: StoreBreakdown[];
    cheapest_distance_mi?: number | null;
    trending_delta_7d?: number | null;
    aisle_location?: AisleLocation | null;
    /** Minutes since last price observation. */
    minutes_since_update?: number;
    /** Whether tapping the freshness badge fires `onprime`. */
    primable?: boolean;
    locale?: Locale;
    onprime?: (id: string) => void;
    onclick_drill?: (id: string) => void;
  }

  let {
    equivalence_group_id,
    name,
    brand_count,
    price_range,
    price_per_unit_cents,
    unit_label = 'unit',
    price_per_g_protein_cents,
    snap_eligible,
    snap_restricted_states = [],
    image_url,
    store_breakdown,
    cheapest_distance_mi,
    trending_delta_7d,
    aisle_location,
    minutes_since_update,
    primable = true,
    locale = 'en',
    onprime,
    onclick_drill,
  }: Props = $props();

  const visible_stores = $derived(store_breakdown.slice(0, 4));
  const overflow_count = $derived(Math.max(0, store_breakdown.length - 4));
  const cheapest = $derived(
    store_breakdown.length > 0 ? store_breakdown[0] : null,
  );
  const min_price_str = $derived(formatCents(price_range.min_cents));
  const per_unit_str = $derived(
    price_per_unit_cents != null ? formatCents(price_per_unit_cents) : null,
  );
  const per_g_protein_str = $derived(
    price_per_g_protein_cents != null
      ? formatCents(price_per_g_protein_cents)
      : null,
  );
  const freshness_text = $derived(
    minutes_since_update != null ? formatRelativeTime(minutes_since_update, locale) : '',
  );
  const trending_class = $derived(
    trending_delta_7d == null
      ? ''
      : trending_delta_7d < -5
      ? 'trending-down'
      : trending_delta_7d > 5
      ? 'trending-up'
      : '',
  );

  function formatCents(cents: number): string {
    return `$${(cents / 100).toFixed(2)}`;
  }

  function handleDrill() {
    onclick_drill?.(equivalence_group_id);
  }

  function handlePrime(event: MouseEvent) {
    event.stopPropagation();
    onprime?.(equivalence_group_id);
  }
</script>

<article
  class="eg-card"
  onclick={handleDrill}
  onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && handleDrill()}
  role="button"
  tabindex="0"
  aria-label={name}
>
  <div class="eg-card-header">
    {#if image_url}
      <img class="eg-thumb" src={image_url} alt={name} loading="lazy" />
    {:else}
      <div class="eg-thumb eg-thumb-placeholder" aria-hidden="true"></div>
    {/if}
    <div class="eg-title-block">
      <h3 class="eg-name">{name}</h3>
      <p class="eg-brand-count">
        {brand_count}
        {t('card.brands', locale)}
      </p>
    </div>
  </div>

  <div class="eg-price-block">
    <span class="eg-price-from">
      {t('card.cheapest_at', locale)}
      <strong>{cheapest?.store_name ?? '—'}</strong>
      {#if cheapest_distance_mi != null}
        <span class="eg-distance">({cheapest_distance_mi.toFixed(1)}mi)</span>
      {/if}
    </span>
    <span class="eg-price-value">{min_price_str}</span>
  </div>

  <div class="eg-econ-block">
    {#if per_unit_str}
      <span class="eg-econ">{per_unit_str} <span class="eg-econ-unit">/ {unit_label}</span></span>
    {/if}
    {#if per_g_protein_str}
      <span class="eg-econ">{per_g_protein_str} {t('card.per_g_protein', locale)}</span>
    {/if}
  </div>

  <div class="eg-badge-row">
    {#if snap_eligible && snap_restricted_states.length === 0}
      <span class="eg-badge eg-badge-snap">{t('card.snap', locale)}</span>
    {:else if snap_eligible && snap_restricted_states.includes('TX')}
      <span class="eg-badge eg-badge-snap-restricted" title="Texas SB 379: candy and sweetened drinks are not EBT-eligible in TX effective April 1, 2026">Not EBT in TX</span>
    {:else if snap_eligible}
      <span class="eg-badge eg-badge-snap">{t('card.snap', locale)}</span>
    {/if}
    {#if trending_delta_7d != null}
      <span class="eg-badge {trending_class}">
        {trending_delta_7d > 0 ? '+' : ''}{trending_delta_7d.toFixed(1)}%
      </span>
    {/if}
  </div>

  {#if aisle_location}
    <p class="eg-aisle">
      {t('card.aisle_location', locale, { aisle: aisle_location.aisle, note: aisle_location.note ?? '' })}
    </p>
  {/if}

  <ul class="eg-store-chips">
    {#each visible_stores as store (store.store_id)}
      <li class="eg-chip" class:on-sale={store.on_sale}>
        <span class="eg-chip-name">{store.store_name}</span>
        <span class="eg-chip-price">{formatCents(store.price_cents)}</span>
      </li>
    {/each}
    {#if overflow_count > 0}
      <li class="eg-chip eg-chip-overflow">+{overflow_count}</li>
    {/if}
  </ul>

  {#if minutes_since_update != null}
    <div class="eg-freshness">
      <span>{freshness_text}</span>
      {#if primable && minutes_since_update > 60}
        <button
          type="button"
          class="eg-prime-btn"
          onclick={handlePrime}
          aria-label={t('card.prime_this', locale)}
        >
          {t('card.prime_this', locale)}
        </button>
      {/if}
    </div>
  {/if}
</article>

<style>
  .eg-card {
    display: block;
    background: #ffffff;
    border: 1px solid #e2e8f0;
    border-radius: 12px;
    padding: 1rem;
    margin-bottom: 0.75rem;
    cursor: pointer;
    transition: box-shadow 0.15s ease, border-color 0.15s ease;
    text-align: left;
  }
  .eg-card:hover, .eg-card:focus-visible {
    border-color: #0369a1;
    box-shadow: 0 2px 8px rgba(3, 105, 161, 0.08);
    outline: none;
  }
  .eg-card-header {
    display: flex;
    gap: 0.75rem;
    align-items: flex-start;
  }
  .eg-thumb {
    width: 56px;
    height: 56px;
    border-radius: 8px;
    object-fit: cover;
    background: #f1f5f9;
    flex-shrink: 0;
  }
  .eg-thumb-placeholder {
    background: linear-gradient(135deg, #e2e8f0 0%, #cbd5e1 100%);
  }
  .eg-title-block {
    flex: 1;
    min-width: 0;
  }
  .eg-name {
    font-size: 1rem;
    font-weight: 600;
    color: #0f172a;
    margin: 0;
    line-height: 1.3;
  }
  .eg-brand-count {
    font-size: 0.8125rem;
    color: #64748b;
    margin: 0.125rem 0 0 0;
  }
  .eg-price-block {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-top: 0.75rem;
    gap: 0.5rem;
  }
  .eg-price-from {
    font-size: 0.875rem;
    color: #334155;
  }
  .eg-distance {
    color: #94a3b8;
    margin-left: 0.25rem;
  }
  .eg-price-value {
    font-size: 1.5rem;
    font-weight: 700;
    color: #0f172a;
  }
  .eg-econ-block {
    display: flex;
    gap: 1rem;
    flex-wrap: wrap;
    font-size: 0.75rem;
    color: #475569;
    margin-top: 0.25rem;
  }
  .eg-econ-unit {
    color: #94a3b8;
  }
  .eg-badge-row {
    display: flex;
    gap: 0.375rem;
    margin-top: 0.5rem;
    flex-wrap: wrap;
  }
  .eg-badge {
    display: inline-flex;
    align-items: center;
    padding: 0.125rem 0.5rem;
    font-size: 0.6875rem;
    font-weight: 600;
    border-radius: 9999px;
    background: #e2e8f0;
    color: #334155;
    letter-spacing: 0.02em;
  }
  .eg-badge-snap {
    background: #dcfce7;
    color: #166534;
  }
  .eg-badge-snap-restricted {
    background: #fef3c7;
    color: #92400e;
    cursor: help;
  }
  .eg-badge.trending-down {
    background: #dcfce7;
    color: #166534;
  }
  .eg-badge.trending-up {
    background: #fef3c7;
    color: #92400e;
  }
  .eg-aisle {
    font-size: 0.75rem;
    color: #64748b;
    margin: 0.5rem 0 0 0;
  }
  .eg-store-chips {
    display: flex;
    gap: 0.375rem;
    margin: 0.625rem 0 0 0;
    padding: 0;
    list-style: none;
    flex-wrap: wrap;
  }
  .eg-chip {
    display: flex;
    flex-direction: column;
    padding: 0.375rem 0.625rem;
    background: #f8fafc;
    border: 1px solid #e2e8f0;
    border-radius: 6px;
    font-size: 0.75rem;
    min-width: 3.5rem;
  }
  .eg-chip.on-sale {
    background: #fef3c7;
    border-color: #fde68a;
  }
  .eg-chip-name {
    color: #475569;
    font-size: 0.6875rem;
  }
  .eg-chip-price {
    color: #0f172a;
    font-weight: 600;
  }
  .eg-chip-overflow {
    justify-content: center;
    align-items: center;
    color: #64748b;
    font-weight: 500;
  }
  .eg-freshness {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 0.625rem;
    font-size: 0.75rem;
    color: #94a3b8;
  }
  .eg-prime-btn {
    background: transparent;
    border: 1px solid #0369a1;
    color: #0369a1;
    padding: 0.25rem 0.625rem;
    border-radius: 4px;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .eg-prime-btn:hover {
    background: #0369a1;
    color: #fff;
  }
  @media (prefers-color-scheme: dark) {
    .eg-card {
      background: #0f172a;
      border-color: #1e293b;
    }
    .eg-card:hover, .eg-card:focus-visible {
      border-color: #38bdf8;
    }
    .eg-name { color: #f1f5f9; }
    .eg-brand-count, .eg-price-from { color: #94a3b8; }
    .eg-price-value { color: #f1f5f9; }
    .eg-econ-block { color: #cbd5e1; }
    .eg-badge { background: #1e293b; color: #cbd5e1; }
    .eg-badge-snap { background: #064e3b; color: #6ee7b7; }
    .eg-badge.trending-down { background: #064e3b; color: #6ee7b7; }
    .eg-badge.trending-up { background: #78350f; color: #fcd34d; }
    .eg-chip { background: #1e293b; border-color: #334155; }
    .eg-chip-name { color: #94a3b8; }
    .eg-chip-price { color: #f1f5f9; }
    .eg-chip.on-sale { background: #78350f; border-color: #92400e; }
  }
</style>
