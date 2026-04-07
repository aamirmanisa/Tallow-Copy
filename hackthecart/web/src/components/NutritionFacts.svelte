<script lang="ts">
  import { onMount } from 'svelte';

  interface Nutrition {
    product_id: number;
    serving_size: {
      value: number | null;
      unit: string | null;
      text: string | null;
      servings_per_container: number | null;
    } | null;
    macros: {
      calories: number | null;
      total_fat_g: number | null;
      saturated_fat_g: number | null;
      trans_fat_g: number | null;
      cholesterol_mg: number | null;
      sodium_mg: number | null;
      total_carbs_g: number | null;
      fiber_g: number | null;
      sugar_g: number | null;
      added_sugar_g: number | null;
      protein_g: number | null;
    };
    vitamins: {
      vitamin_d_mcg: number | null;
      vitamin_a_rae_mcg: number | null;
      vitamin_c_mg: number | null;
      vitamin_e_mg: number | null;
      vitamin_k_mcg: number | null;
      thiamine_mg: number | null;
      riboflavin_mg: number | null;
      niacin_mg: number | null;
      vitamin_b6_mg: number | null;
      folate_mcg: number | null;
      vitamin_b12_mcg: number | null;
    };
    minerals: {
      calcium_mg: number | null;
      iron_mg: number | null;
      potassium_mg: number | null;
      magnesium_mg: number | null;
      phosphorus_mg: number | null;
      zinc_mg: number | null;
    };
    classifications: {
      nutri_score: string | null;
      nova_group: number | null;
      eco_score: string | null;
    };
    source: string;
    last_updated: string;
  }

  interface Props {
    productId: number;
  }

  let { productId }: Props = $props();
  let data = $state<Nutrition | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);

  // FDA 2016 Daily Values (based on 2000 kcal diet)
  const DV = {
    total_fat_g: 78,
    saturated_fat_g: 20,
    cholesterol_mg: 300,
    sodium_mg: 2300,
    total_carbs_g: 275,
    fiber_g: 28,
    added_sugar_g: 50,
    vitamin_d_mcg: 20,
    calcium_mg: 1300,
    iron_mg: 18,
    potassium_mg: 4700,
  };

  function dv(value: number | null, key: keyof typeof DV): string {
    if (value == null) return '';
    const pct = Math.round((value / DV[key]) * 100);
    return `${pct}%`;
  }

  function fmt(value: number | null, unit: string = 'g', decimals: number = 0): string {
    if (value == null) return '';
    return `${value.toFixed(decimals)}${unit}`;
  }

  onMount(async () => {
    try {
      const res = await fetch(`/api/v1/products/${productId}/nutrition`);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      data = await res.json();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to load nutrition';
    } finally {
      loading = false;
    }
  });
</script>

