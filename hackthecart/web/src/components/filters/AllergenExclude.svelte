<script lang="ts">
  interface Props {
    excluded: string[];
    onchange: (v: any) => void;
  }

  let { excluded = $bindable([]), onchange }: Props = $props();

  const ALLERGENS = [
    { key: 'milk', label: 'Milk' },
    { key: 'wheat', label: 'Wheat' },
    { key: 'soy', label: 'Soy' },
    { key: 'peanut', label: 'Peanut' },
    { key: 'tree_nut', label: 'Tree Nut' },
    { key: 'egg', label: 'Egg' },
    { key: 'fish', label: 'Fish' },
    { key: 'shellfish', label: 'Shellfish' },
    { key: 'sesame', label: 'Sesame' },
  ];

  function toggle(key: string) {
    if (excluded.includes(key)) {
      excluded = excluded.filter(k => k !== key);
    } else {
      excluded = [...excluded, key];
    }
    onchange(excluded);
  }
</script>

<div class="list">
  {#each ALLERGENS as a (a.key)}
    <label class="row">
      <input
        type="checkbox"
        checked={excluded.includes(a.key)}
        onchange={() => toggle(a.key)}
      />
      <span>{a.label}</span>
    </label>
  {/each}
</div>

<style>
  .list {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 10px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--text, #e8e8ec);
    cursor: pointer;
    padding: 2px 0;
  }
</style>
