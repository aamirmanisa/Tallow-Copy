<!--
  StoreLogo — displays a store logo with 4-tier fallback:
    1. Local cached PNG (/img/store-logos/{id}.png)
    2. Brandfetch CDN (free, high-quality)
    3. Google Favicon (always works, lower quality)
    4. Styled initials SVG (legally bulletproof)

  Usage:
    <StoreLogo storeId="heb" size={48} />
    <StoreLogo storeId="lamichoacana" size={32} />
-->
<script lang="ts">
  import {
    getStoreById,
    getBrandfetchUrl,
    getGoogleFaviconUrl,
    getInitialsSvg,
  } from '../lib/store-logos';

  interface Props {
    storeId: string;
    size?: number;
    class?: string;
  }

  let { storeId, size = 48, class: className = '' }: Props = $props();

  const store = $derived(getStoreById(storeId));
  const localSrc = $derived(`/img/store-logos/${storeId}.png`);
  const brandfetchSrc = $derived(
    store ? getBrandfetchUrl(store.domain, size * 2) : '',
  );
  const faviconSrc = $derived(
    store ? getGoogleFaviconUrl(store.domain, 128) : '',
  );
  const initialsSrc = $derived(
    store ? getInitialsSvg(store.initials, store.color, size * 2) : '',
  );

  let currentSrc = $state('');
  let fallbackLevel = $state(0);

  $effect(() => {
    fallbackLevel = 0;
    currentSrc = localSrc;
  });

  function handleError() {
    fallbackLevel++;
    if (fallbackLevel === 1 && brandfetchSrc) {
      currentSrc = brandfetchSrc;
    } else if (fallbackLevel === 2 && faviconSrc) {
      currentSrc = faviconSrc;
    } else {
      currentSrc = initialsSrc;
    }
  }
</script>

{#if store}
  <img
    src={currentSrc}
    alt="{store.name} logo"
    width={size}
    height={size}
    loading="lazy"
    onerror={handleError}
    class="store-logo {className}"
    style="border-radius: 6px; object-fit: contain; background: #f8f8f6;"
  />
{/if}
