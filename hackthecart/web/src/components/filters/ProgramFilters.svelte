<script lang="ts">
  interface ProgramState {
    snap: boolean;
    wic: boolean;
  }

  interface Props {
    state: ProgramState;
    onchange: (v: any) => void;
  }

  let { state = $bindable(), onchange }: Props = $props();

  function notify() {
    onchange(state);
  }
</script>

<div class="wrap">
  <label class="program">
    <input type="checkbox" bind:checked={state.snap} onchange={notify} />
    <div class="text">
      <div class="name">SNAP Eligible</div>
      <div class="desc">Accepts EBT food benefits</div>
    </div>
  </label>
  <label class="program">
    <input type="checkbox" bind:checked={state.wic} onchange={notify} />
    <div class="text">
      <div class="name">WIC Approved</div>
      <div class="desc">Women, Infants & Children program</div>
    </div>
  </label>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 10px; }
  .program {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    cursor: pointer;
    padding: 6px;
    border-radius: 6px;
  }
  .program:hover { background: var(--surface-2, #1a1a1f); }
  .text { display: flex; flex-direction: column; gap: 2px; }
  .name {
    font-size: 13px;
    color: var(--text, #e8e8ec);
    font-weight: 500;
  }
  .desc {
    font-size: 11px;
    color: var(--text-dim, #8b8b95);
  }
</style>
