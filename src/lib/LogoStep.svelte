<script lang="ts">
  // Screen 2: the boot logo, ours or the user's, then the button that
  // starts the install.
  import { onMount } from "svelte";

  import { checkLogo, chooseLogo, onFileDrop, type Failure } from "./api";
  import { logoStep } from "./copy";
  import Frame from "./Frame.svelte";

  let {
    onInstall,
    version = null,
  }: {
    /** Called with the user's logo file and its preview, or two nulls for ours. */
    onInstall: (logo: string | null, preview: string | null) => void;
    /** The version picked by hand, if one was: said, so it isn't a surprise. */
    version?: string | null;
  } = $props();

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
    const listening = onFileDrop({ over: (held) => (dropping = held), drop: offer });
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
    <!-- a file let go of anywhere in the window is taken; this says so -->
    <button class="zone" data-dropping={dropping} onclick={choose}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M12 16V5m0 0l-4.5 4.5M12 5l4.5 4.5M4.5 15.5v2.5a1.5 1.5 0 0 0 1.5 1.5h12a1.5 1.5 0 0 0 1.5-1.5v-2.5" />
      </svg>
      <b>{logoStep.zone.title}</b>
      <span class="or">{logoStep.zone.or}</span>
      <small>{logoStep.zone.kinds}</small>
    </button>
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
    {#if version}
      <p class="version">{logoStep.version(version)}</p>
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
  {/snippet}
</Frame>

<style>
  section {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }

  .state {
    margin: 12px 0 10px;
    color: var(--quiet);
    font-size: 14px;
  }

  .version {
    margin: 10px 0 0;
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
</style>
