<script lang="ts">
  const OPTIONS = [
    { value: 'best_value', label: 'Best Value', desc: 'Recommended mix of price + distance' },
    { value: 'price_asc', label: 'Price: Low → High', desc: 'Cheapest first' },
    { value: 'unit_price_asc', label: 'Unit Price', desc: '$ per oz / lb / ct' },
    { value: 'distance', label: 'Distance', desc: 'Nearest first' },
    { value: 'discount', label: 'Biggest Discount', desc: 'Highest % off' },
    { value: 'protein_value', label: '$ per gram Protein', desc: 'Fitness value' },
    { value: 'snap_stretcher', label: 'SNAP Stretcher', desc: 'Most calories per dollar' },
    { value: 'newest', label: 'Newest', desc: 'Recently added' },
  ];

  interface Props {
    open: boolean;
    value: string;
    onclose: () => void;
    onchange: (value: string) => void;
  }

  let { open = $bindable(false), value = $bindable('best_value'), onclose, onchange }: Props = $props();

  function select(v: string) {
    value = v;
    onchange(v);
    onclose();
  }

  function stop(e: MouseEvent) {
    e.stopPropagation();
  }
</script>

{#if open}
  <div class="backdrop" onclick={onclose} role="dialog" aria-modal="true">
    <div class="sheet" onclick={stop}>
      <div class="handle"></div>
      <header>
        <h2>Sort by</h2>
      </header>
      <div class="options">
        {#each OPTIONS as opt}
          <button
            class="option"
            class:selected={value === opt.value}
            onclick={() => select(opt.value)}
          >
            <div class="label">{opt.label}</div>
            <div class="desc">{opt.desc}</div>
            {#if value === opt.value}
              <span class="check">✓</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.7);
    backdrop-filter: blur(4px);
    z-index: 200;
    display: flex;
    align-items: flex-end;
  }

  .sheet {
    background: var(--bg, #0a0a0b);
    border-top: 1px solid var(--border);
    border-top-left-radius: 20px;
    border-top-right-radius: 20px;
    width: 100%;
    max-height: 80vh;
    font-family: Inter, sans-serif;
    color: var(--text);
    animation: slideUp 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes slideUp {
    from { transform: translateY(100%); }
    to { transform: translateY(0); }
  }

  .handle {
    width: 40px;
    height: 4px;
    background: var(--border);
    border-radius: 999px;
    margin: 12px auto 0;
  }

  header {
    padding: 16px;
    border-bottom: 1px solid var(--border);
  }

  h2 {
    font-size: 18px;
    font-weight: 600;
    margin: 0;
  }

  .options {
    padding: 8px 0;
    padding-bottom: env(safe-area-inset-bottom);
  }

  .option {
    width: 100%;
    background: transparent;
    border: none;
    padding: 14px 16px;
    text-align: left;
    cursor: pointer;
    position: relative;
    color: var(--text);
  }

  .option.selected {
    background: rgba(56, 189, 248, 0.08);
  }

  .label {
    font-size: 15px;
    font-weight: 500;
  }

  .desc {
    font-size: 12px;
    color: var(--text-dim, #8b8b95);
    margin-top: 2px;
  }

  .check {
    position: absolute;
    right: 16px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--accent, #38bdf8);
    font-size: 18px;
    font-weight: 700;
  }
</style>
