<script lang="ts">
  // Not on any screen an ordinary user is shown. The versions that have
  // been released; the one picked is installed in place of the latest.
  import { onMount } from "svelte";

  import { releases, type Failure, type Release } from "./api";
  import { installing, versions } from "./copy";
  import FailureNote from "./Failure.svelte";
  import Frame from "./Frame.svelte";

  let { onPick, onBack }: { onPick: (tag: string) => void; onBack: () => void } = $props();

  let list: Release[] | null = $state(null);
  let failure: Failure | null = $state(null);

  async function load() {
    list = null;
    failure = null;
    try {
      list = await releases();
    } catch (why) {
      const told = why as Partial<Failure> | null;
      failure = typeof told?.title === "string" ? (told as Failure) : installing.broken;
    }
  }

  /** The day it was published, the way this Mac writes dates. */
  function day(published: string): string {
    const when = new Date(published);
    return Number.isNaN(when.getTime())
      ? ""
      : when.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
  }

  onMount(() => {
    load();
  });
</script>

<Frame>
  {#snippet caption()}{versions.stage}{/snippet}

  {#if failure}
    <FailureNote {failure} />
  {:else}
    <h2>{versions.title}</h2>
    {#if list === null}
      <p role="status">{versions.loading}</p>
    {:else if list.length === 0}
      <p>{versions.none}</p>
    {:else}
      <ul>
        {#each list as release (release.tag)}
          <li>
            <button onclick={() => onPick(release.tag)}>
              <b>{release.tag}</b>
              {#if release.latest}
                <span class="tag latest">{versions.latest}</span>
              {:else if release.prerelease}
                <span class="tag">{versions.prerelease}</span>
              {/if}
              <small>
                {#if release.name !== release.tag}{release.name} · {/if}{day(release.published)}
              </small>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  {#snippet foot()}
    {#if failure}
      <button class="btn" onclick={load}>{versions.retry}</button>
    {/if}
    <button class="link" onclick={onBack}>{versions.back}</button>
  {/snippet}
</Frame>

<style>
  h2 {
    font-family: var(--body);
    font-weight: 600;
    font-size: 16px;
    margin: 0 0 6px;
  }

  p {
    margin: 0;
    color: var(--quiet);
    font-size: 14px;
  }

  /* a long list scrolls inside the window, under the heading */
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: calc(100% - 30px);
    overflow-y: auto;
  }

  li {
    border-top: 1px solid var(--line);
  }

  li button {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    gap: 2px 12px;
    width: 100%;
    padding: 10px 6px;
    border: 0;
    background: none;
    color: var(--paper);
    font: inherit;
    text-align: left;
  }

  li button:hover {
    background: var(--panel);
  }

  li button:focus-visible {
    outline-offset: -2px;
  }

  b {
    font-family: var(--head);
    font-weight: 600;
  }

  small {
    grid-column: 1 / -1;
    color: var(--quiet);
    font-size: 14px;
  }

  .tag {
    font-size: 12px;
    padding: 1px 8px;
    border: 1px solid var(--line);
    border-radius: 999px;
    color: var(--quiet);
  }

  .tag.latest {
    border-color: var(--aqua);
    color: var(--aqua);
  }
</style>
