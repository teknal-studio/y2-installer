<script lang="ts">
  // Screen 1: what you need. Nothing else can happen until the four
  // required things are ticked.
  import { checklist } from "./copy";
  import Frame from "./Frame.svelte";

  let { onDone }: { onDone: () => void } = $props();

  let ticked: Record<string, boolean> = $state({});
  const ready = $derived(checklist.items.every((item) => !item.required || ticked[item.id]));
</script>

<Frame>
  {#snippet caption()}{checklist.stage}{/snippet}

  <h2>{checklist.intro}</h2>
  <ul>
    {#each checklist.items as item (item.id)}
      <li>
        <label>
          <input type="checkbox" bind:checked={ticked[item.id]} />
          <span class="words">
            <b>{item.title}</b>
            {#each item.notes as note}
              <small>{note}</small>
            {/each}
          </span>
        </label>
      </li>
    {/each}
  </ul>

  {#snippet foot()}
    <button class="btn" disabled={!ready} onclick={onDone}>{checklist.button}</button>
  {/snippet}
</Frame>

<style>
  h2 {
    font-family: var(--body);
    font-weight: 600;
    font-size: 16px;
    margin: 0 0 6px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    border-top: 1px solid var(--line);
  }

  label {
    display: grid;
    grid-template-columns: 22px 1fr;
    gap: 14px;
    padding: 8px 0;
  }

  input {
    appearance: none;
    -webkit-appearance: none;
    width: 22px;
    height: 22px;
    margin: 1px 0 0;
    border-radius: 5px;
    border: 1.5px solid #5a5a72;
    background: transparent center / 14px no-repeat;
  }

  input:checked {
    border-color: var(--aqua);
    background-color: var(--aqua);
    /* an Ink tick */
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14'%3E%3Cpath d='M2.5 7.5l3 3 6-7' fill='none' stroke='%230b0b12' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E");
  }

  b {
    font-weight: 600;
    display: block;
  }

  small {
    display: block;
    color: var(--quiet);
    font-size: 14px;
    line-height: 1.35;
  }

  small + small {
    margin-top: 3px;
  }
</style>
