<script lang="ts">
  import { onMount } from 'svelte';

  let show = $state(false);
  let isIOS = $state(false);

  const STORAGE_KEY = 'hackthecart:install-prompt-dismissed';
  const VISIT_KEY = 'hackthecart:visit-count';

  function detectIOS(): boolean {
    if (typeof navigator === 'undefined') return false;
    const ua = navigator.userAgent;
    const iOS = /iPad|iPhone|iPod/.test(ua) && !(window as any).MSStream;
    const isSafari = /Safari/.test(ua) && !/CriOS|FxiOS|EdgiOS/.test(ua);
    return iOS && isSafari;
  }

  function isStandalone(): boolean {
    if (typeof window === 'undefined') return false;
    return (
      (window.matchMedia && window.matchMedia('(display-mode: standalone)').matches) ||
      (navigator as any).standalone === true
    );
  }

  function dismiss() {
    show = false;
    try { localStorage.setItem(STORAGE_KEY, '1'); } catch {}
  }

  onMount(() => {
    try {
      if (isStandalone()) return;
      if (localStorage.getItem(STORAGE_KEY) === '1') return;
      const visits = parseInt(localStorage.getItem(VISIT_KEY) || '0', 10) + 1;
      localStorage.setItem(VISIT_KEY, String(visits));
      isIOS = detectIOS();
      // Only show on visit 2+
      if (isIOS && visits >= 2) {
        show = true;
      }
    } catch {}
  });
</script>

{#if show}
  <div class="install-overlay" role="dialog" aria-modal="true" aria-labelledby="install-title">
    <div class="install-card">
      <h2 id="install-title">Install HackTheCart</h2>
      <p>Add HackTheCart to your home screen for the best experience.</p>
      <ol>
        <li>Tap the <strong>Share</strong> icon <span aria-hidden="true">⎋</span> in Safari's toolbar.</li>
        <li>Scroll and tap <strong>Add to Home Screen</strong>.</li>
        <li>Tap <strong>Add</strong> in the top right.</li>
      </ol>
      <button type="button" onclick={dismiss}>Got it</button>
    </div>
  </div>
{/if}

<style>
  .install-overlay {
    position: fixed;
    inset: 0;
    background: rgba(10, 10, 11, 0.7);
    backdrop-filter: blur(8px);
    display: flex;
    align-items: flex-end;
    justify-content: center;
    z-index: 9999;
    padding: 1rem;
  }
  .install-card {
    background: #18181b;
    color: #fafafa;
    border-radius: 1rem;
    padding: 1.5rem;
    max-width: 28rem;
    width: 100%;
    border: 1px solid #26262d;
  }
  h2 { margin: 0 0 0.5rem; font-size: 1.25rem; color: #38bdf8; }
  p { margin: 0 0 1rem; color: #a1a1aa; }
  ol { padding-left: 1.25rem; margin: 0 0 1rem; line-height: 1.6; }
  strong { color: #38bdf8; }
  button {
    width: 100%;
    padding: 0.75rem;
    background: #38bdf8;
    color: #0a0a0b;
    border: none;
    border-radius: 0.5rem;
    font-weight: 600;
    cursor: pointer;
  }
  button:hover { background: #7dd3fc; }
</style>
