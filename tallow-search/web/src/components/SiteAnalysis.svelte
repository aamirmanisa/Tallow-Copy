<script lang="ts">
  interface Props {
    url: string;
  }
  let { url }: Props = $props();
</script>

<div class="analysis-placeholder">
  <p>Site analysis for {url} will appear here.</p>
</div>

<style>
  .analysis-placeholder {
    max-width: 760px;
    margin: 0 auto;
    padding: 60px clamp(24px, 5vw, 40px);
    color: var(--text-2);
    font-size: 14px;
  }
</style>
