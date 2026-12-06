<script lang="ts">
  // The drawn Y2, with the boot logo turning on its screen the way it will
  // on the real one: once about its upright axis every two seconds. It can
  // also show how to get the real one ready: the card coming out of its left
  // side, the button that turns it off, the cable going in underneath.
  import { prepare } from "./copy";

  let {
    logo,
    alt,
    dropping = false,
    show = "logo",
  }: {
    logo: string;
    alt: string;
    dropping?: boolean;
    show?: "logo" | "card" | "power" | "cable";
  } = $props();
</script>

<div class="around" data-testid="y2" data-show={show}>
  {#if show === "card"}
    <span class="card" data-testid="y2-card" aria-hidden="true"></span>
  {:else if show === "power"}
    <span class="key upper" aria-hidden="true"></span>
    <span class="key lower" data-testid="y2-power" aria-hidden="true"></span>
    <span class="here" aria-hidden="true"></span>
  {:else if show === "cable"}
    <span class="cable" data-testid="y2-cable" aria-hidden="true">
      <span class="tip"></span>
      <span class="grip"></span>
      <span class="cord"></span>
    </span>
  {/if}

  <div class="y2">
    <div class="screen" class:dropping>
      {#if show === "logo" || show === "card"}
        <img class="logo" data-testid="y2-logo" src={logo} {alt} draggable="false" />
      {:else if show === "power"}
        <span class="said" aria-hidden="true">{prepare.power.onScreen}</span>
      {/if}
    </div>
    <div class="wheel" aria-hidden="true">
      <span class="t">↩ / ▦</span>
      <span class="l">|◂◂</span>
      <span class="r">▸▸|</span>
      <span class="b">▸II / ■</span>
    </div>
    {#if show === "card"}
      <span class="slot" aria-hidden="true"></span>
    {:else if show === "cable"}
      <span class="port" aria-hidden="true"></span>
    {/if}
  </div>
</div>

<style>
  /* Holds the body still while things move around it. They sit behind the
     body, so whatever is inside the player is hidden by it. */
  .around {
    position: relative;
    width: 300px;
  }

  .y2 {
    position: relative;
    z-index: 1;
    width: 300px;
    padding: 14px 14px 28px;
    border-radius: 24px;
    background: #cacac4;
    border: 1px solid #8e8e88;
  }

  .screen {
    aspect-ratio: 4 / 3;
    background: #000;
    display: grid;
    place-items: center;
    perspective: 640px;
    overflow: hidden;
    border: 9px solid #101014;
    border-radius: 10px;
  }

  .screen.dropping {
    border-color: var(--aqua);
  }

  .logo {
    width: 64%;
    max-height: 78%;
    object-fit: contain;
    animation: turn 2s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotateY(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .logo {
      animation: none;
    }
  }

  .wheel {
    width: 176px;
    height: 176px;
    margin: 26px auto 0;
    border-radius: 50%;
    background: #f2f2ee;
    position: relative;
  }

  .wheel::after {
    content: "";
    position: absolute;
    inset: 57px;
    border-radius: 50%;
    background: #a7a7a1;
  }

  .wheel span {
    position: absolute;
    font-family: var(--head);
    font-weight: 600;
    font-size: 10px;
    color: #8a8a86;
  }

  .t {
    top: 12px;
    left: 0;
    right: 0;
    text-align: center;
  }

  .b {
    bottom: 12px;
    left: 0;
    right: 0;
    text-align: center;
  }

  .l {
    left: 14px;
    top: 80px;
  }

  .r {
    right: 14px;
    top: 80px;
  }

  /* ---- taking the card out: pushed in, it clicks, it springs out ---- */

  .slot,
  .port {
    position: absolute;
    background: #101014;
  }

  .slot {
    left: 0;
    top: 248px;
    width: 3px;
    height: 40px;
    border-radius: 0 2px 2px 0;
  }

  .card {
    position: absolute;
    left: -3px;
    top: 251px;
    width: 46px;
    height: 34px;
    background: #3a3a4c;
    border: 1.5px solid var(--aqua);
    border-radius: 3px;
    /* the lip a fingernail catches, on the end that stays outside */
    clip-path: polygon(0 0, 100% 0, 100% 100%, 9px 100%, 9px 78%, 0 78%);
    animation: card-out 3.2s infinite;
  }

  @keyframes card-out {
    0% {
      transform: translateX(0);
      opacity: 0;
    }
    8%,
    22% {
      transform: translateX(0);
      opacity: 1;
      animation-timing-function: ease-in;
    }
    30%,
    38% {
      transform: translateX(5px);
      animation-timing-function: cubic-bezier(0.2, 1.4, 0.4, 1);
    }
    52%,
    78% {
      transform: translateX(-26px);
      opacity: 1;
      animation-timing-function: ease-in;
    }
    92%,
    100% {
      transform: translateX(-54px);
      opacity: 0;
    }
  }

  /* ---- turning it off: the lower button on the right, held ---- */

  .key {
    position: absolute;
    right: -6px;
    width: 10px;
    border-radius: 2px;
    background: #8e8e88;
  }

  .upper {
    top: 118px;
    height: 44px;
  }

  .lower {
    top: 176px;
    height: 22px;
    background: var(--aqua);
    animation: held 4s infinite;
  }

  /* an arrowhead pointing at the button */
  .here {
    position: absolute;
    right: -32px;
    top: 176px;
    border: 11px solid transparent;
    border-right-color: var(--aqua);
    border-left-width: 0;
    animation: press 4s infinite;
  }

  .said {
    font-family: var(--body);
    font-size: 15px;
    color: #f4f4f8;
    animation: said 4s infinite;
  }

  @keyframes held {
    0%,
    8%,
    72%,
    100% {
      transform: translateX(0);
    }
    14%,
    66% {
      transform: translateX(-2px);
    }
  }

  @keyframes press {
    0%,
    8%,
    72%,
    100% {
      transform: translateX(0);
      opacity: 0.55;
    }
    14%,
    66% {
      transform: translateX(-4px);
      opacity: 1;
    }
  }

  @keyframes said {
    0%,
    28%,
    74%,
    100% {
      opacity: 0;
    }
    34%,
    68% {
      opacity: 1;
    }
  }

  /* ---- plugging it in: the cable comes up into the bottom ---- */

  .port {
    left: 50%;
    bottom: 0;
    width: 30px;
    height: 4px;
    margin-left: -15px;
    border-radius: 2px 2px 0 0;
  }

  .cable {
    position: absolute;
    left: 50%;
    top: calc(100% - 12px);
    width: 36px;
    margin-left: -18px;
    display: flex;
    flex-direction: column;
    align-items: center;
    animation: plug-in 3.2s infinite;
  }

  .tip {
    width: 24px;
    height: 12px;
    background: #cacac4;
    border: 1px solid #8e8e88;
    border-bottom: 0;
    border-radius: 4px 4px 0 0;
  }

  .grip {
    width: 36px;
    height: 28px;
    background: #3a3a4c;
    border: 1.5px solid var(--aqua);
    border-radius: 5px;
  }

  .cord {
    width: 9px;
    height: 44px;
    background: #3a3a4c;
    border: 1.5px solid var(--aqua);
    border-top: 0;
    border-radius: 0 0 3px 3px;
  }

  @keyframes plug-in {
    0% {
      transform: translateY(34px);
      opacity: 0;
    }
    10%,
    18% {
      transform: translateY(34px);
      opacity: 1;
      animation-timing-function: ease-in-out;
    }
    46%,
    86% {
      transform: translateY(0);
      opacity: 1;
    }
    100% {
      transform: translateY(0);
      opacity: 0;
    }
  }

  /* Still pictures: the card half out, the button marked, the cable in. */
  @media (prefers-reduced-motion: reduce) {
    .card {
      animation: none;
      transform: translateX(-16px);
    }

    .lower,
    .here,
    .said,
    .cable {
      animation: none;
    }
  }
</style>
