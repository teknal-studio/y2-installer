<script lang="ts">
  import "$lib/tokens.css";
  import Checklist from "$lib/Checklist.svelte";
  import Frame from "$lib/Frame.svelte";
  import LogoStep from "$lib/LogoStep.svelte";

  let screen: "checklist" | "logo" | "installing" = $state("checklist");
  /** The user's logo file, or null for ours. */
  let logo: string | null = $state(null);
</script>

{#if screen === "checklist"}
  <Checklist onDone={() => (screen = "logo")} />
{:else if screen === "logo"}
  <LogoStep
    onInstall={(chosen) => {
      logo = chosen;
      screen = "installing";
    }}
  />
{:else}
  <!-- the installing and done screens come next; nothing is started yet -->
  <Frame />
{/if}
