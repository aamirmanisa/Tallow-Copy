<script lang="ts">
  interface Props {
    zip: string;
    radius: number;
    onchange: (v: any) => void;
  }

  let { zip = $bindable(''), radius = $bindable(10), onchange }: Props = $props();

  const OPTIONS = [5, 10, 25, 50];

  function setRadius(r: number) {
    radius = r;
    onchange({ zip, radius });
  }

  function commitZip() {
    onchange({ zip, radius });
  }
</script>

<div class="wrap">
  <input
    type="text"
    placeholder="ZIP code"
    maxlength="5"
    bind:value={zip}
    onchange={commitZip}
    class="zip"
  />
  <div class="segmented" role="radiogroup" aria-label="Radius in miles">
    {#each OPTIONS as opt}
      <button
        type="button"
        class="seg"
        class:active={radius === opt}
        onclick={() => setRadius(opt)}
        role="radio"
        aria-checked={radius === opt}
      >
        {opt} mi
      </button>
    {/each}
  </div>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 8px; }
  .zip {
    background: var(--surface-2, #1a1a1f);
    border: 1px solid var(--border, #26262d);
    color: var(--text, #e8e8ec);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    font-family: Inter, sans-serif;
  }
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
