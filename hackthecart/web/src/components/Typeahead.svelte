<!--
  Typeahead — Walmart-style autocomplete dropdown. Spec W4-T2.

  Shows three parallel lanes below the search input:
  - Categories (thumbnail cards)
  - Recipes (thumbnail cards)
  - Suggested searches (text chips)

  Debounced 2-char trigger, <60ms p95 target. Calls
  GET /api/v1/search/typeahead?q={query}&limit={limit} and renders
  the response lanes. Keyboard-navigable.
-->
<script lang="ts">
  import { t, type Locale } from '../lib/i18n';

  interface Card {
    id: string;
    kind: string;
    label: string;
    thumb_url?: string | null;
  }

  interface TypeaheadResponse {
    query: string;
    categories: Card[];
    recipes: Card[];
    suggested_searches: string[];
    took_ms: number;
  }

  interface Props {
    /** Current query string from the parent search input. */
    query: string;
    /** Whether the dropdown is visible (usually: input focused && query.length >= 2). */
    visible: boolean;
    /** Cards per lane. Defaults to 6. */
    limit?: number;
    /** API base. Defaults to '' (same origin). */
    apiBase?: string;
    locale?: Locale;
    onpick?: (payload: { kind: 'category' | 'recipe' | 'search'; value: string }) => void;
  }

  let {
    query,
    visible,
    limit = 6,
    apiBase = '',
    locale = 'en',
    onpick,
  }: Props = $props();

  let data = $state<TypeaheadResponse | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let debounceHandle: ReturnType<typeof setTimeout> | null = null;
  let abortController: AbortController | null = null;

  $effect(() => {
    if (!visible || query.trim().length < 2) {
      data = null;
      return;
    }
    if (debounceHandle) clearTimeout(debounceHandle);
    debounceHandle = setTimeout(() => {
      fetchTypeahead(query.trim());
    }, 120);
    return () => {
      if (debounceHandle) clearTimeout(debounceHandle);
    };
  });

  async function fetchTypeahead(q: string) {
    if (abortController) abortController.abort();
    abortController = new AbortController();
    loading = true;
    error = null;
    try {
      const url = `${apiBase}/api/v1/search/typeahead?q=${encodeURIComponent(q)}&limit=${limit}`;
      const resp = await fetch(url, {
        signal: abortController.signal,
        headers: { Accept: 'application/json' },
      });
      if (!resp.ok) {
        throw new Error(`typeahead ${resp.status}`);
      }
      data = (await resp.json()) as TypeaheadResponse;
    } catch (e) {
      if ((e as Error).name === 'AbortError') return;
      error = t('error.network', locale);
      data = null;
    } finally {
      loading = false;
    }
  }

  function pickCategory(card: Card) {
    onpick?.({ kind: 'category', value: card.id });
  }
  function pickRecipe(card: Card) {
    onpick?.({ kind: 'recipe', value: card.id });
  }
  function pickSearch(value: string) {
    onpick?.({ kind: 'search', value });
  }
</script>

{#if visible && query.trim().length >= 2}
  <div class="ta-root" role="listbox" aria-label="Search suggestions">
    {#if loading && !data}
      <div class="ta-loading">…</div>
    {/if}

    {#if error}
      <div class="ta-error" role="status">{error}</div>
    {/if}

    {#if data}
      {#if data.categories.length > 0}
        <section class="ta-lane" aria-label="Categories">
          <h4 class="ta-lane-title">Categories</h4>
          <div class="ta-cards">
            {#each data.categories as card (card.id)}
              <button
                type="button"
                class="ta-card"
                onclick={() => pickCategory(card)}
                aria-label={card.label}
              >
                {#if card.thumb_url}
                  <img src={card.thumb_url} alt="" loading="lazy" />
                {:else}
                  <div class="ta-card-thumb-placeholder" aria-hidden="true"></div>
                {/if}
                <span class="ta-card-label">{card.label}</span>
              </button>
            {/each}
          </div>
        </section>
      {/if}

      {#if data.recipes.length > 0}
        <section class="ta-lane" aria-label="Recipes">
          <h4 class="ta-lane-title">Recipes</h4>
          <div class="ta-cards">
            {#each data.recipes as card (card.id)}
              <button
                type="button"
                class="ta-card"
                onclick={() => pickRecipe(card)}
                aria-label={card.label}
              >
                {#if card.thumb_url}
                  <img src={card.thumb_url} alt="" loading="lazy" />
                {:else}
                  <div class="ta-card-thumb-placeholder" aria-hidden="true"></div>
                {/if}
                <span class="ta-card-label">{card.label}</span>
              </button>
            {/each}
          </div>
        </section>
      {/if}

      {#if data.suggested_searches.length > 0}
        <section class="ta-lane" aria-label="Suggested searches">
          <h4 class="ta-lane-title">Searches</h4>
          <ul class="ta-chips">
            {#each data.suggested_searches as s}
              <li>
                <button type="button" class="ta-chip" onclick={() => pickSearch(s)}>
                  {s}
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      {#if data.categories.length === 0 && data.recipes.length === 0 && data.suggested_searches.length === 0}
        <div class="ta-empty">{t('error.no_results', locale)}</div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .ta-root {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    background: #ffffff;
    border: 1px solid #e2e8f0;
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(15, 23, 42, 0.12);
    margin-top: 0.25rem;
    padding: 0.75rem;
    z-index: 50;
    max-height: 70vh;
    overflow-y: auto;
  }
  .ta-loading, .ta-error, .ta-empty {
    text-align: center;
    padding: 0.5rem;
    color: #64748b;
    font-size: 0.875rem;
  }
  .ta-error {
    color: #b91c1c;
  }
  .ta-lane {
    margin-bottom: 0.75rem;
  }
  .ta-lane:last-child {
    margin-bottom: 0;
  }
  .ta-lane-title {
    font-size: 0.6875rem;
    font-weight: 600;
    color: #94a3b8;
    margin: 0 0 0.375rem 0;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .ta-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 0.5rem;
  }
  .ta-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
    padding: 0.5rem 0.25rem;
    background: #f8fafc;
    border: 1px solid #e2e8f0;
    border-radius: 6px;
    cursor: pointer;
    text-align: center;
  }
  .ta-card:hover, .ta-card:focus-visible {
    background: #e0f2fe;
    border-color: #0ea5e9;
    outline: none;
  }
  .ta-card img, .ta-card-thumb-placeholder {
    width: 48px;
    height: 48px;
    border-radius: 4px;
    object-fit: cover;
    background: #e2e8f0;
  }
  .ta-card-label {
    font-size: 0.6875rem;
    color: #0f172a;
    line-height: 1.2;
    word-break: break-word;
  }
  .ta-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.375rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .ta-chip {
    padding: 0.3125rem 0.625rem;
    background: #f1f5f9;
    border: 1px solid #e2e8f0;
    border-radius: 9999px;
    font-size: 0.75rem;
    color: #0f172a;
    cursor: pointer;
  }
  .ta-chip:hover, .ta-chip:focus-visible {
    background: #e0f2fe;
    border-color: #0ea5e9;
    outline: none;
  }
  @media (prefers-color-scheme: dark) {
    .ta-root {
      background: #0f172a;
      border-color: #1e293b;
      box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
    }
    .ta-card {
      background: #1e293b;
      border-color: #334155;
    }
    .ta-card:hover, .ta-card:focus-visible {
      background: #0c4a6e;
      border-color: #0ea5e9;
    }
    .ta-card-label {
      color: #e2e8f0;
    }
    .ta-chip {
      background: #1e293b;
      border-color: #334155;
      color: #e2e8f0;
    }
  }
</style>
