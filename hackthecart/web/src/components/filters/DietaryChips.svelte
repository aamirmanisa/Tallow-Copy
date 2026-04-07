<script lang="ts">
  interface DietaryState {
    vegan: boolean;
    vegetarian: boolean;
    gluten_free: boolean;
    dairy_free: boolean;
    kosher: boolean;
    halal: boolean;
    organic: boolean;
    non_gmo: boolean;
  }

  interface Props {
    state: DietaryState;
    onchange: (v: any) => void;
  }

  let { state = $bindable(), onchange }: Props = $props();

  const CHIPS: { key: keyof DietaryState; label: string }[] = [
    { key: 'vegan', label: 'Vegan' },
    { key: 'vegetarian', label: 'Vegetarian' },
    { key: 'gluten_free', label: 'Gluten-Free' },
    { key: 'dairy_free', label: 'Dairy-Free' },
    { key: 'kosher', label: 'Kosher' },
    { key: 'halal', label: 'Halal' },
    { key: 'organic', label: 'Organic' },
    { key: 'non_gmo', label: 'Non-GMO' },
  ];

  function toggle(key: keyof DietaryState) {
    state[key] = !state[key];
    onchange(state);
  }
</script>

<div class="chips">
  {#each CHIPS as chip (chip.key)}
    <button
      type="button"
      class="chip"
      class:active={state[chip.key]}
      onclick={() => toggle(chip.key)}
      aria-pressed={state[chip.key]}
    >
      {chip.label}
    </button>
  {/each}
</div>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    background: var(--surface-2, #1a1a1f);
    border: 1px solid var(--border, #26262d);
    color: var(--text-dim, #8b8b95);
    padding: 5px 10px;
    border-radius: 999px;
    font-size: 12px;
    cursor: pointer;
    font-family: Inter, sans-serif;
  }
  .chip.active {
    background: rgba(56, 189, 248, 0.12);
    border-color: rgba(56, 189, 248, 0.5);
    color: var(--accent, #38bdf8);
  }
</style>
