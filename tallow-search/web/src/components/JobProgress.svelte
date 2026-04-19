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
  let total = $state(0);
  let completed = $state(0);
  let eta = $state('');
  let currentUrl = $state('');
  let jobStatus = $state('running');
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
    if (code === 429) return 'var(--amber)';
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

  function dispatchProgress(data: any) {
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('job-progress', { detail: data }));
    }
  }

  function connect() {
    const token = typeof localStorage !== 'undefined' ? localStorage.getItem('tallow_token') : null;
    const url = `/api/v1/sse/jobs/${jobId}${token ? '?token=' + encodeURIComponent(token) : ''}`;
    eventSource = new EventSource(url);

    eventSource.addEventListener('progress', (e: MessageEvent) => {
      try {
        const data = JSON.parse(e.data);

        if (data.percent != null) progress = data.percent;
        if (data.total != null) total = data.total;
        if (data.completed != null) completed = data.completed;
        if (data.eta_seconds != null) eta = formatEta(data.eta_seconds);
        if (data.current_url) currentUrl = data.current_url;

        if (data.vendor && !vendors.includes(data.vendor)) {
          vendors = [...vendors, data.vendor];
        }

        if (data.log_line || data.current_url) {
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

        if (data.status === 'completed') {
          jobStatus = 'completed';
          progress = 100;
          eventSource?.close();
        } else if (data.status === 'failed') {
          jobStatus = 'failed';
          eventSource?.close();
        }

        dispatchProgress({ ...data, percent: progress });
      } catch {}
    });

    eventSource.addEventListener('error', () => {
      if (eventSource?.readyState === EventSource.CLOSED) {
        // Connection closed -- don't assume failure, job may be done
      }
    });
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

{#if jobStatus === 'running' || jobStatus === 'pending'}
  <div class="progress-wrap">
    <!-- Running status line -->
    <div class="progress-meta">
      <span class="progress-detail">
        {#if total > 0}
          {completed.toLocaleString()} of {total.toLocaleString()} URLs
          &middot; {progress.toFixed(0)}%
          {#if eta}
            &middot; ETA: {eta}
          {/if}
        {:else}
          {progress.toFixed(1)}%
          {#if eta}
            &middot; ETA: {eta}
          {/if}
        {/if}
      </span>
    </div>

    <!-- Vendor badges inline -->
    {#if vendors.length > 0}
      <div class="vendor-badges">
        {#each vendors as vendor}
          <span class="vendor-badge" style="border-color: {vendorColors[vendor] || 'var(--border)'}; color: {vendorColors[vendor] || 'var(--text-2)'}">
            {vendor}
          </span>
        {/each}
      </div>
    {/if}

    <!-- Log toggle -->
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
            <span class="log-status" style="color: {statusColor(line.status)}">{line.status || ''}</span>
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
{/if}

<style>
  .progress-wrap {
    width: 100%;
    margin-bottom: 24px;
  }

  .progress-meta {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 12px;
  }

  .progress-detail {
    font-family: var(--mono);
    font-size: 12px;
    font-weight: 300;
    color: var(--text-2);
    line-height: 1.5;
  }

  /* Vendor badges */
  .vendor-badges {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-bottom: 12px;
  }

  .vendor-badge {
    font-family: var(--mono);
    font-size: 10px;
    font-weight: 300;
    letter-spacing: 0.02em;
    padding: 3px 8px;
    border-radius: 3px;
    border: 0.5px solid var(--faint);
    background: none;
  }

  /* Log toggle */
  .log-toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-family: var(--sans);
    font-size: 12px;
    font-weight: 400;
    color: var(--text-3);
    background: none;
    border: none;
    cursor: pointer;
    padding: 0;
    transition: color 0.2s ease;
    text-decoration: none;
    margin-bottom: 8px;
  }

  .log-toggle:hover {
    color: var(--text);
  }

  /* Log container */
  .log-container {
    max-height: 280px;
    overflow-y: auto;
    background: var(--warm-gray);
    border-radius: 8px;
    padding: 14px 16px;
    font-family: var(--mono);
    font-size: 11px;
    border: 0.5px solid var(--faint);
  }

  .log-line {
    display: flex;
    gap: 10px;
    padding: 2px 0;
    line-height: 1.5;
    white-space: nowrap;
  }

  .log-ts {
    color: var(--text-3);
    flex-shrink: 0;
  }

  .log-status {
    flex-shrink: 0;
    font-weight: 400;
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
    padding: 16px;
  }

  /* Scrollbar */
  .log-container::-webkit-scrollbar { width: 4px; }
  .log-container::-webkit-scrollbar-track { background: transparent; }
  .log-container::-webkit-scrollbar-thumb { background: var(--border); border-radius: 2px; }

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
