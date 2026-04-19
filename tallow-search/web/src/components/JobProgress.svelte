<script lang="ts">
  import { onMount, onDestroy } from 'svelte';

  let { jobId = '' } = $props();

  interface LogLine {
    timestamp: string;
    status: number;
    url: string;
    latency: string;
  }

  let progress = $state(0);
  let eta = $state('');
  let currentUrl = $state('');
  let completed = $state(false);
  let failed = $state(false);
  let vendors = $state<string[]>([]);
  let logLines = $state<LogLine[]>([]);
  let showLog = $state(false);
  let eventSource: EventSource | null = null;
  let logEl: HTMLDivElement | undefined;

  const vendorColors: Record<string, string> = {
    'Cloudflare': '#F48120',
    'PerimeterX': '#C47F17',
    'DataDome': '#5E6AD2',
    'Akamai': '#003B73',
    'Incapsula': '#E31837',
    'hCaptcha': '#0074BF',
    'reCAPTCHA': '#4285F4',
  };

  function statusColor(code: number): string {
    if (code >= 200 && code < 300) return 'var(--green)';
    if (code >= 300 && code < 400) return 'var(--amber)';
    return 'var(--red)';
  }

  function formatEta(seconds: number): string {
    if (!seconds || seconds <= 0) return '';
    const m = Math.floor(seconds / 60);
    const s = Math.round(seconds % 60);
    if (m > 0) return `${m}m ${s}s`;
    return `${s}s`;
  }

  function connect() {
    eventSource = new EventSource(`/api/v1/sse/jobs/${jobId}`);

    eventSource.addEventListener('progress', (e: MessageEvent) => {
      try {
        const data = JSON.parse(e.data);

        // Map percent to progress bar
        if (data.percent != null) progress = data.percent;

        // Map eta_seconds to formatted ETA string
        if (data.eta_seconds != null) eta = formatEta(data.eta_seconds);

        // Map current_url for display
        if (data.current_url) currentUrl = data.current_url;

        // Map vendor for vendor badges
        if (data.vendor && !vendors.includes(data.vendor)) {
          vendors = [...vendors, data.vendor];
        }

        // Map log_line to live log
        if (data.log_line) {
          const line: LogLine = {
            timestamp: new Date().toISOString().slice(11, 19),
            status: data.status_code ?? 0,
            url: data.current_url ?? '',
            latency: data.latency ?? '',
          };
          logLines = [...logLines.slice(-499), line];
          requestAnimationFrame(() => {
            if (logEl) logEl.scrollTop = logEl.scrollHeight;
          });
        }

        // Detect completion or failure via status field
        if (data.status === 'completed') {
          completed = true;
          progress = 100;
          eventSource?.close();
        } else if (data.status === 'failed') {
          failed = true;
          eventSource?.close();
        }
      } catch {}
    });

    eventSource.addEventListener('error', (e: Event) => {
      if (eventSource?.readyState === EventSource.CLOSED) {
        failed = true;
      }
    });
  }

  async function stopJob() {
    try {
      await fetch(`/api/v1/jobs/${jobId}/stop`, { method: 'POST' });
      failed = true;
      eventSource?.close();
    } catch {}
  }

  function toggleLog() {
    showLog = !showLog;
  }

  onMount(() => {
    connect();
  });

  onDestroy(() => {
    eventSource?.close();
  });
</script>

