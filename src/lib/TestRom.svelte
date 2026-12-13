<script lang="ts">
  // Not on any screen an ordinary user is shown. A ready-to-flash ROM zip,
  // chosen or dropped, then the button that writes it to the Y2 as it is.
  import { onMount } from "svelte";

  import { chooseZip, onFileDrop } from "./api";
  import { testRom } from "./copy";
  import Frame from "./Frame.svelte";

  let { onInstall, onBack }: { onInstall: (zip: string) => void; onBack: () => void } = $props();

  let zip: string | null = $state(null);
  let refused = $state(false);
  let dropping = $state(false);

  /** The file's name, without where it is. */
  const name = (path: string) => path.split(/[\\/]/).pop() ?? path;

  function offer(path: string) {
    // the zip already chosen stays if this one can't be used
    refused = !path.toLowerCase().endsWith(".zip");
    if (!refused) zip = path;
  }

  async function choose() {
    const path = await chooseZip();
    if (path) offer(path);
  }

  onMount(() => {
    const listening = onFileDrop({ over: (held) => (dropping = held), drop: offer });
    return () => {
      listening.then((stop) => stop());
    };
  });
</script>

<Frame {dropping}>
  {#snippet caption()}{testRom.stage}{/snippet}

  <section>
    <button class="zone" data-dropping={dropping} onclick={choose}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path
          d="M12 16V5m0 0l-4.5 4.5M12 5l4.5 4.5M4.5 15.5v2.5a1.5 1.5 0 0 0 1.5 1.5h12a1.5 1.5 0 0 0 1.5-1.5v-2.5"
        />
      </svg>
      <b>{testRom.zone.title}</b>
      <span class="or">{testRom.zone.or}</span>
      <small>{testRom.zone.kinds}</small>
    </button>
    <p class="chosen">
      {#if zip}<b>{name(zip)}</b>{:else}{testRom.none}{/if}
    </p>
    <p class="note">{testRom.note}</p>
    {#if refused}
      <p class="refused" role="alert">{testRom.notZip}</p>
    {/if}
  </section>

  {#snippet foot()}
    <button class="btn" disabled={zip === null} onclick={() => zip && onInstall(zip)}>
      {testRom.button}
    </button>
    <button class="link" onclick={onBack}>{testRom.back}</button>
  {/snippet}
</Frame>

<style>
  section {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }

  p {
    margin: 12px 0 0;
    color: var(--quiet);
    font-size: 14px;
  }

  .chosen b {
    color: var(--paper);
    font-weight: 600;
    font-size: 16px;
    overflow-wrap: anywhere;
  }

  .refused {
    padding: 10px 14px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--paper);
    border-radius: 6px;
    color: var(--paper);
  }
</style>
