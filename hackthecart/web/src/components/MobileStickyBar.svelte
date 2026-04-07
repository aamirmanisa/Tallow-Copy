<script lang="ts">
  interface Props {
    activeFilterCount: number;
    currentSort: string;
    onopenfilter: () => void;
    onopensort: () => void;
  }

  let { activeFilterCount, currentSort, onopenfilter, onopensort }: Props = $props();
</script>

<nav class="sticky-bar">
  <button class="bar-btn" onclick={onopenfilter}>
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <line x1="4" y1="6" x2="20" y2="6" />
      <line x1="4" y1="12" x2="14" y2="12" />
      <line x1="4" y1="18" x2="10" y2="18" />
    </svg>
    Filters
    {#if activeFilterCount > 0}
      <span class="badge">{activeFilterCount}</span>
    {/if}
  </button>

  <div class="divider"></div>

  <button class="bar-btn" onclick={onopensort}>
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <path d="M3 6h18M6 12h12M10 18h4" />
    </svg>
    {currentSort}
  </button>
</nav>

<style>
  .sticky-bar {
    position: fixed;
    bottom: 0;
    left: 0;
    right: 0;
    display: flex;
    align-items: center;
    justify-content: space-around;
    background: rgba(10, 10, 11, 0.95);
    backdrop-filter: blur(12px);
    border-top: 1px solid var(--border, #26262d);
    padding: 12px 16px;
    padding-bottom: calc(12px + env(safe-area-inset-bottom));
    z-index: 100;
  }

  .bar-btn {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: var(--text, #e8e8ec);
    font-family: Inter, sans-serif;
    font-size: 14px;
    font-weight: 500;
    padding: 8px 12px;
    cursor: pointer;
    position: relative;
  }

  .bar-btn svg {
    width: 18px;
    height: 18px;
  }

  .badge {
    position: absolute;
    top: 0;
    right: 0;
    background: var(--accent, #38bdf8);
    color: #001825;
    font-size: 10px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 999px;
    min-width: 18px;
    text-align: center;
  }

  .divider {
    width: 1px;
    height: 24px;
    background: var(--border, #26262d);
  }

  @media (min-width: 768px) {
    .sticky-bar { display: none; }
  }
</style>
