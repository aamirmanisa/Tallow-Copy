<script lang="ts">
  import { onMount, onDestroy } from 'svelte';

  let query = $state('');
  let focused = $state(false);
  let isUrl = $state(false);
  let recentSearches = $state<string[]>([]);
  let inputEl: HTMLInputElement | undefined = $state();

  const URL_PATTERN = /^(https?:\/\/|www\.)[^\s]+$|^[a-zA-Z0-9-]+\.[a-zA-Z]{2,}/;

  $effect(() => {
    isUrl = URL_PATTERN.test(query.trim());
  });

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && query.trim()) {
      const trimmed = query.trim();

      // Save to recent searches
      const recents = JSON.parse(localStorage.getItem('tallow-recent') || '[]') as string[];
      const updated = [trimmed, ...recents.filter((r: string) => r !== trimmed)].slice(0, 5);
      localStorage.setItem('tallow-recent', JSON.stringify(updated));

      if (isUrl) {
        const url = trimmed.startsWith('http') ? trimmed : `https://${trimmed}`;
        window.location.href = `/analyze?url=${encodeURIComponent(url)}`;
      } else {
        window.location.href = `/search?q=${encodeURIComponent(trimmed)}`;
      }
    }
  }

  function selectRecent(search: string) {
    query = search;
    window.location.href = `/search?q=${encodeURIComponent(search)}`;
  }

  function globalKeydown(e: KeyboardEvent) {
    if (e.key === '/' && document.activeElement !== inputEl) {
      e.preventDefault();
      inputEl?.focus();
    }
    if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
      e.preventDefault();
      inputEl?.focus();
    }
  }

  onMount(() => {
    recentSearches = JSON.parse(localStorage.getItem('tallow-recent') || '[]');
    document.addEventListener('keydown', globalKeydown);
  });

  onDestroy(() => {
    if (typeof document !== 'undefined') {
      document.removeEventListener('keydown', globalKeydown);
    }
  });
</script>

<div class="search-wrap">
  <div class="input-container" class:focused class:url-mode={isUrl}>
    <input
      bind:this={inputEl}
      bind:value={query}
      class="search-input"
      type="text"
      placeholder="Search, or enter a URL"
      onfocus={() => focused = true}
      onblur={() => setTimeout(() => focused = false, 150)}
      onkeydown={handleKeydown}
      autocomplete="off"
      spellcheck="false"
    />
    <a href="/settings" class="gear-btn" aria-label="Settings" title="Settings">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="12" cy="12" r="3" />
        <path d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 010 2.83 2 2 0 01-2.83 0l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 01-2 2 2 2 0 01-2-2v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 01-2.83 0 2 2 0 010-2.83l.06-.06A1.65 1.65 0 004.68 15a1.65 1.65 0 00-1.51-1H3a2 2 0 01-2-2 2 2 0 012-2h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 010-2.83 2 2 0 012.83 0l.06.06A1.65 1.65 0 009 4.68a1.65 1.65 0 001-1.51V3a2 2 0 012-2 2 2 0 012 2v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 012.83 0 2 2 0 010 2.83l-.06.06A1.65 1.65 0 0019.32 9a1.65 1.65 0 001.51 1H21a2 2 0 012 2 2 2 0 01-2 2h-.09a1.65 1.65 0 00-1.51 1z" />
      </svg>
    </a>
  </div>

  {#if isUrl && query.trim()}
    <div class="url-indicator">
      <span class="url-dot"></span>
      Analyzing...
    </div>
  {/if}

  {#if focused && recentSearches.length > 0 && !query}
    <div class="recents">
      <div class="recents-label">Recent</div>
      {#each recentSearches as search}
        <button class="recent-item" onmousedown={() => selectRecent(search)}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="10" />
            <polyline points="12 6 12 12 16 14" />
          </svg>
          {search}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .search-wrap {
    width: 560px;
    max-width: calc(100vw - 48px);
    position: relative;
  }

  .input-container {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    height: 54px;
    background: var(--bg-surface);
    border: 1.5px solid var(--text-3);
    border-radius: 16px;
    transition: border-color 0.5s var(--ease), box-shadow 0.5s var(--ease);
    overflow: hidden;
  }

  .input-container.focused {
    border-color: var(--text);
    box-shadow: 0 0 0 4px rgba(0, 0, 0, 0.03);
  }

  :global([data-theme="dark"]) .input-container.focused {
    border-color: var(--text-3);
    box-shadow: 0 0 0 4px rgba(255, 255, 255, 0.04);
  }

  .input-container.url-mode {
    border-color: var(--amber);
    box-shadow: 0 0 0 4px rgba(196, 127, 23, 0.08);
  }

  .search-input {
    flex: 1;
    height: 100%;
    padding: 0 20px;
    font-size: 17px;
    font-family: var(--sans);
    font-weight: 400;
    color: var(--text);
    background: transparent;
    border: none;
    outline: none;
    letter-spacing: -0.01em;
  }

  .search-input::placeholder {
    color: var(--text-3);
    font-weight: 300;
  }

  .gear-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    margin-right: 6px;
    border-radius: 10px;
    color: var(--text-3);
    transition: color 0.2s ease, background 0.2s ease;
    flex-shrink: 0;
  }

  .gear-btn:hover {
    color: var(--text-2);
    background: var(--faint);
    text-decoration: none;
  }

  .url-indicator {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 10px;
    font-size: 12px;
    font-family: var(--mono);
    font-weight: 400;
    color: var(--amber);
    letter-spacing: 0.02em;
  }

  .url-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--amber);
    animation: pulse 1.5s ease-in-out infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }

  .recents {
    position: absolute;
    top: calc(100% + 8px);
    left: 0;
    right: 0;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 8px 0;
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.08);
    z-index: 10;
  }

  .recents-label {
    font-size: 11px;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-3);
    padding: 4px 16px 8px;
  }

  .recent-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 16px;
    font-size: 14px;
    font-weight: 400;
    color: var(--text-2);
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .recent-item:hover {
    background: var(--faint);
    color: var(--text);
  }
</style>
