<script lang="ts">
  import "$lib/tokens.css";
  import { onMount } from "svelte";
  import { readAppVersion, setAppVersionContext } from "$lib/app-version";
  import { checkAppUpdate, restartApp, type AppUpdate } from "$lib/app-update";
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
  let update: AppUpdate | null = $state.raw(null);
  let updating = $state(false);
  let progress: number | null = $state(null);
  let updateError = $state("");
  let mounted = false;

  let version: string | null = $state(null);
  setAppVersionContext(() => version);

  function closeUpdate(pending: AppUpdate) {
    void pending.close().catch(() => {});
  }

  onMount(() => {
    mounted = true;
    void readAppVersion().then((installed) => {
      if (mounted) version = installed;
    });
    void checkAppUpdate().then((pending) => {
      if (mounted) update = pending;
      else if (pending) closeUpdate(pending);
    });
    return () => {
      mounted = false;
      if (update && !updating) closeUpdate(update);
    };
  });

  async function installAppUpdate() {
    const pending = update;
    if (!pending || screen !== "checklist" || updating) return;

    updating = true;
    updateError = "";
    progress = null;
    try {
      await pending.install((percent) => (progress = percent));
    } catch {
      if (!mounted) closeUpdate(pending);
      updateError = "App update failed. Try again.";
      updating = false;
      return;
    }

    update = null;
    closeUpdate(pending);
    try {
      await restartApp();
    } catch {
      updateError = "Reopen the app to finish updating.";
      updating = false;
    }
  }

  function enterSetup(next: "logo" | "testrom" | "versions") {
    if (screen === "checklist" && !updating) screen = next;
  }
</script>

{#if screen === "checklist"}
  <Checklist
    onDone={() => enterSetup("logo")}
    onTestRom={() => enterSetup("testrom")}
    onVersions={() => enterSetup("versions")}
    navigationDisabled={updating}
  >
    {#snippet updateFooter()}
      {#if update || updating || updateError}
        <div class="app-update">
          {#if updating}
            <span role="status">
              {#if !update}Restarting…
              {:else if progress === 100}Installing update…
              {:else if progress === null}Downloading update…
              {:else}Downloading update… {progress}%
              {/if}
            </span>
          {:else}
            {#if update}
              <span>v{update.version} available</span>
              <button class="btn quiet" onclick={installAppUpdate}>Update &amp; Restart</button>
            {/if}
            {#if updateError}<span role="alert">{updateError}</span>{/if}
          {/if}
        </div>
      {/if}
    {/snippet}
  </Checklist>
{:else if screen === "testrom"}
  <TestRom
    onInstall={(file) => {
      if (updating || screen !== "testrom") return;
      zip = file;
      screen = "installing";
    }}
    onBack={() => {
      if (!updating && screen === "testrom") screen = "checklist";
    }}
  />
{:else if screen === "versions"}
  <Versions
    onPick={(picked) => {
      if (updating || screen !== "versions") return;
      tag = picked;
      screen = "logo";
    }}
    onBack={() => {
      if (!updating && screen === "versions") screen = "checklist";
    }}
  />
{:else if screen === "logo"}
  <LogoStep
    version={tag}
    onInstall={(file, shown) => {
      if (updating || screen !== "logo") return;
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
      if (updating || screen !== "installing") return;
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

<style>
  .app-update {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 10px;
    color: var(--quiet);
    font-size: 13px;
  }

  .app-update [role="alert"] {
    width: 100%;
  }
</style>
