<script lang="ts">
  import { onMount } from 'svelte';
  import { analyzeAdaptive, createJob, startJob } from '../lib/api';
  import type { AdaptiveAnalysis } from '../lib/types';

  interface Props {
    url: string;
    onAnalysis?: (analysis: AdaptiveAnalysis) => void;
  }

  let { url, onAnalysis }: Props = $props();

  let loading = $state(true);
  let analysisTime = $state(0);
  let analysis = $state<AdaptiveAnalysis | null>(null);
  let error = $state('');

  const PIPELINE = [
    { name: 'BLAKE3', color: '#5AC8FA' },
    { name: 'Argon2id', color: '#AF52DE' },
    { name: 'AES-256', color: '#FF9500' },
    { name: 'XChaCha20', color: '#FF3B30' },
    { name: 'ML-KEM', color: '#34C759' },
  ];

  const PAGE_TYPE_LABELS: Record<string, string> = {
    product_detail: 'Product Detail',
    product_listing: 'Product Listing',
    search_results: 'Search Results',
    article: 'Article',
    recipe: 'Recipe',
    job_listing: 'Job Listing',
    real_estate: 'Real Estate',
    category_page: 'Category Page',
    homepage: 'Homepage',
    generic: 'Generic Page',
  };

  const DIFFICULTY_LABELS: Record<string, { label: string; bars: number }> = {
    easy: { label: 'Easy', bars: 1 },
    moderate: { label: 'Moderate', bars: 2 },
    hard: { label: 'Hard', bars: 3 },
    very_hard: { label: 'Very Hard', bars: 4 },
    extreme: { label: 'Extreme', bars: 5 },
  };

  const LEVEL_COLORS: Record<string, string> = {
    L1: '#7BA68C',
    L2: '#8B9DC3',
    L3: '#D4A574',
    L4: '#C4897A',
    L5: '#AF52DE',
  };

  function parseDomain(u: string): string {
    try {
      return new URL(u).hostname;
    } catch {
      return u.replace(/^https?:\/\//, '').split('/')[0];
    }
  }

  async function doAnalysis() {
    loading = true;
    error = '';
    const start = performance.now();

    try {
      const res = await analyzeAdaptive(url);
      analysisTime = parseFloat(((performance.now() - start) / 1000).toFixed(1));
      analysis = res;
      if (onAnalysis) onAnalysis(res);
      window.dispatchEvent(new CustomEvent('tallow:analysis', { detail: res }));
    } catch (e: any) {
      error = e?.message || 'Analysis failed';
      analysisTime = parseFloat(((performance.now() - start) / 1000).toFixed(1));
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    if (!url && typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search);
      url = params.get('url') || '';
    }
    if (url) doAnalysis();
    else loading = false;
  });

  let difficultyInfo = $derived(
    analysis ? (DIFFICULTY_LABELS[analysis.difficulty] || { label: analysis.difficulty, bars: 2 }) : { label: '', bars: 0 }
  );

  async function startScrape() {
    if (!analysis) return;
    try {
      const job = await createJob({
        name: `Scrape ${analysis.domain}`,
        config: { urls: [url], level: analysis.recommended_level },
      });
      await startJob(job.id);
      window.location.href = `/jobs/${job.id}`;
    } catch (e: any) {
      alert('Failed to start job: ' + (e.message || 'Unknown error'));
    }
  }
</script>

