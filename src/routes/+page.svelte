<script lang="ts">
  import "$lib/tokens.css";
  import { onMount } from "svelte";
  import { readAppVersion, setAppVersionContext } from "$lib/app-version";
  import { startAppUpdate, watchAppUpdate, type AppUpdateStatus } from "$lib/app-update";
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
  let update: AppUpdateStatus | null = $state.raw(null);
  let startingAttempt: number | null = $state(null);
  let startError = $state(false);
  let updating = $derived.by(() => {
    const phase = update?.phase;
    return startingAttempt !== null || phase === "downloading" ||
      phase === "installing" || phase === "restarting";
  });

  let version: string | null = $state(null);
  setAppVersionContext(() => version);

  onMount(() => {
    let mounted = true;
    void readAppVersion().then((installed) => {
      if (mounted) version = installed;
    });
    const unwatch = watchAppUpdate((status) => {
      // Ignore an available snapshot read before the start command takes effect.
      if (startingAttempt !== null && status.attempt > startingAttempt) startingAttempt = null;
      update = status;
    });
    return () => {
      mounted = false;
      unwatch();
    };
  });

  async function installAppUpdate() {
    if (update?.phase !== "available" || update.y2Running || screen !== "checklist" || updating) return;
    startingAttempt = update.attempt;
    startError = false;
    try {
      await startAppUpdate();
    } catch {
      startError = true;
      startingAttempt = null;
    }
  }

  function enterSetup(next: "logo" | "testrom" | "versions") {
    if (screen === "checklist" && !updating && update) screen = next;
  }
</script>

{#snippet updateVersion()}
  <button class="link update-version" onclick={installAppUpdate}>
    v{update?.version} available!{version ? ` You are on v${version}.` : ""} <span>Click to Update and restart</span>
  </button>
  {#if startError || update?.failed}
    <div class="update-error" role="alert">App update failed. Try again.</div>
  {/if}
{/snippet}

{#if screen === "checklist"}
  <Checklist
    onDone={() => enterSetup("logo")}
    onTestRom={() => enterSetup("testrom")}
    onVersions={() => enterSetup("versions")}
    navigationDisabled={updating || !update}
    versionAction={!updating && update?.phase === "available" && !update.y2Running ? updateVersion : undefined}
  >
    {#snippet updateFooter()}
      {#if update?.y2Running}
        <div class="app-update" role="status">Y2 installation in progress…</div>
      {:else if updating || update?.phase === "reopen"}
        <div class="app-update">
          {#if updating}
            <span role="status">
              {#if update?.phase === "restarting"}Restarting…
              {:else if update?.phase === "installing"}Installing update…
              {:else if startingAttempt === null && update?.progress != null}Downloading update… {update.progress}%
              {:else}Downloading update…
              {/if}
            </span>
          {:else}
            <span role="alert">Reopen the app to finish updating.</span>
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

  .update-version {
    color: var(--paper);
    font-size: 13px;
    line-height: 1.4;
    text-align: right;
    text-decoration: none;
  }

  .update-version span {
    display: block;
    color: var(--aqua);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .update-error {
    color: var(--quiet);
    font-size: 13px;
  }
</style>
