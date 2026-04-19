<script lang="ts">
  import { onMount } from 'svelte';
  import { toast } from '../stores/toast';
  import { listJobs, exportJob, request } from '../lib/api';

  interface Job { id: string; name: string; status: string; created_at: string; }
  interface RecentExport { id: string; format: string; file_path: string; created_at: string; file_size: number; }

  let jobs: Job[] = $state([]);
  let selectedJob = $state('');
  let selectedFormats: Set<string> = $state(new Set());
  let title = $state('');
  let exporting = $state(false);
  let downloadUrl = $state('');
  let scheduleEnabled = $state(false);
  let cronPreset = $state('daily');
  let cronExpr = $state('0 9 * * *');
  let recentExports: RecentExport[] = $state([]);

  const formats = ['CSV', 'JSON'];
  const presets: Record<string, string> = {
    daily: '0 9 * * *',
    weekly: '0 9 * * 1',
    monthly: '0 9 1 * *',
  };

  function toggleFormat(fmt: string) {
    const next = new Set(selectedFormats);
    if (next.has(fmt)) next.delete(fmt); else next.add(fmt);
    selectedFormats = next;
  }

  function selectPreset(p: string) {
    cronPreset = p;
    cronExpr = presets[p] || cronExpr;
  }

  async function fetchJobs() {
    try {
      jobs = await listJobs() as any[];
    } catch { /* offline */ }
  }

  async function fetchRecentExports() {
    try {
      recentExports = await request<RecentExport[]>('/exports/recent');
    } catch { /* offline */ }
  }

  async function doExport() {
    if (!selectedJob || selectedFormats.size === 0) {
      toast.warning('Select a job and at least one format');
      return;
    }
    exporting = true;
    downloadUrl = '';
    try {
      for (const fmt of selectedFormats) {
        const fmtLower = fmt.toLowerCase() as 'json' | 'csv';
        const result = await exportJob(selectedJob, fmtLower, title || undefined);
        if (result.id) {
          downloadUrl = `/api/v1/exports/${result.id}/download`;
        }
      }
      // If scheduling is enabled, register the scheduled export
      if (scheduleEnabled) {
        try {
          await fetch('/api/v1/scheduled-exports', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              job_id: selectedJob,
              format: [...selectedFormats].map(f => f.toLowerCase()).join(','),
              cron_expression: cronExpr,
            }),
          });
        } catch {
          // Route may not exist yet — fail gracefully
        }
      }

      toast.success('Export ready');
      fetchRecentExports();
    } catch (e: any) {
      toast.error(e.message || 'Export failed');
    } finally {
      exporting = false;
    }
  }

  onMount(() => { fetchJobs(); fetchRecentExports(); });
</script>

