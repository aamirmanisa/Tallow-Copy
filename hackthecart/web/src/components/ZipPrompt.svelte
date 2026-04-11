<script lang="ts">
  import { onMount } from 'svelte';

  let zip = '';
  let showPrompt = false;
  let saving = false;

  // Common Houston ZIP codes for quick select
  const QUICK_ZIPS = [
    { zip: '77002', label: 'Downtown' },
    { zip: '77004', label: 'Midtown' },
    { zip: '77006', label: 'Montrose' },
    { zip: '77007', label: 'Heights' },
    { zip: '77019', label: 'River Oaks' },
    { zip: '77024', label: 'Memorial' },
    { zip: '77030', label: 'Med Center' },
    { zip: '77040', label: 'NW Houston' },
    { zip: '77056', label: 'Galleria' },
    { zip: '77077', label: 'Westchase' },
    { zip: '77079', label: 'Energy Corridor' },
    { zip: '77095', label: 'Cypress' },
    { zip: '77406', label: 'Richmond' },
    { zip: '77494', label: 'Katy' },
    { zip: '77573', label: 'League City' },
    { zip: '77584', label: 'Pearland' },
    { zip: '77339', label: 'Kingwood' },
    { zip: '77375', label: 'Tomball' },
    { zip: '77429', label: 'Cypress NW' },
    { zip: '77386', label: 'Spring' },
  ];

  export function getZip(): string {
    if (typeof window === 'undefined') return '77002';
    return localStorage.getItem('htc_zip') || '';
  }

  export function setZip(z: string) {
    if (typeof window === 'undefined') return;
    localStorage.setItem('htc_zip', z);
    // Dispatch event so other components can react
    window.dispatchEvent(new CustomEvent('htc:zip-changed', { detail: { zip: z } }));
  }

  function save() {
    if (!zip || zip.length !== 5 || !/^\d{5}$/.test(zip)) return;
    saving = true;
    setZip(zip);
    showPrompt = false;
    saving = false;
  }

  function selectQuick(z: string) {
    zip = z;
    save();
  }

  function dismiss() {
    // Set a default ZIP and hide
    if (!zip) zip = '77002';
    save();
  }

  onMount(() => {
    const stored = getZip();
    if (stored) {
      zip = stored;
    } else {
      showPrompt = true;
    }
  });
</script>

{#if showPrompt}
  <div class="zip-overlay" role="dialog" aria-label="Set your ZIP code">
    <div class="zip-modal">
      <button class="zip-close" on:click={dismiss} aria-label="Close">&times;</button>
      <h2>Where do you shop?</h2>
      <p>Enter your ZIP code to see prices at stores near you.</p>

      <div class="zip-input-row">
        <input
          type="text"
          inputmode="numeric"
          pattern="[0-9]*"
          maxlength="5"
          placeholder="77002"
          bind:value={zip}
          on:keydown={(e) => e.key === 'Enter' && save()}
          class="zip-input"
          autofocus
        />
        <button class="zip-btn" on:click={save} disabled={saving || zip.length !== 5}>
          {saving ? 'Saving...' : 'Set location'}
        </button>
      </div>

      <div class="zip-quick">
        <span class="zip-quick-label">Quick select:</span>
        <div class="zip-chips">
          {#each QUICK_ZIPS.slice(0, 12) as q}
            <button class="zip-chip" on:click={() => selectQuick(q.zip)}>
              {q.label}
            </button>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

<!-- Always show the current ZIP in the header bar for changing -->
{#if zip && !showPrompt}
  <button class="zip-badge" on:click={() => showPrompt = true} title="Change location">
    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 10c0 7-9 13-9 13s-9-6-9-13a9 9 0 0 1 18 0z"/><circle cx="12" cy="10" r="3"/></svg>
    {zip}
  </button>
{/if}

<style>
  .zip-overlay {
    position: fixed;
    inset: 0;
    z-index: 10001;
    background: rgba(26, 23, 20, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .zip-modal {
    background: var(--paper, #faf8f4);
    border-radius: 8px;
    padding: 32px;
    max-width: 440px;
    width: 100%;
    position: relative;
    box-shadow: 0 20px 60px rgba(0,0,0,0.3);
  }
  .zip-close {
    position: absolute;
    top: 12px;
    right: 16px;
    background: none;
    border: none;
    font-size: 24px;
    color: var(--ink-50, #6b6358);
    cursor: pointer;
    line-height: 1;
  }
  .zip-modal h2 {
    font-family: var(--serif, Georgia);
    font-size: 24px;
    font-weight: 400;
    color: var(--ink, #1a1714);
    margin-bottom: 8px;
  }
  .zip-modal p {
    font-family: var(--sans, system-ui);
    font-size: 14px;
    color: var(--ink-50, #6b6358);
    margin-bottom: 20px;
  }
  .zip-input-row {
    display: flex;
    gap: 8px;
    margin-bottom: 20px;
  }
  .zip-input {
    flex: 1;
    padding: 12px 16px;
    font-family: var(--mono, monospace);
    font-size: 18px;
    font-weight: 600;
    letter-spacing: 0.15em;
    text-align: center;
    border: 2px solid var(--ink-08, #e8e2d8);
    border-radius: 4px;
    background: #fff;
    color: var(--ink, #1a1714);
    outline: none;
    max-width: 140px;
  }
  .zip-input:focus {
    border-color: var(--teal, #0d7377);
  }
  .zip-btn {
    padding: 12px 20px;
    background: var(--teal, #0d7377);
    color: #fff;
    font-family: var(--sans, system-ui);
    font-size: 14px;
    font-weight: 600;
    border: none;
    border-radius: 4px;
    cursor: pointer;
  }
  .zip-btn:hover { background: var(--teal-dark, #065456); }
  .zip-btn:disabled { opacity: 0.5; cursor: not-allowed; }
  .zip-quick {
    border-top: 1px solid var(--ink-08, #e8e2d8);
    padding-top: 16px;
  }
  .zip-quick-label {
    font-family: var(--sans, system-ui);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--ink-30, #9e9487);
    display: block;
    margin-bottom: 10px;
  }
  .zip-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .zip-chip {
    padding: 6px 12px;
    font-family: var(--sans, system-ui);
    font-size: 12px;
    background: var(--ink-04, #f3efe8);
    color: var(--ink-75, #3d3830);
    border: 1px solid var(--ink-08, #e8e2d8);
    border-radius: 20px;
    cursor: pointer;
    white-space: nowrap;
  }
  .zip-chip:hover {
    background: var(--teal-light, #e6f5f5);
    border-color: var(--teal, #0d7377);
    color: var(--teal, #0d7377);
  }
  .zip-badge {
    position: fixed;
    bottom: 20px;
    left: 20px;
    z-index: 9999;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    background: var(--ink, #1a1714);
    color: #fff;
    font-family: var(--mono, monospace);
    font-size: 13px;
    font-weight: 600;
    border: none;
    border-radius: 20px;
    cursor: pointer;
    box-shadow: 0 4px 12px rgba(0,0,0,0.2);
  }
  .zip-badge:hover { background: var(--teal-dark, #065456); }

  @media (max-width: 480px) {
    .zip-modal { padding: 24px 20px; }
    .zip-chips { gap: 4px; }
    .zip-chip { font-size: 11px; padding: 5px 10px; }
  }
</style>
