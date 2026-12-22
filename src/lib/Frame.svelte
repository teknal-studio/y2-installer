<script lang="ts">
  // The window, the same on every screen: the Y2 on the left, words on the
  // right, and a foot that stays at the bottom.
  import type { Snippet } from "svelte";

  import lockup from "../../assets/brand/lockup-white.png";
  import { brand, checklist } from "./copy";
  import { getAppVersionContext } from "./app-version";
  import Y2 from "./Y2.svelte";

  let {
    logo = lockup,
    logoAlt = brand,
    dropping = false,
    show = "logo",
    caption,
    children,
    foot,
    versionAction,
  }: {
    logo?: string;
    logoAlt?: string;
    dropping?: boolean;
    /** What the drawn Y2 is showing the user how to do, if anything. */
    show?: "logo" | "card" | "power" | "cable" | "pin" | "wheel" | "hold";
    caption?: Snippet;
    children?: Snippet;
    foot?: Snippet;
    versionAction?: Snippet;
  } = $props();
  const appVersion = getAppVersionContext();
  const version = $derived(appVersion());
</script>

<div class="frame">
  <section class="stage">
    <Y2 {logo} alt={logoAlt} {dropping} {show} />
    <p class="caption">{@render caption?.()}</p>
  </section>
  <main class="side">
    <img class="lockup" src={lockup} alt={brand} draggable="false" />
    <h1>{checklist.headline}</h1>
    <div class="body">{@render children?.()}</div>
    <footer class="foot">
      {@render foot?.()}
      {#if versionAction}
        <div class="version-action">{@render versionAction()}</div>
      {:else if version}
        <small class="version">v{version}</small>
      {/if}
    </footer>
  </main>
</div>

<style>
  .frame {
    display: grid;
    grid-template-columns: 0.9fr 1.1fr;
    height: 100vh;
  }

  .stage {
    background: var(--panel);
    border-right: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 20px;
    padding: 24px;
  }

  .caption {
    margin: 0;
    min-height: 2.9em;
    color: var(--quiet);
    font-size: 14px;
    text-align: center;
    max-width: 32ch;
  }

  .side {
    padding: 20px 38px 22px;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .lockup {
    display: block;
    width: 168px;
  }

  h1 {
    font-family: var(--head);
    font-weight: 500;
    font-size: 34px;
    line-height: 1.15;
    margin: 12px 0 10px;
  }

  .body {
    flex: 1;
    min-height: 0;
  }

  .foot {
    padding-top: 14px;
    border-top: 1px solid var(--line);
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .version-action {
    margin-left: auto;
    text-align: right;
  }

  .version {
    margin-left: auto;
    color: var(--quiet);
    white-space: nowrap;
  }
</style>
