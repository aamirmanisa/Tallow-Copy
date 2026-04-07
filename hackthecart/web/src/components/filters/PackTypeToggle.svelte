<script lang="ts">
  type PackType = 'all' | 'single' | 'multi' | 'bulk';

  interface Props {
    value: PackType;
    onchange: (v: any) => void;
  }

  let { value = $bindable('all'), onchange }: Props = $props();

  const OPTIONS: { key: PackType; label: string }[] = [
    { key: 'all', label: 'All' },
    { key: 'single', label: 'Single' },
    { key: 'multi', label: 'Multi' },
    { key: 'bulk', label: 'Bulk' },
  ];

  function set(v: PackType) {
    value = v;
    onchange(value);
  }
</script>

<div class="segmented" role="radiogroup" aria-label="Pack type">
  {#each OPTIONS as opt (opt.key)}
    <button
      type="button"
      class="seg"
      class:active={value === opt.key}
      onclick={() => set(opt.key)}
      role="radio"
      aria-checked={value === opt.key}
    >
      {opt.label}
    </button>
  {/each}
</div>

<style>
  .segmented {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
    background: var(--surface-2, #1a1a1f);
    border: 1px solid var(--border, #26262d);
    border-radius: 8px;
    padding: 3px;
  }
  .seg {
    background: transparent;
    border: none;
    color: var(--text-dim, #8b8b95);
    padding: 6px 4px;
    font-size: 12px;
    border-radius: 5px;
    cursor: pointer;
    font-family: Inter, sans-serif;
  }
  .seg.active {
    background: var(--accent, #38bdf8);
    color: #0a0a0b;
    font-weight: 600;
  }
</style>
