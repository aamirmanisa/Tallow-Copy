<script lang="ts">
  import { onMount } from 'svelte';
  import { toast } from '../stores/toast';

  const API = import.meta.env.PUBLIC_API_URL || 'http://localhost:3001';

  interface Alert { id: string; product: string; target_price: number; direction: string; web_push: boolean; }

  let alerts: Alert[] = $state([]);
  let product = $state('');
  let targetPrice = $state('');
  let direction: 'below' | 'above' = $state('below');
  let webPush = $state(false);
  let adding = $state(false);

  async function fetchAlerts() {
    try {
      const res = await fetch(`${API}/api/alerts`);
      if (res.ok) alerts = await res.json();
    } catch { /* offline */ }
  }

  async function addAlert() {
    const p = product.trim();
    const price = parseFloat(targetPrice);
    if (!p || isNaN(price)) { toast.warning('Enter product and valid price'); return; }
    adding = true;
    try {
      const res = await fetch(`${API}/api/alerts`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ product: p, target_price: price, direction, web_push: webPush }),
      });
      if (!res.ok) throw new Error('Failed to create alert');
      toast.success('Alert created');
      product = '';
      targetPrice = '';
      fetchAlerts();
    } catch (e: any) {
      toast.error(e.message || 'Failed to create alert');
    } finally {
      adding = false;
    }
  }

  async function deleteAlert(id: string) {
    try {
      await fetch(`${API}/api/alerts/${id}`, { method: 'DELETE' });
      toast.info('Alert removed');
      fetchAlerts();
    } catch {
      toast.error('Failed to remove alert');
    }
  }

  onMount(fetchAlerts);
</script>

<div class="alert-cfg">
  <h3 class="section-title">Price Alerts</h3>

  <!-- Add alert form -->
  <div class="form-grid">
    <div class="field">
      <label class="label">Product</label>
      <input class="input" type="text" bind:value={product} placeholder="Search scraped products..." />
    </div>

    <div class="field-row">
      <div class="field">
        <label class="label">Target Price</label>
        <input class="input mono" type="number" bind:value={targetPrice} placeholder="4.99" step="0.01" min="0" />
      </div>
      <div class="field">
        <label class="label">Direction</label>
        <div class="dir-btns">
          <button
            class="dir-btn"
            class:active={direction === 'below'}
            onclick={() => direction = 'below'}
          >Drops below</button>
          <button
            class="dir-btn"
            class:active={direction === 'above'}
            onclick={() => direction = 'above'}
          >Rises above</button>
        </div>
      </div>
    </div>

    <div class="push-row">
      <span class="push-label">Web Push notifications</span>
      <button
        class="toggle-btn"
        class:on={webPush}
        onclick={() => webPush = !webPush}
        aria-label="Toggle web push"
      >
        <span class="toggle-knob"></span>
      </button>
    </div>

    <button class="add-btn" onclick={addAlert} disabled={adding}>
      {adding ? 'Creating...' : 'Create Alert'}
    </button>
  </div>

  <!-- Active alerts -->
  <div class="alert-list">
    {#if alerts.length === 0}
      <p class="empty">No alerts yet. Create one to get notified when prices change.</p>
    {:else}
      {#each alerts as alert}
        <div class="alert-row">
          <div class="alert-info">
            <span class="alert-product">{alert.product}</span>
            <span class="alert-rule">
              {alert.direction === 'below' ? 'Drops below' : 'Rises above'}
              <strong>${alert.target_price.toFixed(2)}</strong>
            </span>
          </div>
          {#if alert.web_push}
            <span class="alert-badge">Push</span>
          {/if}
          <button class="del-btn" onclick={() => deleteAlert(alert.id)} aria-label="Delete alert">&times;</button>
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .alert-cfg {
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
  }

  .form-grid {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-bottom: 32px;
    padding-bottom: 24px;
    border-bottom: 1px solid var(--border);
  }

  .field { flex: 1; }

  .field-row {
    display: flex;
    gap: 12px;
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

  .dir-btns {
    display: flex;
    gap: 4px;
  }

  .dir-btn {
    flex: 1;
    height: 42px;
    font-size: 12px;
    font-weight: 500;
    font-family: var(--sans);
    color: var(--text-2);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .dir-btn.active {
    color: var(--accent);
    border-color: var(--accent);
  }

  .push-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .push-label {
    font-size: 13px;
    color: var(--text);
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

  .add-btn {
    width: 100%;
    height: 40px;
    font-size: 13px;
    font-weight: 500;
    font-family: var(--sans);
    color: #fff;
    background: var(--text);
    border: none;
    border-radius: 10px;
    cursor: pointer;
  }

  .add-btn:hover:not(:disabled) {
    opacity: 0.85;
  }

  .add-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .alert-list {
    margin-top: 8px;
  }

  .empty {
    font-size: 13px;
    font-weight: 300;
    color: var(--text-3);
    line-height: 1.5;
  }

  .alert-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }

  .alert-row:last-child {
    border-bottom: none;
  }

  .alert-info {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .alert-product {
    font-size: 14px;
    font-weight: 500;
    color: var(--text);
  }

  .alert-rule {
    font-size: 12px;
    color: var(--text-2);
  }

  .alert-rule strong {
    color: var(--text);
    font-family: var(--mono);
  }

  .alert-badge {
    font-size: 10px;
    font-weight: 500;
    font-family: var(--mono);
    color: var(--accent);
    background: rgba(0, 102, 204, 0.06);
    padding: 2px 8px;
    border-radius: 4px;
    letter-spacing: 0.02em;
  }

  .del-btn {
    background: none;
    border: none;
    color: var(--text-3);
    font-size: 18px;
    cursor: pointer;
    padding: 0 4px;
    line-height: 1;
  }

  .del-btn:hover {
    color: var(--red);
  }

  @media (max-width: 640px) {
    .field-row {
      flex-direction: column;
    }
  }
</style>
