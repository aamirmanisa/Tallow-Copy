<script lang="ts">
  interface Props {
    min: number | null;
    max: number | null;
    onchange: (v: any) => void;
  }

  let { min = $bindable(null), max = $bindable(null), onchange }: Props = $props();

  const FLOOR = 0;
  const CEIL = 500;

  let lo = $state(min ?? FLOOR);
  let hi = $state(max ?? CEIL);

  function commit() {
    if (lo > hi) lo = hi;
    min = lo === FLOOR ? null : lo;
    max = hi === CEIL ? null : hi;
    onchange({ min, max });
  }
</script>

<div class="wrap">
  <div class="inputs">
    <label>
      Min
      <input
        type="number"
        min={FLOOR}
        max={CEIL}
        bind:value={lo}
        onchange={commit}
      />
    </label>
    <label>
      Max
      <input
        type="number"
        min={FLOOR}
        max={CEIL}
        bind:value={hi}
        onchange={commit}
      />
    </label>
  </div>
  <div class="sliders">
    <input
      type="range"
      min={FLOOR}
      max={CEIL}
      bind:value={lo}
      onchange={commit}
      class="range range-lo"
    />
    <input
      type="range"
      min={FLOOR}
      max={CEIL}
      bind:value={hi}
      onchange={commit}
      class="range range-hi"
    />
  </div>
  <div class="display">${lo} – ${hi}{hi === CEIL ? '+' : ''}</div>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 10px; }
  .inputs {
    display: flex;
    gap: 8px;
  }
  .inputs label {
    flex: 1;
    display: flex;
    flex-direction: column;
    font-size: 11px;
    color: var(--text-dim, #8b8b95);
    gap: 4px;
  }
  .inputs input {
    background: var(--surface-2, #1a1a1f);
    border: 1px solid var(--border, #26262d);
    color: var(--text, #e8e8ec);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 13px;
    font-family: Inter, sans-serif;
    width: 100%;
    box-sizing: border-box;
  }
  .sliders {
    position: relative;
    height: 24px;
  }
  .range {
    position: absolute;
    left: 0;
    right: 0;
    width: 100%;
    pointer-events: none;
    background: transparent;
    -webkit-appearance: none;
    appearance: none;
  }
  .range::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    pointer-events: auto;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--accent, #38bdf8);
    cursor: pointer;
    border: 2px solid var(--surface, #131316);
  }
  .range::-moz-range-thumb {
    pointer-events: auto;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--accent, #38bdf8);
    cursor: pointer;
    border: 2px solid var(--surface, #131316);
  }
  .display {
    font-size: 12px;
    color: var(--text-dim, #8b8b95);
    text-align: center;
  }
</style>
