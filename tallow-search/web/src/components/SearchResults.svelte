<script lang="ts">
  interface Props {
    query: string;
  }
  let { query }: Props = $props();
</script>

<div class="results-placeholder">
  <p>Search results for "{query}" will appear here.</p>
</div>

<style>
  .results-placeholder {
    max-width: 760px;
    margin: 0 auto;
    padding: 40px clamp(24px, 5vw, 40px);
    color: var(--text-2);
    font-size: 14px;
  }
</style>
