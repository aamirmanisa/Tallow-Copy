<script lang="ts">
  interface Props {
    selected: string[];
    facets: Record<string, number>;
    onchange: (v: any) => void;
  }

  let { selected = $bindable([]), facets, onchange }: Props = $props();

  let expanded = $state<Set<string>>(new Set());

  // Build a tree from paths like "Food > Dairy > Milk"
  interface Node {
    name: string;
    path: string;
    count: number;
    children: Map<string, Node>;
  }

  let tree = $derived.by(() => {
    const root = new Map<string, Node>();
    for (const [path, count] of Object.entries(facets)) {
      const parts = path.split('>').map(p => p.trim()).filter(Boolean);
      let level = root;
      let cur = '';
      for (const part of parts) {
        cur = cur ? `${cur} > ${part}` : part;
        if (!level.has(part)) {
          level.set(part, { name: part, path: cur, count: 0, children: new Map() });
        }
        const node = level.get(part)!;
        if (cur === path) node.count = count;
        level = node.children;
      }
    }
    return root;
  });

  function toggleExpand(path: string) {
    if (expanded.has(path)) expanded.delete(path);
    else expanded.add(path);
    expanded = new Set(expanded);
  }

  function toggleSelect(path: string) {
    if (selected.includes(path)) {
      selected = selected.filter(s => s !== path);
    } else {
      selected = [...selected, path];
    }
    onchange(selected);
  }
</script>

{#snippet renderNode(node: Node, depth: number)}
  <div class="node" style="padding-left: {depth * 12}px">
    <div class="row">
      {#if node.children.size > 0}
        <button
          type="button"
          class="caret-btn"
          onclick={() => toggleExpand(node.path)}
          aria-label="Expand"
        >
          {expanded.has(node.path) ? '▾' : '▸'}
        </button>
      {:else}
        <span class="caret-spacer"></span>
      {/if}
      <label class="label">
        <input
          type="checkbox"
          checked={selected.includes(node.path)}
          onchange={() => toggleSelect(node.path)}
        />
        <span class="name">{node.name}</span>
        {#if node.count > 0}
          <span class="count">{node.count}</span>
        {/if}
      </label>
    </div>
    {#if expanded.has(node.path) && node.children.size > 0}
      {#each [...node.children.values()] as child (child.path)}
        {@render renderNode(child, depth + 1)}
      {/each}
    {/if}
  </div>
{/snippet}

<div class="tree">
  {#each [...tree.values()] as node (node.path)}
    {@render renderNode(node, 0)}
  {/each}
  {#if tree.size === 0}
    <div class="empty">No categories</div>
  {/if}
</div>

<style>
  .tree {
    display: flex;
    flex-direction: column;
    max-height: 280px;
    overflow-y: auto;
    font-size: 13px;
  }
  .node { display: flex; flex-direction: column; }
  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 0;
  }
  .caret-btn {
    background: transparent;
    border: none;
    color: var(--text-dim, #8b8b95);
    cursor: pointer;
    width: 16px;
    height: 16px;
    padding: 0;
    font-size: 11px;
  }
  .caret-spacer { width: 16px; display: inline-block; }
  .label {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
    cursor: pointer;
    color: var(--text, #e8e8ec);
  }
  .name { flex: 1; }
  .count { color: var(--text-dim, #8b8b95); font-size: 11px; }
  .empty { color: var(--text-dim, #8b8b95); padding: 8px; }
</style>
