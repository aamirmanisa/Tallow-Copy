<script lang="ts">
  import { toast } from '../stores/toast';

  const API = import.meta.env.PUBLIC_API_URL || 'http://localhost:3001';

  interface Proxy { id: string; url: string; type: string; active: boolean; }

  let proxies: Proxy[] = $state([]);
  let newUrl = $state('');
  let adding = $state(false);

  function detectType(url: string): string {
    if (url.startsWith('socks5://')) return 'SOCKS5';
    if (url.startsWith('socks4://')) return 'SOCKS4';
    if (url.startsWith('https://')) return 'HTTPS';
    return 'HTTP';
  }

  async function fetchProxies() {
    try {
      const res = await fetch(`${API}/api/proxies`);
      if (res.ok) proxies = await res.json();
    } catch { /* offline */ }
  }

  async function addProxy() {
    const url = newUrl.trim();
    if (!url) return;
    adding = true;
    try {
      const res = await fetch(`${API}/api/proxies`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ url, type: detectType(url) }),
      });
      if (!res.ok) throw new Error('Failed to add proxy');
      toast.success('Proxy added');
      newUrl = '';
      fetchProxies();
    } catch (e: any) {
      toast.error(e.message || 'Failed to add proxy');
    } finally {
      adding = false;
    }
  }

  async function deleteProxy(id: string) {
    try {
      await fetch(`${API}/api/proxies/${id}`, { method: 'DELETE' });
      toast.info('Proxy removed');
      fetchProxies();
    } catch {
      toast.error('Failed to remove proxy');
    }
  }

  import { onMount } from 'svelte';
  onMount(fetchProxies);
</script>

<div class="proxy-mgr">
  <h3 class="section-title">Proxies</h3>

  <!-- Default proxy -->
  <div class="default-proxy">
    <div class="proxy-row">
      <span class="dot on"></span>
      <span class="proxy-url">Tor (default)</span>
      <span class="proxy-type">SOCKS5</span>
      <span class="badge default">Built-in</span>
    </div>
  </div>

  <!-- User proxies -->
  {#if proxies.length > 0}
    <div class="proxy-list">
      {#each proxies as proxy}
        <div class="proxy-row">
          <span class="dot" class:on={proxy.active}></span>
          <span class="proxy-url">{proxy.url}</span>
          <span class="proxy-type">{proxy.type}</span>
          <button class="del-btn" onclick={() => deleteProxy(proxy.id)} aria-label="Delete proxy">&times;</button>
        </div>
      {/each}
    </div>
  {:else}
    <p class="empty">Using default Tor proxy. Add your own for faster speeds.</p>
  {/if}

  <!-- Add proxy -->
  <div class="add-row">
    <input
      class="input"
      type="text"
      bind:value={newUrl}
      placeholder="socks5://user:pass@host:port"
      onkeydown={(e) => e.key === 'Enter' && addProxy()}
    />
    <button class="add-btn" onclick={addProxy} disabled={adding || !newUrl.trim()}>
      {adding ? '...' : 'Add'}
    </button>
  </div>
</div>

<style>
  .proxy-mgr {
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

  .default-proxy {
    margin-bottom: 12px;
  }

  .proxy-list {
    margin-bottom: 16px;
  }

  .proxy-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
  }

  .proxy-row:last-child {
    border-bottom: none;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-3);
    flex-shrink: 0;
  }

  .dot.on {
    background: var(--green);
  }

  .proxy-url {
    flex: 1;
    font-family: var(--mono);
    font-size: 12px;
    color: var(--text);
    word-break: break-all;
  }

  .proxy-type {
    font-family: var(--mono);
    font-size: 10px;
    font-weight: 500;
    color: var(--text-2);
    background: var(--faint);
    padding: 2px 6px;
    border-radius: 4px;
    letter-spacing: 0.02em;
  }

  .badge {
    font-size: 10px;
    font-weight: 500;
    padding: 2px 8px;
    border-radius: 4px;
    letter-spacing: 0.02em;
  }

  .badge.default {
    color: var(--green);
    background: rgba(40, 167, 69, 0.08);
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

  .empty {
    font-size: 13px;
    font-weight: 300;
    color: var(--text-3);
    margin: 8px 0 16px;
    line-height: 1.5;
  }

  .add-row {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }

  .input {
    flex: 1;
    height: 38px;
    padding: 0 12px;
    font-size: 13px;
    font-family: var(--mono);
    color: var(--text);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    outline: none;
  }

  .input:focus {
    border-color: var(--text-3);
  }

  .input::placeholder {
    color: var(--text-3);
  }

  .add-btn {
    height: 38px;
    padding: 0 16px;
    font-size: 13px;
    font-weight: 500;
    font-family: var(--sans);
    color: #fff;
    background: var(--text);
    border: none;
    border-radius: 8px;
    cursor: pointer;
    flex-shrink: 0;
  }

  .add-btn:hover:not(:disabled) {
    opacity: 0.85;
  }

  .add-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
