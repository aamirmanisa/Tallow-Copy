<script lang="ts">
  let query = $state("");
  let results = $state<Array<{ slug: string; name: string; price: number; store: string }>>([]);
  let open = $state(false);
  let loading = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function search(q: string) {
    if (q.trim().length < 2) {
      results = [];
      open = false;
      return;
    }
    loading = true;
    try {
      const res = await fetch(`/api/v1/search?q=${encodeURIComponent(q)}`);
      if (res.ok) {
        const data = await res.json() as { groups: Array<{ equivalence_group_id: string; name: string; category_path: string; price_range: { min_cents: number; max_cents: number } }> };
        results = (data.groups || []).map((g) => ({
          slug: g.equivalence_group_id,
          name: g.name,
          price: g.price_range.min_cents / 100,
          store: g.category_path.replace('.', ' › '),
        }));
        open = results.length > 0;
      }
    } catch (e) {
      results = [];
    } finally {
      loading = false;
    }
  }

  function onInput(e: Event) {
    query = (e.target as HTMLInputElement).value;
    clearTimeout(timer);
    timer = setTimeout(() => search(query), 180);
  }

  function onSubmit(e: Event) {
    e.preventDefault();
    if (query.trim()) window.location.href = `/search?q=${encodeURIComponent(query)}`;
  }
</script>

<form onsubmit={onSubmit} class="relative w-full max-w-xl">
  <div class="relative">
    <input
      type="search"
      value={query}
      oninput={onInput}
      placeholder="Search eggs, milk, raspberries..."
      class="w-full h-14 px-5 pr-28 rounded-xl bg-white border border-[var(--ink-08)] text-[var(--ink)] font-[var(--sans)] placeholder:text-[var(--ink-30)] focus:outline-none focus:border-[var(--teal)] transition-colors"
      autocomplete="off"
    />
    <button type="submit" class="absolute right-2 top-2 bottom-2 px-5 rounded-lg bg-[var(--teal)] text-white font-[var(--sans)] font-semibold">
      Search
    </button>
  </div>

  {#if open && results.length > 0}
    <div class="absolute left-0 right-0 mt-2 rounded-xl bg-white border border-[var(--ink-08)] overflow-hidden shadow-lg z-50">
      {#each results as r}
        <a href={`/product/${r.slug}`} class="flex items-center justify-between px-4 py-3 hover:bg-[var(--ink-04)] border-b border-[var(--ink-08)] last:border-0 text-[var(--ink)] no-underline">
          <div>
            <div class="font-[var(--serif)] font-medium">{r.name}</div>
            <div class="text-xs text-[var(--ink-50)]">{r.store}</div>
          </div>
          <div class="font-[var(--mono)] text-[var(--teal)]">${r.price.toFixed(2)}</div>
        </a>
      {/each}
    </div>
  {/if}

  {#if loading}
    <div class="absolute right-32 top-1/2 -translate-y-1/2 text-xs text-[var(--ink-30)]">…</div>
  {/if}
</form>
