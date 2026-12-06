<script lang="ts">
  import "$lib/tokens.css";
  import Checklist from "$lib/Checklist.svelte";
  import Installing from "$lib/Installing.svelte";
  import LogoStep from "$lib/LogoStep.svelte";

  let screen: "checklist" | "logo" | "installing" = $state("checklist");
  /** The user's logo: its file and how the Y2 shows it. Nulls for ours. */
  let logo: string | null = $state(null);
  let preview: string | null = $state(null);
</script>

{#if screen === "checklist"}
  <Checklist onDone={() => (screen = "logo")} />
{:else if screen === "logo"}
  <LogoStep
    onInstall={(file, shown) => {
      logo = file;
      preview = shown;
      screen = "installing";
    }}
  />
{:else}
  <!-- starts the install, and shows the done screen when it ends -->
  <Installing
    {logo}
    {preview}
    onAgain={() => {
      // another Y2: from the top, with nothing kept
      logo = null;
      preview = null;
      screen = "checklist";
    }}
  />
{/if}
