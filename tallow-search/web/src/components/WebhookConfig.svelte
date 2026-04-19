<script lang="ts">
  import { onMount } from 'svelte';
  import { toast } from '../stores/toast';

  const API = import.meta.env.PUBLIC_API_URL || 'http://localhost:3001';

  let url = $state('');
  let events = $state({ job_complete: false, price_change: false, export_ready: false });
  let testing = $state(false);
  let saving = $state(false);
  let lastDelivery: { success: boolean; at: string } | null = $state(null);

  async function loadConfig() {
    try {
      const res = await fetch(`${API}/api/webhooks`);
      if (res.ok) {
        const data = await res.json();
        if (data.url) url = data.url;
        if (data.events) events = { ...events, ...data.events };
        if (data.last_delivery) lastDelivery = data.last_delivery;
      }
    } catch { /* offline */ }
  }

  async function save() {
    saving = true;
    try {
      const res = await fetch(`${API}/api/webhooks`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, events }),
      });
      if (!res.ok) throw new Error('Save failed');
      toast.success('Webhook saved');
    } catch (e: any) {
      toast.error(e.message || 'Save failed');
    } finally {
      saving = false;
    }
  }

  async function testWebhook() {
    if (!url.trim()) { toast.warning('Enter a webhook URL first'); return; }
    testing = true;
    try {
      const res = await fetch(`${API}/api/webhooks/test`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url }),
      });
      if (!res.ok) throw new Error('Test failed');
      const data = await res.json();
      lastDelivery = { success: data.success !== false, at: new Date().toISOString() };
      if (data.success !== false) toast.success('Test webhook sent');
      else toast.error('Test webhook failed');
    } catch (e: any) {
      lastDelivery = { success: false, at: new Date().toISOString() };
      toast.error(e.message || 'Test failed');
    } finally {
      testing = false;
    }
  }

  onMount(loadConfig);
</script>

<div class="webhook-cfg">
  <h3 class="section-title">Webhooks</h3>

  <label class="label">Webhook URL</label>
  <input
    class="input"
    type="url"
    bind:value={url}
    placeholder="https://your-server.com/webhook"
  />

  <label class="label">Events</label>
  <div class="event-list">
    <label class="check-row">
      <input type="checkbox" bind:checked={events.job_complete} />
      <span>Job Complete</span>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={events.price_change} />
      <span>Price Change</span>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={events.export_ready} />
      <span>Export Ready</span>
    </label>
  </div>

  {#if lastDelivery}
    <div class="status" class:ok={lastDelivery.success} class:fail={!lastDelivery.success}>
      <span class="status-dot"></span>
      <span>Last delivery: {lastDelivery.success ? 'Success' : 'Failed'}</span>
      <span class="status-time">{new Date(lastDelivery.at).toLocaleString()}</span>
    </div>
  {/if}

  <div class="btn-row">
    <button class="btn-ghost" onclick={testWebhook} disabled={testing}>
      {testing ? 'Testing...' : 'Test'}
    </button>
    <button class="btn-primary" onclick={save} disabled={saving}>
      {saving ? 'Saving...' : 'Save'}
    </button>
  </div>
</div>

<style>
  .webhook-cfg {
    max-width: 560px;
  }

  .section-title {
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--text);
    margin-bottom: 16px;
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

  .event-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text);
    cursor: pointer;
  }

  .check-row input[type="checkbox"] {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
    cursor: pointer;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
    font-size: 12px;
    font-family: var(--mono);
    color: var(--text-2);
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--faint);
  }

  .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .status.ok .status-dot { background: var(--green); }
  .status.fail .status-dot { background: var(--red); }

  .status-time {
    margin-left: auto;
    color: var(--text-3);
    font-size: 11px;
  }

  .btn-row {
    display: flex;
    gap: 8px;
    margin-top: 20px;
  }

  .btn-ghost {
    height: 38px;
    padding: 0 16px;
    font-size: 13px;
    font-weight: 500;
    font-family: var(--sans);
    color: var(--text-2);
    background: none;
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
  }

  .btn-ghost:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--text-3);
  }

  .btn-ghost:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .btn-primary {
    height: 38px;
    padding: 0 20px;
    font-size: 13px;
    font-weight: 500;
    font-family: var(--sans);
    color: #fff;
    background: var(--text);
    border: none;
    border-radius: 8px;
    cursor: pointer;
  }

  .btn-primary:hover:not(:disabled) {
    opacity: 0.85;
  }

  .btn-primary:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
