<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import type { AdaptiveAnalysis, LevelPreview, DetectedField } from '../lib/types';

  interface Props {
    domain: string;
    analysis?: AdaptiveAnalysis | null;
  }

  let { domain, analysis = null }: Props = $props();

  let currentLevel = $state(3);

  function handleAnalysisEvent(e: Event) {
    const detail = (e as CustomEvent<AdaptiveAnalysis>).detail;
    if (detail) {
      analysis = detail;
      if (detail.recommended_level) {
        const info = LEVEL_NAMES[detail.recommended_level];
        if (info) currentLevel = info.index;
      }
    }
  }

  onMount(() => {
    window.addEventListener('tallow:analysis', handleAnalysisEvent);
  });

  onDestroy(() => {
    if (typeof window !== 'undefined') {
      window.removeEventListener('tallow:analysis', handleAnalysisEvent);
    }
  });

  interface LevelField {
    name: string;
    included: boolean;
    level?: string;
    sample?: string;
    count?: number;
    selector?: string;
  }

  interface LevelInfo {
    name: string;
    code: string;
    desc: string;
    items: string;
    itemsNote: string;
    time: string;
    timeNote: string;
    method: string;
    fields: LevelField[];
  }

  // Default/fallback level data for when no adaptive analysis is available
  const defaultLevelData: Record<number, LevelInfo> = {
    1: {
      name: 'Scout', code: 'L1',
      desc: '<strong>Scout</strong> performs a fast surface scan. Grabs titles, prices, and URLs only. No browser needed \u2014 pure HTTP with stealth headers.',
      items: '~12,000', itemsNote: 'titles + prices only',
      time: '~2 min', timeNote: 'direct HTTP, no rendering',
      method: 'HTTP fetch + stealth headers',
      fields: [
        { name: 'Product name', included: true },
        { name: 'Price', included: true },
        { name: 'URL / SKU', included: true },
        { name: 'Category', included: false, level: 'L2' },
        { name: 'Description', included: false, level: 'L2' },
        { name: 'Images', included: false, level: 'L2' },
        { name: 'Nutrition facts', included: false, level: 'L3' },
        { name: 'Stock / availability', included: false, level: 'L3' },
        { name: 'Reviews + ratings', included: false, level: 'L4' },
        { name: 'Price history', included: false, level: 'L4' },
        { name: 'Seller / vendor data', included: false, level: 'L5' },
        { name: 'Related products', included: false, level: 'L5' },
      ]
    },
    2: {
      name: 'Standard', code: 'L2',
      desc: '<strong>Standard extraction</strong> adds descriptions, images, and category data. Uses lightweight browser with basic fingerprint rotation.',
      items: '32,400', itemsNote: 'with descriptions + images',
      time: '~8 min', timeNote: 'lightweight browser mode',
      method: 'Headless browser + proxy pool',
      fields: [
        { name: 'Product name', included: true },
        { name: 'Price', included: true },
        { name: 'URL / SKU', included: true },
        { name: 'Category', included: true },
        { name: 'Description', included: true },
        { name: 'Images', included: true },
        { name: 'Nutrition facts', included: false, level: 'L3' },
        { name: 'Stock / availability', included: false, level: 'L3' },
        { name: 'Reviews + ratings', included: false, level: 'L4' },
        { name: 'Price history', included: false, level: 'L4' },
        { name: 'Seller / vendor data', included: false, level: 'L5' },
        { name: 'Related products', included: false, level: 'L5' },
      ]
    },
    3: {
      name: 'Deep', code: 'L3',
      desc: '<strong>Deep extraction</strong> captures structured product data with full pricing, nutrition labels, and category taxonomy.',
      items: '~48,000', itemsNote: 'across all categories',
      time: '~18 min', timeNote: 'at 2 req/s with rotation',
      method: 'Full browser + cookie farm',
      fields: [
        { name: 'Product name', included: true },
        { name: 'Price', included: true },
        { name: 'URL / SKU', included: true },
        { name: 'Category', included: true },
        { name: 'Description', included: true },
        { name: 'Images', included: true },
        { name: 'Nutrition facts', included: true },
        { name: 'Stock / availability', included: true },
        { name: 'Reviews + ratings', included: false, level: 'L4' },
        { name: 'Price history', included: false, level: 'L4' },
        { name: 'Seller / vendor data', included: false, level: 'L5' },
        { name: 'Related products', included: false, level: 'L5' },
      ]
    },
    4: {
      name: 'Full', code: 'L4',
      desc: '<strong>Full extraction</strong> adds historical data, customer reviews, and ratings.',
      items: '~48,000', itemsNote: '+ reviews + price history',
      time: '~45 min', timeNote: 'multi-pass with session persistence',
      method: 'Distributed browser farm',
      fields: [
        { name: 'Product name', included: true },
        { name: 'Price', included: true },
        { name: 'URL / SKU', included: true },
        { name: 'Category', included: true },
        { name: 'Description', included: true },
        { name: 'Images', included: true },
        { name: 'Nutrition facts', included: true },
        { name: 'Stock / availability', included: true },
        { name: 'Reviews + ratings', included: true },
        { name: 'Price history', included: true },
        { name: 'Seller / vendor data', included: false, level: 'L5' },
        { name: 'Related products', included: false, level: 'L5' },
      ]
    },
    5: {
      name: 'Maximum', code: 'L5',
      desc: '<strong>Maximum extraction</strong> captures everything. Full graph traversal with maximum stealth.',
      items: '~48,000', itemsNote: '+ sellers + related graph + full history',
      time: '~90 min', timeNote: 'full anti-detection suite active',
      method: 'Multi-node + DPDK bypass',
      fields: [
        { name: 'Product name', included: true },
        { name: 'Price', included: true },
        { name: 'URL / SKU', included: true },
        { name: 'Category', included: true },
        { name: 'Description', included: true },
        { name: 'Images', included: true },
        { name: 'Nutrition facts', included: true },
        { name: 'Stock / availability', included: true },
        { name: 'Reviews + ratings', included: true },
        { name: 'Price history', included: true },
        { name: 'Seller / vendor data', included: true },
        { name: 'Related products', included: true },
      ]
    }
  };

  const LEVEL_NAMES: Record<string, { index: number; name: string }> = {
    'L1': { index: 1, name: 'Scout' },
    'L2': { index: 2, name: 'Standard' },
    'L3': { index: 3, name: 'Deep' },
    'L4': { index: 4, name: 'Full' },
    'L5': { index: 5, name: 'Maximum' },
  };

  // Build level data from adaptive analysis when available
  function buildAdaptiveLevelData(a: AdaptiveAnalysis): Record<number, LevelInfo> {
    const result: Record<number, LevelInfo> = {};

    // Collect ALL unique fields across all levels for the full field list
    const allDetectedFields = new Map<string, DetectedField>();
    for (const lp of a.levels) {
      for (const f of lp.fields) {
        if (!allDetectedFields.has(f.name)) {
          allDetectedFields.set(f.name, f);
        }
      }
    }
    const allFieldsList = Array.from(allDetectedFields.values());

    for (const lp of a.levels) {
      const info = LEVEL_NAMES[lp.level];
      if (!info) continue;

      const includedNames = new Set(lp.fields.map(f => f.name));

      // Build field list: included fields first, then not-yet-included from higher levels
      const fields: LevelField[] = [];

      for (const f of allFieldsList) {
        const isIncluded = includedNames.has(f.name);
        fields.push({
          name: f.name.replace(/_/g, ' '),
          included: isIncluded,
          level: isIncluded ? undefined : f.min_level,
          sample: f.sample_value,
          count: f.count,
          selector: f.selector,
        });
      }

      // Sort: included first, then by name
      fields.sort((a, b) => {
        if (a.included && !b.included) return -1;
        if (!a.included && b.included) return 1;
        return a.name.localeCompare(b.name);
      });

      result[info.index] = {
        name: lp.level_name,
        code: lp.level,
        desc: `<strong>${lp.level_name}</strong> \u2014 ${lp.description}`,
        items: lp.estimated_items.toLocaleString(),
        itemsNote: `from ${a.stats.estimated_pages} page${a.stats.estimated_pages !== 1 ? 's' : ''}`,
        time: lp.estimated_time,
        timeNote: lp.method,
        method: lp.method,
        fields,
      };
    }

    // Fill in any missing levels with defaults
    for (let i = 1; i <= 5; i++) {
      if (!result[i]) {
        result[i] = defaultLevelData[i];
      }
    }

    return result;
  }

  let levelData = $derived(
    analysis ? buildAdaptiveLevelData(analysis) : defaultLevelData
  );

  let current = $derived(levelData[currentLevel]);
  let fillPct = $derived(((currentLevel - 1) / 4) * 100);
  let isAdaptive = $derived(!!analysis);

  function selectLevel(level: number) {
    currentLevel = level;
  }
