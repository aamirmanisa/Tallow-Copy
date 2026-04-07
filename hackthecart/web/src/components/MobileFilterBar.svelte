<script lang="ts">
  interface QuickFilter {
    key: string;
    label: string;
    active: boolean;
    onclick: () => void;
  }

  interface Props {
    filters: QuickFilter[];
  }

  let { filters }: Props = $props();
</script>

<div class="pill-scroll">
  {#each filters as filter (filter.key)}
    <button
      class="pill"
      class:active={filter.active}
      onclick={filter.onclick}
    >
      {filter.label}
    </button>
  {/each}
</div>

<style>
  .pill-scroll {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scroll-snap-type: x mandatory;
    padding: 8px 16px;
    background: var(--bg, #0a0a0b);
    position: sticky;
    top: 0;
    z-index: 10;
    scrollbar-width: none;
    -webkit-overflow-scrolling: touch;
  }

  .pill-scroll::-webkit-scrollbar {
    display: none;
  }

  .pill {
    flex-shrink: 0;
    scroll-snap-align: start;
    padding: 8px 16px;
    border-radius: 999px;
    background: var(--surface, #131316);
    border: 1px solid var(--border, #26262d);
    color: var(--text-dim, #8b8b95);
    font-family: Inter, sans-serif;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.15s;
  }

  .pill.active {
    background: var(--accent, #38bdf8);
    border-color: var(--accent);
    color: #001825;
    font-weight: 600;
  }

  .pill:active {
    transform: scale(0.95);
  }
</style>