<div class="job-progress-wrap">
  {#if completed}
    <!-- Completed state -->
    <div class="completed-banner">
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none">
        <circle cx="8" cy="8" r="7" stroke="var(--green)" stroke-width="1.5"/>
        <path d="M5 8l2 2 4-4" stroke="var(--green)" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>
      <span>Completed</span>
    </div>
  {:else if failed}
    <div class="failed-banner">
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none">
        <circle cx="8" cy="8" r="7" stroke="var(--red)" stroke-width="1.5"/>
        <path d="M6 6l4 4M10 6l-4 4" stroke="var(--red)" stroke-width="1.5" stroke-linecap="round"/>
      </svg>
      <span>Stopped</span>
    </div>
  {:else}
    <!-- Progress bar -->
    <div class="progress-track">
      <div class="progress-fill" style="width: {progress}%"></div>
    </div>

    <div class="progress-meta">
      <span class="progress-pct">{progress.toFixed(1)}%</span>
      {#if eta}
        <span class="progress-eta">ETA {eta}</span>
      {/if}
      {#if currentUrl}
        <span class="progress-url" title={currentUrl}>{currentUrl}</span>
      {/if}
      <button class="stop-btn" onclick={stopJob}>Stop</button>
    </div>
  {/if}

  <!-- Vendor badges -->
  {#if vendors.length > 0}
    <div class="vendor-badges">
      {#each vendors as vendor}
        <span class="vendor-badge" style="color: {vendorColors[vendor] || 'var(--text-2)'}">
          {vendor}
        </span>
      {/each}
    </div>
  {/if}

  <!-- Live log toggle -->
  <button class="log-toggle" onclick={toggleLog}>
    {showLog ? 'Hide Log' : 'Show Log'}
    <svg
      width="12" height="12" viewBox="0 0 12 12" fill="none"
      style="transform: rotate({showLog ? 180 : 0}deg); transition: transform 0.2s ease"
    >
      <path d="M3 5l3 3 3-3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
    </svg>
  </button>

  <!-- Expandable log -->
  {#if showLog}
    <div class="log-container" bind:this={logEl}>
      {#each logLines as line}
        <div class="log-line">
          <span class="log-ts">{line.timestamp}</span>
          <span class="log-status" style="color: {statusColor(line.status)}">{line.status}</span>
          <span class="log-url">{line.url}</span>
          <span class="log-latency">{line.latency}</span>
        </div>
      {/each}
      {#if logLines.length === 0}
        <div class="log-empty">Waiting for log data...</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .job-progress-wrap {
    width: 100%;
  }

  /* Progress bar */
  .progress-track {
    width: 100%;
    height: 4px;
    background: var(--faint);
    border-radius: 2px;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    transition: width 0.5s var(--ease);
  }

  .progress-meta {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
  }

  .progress-pct {
    font-family: var(--mono);
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
  }

  .progress-eta {
    font-family: var(--mono);
    font-size: 12px;
    color: var(--text-2);
  }

  .progress-url {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 300px;
  }

  .stop-btn {
    margin-left: auto;
    height: 28px;
    padding: 0 14px;
    font-size: 12px;
    font-weight: 500;
    font-family: var(--sans);
    color: var(--red);
    background: none;
    border: 1px solid var(--red);
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .stop-btn:hover {
    background: var(--red);
    color: #fff;
  }

  /* Completed / Failed banners */
  .completed-banner,
  .failed-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: var(--mono);
    font-size: 13px;
    font-weight: 500;
    padding: 10px 0;
  }

  .completed-banner {
    color: var(--green);
  }

  .failed-banner {
    color: var(--red);
  }

  /* Vendor badges */
  .vendor-badges {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 12px;
  }

  .vendor-badge {
    font-family: var(--mono);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.02em;
    padding: 3px 7px;
    border-radius: 4px;
    background: var(--faint);
  }

  /* Log toggle */
  .log-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 16px;
    font-family: var(--sans);
    font-size: 12px;
    font-weight: 500;
    color: var(--text-2);
    background: none;
    border: none;
    cursor: pointer;
    padding: 0;
    transition: color 0.2s ease;
  }

  .log-toggle:hover {
    color: var(--text);
  }

  /* Log container */
  .log-container {
    margin-top: 8px;
    max-height: 300px;
    overflow-y: auto;
    background: var(--faint);
    border-radius: 8px;
    padding: 12px;
    font-family: var(--mono);
    font-size: 11px;
  }

  .log-line {
    display: flex;
    gap: 10px;
    padding: 3px 0;
    line-height: 1.5;
    white-space: nowrap;
  }

  .log-ts {
    color: var(--text-3);
    flex-shrink: 0;
  }

  .log-status {
    flex-shrink: 0;
    font-weight: 500;
    min-width: 28px;
  }

  .log-url {
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    flex: 1;
    min-width: 0;
  }

  .log-latency {
    color: var(--text-3);
    flex-shrink: 0;
  }

  .log-empty {
    color: var(--text-3);
    text-align: center;
    padding: 20px;
  }

  /* Scrollbar styling */
  .log-container::-webkit-scrollbar {
    width: 4px;
  }

  .log-container::-webkit-scrollbar-track {
    background: transparent;
  }

  .log-container::-webkit-scrollbar-thumb {
    background: var(--border);
    border-radius: 2px;
  }

  @media (max-width: 640px) {
    .log-line {
      flex-wrap: wrap;
      gap: 4px;
    }

    .log-url {
      width: 100%;
    }
  }
</style>