<section class="cinematic-section">
  <div class="cinematic-inner">
    {#if loading}
      <div class="analysis-loading">
        <p class="section-label">Site Analysis</p>
        <h2 class="analysis-domain">{parseDomain(url) || 'Analyzing...'}</h2>
        <div class="analysis-status scanning">
          <span class="status-dot scanning-dot"></span>
          Scanning HTML structure...
        </div>
      </div>
    {:else if error}
      <p class="section-label">Site Analysis</p>
      <h2 class="analysis-domain">{parseDomain(url)}</h2>
      <div class="analysis-status error">
        <span class="status-dot error-dot"></span>
        Failed: {error}
      </div>
    {:else if analysis}
      <p class="section-label">Site Analysis</p>
      <h2 class="analysis-domain">{analysis.domain}</h2>
      <div class="analysis-status">
        <span class="status-dot"></span>
        Analyzed in {analysisTime}s
      </div>

      <!-- Badges row -->
      <div class="badges-row">
        <span class="badge badge-type">{PAGE_TYPE_LABELS[analysis.page_type] || analysis.page_type}</span>
        {#each analysis.stats.frameworks_detected as fw}
          <span class="badge badge-framework">{fw}</span>
        {/each}
        {#each analysis.stats.structured_data_types as sd}
          <span class="badge badge-schema">{sd}</span>
        {/each}
      </div>

      <!-- Metrics grid -->
      <div class="metrics-grid">
        <div class="metric-cell">
          <div class="metric-label">Protection</div>
          <div class="metric-value" class:amber-value={analysis.vendor && analysis.vendor !== 'None'}>
            {analysis.vendor || 'None detected'}
          </div>
        </div>
        <div class="metric-cell">
          <div class="metric-label">Difficulty</div>
          <div class="difficulty-row">
            {#each Array(5) as _, i}
              <div class="difficulty-bar" class:filled={i < difficultyInfo.bars}></div>
            {/each}
            <span class="difficulty-text">{difficultyInfo.label}</span>
          </div>
        </div>
        <div class="metric-cell">
          <div class="metric-label">Confidence</div>
          <div class="metric-value">{analysis.vendor_confidence.toFixed(1)}%</div>
        </div>
        <div class="metric-cell">
          <div class="metric-label">Items Detected</div>
          <div class="metric-value">{analysis.stats.estimated_items.toLocaleString()}</div>
        </div>
        <div class="metric-cell">
          <div class="metric-label">Pages</div>
          <div class="metric-value">{analysis.stats.estimated_pages.toLocaleString()}</div>
        </div>
        <div class="metric-cell">
          <div class="metric-label">Links</div>
          <div class="metric-value">{analysis.stats.total_links.toLocaleString()}</div>
          <div class="metric-sub">{analysis.stats.internal_links} int / {analysis.stats.external_links} ext</div>
        </div>
      </div>

      <!-- Capabilities row -->
      <div class="capabilities-row">
        <div class="cap-item" class:cap-on={analysis.stats.has_pagination}>
          <span class="cap-dot"></span> Pagination
        </div>
        <span class="cap-sep">&middot;</span>
        <div class="cap-item" class:cap-on={analysis.stats.has_sitemap}>
          <span class="cap-dot"></span> Sitemap
        </div>
        <span class="cap-sep">&middot;</span>
        <div class="cap-item" class:cap-on={analysis.stats.has_search}>
          <span class="cap-dot"></span> Search
        </div>
        <span class="cap-sep">&middot;</span>
        <div class="cap-item" class:cap-on={analysis.stats.has_login}>
          <span class="cap-dot"></span> Login
        </div>
        <span class="cap-sep">&middot;</span>
        <div class="cap-item" class:cap-on={analysis.stats.image_count > 0}>
          <span class="cap-dot"></span> {analysis.stats.image_count} Images
        </div>
      </div>

      <!-- Detected fields grid -->
      {#if analysis.levels.length > 0}
        {@const allFields = analysis.levels.flatMap(l => l.fields)}
        {@const uniqueFields = allFields.filter((f, i, arr) => arr.findIndex(x => x.name === f.name) === i)}
        {#if uniqueFields.length > 0}
          <div class="fields-section">
            <div class="fields-heading">Detected Fields ({uniqueFields.length})</div>
            <div class="fields-grid">
              {#each uniqueFields.slice(0, 12) as field}
                <div class="field-card">
                  <span class="field-level-badge" style="background:{LEVEL_COLORS[field.min_level] || '#8B9DC3'}20; color:{LEVEL_COLORS[field.min_level] || '#8B9DC3'}">{field.min_level}</span>
                  <div class="field-name">{field.name.replace(/_/g, ' ')}</div>
                  <div class="field-selector">{field.selector}</div>
                  <div class="field-sample">{field.sample_value}</div>
                  {#if field.count > 1}
                    <div class="field-count">{field.count}x</div>
                  {/if}
                </div>
              {/each}
            </div>
            {#if uniqueFields.length > 12}
              <div class="fields-overflow">+{uniqueFields.length - 12} more fields detected</div>
            {/if}
          </div>
        {/if}
      {/if}

      <!-- Crypto pipeline -->
      <div class="crypto-section">
        <div class="crypto-label">Encryption Pipeline</div>
        <div class="crypto-pipeline">
          {#each PIPELINE.slice(0, analysis.crypto_layers) as node, i}
            {#if i > 0}
              <div class="crypto-line"></div>
            {/if}
            <div class="crypto-node">
              <div class="crypto-dot" style="background:{node.color}"></div>
              <span class="crypto-name">{node.name}</span>
            </div>
          {/each}
        </div>
      </div>

      <!-- Recommendation + Start -->
      <div class="rec-bar">
        <span class="rec-text">Recommended: <strong>{analysis.recommended_level}</strong> extraction level for {analysis.domain}</span>
        <button class="rec-btn" onclick={startScrape}>Start</button>
      </div>
    {/if}
  </div>
</section>

<style>
  /* ── CINEMATIC DARK SECTION ── */
  .cinematic-section {
    position: relative;
    width: 100vw;
    margin-left: calc(-50vw + 50%);
    background: linear-gradient(180deg, #0C0C0C 0%, #111111 100%);
    color: #F5F5F7;
    padding: clamp(80px, 12vw, 160px) 48px;
    overflow: hidden;
  }

  /* Smooth gradient blend at top */
  .cinematic-section::before {
    content: '';
    position: absolute;
    top: -1px;
    left: 0;
    right: 0;
    height: 120px;
    background: linear-gradient(180deg, var(--bg, #FEFDFB) 0%, #0C0C0C 100%);
    pointer-events: none;
  }

  /* Smooth gradient blend at bottom */
  .cinematic-section::after {
    content: '';
    position: absolute;
    bottom: -1px;
    left: 0;
    right: 0;
    height: 120px;
    background: linear-gradient(0deg, var(--bg, #FEFDFB) 0%, #111111 100%);
    pointer-events: none;
  }

  .cinematic-inner {
    max-width: 1200px;
    margin: 0 auto;
    position: relative;
    z-index: 1;
  }

  .analysis-loading {
    min-height: 200px;
  }

  /* ── Section label ── */
  .section-label {
    font-family: var(--sans);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: rgba(255, 255, 255, 0.25);
    margin: 0 0 16px 0;
  }

  /* ── Domain name ── */
  .analysis-domain {
    font-family: var(--serif);
    font-size: clamp(48px, 6vw, 80px);
    font-weight: 400;
    letter-spacing: -0.02em;
    line-height: 1.05;
    color: #F5F5F7;
    margin: 0 0 12px 0;
  }

  /* ── Status line ── */
  .analysis-status {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 400;
    color: #7BA68C;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 40px;
  }

  .analysis-status.scanning { color: #D4A574; }
  .analysis-status.error { color: #C4897A; }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #7BA68C;
    flex-shrink: 0;
    animation: status-pulse 2s ease-in-out infinite;
  }

  .scanning-dot { background: #D4A574; }
  .error-dot { background: #C4897A; animation: none; }

  @keyframes status-pulse {
    0%, 100% { opacity: 0.5; transform: scale(1); }
    50% { opacity: 1; transform: scale(1.4); }
  }

  /* ── Badges row ── */
  .badges-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 40px;
  }

  .badge {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 400;
    padding: 5px 12px;
    border-radius: 100px;
    letter-spacing: 0.02em;
  }

  .badge-type {
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.7);
  }

  .badge-framework {
    background: transparent;
    border: 0.5px solid rgba(255, 255, 255, 0.12);
    color: rgba(255, 255, 255, 0.5);
  }

  .badge-schema {
    background: transparent;
    border: 0.5px solid rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.4);
  }

  /* ── Metrics grid ── */
  .metrics-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    margin-bottom: 32px;
  }

  .metric-cell {
    padding: 24px 28px;
    border-bottom: 0.5px solid rgba(255, 255, 255, 0.06);
    border-right: 0.5px solid rgba(255, 255, 255, 0.06);
  }

  .metric-cell:nth-child(3n) { border-right: none; }
  .metric-cell:nth-last-child(-n+3) { border-bottom: none; }

  .metric-label {
    font-family: var(--sans);
    font-size: 10px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.35);
    text-transform: uppercase;
    letter-spacing: 0.2em;
    margin-bottom: 10px;
  }

  .metric-value {
    font-family: var(--sans);
    font-size: 22px;
    font-weight: 500;
    color: #F5F5F7;
    letter-spacing: -0.01em;
  }

  .metric-sub {
    font-family: var(--mono);
    font-size: 11px;
    color: rgba(255, 255, 255, 0.3);
    margin-top: 4px;
  }

  .amber-value { color: #D4A574; }

  /* ── Difficulty bars ── */
  .difficulty-row {
    display: flex;
    align-items: center;
    gap: 3px;
  }

  .difficulty-bar {
    width: 24px;
    height: 4px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.08);
    transition: background 0.3s ease;
  }

  .difficulty-bar.filled {
    background: linear-gradient(90deg, #D4A574, #C4897A);
  }

  .difficulty-text {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 400;
    color: rgba(255, 255, 255, 0.5);
    margin-left: 10px;
  }

  /* ── Capabilities row ── */
  .capabilities-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 20px 0;
    margin-bottom: 32px;
    border-bottom: 0.5px solid rgba(255, 255, 255, 0.06);
  }

  .cap-item {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--mono);
    font-size: 12px;
    color: rgba(255, 255, 255, 0.25);
  }

  .cap-sep {
    color: rgba(255, 255, 255, 0.1);
    font-size: 12px;
  }

  .cap-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.12);
    transition: background 0.3s;
  }

  .cap-item.cap-on {
    color: rgba(255, 255, 255, 0.6);
  }

  .cap-item.cap-on .cap-dot {
    background: #7BA68C;
  }

  /* ── Detected fields ── */
  .fields-section {
    margin-bottom: 40px;
  }

  .fields-heading {
    font-family: var(--sans);
    font-size: 10px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.25);
    text-transform: uppercase;
    letter-spacing: 0.2em;
    margin-bottom: 20px;
  }

  .fields-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }

  .field-card {
    background: rgba(255, 255, 255, 0.04);
    border-radius: 12px;
    padding: 16px 18px;
    position: relative;
  }

  .field-level-badge {
    position: absolute;
    top: 12px;
    right: 12px;
    font-family: var(--mono);
    font-size: 9px;
    font-weight: 500;
    padding: 2px 6px;
    border-radius: 4px;
    letter-spacing: 0.04em;
  }

  .field-name {
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 500;
    color: #F5F5F7;
    text-transform: capitalize;
    margin-bottom: 6px;
    padding-right: 36px;
  }

  .field-selector {
    font-family: var(--mono);
    font-size: 11px;
    color: rgba(255, 255, 255, 0.3);
    margin-bottom: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .field-sample {
    font-family: var(--mono);
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .field-count {
    position: absolute;
    bottom: 12px;
    right: 12px;
    font-family: var(--mono);
    font-size: 10px;
    color: rgba(255, 255, 255, 0.2);
  }

  .fields-overflow {
    font-family: var(--mono);
    font-size: 12px;
    color: rgba(255, 255, 255, 0.25);
    margin-top: 16px;
    text-align: center;
  }

  /* ── Crypto pipeline ── */
  .crypto-section {
    padding: 32px 0;
    border-top: 0.5px solid rgba(255, 255, 255, 0.06);
  }

  .crypto-label {
    font-family: var(--sans);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: rgba(255, 255, 255, 0.25);
    margin-bottom: 20px;
  }

  .crypto-pipeline {
    display: flex;
    align-items: center;
    gap: 0;
  }

  .crypto-node {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .crypto-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    animation: crypto-pulse 2s ease-in-out infinite;
  }

  .crypto-node:nth-child(1) .crypto-dot { animation-delay: 0s; }
  .crypto-node:nth-child(3) .crypto-dot { animation-delay: 0.2s; }
  .crypto-node:nth-child(5) .crypto-dot { animation-delay: 0.4s; }
  .crypto-node:nth-child(7) .crypto-dot { animation-delay: 0.6s; }
  .crypto-node:nth-child(9) .crypto-dot { animation-delay: 0.8s; }

  @keyframes crypto-pulse {
    0%, 100% { opacity: 0.4; transform: scale(1); }
    50% { opacity: 1; transform: scale(1.3); }
  }

  .crypto-name {
    font-family: var(--mono);
    font-size: 10px;
    color: rgba(255, 255, 255, 0.4);
  }

  .crypto-line {
    width: 40px;
    height: 0.5px;
    background: rgba(255, 255, 255, 0.1);
    margin: 0 8px;
    align-self: flex-start;
    margin-top: 5px;
  }

  /* ── Recommendation bar ── */
  .rec-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 28px 0;
    border-top: 0.5px solid rgba(255, 255, 255, 0.06);
    gap: 24px;
  }

  .rec-text {
    font-family: var(--sans);
    font-size: 15px;
    font-weight: 300;
    color: rgba(255, 255, 255, 0.6);
    line-height: 1.5;
  }

  .rec-text :global(strong) {
    color: #F5F5F7;
    font-weight: 500;
  }

  .rec-btn {
    height: 42px;
    padding: 0 28px;
    font-size: 14px;
    font-weight: 500;
    font-family: var(--sans);
    background: #F5F5F7;
    color: #0C0C0C;
    border: none;
    border-radius: 12px;
    cursor: pointer;
    transition: all 0.3s cubic-bezier(0.25, 0.1, 0.25, 1.0);
    letter-spacing: -0.01em;
    flex-shrink: 0;
    white-space: nowrap;
  }

  .rec-btn:hover {
    background: #fff;
    transform: translateY(-1px);
    box-shadow: 0 4px 16px rgba(255, 255, 255, 0.1);
  }

  /* ── Responsive ── */
  @media (max-width: 1024px) {
    .fields-grid {
      grid-template-columns: repeat(2, 1fr);
    }
  }

  @media (max-width: 768px) {
    .cinematic-section {
      padding: clamp(80px, 12vw, 160px) 24px;
    }

    .analysis-domain {
      font-size: clamp(36px, 6vw, 56px);
    }

    .metrics-grid {
      grid-template-columns: repeat(2, 1fr);
    }

    .metric-cell:nth-child(2n) { border-right: none; }
    .metric-cell:nth-child(3n) { border-right: 0.5px solid rgba(255, 255, 255, 0.06); }

    .fields-grid {
      grid-template-columns: 1fr;
    }

    .rec-bar {
      flex-direction: column;
      align-items: flex-start;
    }

    .rec-btn {
      width: 100%;
      text-align: center;
    }
  }

  @media (max-width: 640px) {
    .metrics-grid {
      grid-template-columns: 1fr;
    }

    .metric-cell {
      border-right: none !important;
    }

    .crypto-pipeline {
      flex-wrap: wrap;
      gap: 12px;
    }

    .crypto-line {
      display: none;
    }

    .crypto-node {
      flex-direction: row;
      gap: 6px;
    }

    .capabilities-row {
      flex-direction: column;
      align-items: flex-start;
      gap: 10px;
    }

    .cap-sep { display: none; }
  }
</style>