{#if loading}
  <div class="label skeleton">
    <div class="skel-line title"></div>
    <div class="skel-line"></div>
    <div class="skel-line"></div>
    <div class="skel-line"></div>
  </div>
{:else if error}
  <div class="label error-box">
    <p>Nutrition facts unavailable</p>
    <small>{error}</small>
  </div>
{:else if data}
  <div class="label">
    <h2 class="title">Nutrition Facts</h2>

    {#if data.serving_size?.servings_per_container}
      <div class="servings">{data.serving_size.servings_per_container} servings per container</div>
    {/if}

    {#if data.serving_size?.text || data.serving_size?.value}
      <div class="serving-size">
        <strong>Serving size</strong>
        <strong>{data.serving_size.text ?? `${data.serving_size.value} ${data.serving_size.unit ?? ''}`}</strong>
      </div>
    {/if}

    <div class="thick-line"></div>

    <div class="amount-per-serving">Amount per serving</div>

    {#if data.macros.calories != null}
      <div class="calories">
        <span>Calories</span>
        <span class="cal-value">{Math.round(data.macros.calories)}</span>
      </div>
    {/if}

    <div class="medium-line"></div>

    <div class="dv-header">% Daily Value*</div>

    {#if data.macros.total_fat_g != null}
      <div class="row">
        <span><strong>Total Fat</strong> {fmt(data.macros.total_fat_g, 'g', 1)}</span>
        <strong>{dv(data.macros.total_fat_g, 'total_fat_g')}</strong>
      </div>
    {/if}
    {#if data.macros.saturated_fat_g != null}
      <div class="row sub">
        <span>Saturated Fat {fmt(data.macros.saturated_fat_g, 'g', 1)}</span>
        <strong>{dv(data.macros.saturated_fat_g, 'saturated_fat_g')}</strong>
      </div>
    {/if}
    {#if data.macros.trans_fat_g != null}
      <div class="row sub">
        <span><em>Trans</em> Fat {fmt(data.macros.trans_fat_g, 'g', 1)}</span>
      </div>
    {/if}
    {#if data.macros.cholesterol_mg != null}
      <div class="row">
        <span><strong>Cholesterol</strong> {fmt(data.macros.cholesterol_mg, 'mg', 0)}</span>
        <strong>{dv(data.macros.cholesterol_mg, 'cholesterol_mg')}</strong>
      </div>
    {/if}
    {#if data.macros.sodium_mg != null}
      <div class="row">
        <span><strong>Sodium</strong> {fmt(data.macros.sodium_mg, 'mg', 0)}</span>
        <strong>{dv(data.macros.sodium_mg, 'sodium_mg')}</strong>
      </div>
    {/if}
    {#if data.macros.total_carbs_g != null}
      <div class="row">
        <span><strong>Total Carbohydrate</strong> {fmt(data.macros.total_carbs_g, 'g', 0)}</span>
        <strong>{dv(data.macros.total_carbs_g, 'total_carbs_g')}</strong>
      </div>
    {/if}
    {#if data.macros.fiber_g != null}
      <div class="row sub">
        <span>Dietary Fiber {fmt(data.macros.fiber_g, 'g', 0)}</span>
        <strong>{dv(data.macros.fiber_g, 'fiber_g')}</strong>
      </div>
    {/if}
    {#if data.macros.sugar_g != null}
      <div class="row sub">
        <span>Total Sugars {fmt(data.macros.sugar_g, 'g', 0)}</span>
      </div>
    {/if}
    {#if data.macros.added_sugar_g != null}
      <div class="row sub sub-sub">
        <span>Includes {fmt(data.macros.added_sugar_g, 'g', 0)} Added Sugars</span>
        <strong>{dv(data.macros.added_sugar_g, 'added_sugar_g')}</strong>
      </div>
    {/if}
    {#if data.macros.protein_g != null}
      <div class="row">
        <span><strong>Protein</strong> {fmt(data.macros.protein_g, 'g', 0)}</span>
      </div>
    {/if}

    <div class="medium-line"></div>

    {#if data.vitamins.vitamin_d_mcg != null}
      <div class="row">
        <span>Vitamin D {fmt(data.vitamins.vitamin_d_mcg, 'mcg', 0)}</span>
        <span>{dv(data.vitamins.vitamin_d_mcg, 'vitamin_d_mcg')}</span>
      </div>
    {/if}
    {#if data.minerals.calcium_mg != null}
      <div class="row">
        <span>Calcium {fmt(data.minerals.calcium_mg, 'mg', 0)}</span>
        <span>{dv(data.minerals.calcium_mg, 'calcium_mg')}</span>
      </div>
    {/if}
    {#if data.minerals.iron_mg != null}
      <div class="row">
        <span>Iron {fmt(data.minerals.iron_mg, 'mg', 1)}</span>
        <span>{dv(data.minerals.iron_mg, 'iron_mg')}</span>
      </div>
    {/if}
    {#if data.minerals.potassium_mg != null}
      <div class="row">
        <span>Potassium {fmt(data.minerals.potassium_mg, 'mg', 0)}</span>
        <span>{dv(data.minerals.potassium_mg, 'potassium_mg')}</span>
      </div>
    {/if}

    <div class="thin-line"></div>

    <p class="footnote">
      * The % Daily Value (DV) tells you how much a nutrient in a serving of food contributes to a daily diet. 2,000 calories a day is used for general nutrition advice.
    </p>

    {#if data.classifications.nutri_score}
      <div class="badges">
        <span class="badge nutri-{data.classifications.nutri_score.toLowerCase()}">
          Nutri-Score {data.classifications.nutri_score}
        </span>
        {#if data.classifications.nova_group}
          <span class="badge nova">NOVA {data.classifications.nova_group}</span>
        {/if}
      </div>
    {/if}

    <div class="source">Source: {data.source}</div>
  </div>
{/if}

<style>
  .label {
    background: white;
    color: black;
    border: 2px solid black;
    padding: 8px 14px;
    font-family: Helvetica, Arial, sans-serif;
    width: 100%;
    max-width: 400px;
    min-width: 280px;
    font-size: 13px;
    line-height: 1.25;
    box-sizing: border-box;
  }

  .title {
    font-size: 32px;
    font-weight: 900;
    margin: 0;
    letter-spacing: -0.5px;
    line-height: 1;
    padding: 2px 0;
  }

  .servings {
    font-size: 12px;
    padding: 2px 0;
    border-bottom: 1px solid black;
  }

  .serving-size {
    display: flex;
    justify-content: space-between;
    font-size: 16px;
    padding: 2px 0;
  }

  .thick-line {
    border-bottom: 10px solid black;
    margin: 0 -14px;
  }

  .medium-line {
    border-bottom: 4px solid black;
    margin: 2px -14px;
  }

  .thin-line {
    border-bottom: 1px solid black;
    margin: 2px -14px;
  }

  .amount-per-serving {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 0;
  }

  .calories {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    font-weight: 900;
    font-size: 22px;
    padding: 2px 0;
  }

  .cal-value {
    font-size: 28px;
  }

  .dv-header {
    font-size: 11px;
    font-weight: 700;
    text-align: right;
    padding: 2px 0;
    border-bottom: 1px solid black;
  }

  .row {
    display: flex;
    justify-content: space-between;
    padding: 2px 0;
    border-bottom: 1px solid black;
  }

  .row.sub {
    padding-left: 16px;
  }

  .row.sub-sub {
    padding-left: 32px;
  }

  .footnote {
    font-size: 10px;
    margin: 6px 0 0;
    line-height: 1.3;
  }

  .badges {
    display: flex;
    gap: 6px;
    margin-top: 8px;
    padding-top: 6px;
    border-top: 1px solid #ccc;
    flex-wrap: wrap;
  }

  .badge {
    padding: 4px 8px;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 700;
  }

  .nutri-a { background: #038141; color: white; }
  .nutri-b { background: #85bb2f; color: white; }
  .nutri-c { background: #fecb02; color: black; }
  .nutri-d { background: #ee8100; color: white; }
  .nutri-e { background: #e63e11; color: white; }
  .nova { background: #4a5568; color: white; }

  .source {
    font-size: 9px;
    color: #666;
    margin-top: 4px;
    text-align: right;
    font-style: italic;
  }

  .skeleton .skel-line {
    height: 16px;
    background: linear-gradient(90deg, #eee, #f5f5f5, #eee);
    background-size: 200% 100%;
    animation: skel 1.5s infinite;
    margin: 4px 0;
    border-radius: 2px;
  }

  .skeleton .title {
    height: 32px;
  }

  @keyframes skel {
    0% { background-position: 200% 0; }
    100% { background-position: -200% 0; }
  }

  .error-box {
    padding: 20px;
    text-align: center;
    color: #666;
  }
</style>
