<script lang="ts">
  interface Props {
    domain: string;
  }
  let { domain }: Props = $props();
</script>

<div class="level-placeholder">
  <p>Level selector for {domain} will appear here.</p>
</div>

<style>
  .level-placeholder {
    max-width: 760px;
    margin: 0 auto;
    padding: 20px clamp(24px, 5vw, 40px);
    color: var(--text-2);
    font-size: 14px;
  }
</style>
