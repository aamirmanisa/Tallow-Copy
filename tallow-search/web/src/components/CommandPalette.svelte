<script lang="ts">
  import { onMount, onDestroy } from 'svelte';

  let open = $state(false);
  let query = $state('');
  let selectedIdx = $state(0);
  let inputEl: HTMLInputElement | undefined = $state(undefined);

  interface CmdItem {
    section: string;
    label: string;
    shortcut: string;
    icon: string;
    action: () => void;
  }

  const actions: CmdItem[] = [
    { section: 'Actions', label: 'New Search', shortcut: 'S', icon: 'search', action: () => go('/') },
    { section: 'Actions', label: 'New Scrape', shortcut: 'C', icon: 'globe', action: () => go('/jobs/new') },
    { section: 'Actions', label: 'Export', shortcut: 'E', icon: 'download', action: () => go('/export') },
    { section: 'Actions', label: 'Analyze URL', shortcut: 'A', icon: 'zap', action: () => go('/analyze') },
    { section: 'Navigate', label: 'Jobs', shortcut: 'G J', icon: 'list', action: () => go('/jobs') },
    { section: 'Navigate', label: 'Settings', shortcut: 'G S', icon: 'settings', action: () => go('/settings') },
    { section: 'Navigate', label: 'Export', shortcut: 'G E', icon: 'download', action: () => go('/export') },
  ];

  function getRecent(): CmdItem[] {
    try {
      const raw = localStorage.getItem('tallow-recent');
      if (!raw) return [];
      const items: string[] = JSON.parse(raw);
      return items.slice(0, 5).map(q => ({
        section: 'Recent',
        label: q,
        shortcut: '',
        icon: 'clock',
        action: () => { window.location.href = `/search?q=${encodeURIComponent(q)}`; },
      }));
    } catch { return []; }
  }

  let allItems: CmdItem[] = $state([]);

  $effect(() => {
    if (open) {
      allItems = [...actions, ...getRecent()];
    }
  });

  let filtered = $derived.by(() => {
    if (!query.trim()) return allItems;
    const q = query.toLowerCase();
    return allItems.filter(i => i.label.toLowerCase().includes(q));
  });

  let grouped = $derived.by(() => {
    const m = new Map<string, CmdItem[]>();
    for (const item of filtered) {
      if (!m.has(item.section)) m.set(item.section, []);
      m.get(item.section)!.push(item);
    }
    return m;
  });

  let flatList = $derived(filtered);

  function go(path: string) {
    close();
    window.location.href = path;
  }

  function close() {
    open = false;
    query = '';
    selectedIdx = 0;
  }

  function handleKey(e: KeyboardEvent) {
    if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
      e.preventDefault();
      open = !open;
      if (open) {
        allItems = [...actions, ...getRecent()];
        requestAnimationFrame(() => inputEl?.focus());
      }
      return;
    }

    if (!open) return;

    if (e.key === 'Escape') { close(); return; }
    if (e.key === 'ArrowDown') { e.preventDefault(); selectedIdx = Math.min(selectedIdx + 1, flatList.length - 1); return; }
    if (e.key === 'ArrowUp') { e.preventDefault(); selectedIdx = Math.max(selectedIdx - 1, 0); return; }
    if (e.key === 'Enter' && flatList[selectedIdx]) { flatList[selectedIdx].action(); return; }
  }

  function iconSvg(name: string): string {
    switch (name) {
      case 'search': return '<path d="M21 21l-4.35-4.35M11 19a8 8 0 100-16 8 8 0 000 16z" stroke="currentColor" stroke-width="1.5" fill="none"/>';
      case 'globe': return '<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M2 12h20M12 2a15.3 15.3 0 014 10 15.3 15.3 0 01-4 10 15.3 15.3 0 01-4-10 15.3 15.3 0 014-10z" stroke="currentColor" stroke-width="1.5" fill="none"/>';
      case 'download': return '<path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4M7 10l5 5 5-5M12 15V3" stroke="currentColor" stroke-width="1.5" fill="none"/>';
      case 'zap': return '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10" stroke="currentColor" stroke-width="1.5" fill="none"/>';
      case 'list': return '<line x1="8" y1="6" x2="21" y2="6" stroke="currentColor" stroke-width="1.5"/><line x1="8" y1="12" x2="21" y2="12" stroke="currentColor" stroke-width="1.5"/><line x1="8" y1="18" x2="21" y2="18" stroke="currentColor" stroke-width="1.5"/><line x1="3" y1="6" x2="3.01" y2="6" stroke="currentColor" stroke-width="2"/><line x1="3" y1="12" x2="3.01" y2="12" stroke="currentColor" stroke-width="2"/><line x1="3" y1="18" x2="3.01" y2="18" stroke="currentColor" stroke-width="2"/>';
      case 'settings': return '<circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 010 2.83 2 2 0 01-2.83 0l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 01-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 01-2.83-2.83l.06-.06A1.65 1.65 0 004.68 15a1.65 1.65 0 00-1.51-1H3a2 2 0 010-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 112.83-2.83l.06.06A1.65 1.65 0 009 4.68a1.65 1.65 0 001-1.51V3a2 2 0 014 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 012.83 2.83l-.06.06A1.65 1.65 0 0019.4 9a1.65 1.65 0 001.51 1H21a2 2 0 010 4h-.09a1.65 1.65 0 00-1.51 1z" stroke="currentColor" stroke-width="1.5" fill="none"/>';
      case 'clock': return '<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="1.5" fill="none"/><polyline points="12 6 12 12 16 14" stroke="currentColor" stroke-width="1.5" fill="none"/>';
      default: return '';
    }
  }

  onMount(() => {
    window.addEventListener('keydown', handleKey);
  });

  onDestroy(() => {
    if (typeof window !== 'undefined') {
      window.removeEventListener('keydown', handleKey);
    }
  });
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={close}>
    <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
    <div class="modal" onclick={(e) => e.stopPropagation()}>
      <input
        bind:this={inputEl}
        class="cmd-input"
        type="text"
        placeholder="Type a command..."
        bind:value={query}
        oninput={() => { selectedIdx = 0; }}
      />

      <div class="results">
        {#each [...grouped.entries()] as [section, items]}
          <div class="section-label">{section}</div>
          {#each items as item, i}
            {@const flatIdx = flatList.indexOf(item)}
            <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
            <div
              class="cmd-item"
              class:selected={flatIdx === selectedIdx}
              onmouseenter={() => selectedIdx = flatIdx}
              onclick={() => item.action()}
            >
              <svg class="cmd-icon" viewBox="0 0 24 24" width="16" height="16">
                {@html iconSvg(item.icon)}
              </svg>
              <span class="cmd-label">{item.label}</span>
              {#if item.shortcut}
                <kbd class="cmd-kbd">{item.shortcut}</kbd>
              {/if}
            </div>
          {/each}
        {/each}

        {#if flatList.length === 0}
          <div class="no-results">No results</div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 9990;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 20vh;
    background: rgba(0, 0, 0, 0.3);
  }

  :global([data-theme="dark"]) .backdrop {
    background: rgba(0, 0, 0, 0.6);
  }

  .modal {
    width: 520px;
    max-width: calc(100vw - 32px);
    background: var(--bg);
    border: 0.5px solid var(--border);
    border-radius: 16px;
    overflow: hidden;
  }

  .cmd-input {
    width: 100%;
    height: 52px;
    padding: 0 20px;
    font-size: 15px;
    font-family: var(--sans);
    font-weight: 300;
    color: var(--text);
    background: transparent;
    border: none;
    border-bottom: 0.5px solid var(--faint);
    outline: none;
  }

  .cmd-input::placeholder {
    color: var(--text-3);
    font-weight: 300;
  }

  .results {
    max-height: 360px;
    overflow-y: auto;
    padding: 8px;
  }

  .section-label {
    font-family: var(--mono);
    font-size: 10px;
    font-weight: 400;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--text-3);
    padding: 10px 12px 4px;
  }

  .cmd-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 8px;
    cursor: pointer;
    transition: background 0.1s ease;
  }

  .cmd-item.selected {
    background: var(--faint);
  }

  .cmd-icon {
    flex-shrink: 0;
    color: var(--text-3);
  }

  .cmd-label {
    flex: 1;
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 400;
    color: var(--text);
  }

  .cmd-kbd {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-3);
    background: var(--faint);
    border: none;
    border-radius: 4px;
    padding: 2px 6px;
    line-height: 1.4;
  }

  .no-results {
    padding: 16px 12px;
    font-family: var(--sans);
    font-size: 13px;
    font-weight: 300;
    color: var(--text-3);
    text-align: center;
  }
</style>
