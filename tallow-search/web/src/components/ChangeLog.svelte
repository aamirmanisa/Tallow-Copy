<script lang="ts">
  import { onMount } from 'svelte';
  import { getChanges, getRecentChanges } from '../lib/api';
  import type { ChangeEvent } from '../lib/api';

  export let url: string | undefined = undefined;
  export let limit: number = 20;

  let changes: ChangeEvent[] = [];
  let loading = true;
  let error = '';

  onMount(async () => {
    try {
      if (url) {
        changes = await getChanges(url, limit);
      } else {
        changes = await getRecentChanges(limit);
      }
    } catch (e: any) {
      error = e.message || 'Failed to load changes';
    } finally {
      loading = false;
    }
  });

  function formatTime(iso: string): string {
    const d = new Date(iso);
    const now = new Date();
    const diff = now.getTime() - d.getTime();
    const mins = Math.floor(diff / 60000);
    const hours = Math.floor(diff / 3600000);
    const days = Math.floor(diff / 86400000);

    if (mins < 1) return 'just now';
    if (mins < 60) return `${mins}m ago`;
    if (hours < 24) return `${hours}h ago`;
    if (days < 7) return `${days}d ago`;
    return d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
  }

  function extractDomain(fullUrl: string): string {
    try {
      return new URL(fullUrl).hostname;
    } catch {
      return fullUrl;
    }
  }

  function formatChange(c: ChangeEvent): string {
    const domain = extractDomain(c.url);
    if (c.change_type === 'price_change' && c.old_value && c.new_value) {
      return `Price changed ${c.old_value} \u2192 ${c.new_value} on ${domain}`;
    }
    if (c.change_type === 'content_change') {
      return `Content updated on ${domain}`;
    }
    return `${c.change_type} on ${domain}`;
  }

  function changeColor(c: ChangeEvent): string {
    if (c.change_type === 'price_change' && c.old_value && c.new_value) {
      const oldCents = parseCents(c.old_value);
      const newCents = parseCents(c.new_value);
      if (oldCents !== null && newCents !== null) {
        if (newCents < oldCents) return 'var(--green, #22c55e)';
        if (newCents > oldCents) return 'var(--red, #ef4444)';
      }
    }
    if (c.change_type === 'content_change') {
      return 'var(--blue, #3b82f6)';
    }
    return 'var(--text-3, #888)';
  }

  function parseCents(val: string): number | null {
    const cleaned = val.replace(/[$,]/g, '');
    const n = parseFloat(cleaned);
    return isNaN(n) ? null : Math.round(n * 100);
  }

  function dotClass(c: ChangeEvent): string {
    if (c.change_type === 'price_change' && c.old_value && c.new_value) {
      const oldCents = parseCents(c.old_value);
      const newCents = parseCents(c.new_value);
      if (oldCents !== null && newCents !== null) {
        if (newCents < oldCents) return 'dot-green';
        if (newCents > oldCents) return 'dot-red';
      }
    }
    if (c.change_type === 'content_change') return 'dot-blue';
    return 'dot-neutral';
  }
</script>

<div class="changelog-wrap">
  {#if loading}
    <p class="changelog-loading">Loading changes...</p>
  {:else if error}
    <p class="changelog-error">{error}</p>
  {:else if changes.length === 0}
    <p class="changelog-empty">No changes detected yet. Changes appear after re-scraping the same URLs.</p>
  {:else}
    <div class="timeline">
      {#each changes as change (change.id)}
        <div class="timeline-item" style="--change-color: {changeColor(change)}">
          <div class="timeline-dot {dotClass(change)}"></div>
          <div class="timeline-content">
            <p class="timeline-text">{formatChange(change)}</p>
            <span class="timeline-time">{formatTime(change.detected_at)}</span>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .changelog-wrap {
    width: 100%;
  }

  .changelog-loading,
  .changelog-error,
  .changelog-empty {
    font-family: var(--sans, 'Outfit', sans-serif);
    font-size: 14px;
    font-weight: 300;
    color: var(--ink-30, #999);
    padding: 32px 0;
    text-align: center;
  }

  .changelog-error {
    color: var(--red, #ef4444);
  }

  .timeline {
    display: flex;
    flex-direction: column;
    gap: 0;
    position: relative;
    padding-left: 20px;
  }

  .timeline::before {
    content: '';
    position: absolute;
    left: 5px;
    top: 8px;
    bottom: 8px;
    width: 1px;
    background: var(--faint, #e5e5e5);
  }

  .timeline-item {
    display: flex;
    align-items: flex-start;
    gap: 16px;
    padding: 14px 0;
    position: relative;
  }

  .timeline-item:not(:last-child) {
    border-bottom: none;
  }

  .timeline-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    flex-shrink: 0;
    margin-top: 5px;
    margin-left: -20px;
    position: relative;
    z-index: 1;
  }

  .dot-green {
    background: var(--green, #22c55e);
    box-shadow: 0 0 0 3px var(--bg, #fff);
  }

  .dot-red {
    background: var(--red, #ef4444);
    box-shadow: 0 0 0 3px var(--bg, #fff);
  }

  .dot-blue {
    background: var(--blue, #3b82f6);
    box-shadow: 0 0 0 3px var(--bg, #fff);
  }

  .dot-neutral {
    background: var(--ink-30, #999);
    box-shadow: 0 0 0 3px var(--bg, #fff);
  }

  .timeline-content {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    flex: 1;
  }

  .timeline-text {
    font-family: var(--sans, 'Outfit', sans-serif);
    font-size: 14px;
    font-weight: 400;
    color: var(--text, #1a1a1a);
    line-height: 1.4;
  }

  .timeline-time {
    font-family: var(--mono, 'JetBrains Mono', monospace);
    font-size: 11px;
    font-weight: 300;
    color: var(--ink-30, #999);
    letter-spacing: 0.02em;
  }
</style>
