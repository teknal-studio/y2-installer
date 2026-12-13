<script lang="ts">
  import "$lib/tokens.css";
  import Checklist from "$lib/Checklist.svelte";
  import Installing from "$lib/Installing.svelte";
  import LogoStep from "$lib/LogoStep.svelte";
  import TestRom from "$lib/TestRom.svelte";
  import Versions from "$lib/Versions.svelte";

  let screen: "checklist" | "logo" | "installing" | "testrom" | "versions" = $state("checklist");
  /** The user's logo: its file and how the Y2 shows it. Nulls for ours. */
  let logo: string | null = $state(null);
  let preview: string | null = $state(null);
  /** From the hidden doors: a version picked by hand, or a ROM zip to write as it is. */
  let tag: string | null = $state(null);
  let zip: string | null = $state(null);
</script>

{#if screen === "checklist"}
  <Checklist
    onDone={() => (screen = "logo")}
    onTestRom={() => (screen = "testrom")}
    onVersions={() => (screen = "versions")}
  />
{:else if screen === "testrom"}
  <TestRom
    onInstall={(file) => {
      zip = file;
      screen = "installing";
    }}
    onBack={() => (screen = "checklist")}
  />
{:else if screen === "versions"}
  <Versions
    onPick={(picked) => {
      tag = picked;
      screen = "logo";
    }}
    onBack={() => (screen = "checklist")}
  />
{:else if screen === "logo"}
  <LogoStep
    version={tag}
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
    {tag}
    {zip}
    onAgain={() => {
      // another Y2: from the top, with nothing kept. From a hidden door,
      // back to that door: the next thing is most likely another try.
      screen = zip !== null ? "testrom" : tag !== null ? "versions" : "checklist";
      logo = null;
      preview = null;
      tag = null;
      zip = null;
    }}
  />
{/if}
