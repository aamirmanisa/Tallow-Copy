<script lang="ts">
  interface Pill {
    key: string;
    label: string;
    onremove: () => void;
  }

  interface Props {
    pills: Pill[];
    onclearall: () => void;
  }

  let { pills, onclearall }: Props = $props();
</script>

{#if pills.length > 0}
  <div class="pills">
    {#each pills as pill (pill.key)}
      <button class="pill" onclick={pill.onremove}>
        {pill.label}
        <span class="x">×</span>
      </button>
    {/each}
    {#if pills.length > 1}
      <button class="clear-all" onclick={onclearall}>Clear all</button>
    {/if}
  </div>
{/if}

<style>
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 16px;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: rgba(56, 189, 248, 0.1);
    border: 1px solid rgba(56, 189, 248, 0.3);
    color: var(--accent, #38bdf8);
    padding: 6px 12px;
    border-radius: 999px;
    font-size: 13px;
    cursor: pointer;
    font-family: Inter, sans-serif;
  }

  .pill:hover {
    background: rgba(56, 189, 248, 0.15);
  }

  .x {
    font-size: 16px;
    line-height: 1;
    opacity: 0.7;
  }

  .clear-all {
    background: transparent;
    border: 1px solid var(--border, #26262d);
    color: var(--text-dim, #8b8b95);
    padding: 6px 12px;
    border-radius: 999px;
    font-size: 13px;
    cursor: pointer;
    font-family: Inter, sans-serif;
  }
</style>