<div class="export-panel">
  <h2 class="heading">Export Data</h2>

  <!-- Job selector -->
  <label class="label">Job</label>
  <select class="select" bind:value={selectedJob}>
    <option value="">Select a job...</option>
    {#each jobs as job}
      <option value={job.id}>{job.name} — {job.status}</option>
    {/each}
  </select>

  <!-- Format pills -->
  <label class="label">Formats</label>
  <div class="format-pills">
    {#each formats as fmt}
      <button
        class="pill"
        class:active={selectedFormats.has(fmt)}
        onclick={() => toggleFormat(fmt)}
      >
        {fmt}
      </button>
    {/each}
  </div>

  <!-- Title -->
  <label class="label">Title <span class="optional">(optional)</span></label>
  <input class="input" type="text" bind:value={title} placeholder="Export title..." />

  <!-- Schedule -->
  <div class="schedule-row">
    <label class="label" style="margin-bottom: 0">Schedule</label>
    <button
      class="toggle-btn"
      class:on={scheduleEnabled}
      onclick={() => scheduleEnabled = !scheduleEnabled}
      aria-label="Toggle schedule"
    >
      <span class="toggle-knob"></span>
    </button>
  </div>

  {#if scheduleEnabled}
    <div class="schedule-opts">
      <div class="preset-row">
        {#each Object.keys(presets) as p}
          <button
            class="preset"
            class:active={cronPreset === p}
            onclick={() => selectPreset(p)}
          >{p}</button>
        {/each}
      </div>
      <input class="input mono" type="text" bind:value={cronExpr} placeholder="0 9 * * *" />
    </div>
  {/if}

  <!-- Export button -->
  <button class="export-btn" onclick={doExport} disabled={exporting}>
    {exporting ? 'Exporting...' : 'Export'}
  </button>

  {#if downloadUrl}
    <a class="download-link" href={downloadUrl} target="_blank" rel="noopener noreferrer">
      Download ready
    </a>
  {/if}

  <!-- Recent exports -->
  {#if recentExports.length > 0}
    <div class="recent">
      <h3 class="sub-heading">Recent Exports</h3>
      {#each recentExports as exp}
        <div class="recent-item">
          <span class="recent-fmt">{exp.format}</span>
          <span class="recent-date">{new Date(exp.created_at).toLocaleDateString()}</span>
          <a class="recent-dl" href="/api/v1/exports/{exp.id}/download" target="_blank" rel="noopener noreferrer">Download</a>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .export-panel {
    max-width: 560px;
  }

  .heading {
    font-family: var(--serif);
    font-size: 28px;
    font-weight: 400;
    letter-spacing: -0.02em;
    margin-bottom: 32px;
    color: var(--text);
  }

  .sub-heading {
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-2);
    margin-bottom: 12px;
  }

  .label {
    display: block;
    font-size: 12px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-2);
    margin-bottom: 8px;
    margin-top: 20px;
  }

  .optional {
    font-weight: 300;
    text-transform: none;
    letter-spacing: 0;
  }

  .select {
    width: 100%;
    height: 42px;
    padding: 0 14px;
    font-size: 14px;
    font-family: var(--sans);
    color: var(--text);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    outline: none;
    appearance: none;
    cursor: pointer;
  }

  .select:focus {
    border-color: var(--text-3);
  }

  .input {
    width: 100%;
    height: 42px;
    padding: 0 14px;
    font-size: 14px;
    font-family: var(--sans);
    color: var(--text);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    outline: none;
  }

  .input:focus {
    border-color: var(--text-3);
  }

  .input::placeholder {
    color: var(--text-3);
  }

  .mono {
    font-family: var(--mono);
    font-size: 13px;
  }

  .format-pills {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .pill {
    padding: 8px 16px;
    font-size: 12px;
    font-weight: 500;
    font-family: var(--mono);
    color: var(--text-2);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
    letter-spacing: 0.02em;
    transition: all 0.2s var(--ease);
  }

  .pill:hover {
    color: var(--text);
    border-color: var(--text-3);
    transform: translateY(-1px);
  }

  .pill.active {
    color: var(--accent);
    border-color: var(--accent);
    background: rgba(var(--bg-rgb), 0.5);
  }

  .schedule-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 24px;
    margin-bottom: 8px;
  }

  .toggle-btn {
    width: 40px;
    height: 22px;
    border-radius: 11px;
    background: var(--border);
    border: none;
    cursor: pointer;
    position: relative;
    transition: background 0.2s ease;
  }

  .toggle-btn.on {
    background: var(--accent);
  }

  .toggle-knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: white;
    transition: transform 0.2s ease;
  }

  .toggle-btn.on .toggle-knob {
    transform: translateX(18px);
  }

  .schedule-opts {
    margin-top: 8px;
  }

  .preset-row {
    display: flex;
    gap: 6px;
    margin-bottom: 8px;
  }

  .preset {
    padding: 4px 12px;
    font-size: 11px;
    font-weight: 500;
    font-family: var(--sans);
    color: var(--text-2);
    background: var(--faint);
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
    text-transform: capitalize;
    transition: all 0.15s ease;
  }

  .preset.active {
    color: var(--accent);
    border-color: var(--accent);
  }

  .export-btn {
    margin-top: 24px;
    width: 100%;
    height: 44px;
    font-size: 14px;
    font-weight: 500;
    font-family: var(--sans);
    color: #fff;
    background: var(--text);
    border: none;
    border-radius: 12px;
    cursor: pointer;
    transition: all 0.3s var(--ease);
    letter-spacing: -0.01em;
  }

  .export-btn:hover:not(:disabled) {
    opacity: 0.85;
    transform: scale(1.01);
  }

  .export-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .download-link {
    display: block;
    text-align: center;
    margin-top: 12px;
    font-size: 13px;
    font-weight: 500;
    color: var(--green);
  }

  .recent {
    margin-top: 40px;
    padding-top: 24px;
    border-top: 1px solid var(--border);
  }

  .recent-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
  }

  .recent-item:last-child {
    border-bottom: none;
  }

  .recent-fmt {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 500;
    color: var(--text-2);
    background: var(--faint);
    padding: 2px 8px;
    border-radius: 4px;
    letter-spacing: 0.02em;
  }

  .recent-date {
    color: var(--text-3);
    flex: 1;
  }

  .recent-dl {
    font-size: 12px;
    font-weight: 500;
    color: var(--accent);
  }
</style>