</script>

<section class="levels">
  <div class="levels-inner">
    <div class="levels-eyebrow">Extraction Depth</div>
    <h2 class="levels-heading">Choose your level.</h2>
    <p class="levels-sub">
      {#if isAdaptive}
        Fields detected from <strong>{analysis?.domain}</strong>. Each level shows what is actually extractable from this site.
      {:else}
        Each level adds more data fields, more processing, and more time. Choose what you need.
      {/if}
    </p>

    <!-- The rail -->
    <div class="level-rail">
      <div class="level-rail-fill" style="width:{fillPct}%"></div>

      {#each [1, 2, 3, 4, 5] as level}
        <button
          class="level-stop"
          class:active={level <= currentLevel}
          class:selected={level === currentLevel}
          onclick={() => selectLevel(level)}
        >
          <div class="level-dot"></div>
          <div class="level-code">{levelData[level].code}</div>
          <div class="level-name">{levelData[level].name}</div>
        </button>
      {/each}
    </div>

    <!-- Expanded detail -->
    {#key currentLevel}
      <div class="level-detail">
        <div class="level-detail-left">
          <div class="level-detail-site">{domain || 'Select a site'}</div>
          <div class="level-detail-level">
            {current.code} {current.name.toUpperCase()}
            {#if isAdaptive}
              <span class="adaptive-badge">ADAPTIVE</span>
            {/if}
          </div>

          <ul class="field-list">
            {#each current.fields as field}
              <li class="field-item" class:included={field.included} class:higher={!field.included}>
                <span class="field-check">{field.included ? '\u2713' : ''}</span>
                <span class="field-label">
                  {field.name}
                  {#if field.included && field.sample}
                    <span class="field-sample" title={field.sample}>{field.sample}</span>
                  {/if}
                </span>
                {#if field.included && field.count && field.count > 1}
                  <span class="field-count">{field.count}x</span>
                {/if}
                {#if !field.included && field.level}
                  <span class="field-level-tag">{field.level}</span>
                {/if}
              </li>
            {/each}
          </ul>
        </div>

        <div class="level-detail-right">
          <div class="level-desc-block">
            <div class="level-desc-text">{@html current.desc}</div>
          </div>

          <div class="detail-stat">
            <div class="detail-stat-label">Items</div>
            <div class="detail-stat-value">{current.items}</div>
            <div class="detail-stat-note">{current.itemsNote}</div>
          </div>

          <div class="detail-stat">
            <div class="detail-stat-label">Estimated Time</div>
            <div class="detail-stat-value">{current.time}</div>
            <div class="detail-stat-note">{current.timeNote}</div>
          </div>

          <div class="detail-stat">
            <div class="detail-stat-label">Method</div>
            <div class="detail-stat-value small">{current.method}</div>
          </div>
        </div>
      </div>
    {/key}
  </div>
</section>

<style>
  .levels {
    background: var(--bg);
    padding: clamp(60px, 8vw, 100px) clamp(24px, 5vw, 80px);
    border-top: 1px solid var(--border);
  }

  .levels-inner {
    max-width: 760px;
    margin: 0 auto;
  }

  .levels-eyebrow {
    font-size: 11px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--text-3);
    margin-bottom: 12px;
  }

  .levels-heading {
    font-family: var(--serif);
    font-size: clamp(1.8rem, 3vw, 2.5rem);
    font-weight: 400;
    letter-spacing: -0.02em;
    color: var(--text);
    margin-bottom: 8px;
  }

  .levels-sub {
    font-size: 15px;
    font-weight: 300;
    color: var(--text-2);
    margin-bottom: 56px;
    max-width: 50ch;
    line-height: 1.6;
  }

  .levels-sub :global(strong) {
    font-weight: 500;
    color: var(--text);
  }

  /* The rail */
  .level-rail {
    position: relative;
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 0;
    margin-bottom: 48px;
  }

  .level-rail::before {
    content: '';
    position: absolute;
    top: 7px;
    left: 24px;
    right: 24px;
    height: 1px;
    background: var(--text-3);
  }

  .level-rail-fill {
    position: absolute;
    top: 7px;
    left: 24px;
    height: 1px;
    background: var(--text);
    transition: width 0.5s cubic-bezier(0.25, 0.1, 0.25, 1.0);
    z-index: 0;
    max-width: calc(100% - 48px);
  }

  .level-stop {
    display: flex;
    flex-direction: column;
    align-items: center;
    cursor: pointer;
    flex: 1;
    position: relative;
    z-index: 1;
    user-select: none;
    -webkit-user-select: none;
    background: none;
    border: none;
    padding: 0;
  }

  .level-dot {
    width: 15px;
    height: 15px;
    border-radius: 50%;
    border: 1.5px solid var(--text-3);
    background: var(--bg);
    transition: all 0.4s cubic-bezier(0.25, 0.1, 0.25, 1.0);
    margin-bottom: 12px;
    position: relative;
  }

  .level-stop:hover .level-dot {
    border-color: var(--text-2);
  }

  .level-stop.active .level-dot {
    border-color: var(--text);
  }

  .level-stop.selected .level-dot {
    border-color: var(--text);
    background: var(--text);
  }

  .level-stop.selected .level-dot::after {
    content: '';
    position: absolute;
    top: 50%;
    left: 50%;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--bg);
    transform: translate(-50%, -50%);
  }

  .level-code {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 500;
    color: var(--text-3);
    letter-spacing: 0.02em;
    margin-bottom: 4px;
    transition: color 0.3s cubic-bezier(0.25, 0.1, 0.25, 1.0);
  }

  .level-stop:hover .level-code {
    color: var(--text-2);
  }

  .level-stop.active .level-code {
    color: var(--text);
  }

  .level-name {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 400;
    color: var(--text-2);
    transition: color 0.3s cubic-bezier(0.25, 0.1, 0.25, 1.0);
  }

  .level-stop.selected .level-name {
    color: var(--text);
    font-weight: 500;
  }

  /* Adaptive badge */
  .adaptive-badge {
    font-size: 9px;
    font-weight: 600;
    color: #34C759;
    background: rgba(52, 199, 89, 0.12);
    padding: 2px 6px;
    border-radius: 3px;
    margin-left: 8px;
    letter-spacing: 0.05em;
    vertical-align: middle;
  }

  /* Expanded detail panel */
  .level-detail {
    border-top: 1px solid var(--border);
    padding-top: 40px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 48px;
    animation: breatheIn 0.5s cubic-bezier(0.25, 0.1, 0.25, 1.0) forwards;
  }

  @keyframes breatheIn {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .level-detail-site {
    font-family: var(--serif);
    font-size: 20px;
    font-weight: 400;
    letter-spacing: -0.01em;
    color: var(--text);
    margin-bottom: 4px;
  }

  .level-detail-level {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 400;
    color: var(--text-2);
    letter-spacing: 0.02em;
    margin-bottom: 24px;
  }

  /* Field checklist */
  .field-list {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .field-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 0;
    font-size: 14px;
    font-weight: 400;
    line-height: 1;
    border-bottom: 1px solid var(--border);
  }

  .field-item:last-child {
    border-bottom: none;
  }

  .field-item.included {
    color: var(--text);
  }

  .field-item.included .field-check {
    color: var(--green);
  }

  .field-item.higher {
    color: var(--text-3);
  }

  .field-item.higher .field-check {
    visibility: hidden;
  }

  .field-check {
    width: 16px;
    flex-shrink: 0;
    font-size: 14px;
    text-align: center;
  }

  .field-label {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .field-sample {
    font-size: 11px;
    color: var(--text-3);
    font-weight: 300;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 200px;
    display: block;
  }

  .field-count {
    font-family: var(--mono);
    font-size: 10px;
    color: var(--text-3);
    flex-shrink: 0;
  }

  .field-level-tag {
    font-family: var(--mono);
    font-size: 10px;
    color: var(--text-3);
    letter-spacing: 0.02em;
  }

  /* Right column stats */
  .level-desc-block {
    padding: 24px 0;
    border-bottom: 1px solid var(--border);
  }

  .level-desc-text {
    font-size: 14px;
    font-weight: 300;
    color: var(--text-2);
    line-height: 1.6;
  }

  .level-desc-text :global(strong) {
    font-weight: 500;
    color: var(--text);
  }

  .detail-stat {
    padding: 20px 0;
    border-bottom: 1px solid var(--border);
  }

  .detail-stat:last-child {
    border-bottom: none;
  }

  .detail-stat-label {
    font-size: 11px;
    font-weight: 400;
    color: var(--text-3);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin-bottom: 6px;
  }

  .detail-stat-value {
    font-family: var(--mono);
    font-size: 22px;
    font-weight: 500;
    letter-spacing: -0.02em;
    color: var(--text);
  }

  .detail-stat-value.small {
    font-size: 15px;
    font-weight: 400;
  }

  .detail-stat-note {
    font-size: 12px;
    font-weight: 300;
    color: var(--text-2);
    margin-top: 4px;
  }

  /* Responsive */
  @media (max-width: 768px) {
    .level-detail {
      grid-template-columns: 1fr;
      gap: 32px;
    }
  }

  @media (max-width: 640px) {
    .level-rail {
      gap: 4px;
    }

    .level-name {
      font-size: 11px;
    }

    .level-code {
      font-size: 10px;
    }
  }
</style>
