<script lang="ts">
  // Screen 3: the install, a line at a time, and everything that can
  // interrupt it. Starts the install as soon as it is shown. Between
  // building the ROM and writing it, the lines give way to three steps that
  // get the Y2 ready, one at a time.
  import { onMount } from "svelte";

  import {
    flashZip,
    install,
    onInstallEvent,
    onQuitAsked,
    playerReady,
    quitAnyway,
    quitBusy,
    type BusyProgram,
    type Failure,
    type InstallEvent,
    type Step,
  } from "./api";
  import { installing, logoStep, prepare, quitGuard } from "./copy";
  import Dialog from "./Dialog.svelte";
  import Done from "./Done.svelte";
  import FailureNote from "./Failure.svelte";
  import Frame from "./Frame.svelte";

  let {
    logo,
    preview,
    tag = null,
    zip = null,
    onAgain,
  }: {
    /** The user's logo file, or null for ours. */
    logo: string | null;
    /** That logo as the Y2 shows it. */
    preview: string | null;
    /** The version picked by hand, or null for the latest. */
    tag?: string | null;
    /** A ROM zip to write as it is, in place of the install. */
    zip?: string | null;
    /** Once it's installed: the user wants to do another Y2. */
    onAgain: () => void;
  } = $props();

  type LineState = "waiting" | "running" | "done";

  /** A line on the screen. Connecting has the three steps in its place. */
  type Line = Exclude<Step, "connect">;
  const all: Line[] = ["firmware", "build", "logo", "flash"];
  /** A zip is only unpacked and written. */
  const steps = $derived<Line[]>(
    zip !== null ? ["build", "flash"] : all.filter((step) => step !== "logo" || logo !== null),
  );
  const title = (step: Line) =>
    zip !== null && step === "build" ? installing.unpacking : installing.lines[step];
  /** Lines whose progress is worth drawing. Building sits at 0, then jumps. */
  const measured: Step[] = ["firmware", "flash"];

  const waiting = (): Record<Step, LineState> => ({
    firmware: "waiting",
    build: "waiting",
    logo: "waiting",
    connect: "waiting",
    flash: "waiting",
  });

  let states = $state(waiting());
  let percent: Partial<Record<Step, number>> = $state({});
  let busy: BusyProgram[] | null = $state(null);
  let failure: Failure | null = $state(null);
  let finished = $state(false);
  let quitAsked = $state(false);
  /** Which step of getting the Y2 ready is showing, if one is. */
  let preparing: "card" | "power" | "cable" | null = $state(null);

  function fail(why: unknown) {
    const told = why as Partial<Failure> | null;
    failure = typeof told?.title === "string" ? (told as Failure) : installing.broken;
    busy = null;
    preparing = null;
  }

  function hear(event: InstallEvent) {
    switch (event.type) {
      case "started":
        states[event.data] = "running";
        // the Y2 was found: back to the lines
        if (event.data === "flash") preparing = null;
        break;
      case "ready":
        preparing = "card";
        break;
      case "progress":
        percent[event.data[0]] = event.data[1];
        break;
      case "done":
        states[event.data] = "done";
        break;
      case "busy":
        busy = event.data;
        break;
      case "finished":
        finished = true;
        preparing = null;
        break;
      case "failed":
        fail(event.data);
        break;
    }
  }

  function run() {
    states = waiting();
    percent = {};
    busy = null;
    failure = null;
    preparing = null;
    // how it goes arrives as events; a refusal may arrive only here
    (zip !== null ? flashZip(zip) : install(logo, tag)).catch(fail);
  }

  /** The Y2 is off: the app may start looking for it. */
  function isOff(click: MouseEvent) {
    // This button appears where the one before it was, so the second click
    // of a double click on that one lands here. It doesn't count: the user
    // hasn't read this step yet.
    if (click.detail > 1) return;
    // said once: the button goes with the step
    if (preparing !== "power") return;
    preparing = "cable";
    playerReady();
  }

  function quitThem() {
    busy = null;
    quitBusy();
  }

  /** The step's heading, to hand the focus to. */
  let stepTitle: HTMLHeadingElement | undefined = $state();
  // The install waits on each step, and the button just pressed is gone:
  // put the focus on the new step so a screen reader says what to do.
  $effect(() => {
    if (preparing) stepTitle?.focus();
  });

  onMount(() => {
    let stops: (() => void)[] = [];
    let gone = false;
    (async () => {
      const found = [await onInstallEvent(hear), await onQuitAsked(() => (quitAsked = true))];
      if (gone) {
        found.forEach((stop) => stop());
      } else {
        stops = found;
        run();
      }
    })();
    return () => {
      gone = true;
      stops.forEach((stop) => stop());
    };
  });
</script>

