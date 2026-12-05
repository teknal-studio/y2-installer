<script lang="ts">
  // Screen 2: the boot logo, ours or the user's, then the button that
  // starts the install.
  import { onMount } from "svelte";

  import { checkLogo, chooseLogo, onLogoDrop, type Failure } from "./api";
  import { logoStep } from "./copy";
  import Frame from "./Frame.svelte";

  /** Called with the user's logo file and its preview, or two nulls for ours. */
  let { onInstall }: { onInstall: (logo: string | null, preview: string | null) => void } = $props();

  /** The user's logo: where it is, and how the Y2 will show it. */
  let mine: { path: string; preview: string } | null = $state(null);
  let refused: Failure | null = $state(null);
  let checking = $state(false);
  let dropping = $state(false);
  /** Only the latest file offered counts, however long an earlier check takes. */
  let latest = 0;

  async function offer(path: string) {
    const turn = ++latest;
    checking = true;
    try {
      const preview = await checkLogo(path);
      if (turn !== latest) return;
      mine = { path, preview };
      refused = null;
    } catch (why) {
      if (turn !== latest) return;
      // the logo already showing stays
      refused = why as Failure;
    } finally {
      if (turn === latest) checking = false;
    }
  }

  async function choose() {
    const path = await chooseLogo();
    if (path) await offer(path);
  }

  function useOurs() {
    latest++;
    mine = null;
    refused = null;
    checking = false;
  }

  onMount(() => {
    const listening = onLogoDrop({ over: (held) => (dropping = held), drop: offer });
    return () => {
      listening.then((stop) => stop());
    };
  });
</script>

<Frame logo={mine?.preview} logoAlt={mine ? logoStep.yourLogoAlt : undefined} {dropping}>
  {#snippet caption()}
    {logoStep.dropBefore}
    <button class="link" onclick={choose}>{logoStep.choose}</button>
  {/snippet}

  <section>
    <h2>{logoStep.title}</h2>
    <p class="state">
      {#if checking}
        {logoStep.checking}
      {:else if mine}
        {logoStep.usingYours}
      {:else}
        {logoStep.usingOurs}
      {/if}
    </p>
    {#if mine}
      <button class="link" onclick={useOurs}>{logoStep.useOurs}</button>
    {/if}
    {#if refused}
      <div class="refused" role="alert">
        <b>{refused.title}</b>
        <span>{refused.body}</span>
      </div>
    {/if}
  </section>

  {#snippet foot()}
    <!-- not while an image is being checked: it would install the one before -->
    <button
      class="btn"
      disabled={checking}
      onclick={() => onInstall(mine?.path ?? null, mine?.preview ?? null)}
    >
      {logoStep.button}
    </button>
    <p class="warning">{logoStep.warning}</p>
  {/snippet}
</Frame>

<style>
  section {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }

  h2 {
    font-family: var(--body);
    font-weight: 600;
    font-size: 16px;
    margin: 0 0 2px;
  }

  .state {
    margin: 0 0 10px;
    color: var(--quiet);
    font-size: 14px;
  }

  .refused {
    margin-top: 16px;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--paper);
    border-radius: 6px;
    font-size: 14px;
  }

  .refused b {
    display: block;
    font-weight: 600;
    font-size: 16px;
  }

  .refused span {
    color: var(--quiet);
  }

  .warning {
    margin: 0;
    color: var(--quiet);
    font-size: 14px;
  }
</style>
