<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import type { AdaptiveAnalysis, LevelPreview, DetectedField, DataSource } from '../lib/types';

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
    dataSources: DataSource[];
    totalItems: number;
    fieldsPerItem: number;
    exampleItem: Record<string, any> | null;
  }

  const defaultLevelData: Record<number, LevelInfo> = {
    1: {
      name: 'Scout', code: 'L1',
      desc: '<strong>Scout</strong> performs a fast surface scan. Grabs titles, prices, and URLs only. No browser needed -- pure HTTP with stealth headers.',
      items: '~12,000', itemsNote: 'titles + prices only',
      time: '~2 min', timeNote: 'direct HTTP, no rendering',
      method: 'HTTP fetch + stealth headers',
      dataSources: [], totalItems: 12000, fieldsPerItem: 3, exampleItem: null,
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
      dataSources: [], totalItems: 32400, fieldsPerItem: 6, exampleItem: null,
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
      dataSources: [], totalItems: 48000, fieldsPerItem: 8, exampleItem: null,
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
      dataSources: [], totalItems: 48000, fieldsPerItem: 10, exampleItem: null,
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
      dataSources: [], totalItems: 48000, fieldsPerItem: 12, exampleItem: null,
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

  function buildAdaptiveLevelData(a: AdaptiveAnalysis): Record<number, LevelInfo> {
    const result: Record<number, LevelInfo> = {};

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

      fields.sort((a, b) => {
        if (a.included && !b.included) return -1;
        if (!a.included && b.included) return 1;
        return a.name.localeCompare(b.name);
      });

      const sourceNote = lp.data_sources?.length
        ? lp.data_sources.map(s => `${s.name} (${s.item_count.toLocaleString()})`).join(' + ')
        : `from ${a.stats.estimated_pages} page${a.stats.estimated_pages !== 1 ? 's' : ''}`;

      result[info.index] = {
        name: lp.level_name,
        code: lp.level,
        desc: `<strong>${lp.level_name}</strong> -- ${lp.description}`,
        items: (lp.total_items || lp.estimated_items).toLocaleString(),
        itemsNote: sourceNote,
        time: lp.estimated_time,
        timeNote: lp.method,
        method: lp.method,
        fields,
        dataSources: lp.data_sources || [],
        totalItems: lp.total_items || lp.estimated_items,
        fieldsPerItem: lp.total_fields_per_item || fields.filter(f => f.included).length,
        exampleItem: lp.example_item || null,
      };
    }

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

  let showExample = $state(false);

  function selectLevel(level: number) {
    currentLevel = level;
    showExample = false;
  }

  function toggleExample() {
    showExample = !showExample;
  }
</script>

<section class="levels-section">
  <div class="levels-inner">
    <div class="levels-overline">Extraction Depth</div>
    <h2 class="levels-title">Choose your level.</h2>
    <p class="levels-subtitle">
      {#if isAdaptive}
        Fields detected from <strong>{analysis?.domain}</strong>. Each level shows what is actually extractable from this site.
      {:else}
        Each level adds more data fields, more processing, and more time. Choose what you need.
      {/if}
    </p>

    <!-- Level rail -->
    <div class="rail">
      <div class="rail-line"></div>
      <div class="rail-fill" style="width:{fillPct}%"></div>

      {#each [1, 2, 3, 4, 5] as level}
        <button
          class="rail-stop"
          class:active={level <= currentLevel}
          class:selected={level === currentLevel}
          onclick={() => selectLevel(level)}
        >
          <div class="rail-dot"></div>
          <div class="rail-code">{levelData[level].code}</div>
          <div class="rail-name">{levelData[level].name}</div>
        </button>
      {/each}
    </div>

    <!-- Detail panel -->
    {#key currentLevel}
      <div class="detail-panel">
        <div class="detail-left">
          <div class="detail-domain">{domain || 'Select a site'}</div>
          <div class="detail-level-label">
            {current.code} {current.name.toUpperCase()}
            {#if isAdaptive}
              <span class="adaptive-tag">ADAPTIVE</span>
            {/if}
          </div>

          <ul class="checklist">
            {#each current.fields as field}
              <li class="check-item" class:included={field.included} class:grayed={!field.included}>
                <span class="check-mark">{field.included ? '\u2713' : ''}</span>
                <span class="check-label">
                  {field.name}
                  {#if field.included && field.sample}
                    <span class="check-sample" title={field.sample}>{field.sample}</span>
                  {/if}
                </span>
                {#if field.included && field.count && field.count > 1}
                  <span class="check-count">{field.count}x</span>
                {/if}
                {#if !field.included && field.level}
                  <span class="check-level-tag">{field.level}</span>
                {/if}
              </li>
            {/each}
          </ul>
        </div>

        <div class="detail-right">
          <div class="desc-block">
            <div class="desc-text">{@html current.desc}</div>
          </div>

          <div class="stat-row">
            <div class="stat-block">
              <div class="stat-label">Items</div>
              <div class="stat-value">{current.items}</div>
              <div class="stat-note">{current.itemsNote}</div>
            </div>

            <div class="stat-block">
              <div class="stat-label">Fields / Item</div>
              <div class="stat-value">{current.fieldsPerItem}</div>
              <div class="stat-note">data points per record</div>
            </div>
          </div>

          <div class="stat-block">
            <div class="stat-label">Estimated Time</div>
            <div class="stat-value">{current.time}</div>
            <div class="stat-note">{current.timeNote}</div>
          </div>

          {#if isAdaptive && current.dataSources.length > 0}
            <div class="sources-block">
              <div class="stat-label">Data Sources</div>
              <ul class="sources-list">
                {#each current.dataSources as source}
                  <li class="source-item" class:inaccessible={!source.accessible}>
                    <div class="source-header">
                      <span class="source-name">
                        {#if source.accessible}
                          <span class="api-badge api-available">AVAILABLE</span>
                        {:else}
                          <span class="api-badge api-blocked">BLOCKED</span>
                        {/if}
                        {source.name}
                      </span>
                      {#if source.accessible}
                        <span class="source-count">{source.item_count.toLocaleString()} items</span>
                      {:else}
                        <span class="source-count blocked-count">0 items</span>
                      {/if}
                    </div>
                    <div class="source-url">{source.url}</div>
                    {#if source.accessible && source.fields.length > 0}
                      <div class="source-fields">
                        {source.fields.slice(0, 8).join(', ')}{source.fields.length > 8 ? ` +${source.fields.length - 8} more` : ''}
                      </div>
                    {/if}
                    {#if !source.accessible && source.sample_value}
                      <div class="source-blocked-msg">{source.sample_value}</div>
                    {:else if source.sample_value}
                      <div class="source-sample">{source.sample_value}</div>
                    {/if}
                  </li>
                {/each}
              </ul>
            </div>
          {/if}

          {#if current.exampleItem}
            <div class="example-block">
              <button class="example-toggle" onclick={toggleExample}>
                {showExample ? 'Hide' : 'Show'} example item
                <span class="toggle-arrow">{showExample ? '\u25B2' : '\u25BC'}</span>
              </button>
              {#if showExample}
                <pre class="example-json">{JSON.stringify(current.exampleItem, null, 2)}</pre>
              {/if}
            </div>
          {/if}

          <div class="stat-block last">
            <div class="stat-label">Method</div>
            <div class="stat-value method">{current.method}</div>
          </div>
        </div>
      </div>
    {/key}
  </div>
</section>

<style>
  /* ── LEVEL SELECTOR — CREAM/LIGHT SECTION ── */
  .levels-section {
    background: var(--bg);
    padding: 80px 48px;
  }

  .levels-inner {
    max-width: 1200px;
    margin: 0 auto;
  }

  /* ── Overline ── */
  .levels-overline {
    font-family: var(--sans);
    font-size: 11px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.25em;
    color: var(--text-3);
    margin-bottom: 12px;
  }

  /* ── Title ── */
  .levels-title {
    font-family: var(--serif);
    font-size: 40px;
    font-weight: 400;
    letter-spacing: -0.02em;
    color: var(--text);
    margin: 0 0 12px 0;
    line-height: 1.1;
  }

  /* ── Subtitle ── */
  .levels-subtitle {
    font-family: var(--sans);
    font-size: 15px;
    font-weight: 300;
    color: var(--text-2);
    margin: 0 0 56px 0;
    max-width: 50ch;
    line-height: 1.6;
  }

  .levels-subtitle :global(strong) {
    font-weight: 500;
    color: var(--text);
  }

  /* ── Rail ── */
  .rail {
    position: relative;
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    margin-bottom: 48px;
  }

  .rail-line {
    position: absolute;
    top: 6px;
    left: 10%;
    right: 10%;
    height: 0.5px;
    background: var(--border);
  }

  .rail-fill {
    position: absolute;
    top: 6px;
    left: 10%;
    height: 0.5px;
    background: var(--text);
    transition: width 0.5s cubic-bezier(0.25, 0.1, 0.25, 1.0);
    z-index: 0;
    max-width: 80%;
  }

  .rail-stop {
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

  .rail-dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 1.5px solid var(--border);
    background: var(--bg);
    transition: all 0.4s cubic-bezier(0.25, 0.1, 0.25, 1.0);
    margin-bottom: 12px;
  }

  .rail-stop:hover .rail-dot {
    border-color: var(--text-2);
  }

  .rail-stop.active .rail-dot {
    border-color: var(--text);
  }

  .rail-stop.selected .rail-dot {
    border-color: var(--text);
    background: var(--text);
  }

  .rail-code {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 400;
    color: var(--text-3);
    letter-spacing: 0.02em;
    margin-bottom: 4px;
    transition: color 0.3s;
  }

  .rail-stop:hover .rail-code { color: var(--text-2); }
  .rail-stop.active .rail-code { color: var(--text); }

  .rail-name {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 400;
    color: var(--text-3);
    transition: all 0.3s;
  }

  .rail-stop.selected .rail-name {
    color: var(--text);
    font-weight: 500;
  }

  .rail-stop.active .rail-name {
    color: var(--text-2);
  }

  /* ── Adaptive badge ── */
  .adaptive-tag {
    font-size: 9px;
    font-weight: 600;
    color: var(--green);
    background: rgba(40, 167, 69, 0.1);
    padding: 2px 6px;
    border-radius: 3px;
    margin-left: 8px;
    letter-spacing: 0.05em;
    vertical-align: middle;
  }

  /* ── Detail panel ── */
  .detail-panel {
    border-top: 0.5px solid var(--border);
    padding-top: 40px;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 48px;
    animation: panel-in 0.5s cubic-bezier(0.25, 0.1, 0.25, 1.0) forwards;
  }

  @keyframes panel-in {
    from { opacity: 0; transform: translateY(8px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .detail-domain {
    font-family: var(--serif);
    font-size: 24px;
    font-weight: 400;
    letter-spacing: -0.01em;
    color: var(--text);
    margin-bottom: 4px;
  }

  .detail-level-label {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 400;
    color: var(--text-2);
    letter-spacing: 0.02em;
    margin-bottom: 24px;
  }

  /* ── Field checklist ── */
  .checklist {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .check-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 0;
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 400;
    line-height: 1;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .check-item:last-child { border-bottom: none; }

  .check-item.included { color: var(--text); }
  .check-item.included .check-mark { color: var(--green); }

  .check-item.grayed { color: var(--text-3); }
  .check-item.grayed .check-mark { visibility: hidden; }

  .check-mark {
    width: 16px;
    flex-shrink: 0;
    font-size: 14px;
    text-align: center;
  }

  .check-label {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .check-sample {
    font-size: 11px;
    color: var(--text-3);
    font-weight: 300;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 200px;
    display: block;
  }

  .check-count {
    font-family: var(--mono);
    font-size: 10px;
    color: var(--text-3);
    flex-shrink: 0;
  }

  .check-level-tag {
    font-family: var(--mono);
    font-size: 10px;
    color: var(--text-3);
    letter-spacing: 0.02em;
  }

  /* ── Right column ── */
  .desc-block {
    padding: 24px 0;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .desc-text {
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 300;
    color: var(--text-2);
    line-height: 1.6;
  }

  .desc-text :global(strong) {
    font-weight: 500;
    color: var(--text);
  }

  .stat-block {
    padding: 20px 0;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .stat-block.last { border-bottom: none; }

  /* ── Stat row (side by side) ── */
  .stat-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .stat-row .stat-block {
    border-bottom: none;
  }

  /* ── Data sources ── */
  .sources-block {
    padding: 20px 0;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .sources-list {
    list-style: none;
    padding: 0;
    margin: 8px 0 0 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .source-item {
    background: var(--bg-alt, rgba(0,0,0,0.02));
    border: 0.5px solid var(--border-subtle);
    border-radius: 6px;
    padding: 10px 12px;
    transition: border-color 0.2s;
  }

  .source-item:hover {
    border-color: var(--border);
  }

  .source-item.inaccessible {
    opacity: 0.7;
    border-color: rgba(220, 53, 69, 0.25);
    background: rgba(220, 53, 69, 0.03);
  }

  /* ── API badges ── */
  .api-badge {
    display: inline-block;
    font-family: var(--mono);
    font-size: 9px;
    font-weight: 600;
    letter-spacing: 0.06em;
    padding: 1px 5px;
    border-radius: 3px;
    margin-right: 6px;
    vertical-align: middle;
  }

  .api-available {
    color: var(--green, #28a745);
    background: rgba(40, 167, 69, 0.1);
    border: 0.5px solid rgba(40, 167, 69, 0.25);
  }

  .api-blocked {
    color: #dc3545;
    background: rgba(220, 53, 69, 0.1);
    border: 0.5px solid rgba(220, 53, 69, 0.25);
  }

  .blocked-count {
    color: var(--text-3);
    opacity: 0.6;
  }

  .source-blocked-msg {
    font-family: var(--sans);
    font-size: 11px;
    color: #dc3545;
    font-weight: 400;
    margin-top: 4px;
    line-height: 1.4;
  }

  .source-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
  }

  .source-name {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
  }

  .source-count {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-2);
    white-space: nowrap;
  }

  .source-url {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
    margin-bottom: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .source-fields {
    font-family: var(--mono);
    font-size: 10px;
    color: var(--text-3);
    line-height: 1.4;
  }

  .source-sample {
    font-family: var(--sans);
    font-size: 11px;
    color: var(--text-2);
    font-style: italic;
    margin-top: 4px;
  }

  /* ── Example item ── */
  .example-block {
    padding: 16px 0;
    border-bottom: 0.5px solid var(--border-subtle);
  }

  .example-toggle {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 400;
    color: var(--text-2);
    background: none;
    border: 0.5px solid var(--border);
    border-radius: 4px;
    padding: 6px 12px;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 6px;
    transition: all 0.2s;
  }

  .example-toggle:hover {
    color: var(--text);
    border-color: var(--text-2);
  }

  .toggle-arrow {
    font-size: 9px;
  }

  .example-json {
    font-family: var(--mono);
    font-size: 11px;
    line-height: 1.5;
    color: var(--text-2);
    background: var(--bg-alt, rgba(0,0,0,0.02));
    border: 0.5px solid var(--border-subtle);
    border-radius: 6px;
    padding: 12px;
    margin-top: 10px;
    overflow-x: auto;
    max-height: 300px;
    overflow-y: auto;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .stat-label {
    font-family: var(--sans);
    font-size: 11px;
    font-weight: 400;
    color: var(--text-3);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin-bottom: 6px;
  }

  .stat-value {
    font-family: var(--mono);
    font-size: 32px;
    font-weight: 500;
    letter-spacing: -0.02em;
    color: var(--text);
  }

  .stat-value.method {
    font-size: 15px;
    font-weight: 400;
  }

  .stat-note {
    font-family: var(--mono);
    font-size: 12px;
    font-weight: 300;
    color: var(--text-2);
    margin-top: 4px;
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .levels-section {
      padding: 60px 24px;
    }

    .levels-title {
      font-size: 32px;
    }

    .detail-panel {
      grid-template-columns: 1fr;
      gap: 32px;
    }

    .detail-domain {
      font-size: 20px;
    }

    .stat-value {
      font-size: 24px;
    }
  }

  @media (max-width: 640px) {
    .rail-name {
      font-size: 11px;
    }

    .rail-code {
      font-size: 10px;
    }

    .rail-dot {
      width: 10px;
      height: 10px;
    }
  }
</style>
