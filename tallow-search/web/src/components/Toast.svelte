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
    background: var(--bg);
    border: 0.5px solid var(--border);
    border-left: 3px solid var(--border);
    border-radius: 12px;
    animation: toastSlideIn 0.9s cubic-bezier(0.16, 1, 0.3, 1);
    font-family: var(--sans);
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
    color: var(--text-3);
    font-size: 18px;
    cursor: pointer;
    padding: 0 2px;
    line-height: 1;
    flex-shrink: 0;
    transition: color 0.2s ease;
  }

  .toast-close:hover {
    color: var(--text);
  }

  @keyframes toastSlideIn {
    from {
      opacity: 0;
      transform: translateY(16px) translateX(60px);
    }
    to {
      opacity: 1;
      transform: translateY(0) translateX(0);
    }
  }
</style>
