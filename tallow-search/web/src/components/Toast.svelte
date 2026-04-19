<script lang="ts">
  import { toast, type ToastItem } from '../stores/toast';

  let items: ToastItem[] = $state([]);

  toast.subscribe(v => { items = v; });

  function borderColor(type: string): string {
    switch (type) {
      case 'success': return 'var(--green)';
      case 'error': return 'var(--red)';
      case 'info': return 'var(--accent)';
      case 'warning': return 'var(--amber)';
      default: return 'var(--border)';
    }
  }
</script>

<div class="toast-container">
  {#each items as item (item.id)}
    <div
      class="toast-item"
      style="border-left-color: {borderColor(item.type)}"
    >
      <span class="toast-msg">{item.message}</span>
      <button class="toast-close" onclick={() => toast.remove(item.id)} aria-label="Dismiss">&times;</button>
    </div>
  {/each}
</div>

<style>
  .toast-container {
    position: fixed;
    bottom: 24px;
    right: 24px;
    z-index: 9999;
    display: flex;
    flex-direction: column;
    gap: 8px;
    pointer-events: none;
  }

  .toast-item {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    min-width: 280px;
    max-width: 400px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-left: 3px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.08);
    animation: slideIn 200ms ease-out;
    font-size: 13px;
    font-weight: 400;
    color: var(--text);
  }

  .toast-msg {
    flex: 1;
    line-height: 1.4;
  }

  .toast-close {
    background: none;
    border: none;
    color: var(--text-2);
    font-size: 18px;
    cursor: pointer;
    padding: 0 2px;
    line-height: 1;
    flex-shrink: 0;
  }

  .toast-close:hover {
    color: var(--text);
  }

  @keyframes slideIn {
    from {
      opacity: 0;
      transform: translateX(60px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }
</style>
