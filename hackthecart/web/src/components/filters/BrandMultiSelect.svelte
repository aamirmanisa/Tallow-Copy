<script lang="ts">
  interface Props {
    selected: string[];
    facets: Record<string, number>;
    onchange: (v: any) => void;
  }

  let { selected = $bindable([]), facets, onchange }: Props = $props();
  let query = $state('');

  let entries = $derived(
    Object.entries(facets)
      .filter(([name]) => name.toLowerCase().includes(query.toLowerCase()))
      .sort((a, b) => b[1] - a[1])
  );

  function toggle(name: string) {
    if (selected.includes(name)) {
      selected = selected.filter(s => s !== name);
    } else {
      selected = [...selected, name];
    }
    onchange(selected);
  }
</script>

<div class="wrap">
  <input
    type="text"
    placeholder="Search brands…"
    bind:value={query}
    class="search"
  />
  <div class="list">
    {#each entries as [name, count] (name)}
      <label class="row">
        <input
          type="checkbox"
          checked={selected.includes(name)}
          onchange={() => toggle(name)}
        />
        <span class="name">{name}</span>
        <span class="count">{count}</span>
      </label>
    {/each}
    {#if entries.length === 0}
      <div class="empty">No brands</div>
    {/if}
  </div>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 8px; }
  .search {
    background: var(--surface-2, #1a1a1f);
    border: 1px solid var(--border, #26262d);
    color: var(--text, #e8e8ec);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    font-family: Inter, sans-serif;
  }
  .list {
    display: flex;
    flex-direction: column;
    max-height: 300px;
    overflow-y: auto;
    gap: 2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 2px;
    font-size: 13px;
    cursor: pointer;
    color: var(--text, #e8e8ec);
  }
  .row:hover { background: var(--surface-2, #1a1a1f); border-radius: 4px; }
  .name { flex: 1; }
  .count { color: var(--text-dim, #8b8b95); font-size: 12px; }
  .empty { color: var(--text-dim, #8b8b95); font-size: 13px; padding: 8px; }
</style>
