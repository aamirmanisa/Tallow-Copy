<script lang="ts">
  import { onMount } from 'svelte';

  let isDark = $state(false);
  let mounted = $state(false);

  onMount(() => {
    isDark = document.documentElement.getAttribute('data-theme') === 'dark';
    mounted = true;
  });

  function toggle() {
    isDark = !isDark;
    const theme = isDark ? 'dark' : 'light';
    document.documentElement.setAttribute('data-theme', theme);
    localStorage.setItem('theme', theme);
  }
</script>

<button
  class="toggle"
  onclick={toggle}
  aria-label={isDark ? 'Switch to light mode' : 'Switch to dark mode'}
  title={isDark ? 'Switch to light mode' : 'Switch to dark mode'}
>
  <svg
    class="icon"
    class:spin={mounted}
    style="transform: rotate({isDark ? 180 : 0}deg)"
    width="24"
    height="24"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    {#if isDark}
      <!-- Moon -->
      <path d="M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z" />
    {:else}
      <!-- Sun -->
      <circle cx="12" cy="12" r="5" />
      <line x1="12" y1="1" x2="12" y2="3" />
      <line x1="12" y1="21" x2="12" y2="23" />
      <line x1="4.22" y1="4.22" x2="5.64" y2="5.64" />
      <line x1="18.36" y1="18.36" x2="19.78" y2="19.78" />
      <line x1="1" y1="12" x2="3" y2="12" />
      <line x1="21" y1="12" x2="23" y2="12" />
      <line x1="4.22" y1="19.78" x2="5.64" y2="18.36" />
      <line x1="18.36" y1="5.64" x2="19.78" y2="4.22" />
    {/if}
  </svg>
</button>

<style>
  .toggle {
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
    color: var(--text-2);
    transition: color 0.3s ease, border-color 0.3s ease;
    padding: 0;
    flex-shrink: 0;
  }

  .toggle:hover {
    color: var(--text);
    border-color: var(--text-3);
  }

  .icon {
    width: 16px;
    height: 16px;
    transition: transform 0.4s cubic-bezier(0.25, 0.1, 0.25, 1.0);
  }

  .icon.spin {
    transition: transform 0.4s cubic-bezier(0.25, 0.1, 0.25, 1.0);
  }
</style>
