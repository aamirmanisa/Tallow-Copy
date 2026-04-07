<script lang="ts">
  interface NutritionState {
    max_calories: number | null;
    min_protein_g: number | null;
    max_sugar_g: number | null;
    max_sodium_mg: number | null;
    nutri_score: string | null;
    max_nova: number | null;
  }

  interface Props {
    state: NutritionState;
    onchange: (v: any) => void;
  }

  let { state = $bindable(), onchange }: Props = $props();

  const NUTRI_SCORES = ['A', 'B', 'C', 'D', 'E'];
  const NOVA_LEVELS = [1, 2, 3, 4];

  function notify() {
    onchange(state);
  }

  function setNutri(score: string) {
    state.nutri_score = state.nutri_score === score ? null : score;
    notify();
  }

  function setNova(n: number) {
    state.max_nova = state.max_nova === n ? null : n;
    notify();
  }
</script>

<div class="wrap">
  <div class="field">
    <div class="label-row">
      <label for="cal">Max Calories</label>
      <span class="val">{state.max_calories ?? '—'}</span>
    </div>
    <input
      id="cal"
      type="range"
      min="0"
      max="1000"
      step="10"
      value={state.max_calories ?? 1000}
      oninput={(e) => {
        const v = Number((e.target as HTMLInputElement).value);
        state.max_calories = v === 1000 ? null : v;
        notify();
      }}
    />
  </div>

  <div class="field">
    <div class="label-row">
      <label for="protein">Min Protein (g)</label>
      <span class="val">{state.min_protein_g ?? '—'}</span>
    </div>
    <input
      id="protein"
      type="range"
      min="0"
      max="50"
      step="1"
      value={state.min_protein_g ?? 0}
      oninput={(e) => {
        const v = Number((e.target as HTMLInputElement).value);
        state.min_protein_g = v === 0 ? null : v;
        notify();
      }}
    />
  </div>

  <div class="field">
    <div class="label-row">
      <label for="sugar">Max Sugar (g)</label>
      <span class="val">{state.max_sugar_g ?? '—'}</span>
    </div>
    <input
      id="sugar"
      type="range"
      min="0"
      max="100"
      step="1"
      value={state.max_sugar_g ?? 100}
      oninput={(e) => {
        const v = Number((e.target as HTMLInputElement).value);
        state.max_sugar_g = v === 100 ? null : v;
        notify();
      }}
    />
  </div>

  <div class="field">
    <div class="label-row">
      <label for="sodium">Max Sodium (mg)</label>
      <span class="val">{state.max_sodium_mg ?? '—'}</span>
    </div>
    <input
      id="sodium"
      type="range"
      min="0"
      max="3000"
      step="50"
      value={state.max_sodium_mg ?? 3000}
      oninput={(e) => {
        const v = Number((e.target as HTMLInputElement).value);
        state.max_sodium_mg = v === 3000 ? null : v;
        notify();
      }}
    />
  </div>

  <div class="field">
    <div class="label-row">
      <span>Nutri-Score (min)</span>
    </div>
    <div class="radios">
      {#each NUTRI_SCORES as s}
        <button
          type="button"
          class="pip nutri-{s.toLowerCase()}"
          class:active={state.nutri_score === s}
          onclick={() => setNutri(s)}
          aria-pressed={state.nutri_score === s}
        >
          {s}
        </button>
      {/each}
    </div>
  </div>

  <div class="field">
    <div class="label-row">
      <span>NOVA (max)</span>
    </div>
    <div class="radios">
      {#each NOVA_LEVELS as n}
        <button
          type="button"
          class="pip"
          class:active={state.max_nova === n}
          onclick={() => setNova(n)}
          aria-pressed={state.max_nova === n}
        >
          {n}
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 14px; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .label-row {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--text-dim, #8b8b95);
  }
  .val { color: var(--text, #e8e8ec); font-variant-numeric: tabular-nums; }
  input[type="range"] {
    width: 100%;
    -webkit-appearance: none;
    appearance: none;
    background: var(--surface-2, #1a1a1f);
    height: 4px;
    border-radius: 2px;
  }
  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--accent, #38bdf8);
    cursor: pointer;
  }
  input[type="range"]::-moz-range-thumb {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--accent, #38bdf8);
    cursor: pointer;
    border: none;
  }
  .radios {
    display: flex;
    gap: 4px;
  }
  .pip {
    flex: 1;
    background: var(--surface-2, #1a1a1f);
    border: 1px solid var(--border, #26262d);
    color: var(--text-dim, #8b8b95);
    padding: 6px 0;
    font-size: 12px;
    border-radius: 6px;
    cursor: pointer;
    font-family: Inter, sans-serif;
    font-weight: 600;
  }
  .pip.active {
    background: var(--accent, #38bdf8);
    color: #0a0a0b;
    border-color: var(--accent, #38bdf8);
  }
</style>
