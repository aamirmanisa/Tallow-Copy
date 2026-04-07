<script lang="ts">
  interface SortOption {
    value: string;
    label: string;
    icon?: string;
  }

  const OPTIONS: SortOption[] = [
    { value: 'best_value', label: 'Best Value' },
    { value: 'price_asc', label: 'Price: Low → High' },
    { value: 'price_desc', label: 'Price: High → Low' },
    { value: 'unit_price_asc', label: 'Unit Price: Low → High' },
    { value: 'distance', label: 'Distance: Nearest' },
    { value: 'discount', label: 'Biggest Discount' },
    { value: 'newest', label: 'Newest First' },
    { value: 'protein_value', label: '$ per g Protein' },
    { value: 'snap_stretcher', label: 'SNAP Stretcher' },
  ];

  interface Props {
    value: string;
    onchange: (value: string) => void;
  }

  let { value = $bindable('best_value'), onchange }: Props = $props();

  function handleChange(e: Event) {
    const target = e.target as HTMLSelectElement;
    value = target.value;
    onchange(value);
  }
</script>

<div class="sort">
  <label for="sort-select">Sort by:</label>
  <select id="sort-select" {value} onchange={handleChange}>
    {#each OPTIONS as opt}
      <option value={opt.value}>{opt.label}</option>
    {/each}
  </select>
</div>

<style>
  .sort {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: Inter, sans-serif;
    font-size: 14px;
    color: var(--text-dim, #8b8b95);
  }

  select {
    background: var(--surface, #131316);
    border: 1px solid var(--border, #26262d);
    color: var(--text, #e8e8ec);
    padding: 8px 12px;
    border-radius: 8px;
    font-family: inherit;
    font-size: 14px;
    cursor: pointer;
    font-feature-settings: 'cv11', 'ss01';
  }
</style>
