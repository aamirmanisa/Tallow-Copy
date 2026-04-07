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
      const res = await fetch(`/api/v1/products/search?q=${encodeURIComponent(q)}`);
      if (res.ok) {
        const hits = (await res.json()) as Array<{ id: string; name: string; score: number }>;
        // Backend search returns ProductSearchResult[]; map to the shape this dropdown expects.
        results = hits.map((h) => ({ slug: h.id, name: h.name, price: 0, store: '' }));
        open = true;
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
      class="w-full h-14 px-5 pr-28 rounded-xl bg-[var(--surface)] border border-[var(--border)] text-[var(--text)] placeholder:text-[var(--text-dim)] focus:outline-none focus:border-[var(--accent)] transition-colors"
      autocomplete="off"
    />
    <button type="submit" class="absolute right-2 top-2 bottom-2 px-5 rounded-lg bg-[var(--accent)] text-[#0a0a0b] font-semibold">
      Search
    </button>
  </div>

  {#if open && results.length > 0}
    <div class="absolute left-0 right-0 mt-2 rounded-xl bg-[var(--surface-2)] border border-[var(--border)] overflow-hidden shadow-2xl z-50">
      {#each results as r}
        <a href={`/product/${r.slug}`} class="flex items-center justify-between px-4 py-3 hover:bg-[var(--surface)] border-b border-[var(--border)] last:border-0">
          <div>
            <div class="font-medium">{r.name}</div>
            <div class="text-xs text-[var(--text-dim)]">{r.store}</div>
          </div>
          <div class="font-mono text-[var(--accent)]">${r.price.toFixed(2)}</div>
        </a>
      {/each}
    </div>
  {/if}

  {#if loading}
    <div class="absolute right-32 top-1/2 -translate-y-1/2 text-xs text-[var(--text-dim)]">…</div>
  {/if}
</form>
