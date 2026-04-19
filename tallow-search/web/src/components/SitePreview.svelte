<script lang="ts">
  import { onMount } from 'svelte';

  interface Props {
    url: string;
  }

  let { url }: Props = $props();
  let loaded = $state(false);
  let error = $state(false);
  let scale = $state(0.5);
  let containerEl: HTMLDivElement | undefined = $state();

  const IFRAME_W = 1440;
  const IFRAME_H = 900;

  function recalcScale() {
    if (!containerEl) return;
    const w = containerEl.clientWidth;
    scale = w / IFRAME_W;
  }

  onMount(() => {
    recalcScale();
    const ro = new ResizeObserver(() => recalcScale());
    if (containerEl) ro.observe(containerEl);
    return () => ro.disconnect();
  });

  function parseDomain(u: string): string {
    try {
      return new URL(u).hostname;
    } catch {
      return u.replace(/^https?:\/\//, '').split('/')[0];
    }
  }
</script>

{#if url}
  <div class="preview-wrap">
    <div class="preview-label">SITE PREVIEW</div>
    <div class="preview-container" class:loaded bind:this={containerEl}>
      {#if !error}
        <div class="preview-frame">
          <iframe
            src={url}
            title="Site preview of {parseDomain(url)}"
            sandbox="allow-same-origin allow-scripts"
            loading="lazy"
            onload={() => loaded = true}
            onerror={() => error = true}
            style="width:{IFRAME_W}px;height:{IFRAME_H}px;transform:scale({scale})"
          ></iframe>
        </div>
        {#if !loaded}
          <div class="preview-skeleton">
            <div class="skeleton-bar skeleton-bar-1"></div>
            <div class="skeleton-bar skeleton-bar-2"></div>
            <div class="skeleton-bar skeleton-bar-3"></div>
          </div>
        {/if}
      {:else}
        <div class="preview-error">
          <span class="preview-error-icon">&#x2715;</span>
          <span>Preview unavailable for {parseDomain(url)}</span>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .preview-wrap {
    max-width: 1200px;
    margin: 0 auto 48px;
    padding: 0 24px;
  }

  .preview-label {
    font-family: var(--sans);
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--ink-30);
    margin-bottom: 12px;
  }

  .preview-container {
    position: relative;
    aspect-ratio: 16 / 9;
    max-width: 100%;
    border: 0.5px solid var(--ink-04);
    border-radius: 12px;
    overflow: hidden;
    background: var(--warm-gray);
  }

  .preview-frame {
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .preview-frame iframe {
    border: none;
    transform-origin: top left;
    display: block;
    pointer-events: none;
  }

  /* Skeleton loading state */
  .preview-skeleton {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 32px;
    background: var(--warm-gray);
  }

  .skeleton-bar {
    height: 16px;
    border-radius: 8px;
    background: var(--ink-04);
    animation: skeleton-pulse 1.5s ease-in-out infinite;
  }

  .skeleton-bar-1 { width: 60%; }
  .skeleton-bar-2 { width: 80%; animation-delay: 0.15s; }
  .skeleton-bar-3 { width: 45%; animation-delay: 0.3s; }

  @keyframes skeleton-pulse {
    0%, 100% { opacity: 0.4; }
    50% { opacity: 1; }
  }

  .preview-container.loaded .preview-skeleton {
    display: none;
  }

  /* Error state */
  .preview-error {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    font-family: var(--sans);
    font-size: 14px;
    font-weight: 400;
    color: var(--ink-30);
    background: var(--warm-gray);
  }

  .preview-error-icon {
    font-size: 24px;
    color: var(--ink-12);
  }

  /* Responsive */
  @media (max-width: 768px) {
    .preview-wrap {
      padding: 0 16px;
      margin-bottom: 32px;
    }
  }
</style>
