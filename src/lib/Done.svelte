<script lang="ts">
  // Screen 4: it's on the Y2. What the user does next, in order; then, if
  // they like, a short walkthrough of the Y2, a tip for TEKNAL, or another
  // Y2 to install on.
  import { openInstagram, openTipPage } from "./api";
  import { done, howTo, logoStep } from "./copy";
  import Frame from "./Frame.svelte";

  let {
    preview,
    onAgain,
  }: {
    /** The user's logo as the Y2 shows it, or null for ours. */
    preview: string | null;
    /** The user wants to install on another Y2. */
    onAgain: () => void;
  } = $props();

  /** Which step of the walkthrough is showing; null before it starts. */
  let at: number | null = $state(null);
  const last = howTo.steps.length - 1;

  /** The walkthrough step's heading, to hand the focus to. */
  let title: HTMLHeadingElement | undefined = $state();
  // the button just pressed is gone: put the focus on the new step
  $effect(() => {
    if (at !== null) title?.focus();
  });
</script>

{#snippet after()}
  <button class="btn quiet" onclick={openTipPage}>{done.coffee}</button>
  <button class="btn quiet" onclick={onAgain}>{done.again}</button>
{/snippet}

<Frame
  logo={preview ?? undefined}
  logoAlt={preview ? logoStep.yourLogoAlt : undefined}
  show={at === null ? "pin" : howTo.steps[at].show}
>
  {#if at === null}
    <section class="done">
      <h2>{done.title}</h2>
      <ol>
        {#each done.steps as step}
          <li>{step}</li>
        {/each}
      </ol>
      <div class="next">
        <button class="btn" onclick={() => (at = 0)}>{done.howTo}</button>
        <div class="more">{@render after()}</div>
      </div>
    </section>
  {:else}
    {@const step = howTo.steps[at]}
    <section class="tip">
      <p class="count">{howTo.count(at + 1, howTo.steps.length)}</p>
      {#key at}
        <h2 tabindex="-1" bind:this={title}>{step.title}</h2>
      {/key}
      <p>{step.text}</p>
      {#if at === last}
        <p>{howTo.unlock}</p>
        <p class="enjoy">{howTo.enjoy}</p>
        <button class="btn quiet insta" aria-label={howTo.instagram.name} onclick={openInstagram}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <rect x="3" y="3" width="18" height="18" rx="5" />
            <circle cx="12" cy="12" r="4.2" />
            <circle class="dot" cx="17.2" cy="6.8" r="1.1" />
          </svg>
          {howTo.instagram.label}
        </button>
      {/if}
    </section>
  {/if}

  {#snippet foot()}
    {#if at !== null && at < last}
      <button class="btn" onclick={() => (at = (at ?? 0) + 1)}>{howTo.next}</button>
    {:else if at === last}
      {@render after()}
    {/if}
  {/snippet}
</Frame>

<style>
  section {
    border-top: 1px solid var(--line);
    padding-top: 16px;
  }

  h2 {
    font-family: var(--head);
    font-weight: 500;
    font-size: 22px;
    line-height: 1.2;
    margin: 0 0 12px;
  }

  .done h2 {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  /* the same tick as a ticked box on the first screen */
  .done h2::before {
    content: "";
    width: 22px;
    height: 22px;
    border-radius: 5px;
    background: var(--aqua) center / 14px no-repeat
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14'%3E%3Cpath d='M2.5 7.5l3 3 6-7' fill='none' stroke='%230b0b12' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E");
  }

  ol {
    list-style: none;
    counter-reset: step;
    margin: 0;
    padding: 0;
  }

  li {
    counter-increment: step;
    display: grid;
    grid-template-columns: 22px 1fr;
    gap: 14px;
    padding: 10px 0;
    border-top: 1px solid var(--line);
    font-size: 17px;
    max-width: 46ch;
  }

  li::before {
    content: counter(step);
    font-family: var(--head);
    font-weight: 600;
    color: var(--aqua);
    text-align: center;
  }

  .next {
    border-top: 1px solid var(--line);
    padding-top: 16px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }

  .more {
    display: flex;
    gap: 12px;
  }

  /* one thing about the Y2, with the whole side to itself */
  .tip h2 {
    font-size: 24px;
  }

  /* focused by the app, not by the user: no ring */
  .tip h2:focus {
    outline: none;
  }

  .count {
    margin: 0 0 6px;
    font-family: var(--head);
    font-weight: 600;
    font-size: 14px;
    color: var(--aqua);
  }

  .tip p:not(.count) {
    margin: 0 0 10px;
    color: var(--quiet);
    font-size: 17px;
    max-width: 40ch;
  }

  .tip p.enjoy {
    margin-top: 18px;
    color: var(--paper);
  }

  /* the Instagram mark, drawn plain: no gradient outside our logo */
  .insta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .insta svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
  }

  .insta .dot {
    fill: currentColor;
    stroke: none;
  }
</style>
