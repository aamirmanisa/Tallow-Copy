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
    // Fallback: read URL from query params if prop is empty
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

<section class="analysis">
  <div class="analysis-inner">
    {#if loading}
      <div class="analysis-loading">
        <div class="analysis-eyebrow">Site Analysis</div>
        <div class="analysis-domain">{parseDomain(url) || 'Analyzing...'}</div>
        <div class="analysis-status scanning">
          <span class="analysis-status-dot scanning-dot"></span>
          Scanning HTML structure...
        </div>
      </div>
    {:else if error}
      <div class="analysis-eyebrow">Site Analysis</div>
      <div class="analysis-domain">{parseDomain(url)}</div>
      <div class="analysis-status" style="color:#FF3B30">
        <span class="analysis-status-dot" style="background:#FF3B30"></span>
        Failed: {error}
      </div>
    {:else if analysis}
      <div class="analysis-eyebrow">Site Analysis</div>
      <div class="analysis-domain">{analysis.domain}</div>
      <div class="analysis-status">
        <span class="analysis-status-dot"></span>
        Analyzed in {analysisTime}s
      </div>

      <!-- Page type + framework badges -->
      <div class="badges">
        <span class="badge badge-type">{PAGE_TYPE_LABELS[analysis.page_type] || analysis.page_type}</span>
        {#each analysis.stats.frameworks_detected as fw}
          <span class="badge badge-framework">{fw}</span>
        {/each}
        {#each analysis.stats.structured_data_types as sd}
          <span class="badge badge-schema">{sd}</span>
        {/each}
      </div>

      <!-- Metrics grid -->
      <div class="metrics">
        <div class="metric">
          <div class="metric-label">Protection</div>
          <div class="metric-value" class:vendor-amber={analysis.vendor && analysis.vendor !== 'None'}>
            {analysis.vendor || 'None detected'}
          </div>
        </div>
        <div class="metric">
          <div class="metric-label">Difficulty</div>
          <div class="dots">
            {#each Array(5) as _, i}
              <div class="dot-bar" class:on={i < difficultyInfo.bars}></div>
            {/each}
            <span class="dot-label">{difficultyInfo.label}</span>
          </div>
        </div>
        <div class="metric">
          <div class="metric-label">Confidence</div>
          <div class="metric-value">{analysis.vendor_confidence.toFixed(1)}%</div>
        </div>
        <div class="metric">
          <div class="metric-label">Items Detected</div>
          <div class="metric-value">{analysis.stats.estimated_items.toLocaleString()}</div>
        </div>
        <div class="metric">
          <div class="metric-label">Pages</div>
          <div class="metric-value">{analysis.stats.estimated_pages.toLocaleString()}</div>
        </div>
        <div class="metric">
          <div class="metric-label">Links</div>
          <div class="metric-value">{analysis.stats.total_links.toLocaleString()}</div>
          <div class="metric-sub">{analysis.stats.internal_links} int / {analysis.stats.external_links} ext</div>
        </div>
      </div>

      <!-- Site capabilities row -->
      <div class="capabilities">
        <div class="cap" class:cap-on={analysis.stats.has_pagination}>
          <span class="cap-dot"></span> Pagination
        </div>
        <div class="cap" class:cap-on={analysis.stats.has_sitemap}>
          <span class="cap-dot"></span> Sitemap
        </div>
        <div class="cap" class:cap-on={analysis.stats.has_search}>
          <span class="cap-dot"></span> Search
        </div>
        <div class="cap" class:cap-on={analysis.stats.has_login}>
          <span class="cap-dot"></span> Login
        </div>
        <div class="cap" class:cap-on={analysis.stats.image_count > 0}>
          <span class="cap-dot"></span> {analysis.stats.image_count} Images
        </div>
      </div>

      <!-- Detected fields -->
      {#if analysis.levels.length > 0}
        {@const allFields = analysis.levels.flatMap(l => l.fields)}
        {@const uniqueFields = allFields.filter((f, i, arr) => arr.findIndex(x => x.name === f.name) === i)}
        {#if uniqueFields.length > 0}
          <div class="fields-section">
            <div class="fields-heading">Detected Fields ({uniqueFields.length})</div>
            <div class="fields-grid">
              {#each uniqueFields.slice(0, 12) as field}
                <div class="field-card">
                  <div class="field-card-header">
                    <span class="field-card-name">{field.name.replace(/_/g, ' ')}</span>
                    <span class="field-card-level">{field.min_level}</span>
                  </div>
                  <div class="field-card-selector">{field.selector}</div>
                  <div class="field-card-sample">{field.sample_value}</div>
                  {#if field.count > 1}
                    <div class="field-card-count">{field.count}x</div>
                  {/if}
                </div>
              {/each}
            </div>
            {#if uniqueFields.length > 12}
              <div class="fields-more">+{uniqueFields.length - 12} more fields detected</div>
            {/if}
          </div>
        {/if}
      {/if}

      <!-- Crypto pipeline -->
      <div class="pipeline">
        <span class="pipeline-label">Encryption</span>
        <div class="pipeline-flow">
          {#each PIPELINE.slice(0, analysis.crypto_layers) as node, i}
            {#if i > 0}
              <div class="pipeline-sep"></div>
            {/if}
            <div class="pipeline-node">
              <span class="pipeline-dot" style="background:{node.color}"></span>
              {node.name}
            </div>
          {/each}
        </div>
      </div>

      <!-- Recommendation -->
      <div class="rec">
        <span class="rec-text">Recommended: <strong>{analysis.recommended_level}</strong> extraction level for {analysis.domain}</span>
        <button class="rec-btn" onclick={startScrape}>Start</button>
      </div>
    {/if}
  </div>
</section>

<style>
  /* Intentionally always dark — Apple.com hero pattern */
  .analysis {
    background: #0C0C0C;
    color: #F5F5F7;
    padding: clamp(60px, 10vw, 120px) clamp(24px, 5vw, 80px);
  }

  .analysis-inner {
    max-width: 760px;
    margin: 0 auto;
  }

  .analysis-loading {
    min-height: 200px;
  }

  .analysis-eyebrow {
    font-size: 11px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: #86868B;
    margin-bottom: 12px;
  }

  .analysis-domain {
    font-family: var(--serif);
    font-size: clamp(2rem, 4vw, 3.5rem);
    font-weight: 400;
    letter-spacing: -0.02em;
    line-height: 1.1;
    margin-bottom: 8px;
    color: #F5F5F7;
  }

  .analysis-status {
    font-size: 13px;
    font-weight: 400;
    color: #28A745;
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 24px;
  }

  .analysis-status.scanning {
    color: #C47F17;
  }

  .analysis-status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #28A745;
    flex-shrink: 0;
  }

  .scanning-dot {
    background: #C47F17;
    animation: pulse 1.5s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }

  /* Badges */
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 32px;
  }

  .badge {
    font-size: 11px;
    font-weight: 500;
    padding: 4px 10px;
    border-radius: 6px;
    letter-spacing: 0.02em;
  }

  .badge-type {
    background: rgba(90, 200, 250, 0.12);
    color: #5AC8FA;
  }

  .badge-framework {
    background: rgba(175, 82, 222, 0.12);
    color: #AF52DE;
  }

  .badge-schema {
    background: rgba(52, 199, 89, 0.12);
    color: #34C759;
  }

  /* Metrics grid */
  .metrics {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 20px;
    overflow: hidden;
    margin-bottom: 24px;
  }

  .metric {
    padding: 28px 32px;
    border-right: 1px solid rgba(255, 255, 255, 0.06);
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }

  .metric:nth-child(3n) {
    border-right: none;
  }

  .metric:nth-last-child(-n+3) {
    border-bottom: none;
  }

  .metric-label {
    font-size: 11px;
    font-weight: 400;
    color: rgba(255, 255, 255, 0.4);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin-bottom: 8px;
  }

  .metric-value {
    font-size: 18px;
    font-weight: 500;
    letter-spacing: -0.01em;
    color: #F5F5F7;
  }

  .metric-sub {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.35);
    margin-top: 4px;
  }

  .vendor-amber {
    color: #C47F17;
  }

  /* Difficulty dots */
  .dots {
    display: flex;
    gap: 4px;
    align-items: center;
  }

  .dot-bar {
    width: 20px;
    height: 5px;
    border-radius: 2.5px;
    background: rgba(255, 255, 255, 0.1);
  }

  .dot-bar.on {
    background: #C47F17;
  }

  .dot-label {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
    margin-left: 8px;
  }

  /* Capabilities row */
  .capabilities {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    padding: 16px 0;
    margin-bottom: 24px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }

  .cap {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: rgba(255, 255, 255, 0.3);
  }

  .cap-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.15);
  }

  .cap.cap-on {
    color: rgba(255, 255, 255, 0.7);
  }

  .cap.cap-on .cap-dot {
    background: #34C759;
  }

  /* Detected fields */
  .fields-section {
    margin-bottom: 32px;
  }

  .fields-heading {
    font-size: 13px;
    font-weight: 500;
    color: rgba(255, 255, 255, 0.5);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin-bottom: 16px;
  }

  .fields-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 10px;
  }

  .field-card {
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 10px;
    padding: 14px 16px;
    position: relative;
  }

  .field-card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
  }

  .field-card-name {
    font-size: 13px;
    font-weight: 500;
    color: #F5F5F7;
    text-transform: capitalize;
  }

  .field-card-level {
    font-family: var(--mono);
    font-size: 10px;
    font-weight: 500;
    color: #5AC8FA;
    background: rgba(90, 200, 250, 0.1);
    padding: 2px 6px;
    border-radius: 4px;
  }

  .field-card-selector {
    font-family: var(--mono);
    font-size: 10px;
    color: rgba(255, 255, 255, 0.3);
    margin-bottom: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .field-card-sample {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .field-card-count {
    position: absolute;
    top: 10px;
    right: 10px;
    font-family: var(--mono);
    font-size: 10px;
    color: rgba(255, 255, 255, 0.25);
  }

  .fields-more {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.35);
    margin-top: 12px;
    text-align: center;
  }

  /* Crypto pipeline */
  .pipeline {
    display: flex;
    align-items: center;
    gap: 0;
    padding: 24px 0;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }

  .pipeline-label {
    font-size: 11px;
    font-weight: 400;
    color: rgba(255, 255, 255, 0.3);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin-right: 20px;
    flex-shrink: 0;
  }

  .pipeline-flow {
    display: flex;
    align-items: center;
    gap: 0;
    flex: 1;
  }

  .pipeline-node {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-family: var(--mono);
    font-weight: 400;
    color: rgba(255, 255, 255, 0.5);
    white-space: nowrap;
  }

  .pipeline-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .pipeline-sep {
    width: 20px;
    height: 1px;
    background: rgba(255, 255, 255, 0.08);
    margin: 0 8px;
    flex-shrink: 0;
  }

  /* Recommendation */
  .rec {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 24px 0;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    gap: 24px;
  }

  .rec-text {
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
    height: 40px;
    padding: 0 24px;
    font-size: 14px;
    font-weight: 500;
    font-family: var(--sans);
    background: #F5F5F7;
    color: #1D1D1F;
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
    transform: scale(1.02);
  }

  /* Responsive */
  @media (max-width: 640px) {
    .metrics {
      grid-template-columns: 1fr;
    }

    .metric {
      border-right: none !important;
    }

    .pipeline-flow {
      flex-wrap: wrap;
      gap: 4px;
    }

    .pipeline-sep {
      display: none;
    }

    .rec {
      flex-direction: column;
      align-items: flex-start;
    }

    .rec-btn {
      width: 100%;
      text-align: center;
    }

    .fields-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
