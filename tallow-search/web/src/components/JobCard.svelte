<script lang="ts">
  interface Job {
    id: string;
    name: string;
    status: 'running' | 'completed' | 'failed' | 'pending';
    progress: number;
    urlsDone: number;
    urlsTotal: number;
    elapsed: string;
    stores: string[];
  }

  let { job, onDelete = () => {} } = $props<{ job: Job; onDelete?: (id: string) => void }>();

  const storeColors: Record<string, string> = {
    'heb': '#E31837',
    'walmart': '#0071CE',
    'kroger': '#003B73',
    'target': '#CC0000',
    'costco': '#E31837',
    'amazon': '#FF9900',
    'aldi': '#00568E',
  };

  const statusConfig: Record<string, { label: string; className: string }> = {
    running:   { label: 'RUNNING',   className: 'status-running' },
    completed: { label: 'COMPLETED', className: 'status-completed' },
    failed:    { label: 'FAILED',    className: 'status-failed' },
    pending:   { label: 'PENDING',   className: 'status-pending' },
  };

  function handleDelete(e: Event) {
    e.preventDefault();
    e.stopPropagation();
    onDelete(job.id);
  }

  function navigate() {
    window.location.href = `/jobs/${job.id}`;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="job-card" onclick={navigate}>
  <div class="job-header">
    <span class="job-name">{job.name}</span>
    <span class="job-status {statusConfig[job.status].className}">
      {#if job.status === 'running'}
        <span class="pulse-dot"></span>
      {/if}
      {statusConfig[job.status].label}
    </span>
  </div>

  <!-- Progress bar -->
  <div class="progress-track">
    <div
      class="progress-fill"
      style="width: {job.progress}%"
      class:progress-running={job.status === 'running'}
      class:progress-completed={job.status === 'completed'}
      class:progress-failed={job.status === 'failed'}
    ></div>
  </div>

  <!-- Stats row -->
  <div class="job-stats">
    <span class="stat">
      {job.urlsDone.toLocaleString()} of {job.urlsTotal.toLocaleString()} URLs
    </span>
    <span class="stat-sep">&middot;</span>
    <span class="stat">{job.elapsed}</span>
  </div>

  <!-- Store dots + actions -->
  <div class="job-footer">
    <div class="store-dots">
      {#each job.stores as store}
        <span
          class="store-dot"
          style="background: {storeColors[store] || '#86868B'}"
          title={store}
        ></span>
      {/each}
    </div>

    <div class="actions">
      <button class="action-btn" onclick={(e) => { e.stopPropagation(); navigate(); }}>View</button>
      <button class="action-btn action-delete" onclick={handleDelete}>Delete</button>
    </div>
  </div>
</div>

<style>
  .job-card {
    display: block;
    padding: 24px 0;
    border-bottom: 1px solid var(--border);
    text-decoration: none;
    color: inherit;
    transition: opacity 0.2s ease;
  }

  .job-card:hover {
    text-decoration: none;
    opacity: 0.8;
  }

  .job-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
  }

  .job-name {
    font-family: var(--sans);
    font-size: 15px;
    font-weight: 500;
    color: var(--text);
  }

  .job-status {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.04em;
    padding: 3px 8px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .status-running {
    background: rgba(94, 106, 210, 0.1);
    color: #5E6AD2;
  }

  .status-completed {
    background: rgba(40, 167, 69, 0.08);
    color: var(--green);
  }

  .status-failed {
    background: rgba(215, 58, 73, 0.08);
    color: var(--red);
  }

  .status-pending {
    background: var(--faint);
    color: var(--text-2);
  }

  .pulse-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #5E6AD2;
    animation: pulse 2s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }

  .progress-track {
    width: 100%;
    height: 4px;
    background: var(--faint);
    border-radius: 2px;
    overflow: hidden;
    margin-bottom: 10px;
  }

  .progress-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.5s var(--ease);
    background: var(--accent);
  }

  .progress-running {
    background: #5E6AD2;
  }

  .progress-completed {
    background: var(--green);
  }

  .progress-failed {
    background: var(--red);
  }

  .job-stats {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 12px;
  }

  .stat {
    font-family: var(--mono);
    font-size: 12px;
    color: var(--text-2);
  }

  .stat-sep {
    color: var(--text-3);
    font-size: 10px;
  }

  .job-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .store-dots {
    display: flex;
    gap: 5px;
  }

  .store-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .actions {
    display: flex;
    gap: 8px;
  }

  .action-btn {
    font-family: var(--sans);
    font-size: 12px;
    font-weight: 500;
    padding: 4px 12px;
    border-radius: 6px;
    cursor: pointer;
    background: none;
    border: 1px solid var(--border);
    color: var(--text-2);
    text-decoration: none;
    transition: all 0.2s ease;
  }

  .action-btn:hover {
    color: var(--text);
    border-color: var(--text-3);
    text-decoration: none;
  }

  .action-delete:hover {
    color: var(--red);
    border-color: var(--red);
  }
</style>
