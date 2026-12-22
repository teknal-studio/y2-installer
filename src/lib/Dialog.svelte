<script lang="ts">
  // A question that has to be answered before anything else happens.
  type Choice = { label: string; pick: () => void };

  let {
    message,
    main,
    other,
  }: {
    message: string;
    /** The safe answer: the main button, and the one that has focus. */
    main: Choice;
    other?: Choice;
  } = $props();

  function focus(node: HTMLElement) {
    node.focus();
  }
</script>

<div class="veil">
  <div class="box" role="alertdialog" aria-modal="true" aria-describedby="dialog-message">
    <p id="dialog-message">{message}</p>
    <div class="choices">
      <button class="btn" use:focus onclick={main.pick}>{main.label}</button>
      {#if other}
        <button class="plain" onclick={other.pick}>{other.label}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    z-index: 2;
    inset: 0;
    background: rgb(11 11 18 / 0.78);
    display: grid;
    place-items: center;
    padding: 24px;
  }

  .box {
    max-width: 460px;
    padding: 24px 26px 22px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 12px;
  }

  p {
    margin: 0 0 20px;
    font-size: 17px;
    line-height: 1.45;
  }

  .choices {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .plain {
    font-family: var(--head);
    font-weight: 600;
    font-size: 16px;
    padding: 12px 18px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: none;
    color: var(--paper);
  }
</style>