{#if finished}
  <Done {preview} {onAgain} />
{:else}
  <Frame
    logo={preview ?? undefined}
    logoAlt={preview ? logoStep.yourLogoAlt : undefined}
    show={preparing ?? "logo"}
  >
    {#if failure}
      <FailureNote {failure} />
    {:else if preparing}
      {@const step = prepare[preparing]}
      <section class="step">
        {#key preparing}
          <h2 tabindex="-1" bind:this={stepTitle}>{step.title}</h2>
        {/key}
        {#if preparing === "cable"}
          <p class="looking" role="status">
            <span class="mark" aria-hidden="true"></span>{prepare.cable.note}
          </p>
        {:else if "note" in step}
          <p>{step.note}</p>
        {/if}
      </section>
    {:else}
      <ol>
        {#each steps as step (step)}
          {@const now = states[step]}
          <li data-state={now}>
            <span class="mark" aria-hidden="true"></span>
            <span class="words">
              <b>{title(step)}</b>
              {#if now === "running" && measured.includes(step)}
                <span
                  class="bar"
                  role="progressbar"
                  aria-label={title(step)}
                  aria-valuemin="0"
                  aria-valuemax="100"
                  aria-valuenow={percent[step] ?? 0}
                >
                  <span style:width="{percent[step] ?? 0}%"></span>
                </span>
              {/if}
              {#if now === "running" && step === "flash"}
                <small>{installing.whileFlashing}</small>
              {/if}
            </span>
          </li>
        {/each}
      </ol>
    {/if}

    {#snippet foot()}
      {#if failure}
        {#if failure.can_retry}
          <button class="btn" onclick={run}>{installing.retry}</button>
        {/if}
        {#if zip !== null || tag !== null}
          <!-- from a hidden door: back to it, to pick another zip or version -->
          <button class="link" onclick={onAgain}>{installing.back}</button>
        {/if}
      {:else if preparing === "card"}
        <button class="btn" onclick={() => (preparing = "power")}>{prepare.card.button}</button>
      {:else if preparing === "power"}
        <button class="btn" onclick={isOff}>{prepare.power.button}</button>
      {/if}
    {/snippet}
  </Frame>
{/if}

{#if quitAsked}
  <Dialog
    message={navigator.userAgent.includes("Windows") ? quitGuard.windowsWarning : quitGuard.warning}
    main={{ label: quitGuard.stay, pick: () => (quitAsked = false) }}
    other={{ label: quitGuard.leave, pick: quitAnyway }}
  />
{:else if busy}
  <Dialog
    message={installing.busy([...new Set(busy.map((program) => program.name))])}
    main={{ label: installing.quitBusy, pick: quitThem }}
  />
{/if}

<style>
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: grid;
    grid-template-columns: 22px 1fr;
    gap: 14px;
    padding: 12px 0;
    border-top: 1px solid var(--line);
    color: var(--quiet);
  }

  li[data-state="running"],
  li[data-state="done"] {
    color: var(--paper);
  }

  b {
    display: block;
    font-weight: 600;
  }

  li[data-state="waiting"] b {
    font-weight: 400;
  }

  small {
    display: block;
    margin-top: 6px;
    color: var(--quiet);
    font-size: 14px;
  }

  .mark {
    width: 22px;
    height: 22px;
    margin-top: 1px;
    border-radius: 50%;
    border: 1.5px solid var(--line);
  }

  /* working on it: a ring with one aqua quarter, going round */
  li[data-state="running"] .mark,
  .looking .mark {
    border-color: var(--line);
    border-top-color: var(--aqua);
    animation: round 0.9s linear infinite;
  }

  /* the same tick as a ticked box on the first screen */
  li[data-state="done"] .mark {
    border-radius: 5px;
    border-color: var(--aqua);
    background: var(--aqua) center / 14px no-repeat
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 14 14'%3E%3Cpath d='M2.5 7.5l3 3 6-7' fill='none' stroke='%230b0b12' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E");
  }

  @keyframes round {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    li[data-state="running"] .mark,
    .looking .mark {
      animation: none;
    }
  }

  /* one thing to do, with the whole side to itself */
  .step {
    border-top: 1px solid var(--line);
    padding-top: 18px;
  }

  .step h2 {
    font-family: var(--head);
    font-weight: 500;
    font-size: 24px;
    line-height: 1.2;
    margin: 0 0 12px;
  }

  /* focused by the app, not by the user: no ring */
  .step h2:focus {
    outline: none;
  }

  .step p {
    margin: 0;
    color: var(--quiet);
    max-width: 38ch;
  }

  .looking {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .looking .mark {
    flex: none;
    margin: 0;
  }

  .bar {
    display: block;
    height: 4px;
    margin-top: 10px;
    border-radius: 2px;
    background: var(--line);
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--aqua);
    transition: width 0.2s linear;
  }
</style>
