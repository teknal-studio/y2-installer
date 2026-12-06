<script lang="ts">
  // The drawn Y2, with the boot logo turning on its screen the way it will
  // on the real one: once about its upright axis every two seconds. It can
  // also show how to handle the real one: the card coming out of its left
  // side, the button that turns it off, the cable going in underneath, and
  // the paperclip that restarts it; and how to use it: a thumb going round
  // the wheel, and the countdown the Y2 shows while its buttons are locked.
  import { howTo, prepare } from "./copy";

  let {
    logo,
    alt,
    dropping = false,
    show = "logo",
  }: {
    logo: string;
    alt: string;
    dropping?: boolean;
    show?: "logo" | "card" | "power" | "cable" | "pin" | "wheel" | "hold";
  } = $props();
</script>

<div class="around" data-testid="y2" data-show={show}>
  {#if show === "card"}
    <!-- a microSD card as it goes in: contacts first and facing up, the
         notched edge towards the top of the Y2 -->
    <svg class="card" data-testid="y2-card" aria-hidden="true" viewBox="-1 -1 60 45">
      <path
        class="body"
        d="M1 0 H23.2 V2 H27.7 V0 H34.3 L38.9 4.6 H57 Q58 4.6 58 5.6 V42 Q58 43 57 43 H1 Q0 43 0 42 V1 Q0 0 1 0 Z"
      />
      {#each [0, 1, 2, 3, 4, 5, 6, 7] as n (n)}
        <rect class="contact" x="43" y={7.2 + n * 4.3} width="11.6" height="3.3" />
      {/each}
    </svg>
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
  {:else if show === "pin"}
    <!-- a paperclip with one end bent straight -->
    <svg class="pin" data-testid="y2-pin" aria-hidden="true" viewBox="0 0 26 78">
      <path d="M4 1 V62 a8 8 0 0 0 16 0 V30 a5.5 5.5 0 0 0 -11 0 V56" />
    </svg>
  {/if}

  {#if show === "cable" || show === "pin"}
    <!-- the underside, as if the Y2 were tipped back: speaker, USB-C,
         the reset pinhole, headphones -->
    <span class="under" aria-hidden="true">
      {#each [0, 1, 2, 3, 4, 5] as n (n)}
        <i class="hole" style:left="{42 + n * 12}px"></i>
      {/each}
      <i class="usb"></i>
      <i class="pinhole" class:wanted={show === "pin"}></i>
      <i class="jack"></i>
    </span>
  {/if}

  <div class="y2">
    <div class="screen" class:dropping>
      {#if show === "logo" || show === "card" || show === "pin"}
        <img class="logo" data-testid="y2-logo" src={logo} {alt} draggable="false" />
      {:else if show === "power"}
        <span class="said" aria-hidden="true">{prepare.power.onScreen}</span>
      {:else if show === "cable"}
        <span class="asks" aria-hidden="true">{prepare.cable.onScreen}</span>
      {:else if show === "wheel" || show === "hold"}
        <!-- a list, the way the Y2 shows one -->
        <span class="list" data-testid="y2-list" aria-hidden="true">
          {#each [0, 1, 2, 3, 4] as n (n)}
            <i style:width="{[62, 48, 70, 40, 56][n]}%"></i>
          {/each}
          <b class="pick" class:moving={show === "wheel"}></b>
        </span>
        {#if show === "hold"}
          <!-- what the Y2 itself draws over the screen while Back is held:
               a ring that counts three seconds down, then HOLD ON -->
          <span class="hold" aria-hidden="true">
            <span class="down">
              <span class="count">
                <svg class="ring" data-testid="y2-ring" viewBox="0 0 60 60">
                  <circle class="track" cx="30" cy="30" r="25" />
                  <circle class="arc" cx="30" cy="30" r="25" />
                </svg>
                {#each [3, 2, 1] as n (n)}
                  <b class="n{n}">{n}</b>
                {/each}
              </span>
              <em>{howTo.onScreen.ring}</em>
            </span>
            <strong>{howTo.onScreen.on}</strong>
          </span>
        {/if}
      {/if}
    </div>
    <div class="wheel" aria-hidden="true">
      <!-- the four marks printed on the wheel, sized as on a Y2 -->
      <svg class="mark t" viewBox="0 0 36 14">
        <path class="line" d="M3 3.7H9.4a3.6 3.6 0 0 1 0 7.2H2" />
        <path d="M4.2.6v6.2L0 3.7z" />
        <path class="line" d="M17.2.4 13.6 13.6" />
        <rect class="line" x="20.8" y="1" width="5" height="5" rx="1" />
        <rect class="line" x="20.8" y="8" width="5" height="5" rx="1" />
        <rect class="line" x="28" y="8" width="5" height="5" rx="1" />
        <path class="line" d="M30.5.2 33.8 3.5 30.5 6.8 27.2 3.5z" />
      </svg>
      <svg class="mark l" viewBox="0 0 22 14">
        <path d="M0 0h2.6v14H0zM12.2 0v14L3.6 7zM21.6 0v14L13 7z" />
      </svg>
      <svg class="mark r" viewBox="0 0 22 14">
        <path d="M19.4 0H22v14h-2.6zM9.8 0v14L18.4 7zM.4 0v14L9 7z" />
      </svg>
      <svg class="mark b" viewBox="0 0 36 14">
        <path d="M0 1v12l8.4-6zM10.4 1H13v12h-2.6zM15 1h2.6v12H15zM25.4 2h10v10h-10z" />
        <path class="line" d="M23 .4 19.4 13.6" />
      </svg>
      {#if show === "wheel"}
        <span class="orbit"><span class="thumb" data-testid="y2-thumb"></span></span>
      {:else if show === "hold"}
        <!-- a thumb kept on the menu button for as long as the ring counts -->
        <span class="press" data-testid="y2-press"></span>
        <span class="hint">{howTo.onButton}</span>
      {/if}
    </div>
    {#if show === "card"}
      <span class="slot" aria-hidden="true"></span>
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
    position: relative;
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

  /* each mark sits in the middle of the wheel's ring */
  .mark {
    position: absolute;
    height: 15px;
    fill: #6a6a66;
  }

  .mark .line {
    fill: none;
    stroke: #6a6a66;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }

  .t,
  .b {
    left: 50%;
    width: 38px;
    margin-left: -19px;
  }

  .t {
    top: 21px;
  }

  .b {
    bottom: 21px;
  }

  .l,
  .r {
    top: 50%;
    width: 23px;
    margin-top: -7.5px;
  }

  .l {
    left: 17px;
  }

  .r {
    right: 17px;
  }

  /* ---- taking the card out: pushed in, it clicks, it springs out ---- */

  /* two thirds of the way down the left side */
  .slot {
    position: absolute;
    background: #101014;
    left: 0;
    top: 280px;
    width: 3px;
    height: 52px;
    border-radius: 0 2px 2px 0;
  }

  .card {
    position: absolute;
    left: -3px;
    top: 283px;
    width: 60px;
    height: 45px;
    animation: card-out 4s infinite;
  }

  .card .body {
    fill: #1b1b24;
    stroke: var(--aqua);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }

  .card .contact {
    fill: #d9b44a;
  }

  /* pushed in, it clicks and springs out; then it is taken out whole */
  @keyframes card-out {
    0% {
      transform: translateX(0);
      opacity: 0;
    }
    6%,
    18% {
      transform: translateX(0);
      opacity: 1;
      animation-timing-function: ease-in;
    }
    25%,
    31% {
      transform: translateX(5px);
      animation-timing-function: cubic-bezier(0.2, 1.4, 0.4, 1);
    }
    42%,
    54% {
      transform: translateX(-22px);
      animation-timing-function: ease-in-out;
    }
    68%,
    90% {
      transform: translateX(-61px);
      opacity: 1;
    }
    100% {
      transform: translateX(-61px);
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

  /* near the top of the right side: a long one, then the short one */
  .upper {
    top: 54px;
    height: 76px;
  }

  .lower {
    top: 161px;
    height: 36px;
    background: var(--aqua);
    animation: held 4s infinite;
  }

  /* an arrowhead pointing at the button */
  .here {
    position: absolute;
    right: -32px;
    top: 168px;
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

  .under {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(100% - 26px);
    height: 48px;
    border: 1px solid #8e8e88;
    border-radius: 0 0 24px 24px;
    background: #b2b2ac;
  }

  .under i {
    position: absolute;
    background: #101014;
  }

  .hole {
    bottom: 8px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
  }

  .usb {
    left: 134px;
    bottom: 6px;
    width: 32px;
    height: 9px;
    border-radius: 4.5px;
  }

  .pinhole {
    left: 201px;
    bottom: 9px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
  }

  /* the one to press */
  .pinhole.wanted {
    outline: 1.5px solid var(--aqua);
    outline-offset: 4px;
  }

  .jack {
    left: 234px;
    bottom: 3px;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    border: 2px solid #77778c;
  }

  .asks {
    font-family: var(--head);
    font-weight: 600;
    font-size: 19px;
    letter-spacing: 0.04em;
    color: #f4f4f8;
  }

  .cable {
    position: absolute;
    z-index: 2;
    left: 50%;
    top: calc(100% + 5px);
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

  /* ---- restarting it: the paperclip goes into the pinhole, once ---- */

  .pin {
    position: absolute;
    z-index: 2;
    left: 199px;
    top: calc(100% + 11px);
    width: 26px;
    height: 78px;
    fill: none;
    stroke: #f4f4f8;
    stroke-width: 2.2;
    stroke-linecap: round;
    animation: poke 3.6s infinite;
  }

  @keyframes poke {
    0% {
      transform: translateY(26px);
      opacity: 0;
    }
    10%,
    22% {
      transform: translateY(26px);
      opacity: 1;
      animation-timing-function: ease-in-out;
    }
    40%,
    52% {
      transform: translateY(0);
      animation-timing-function: ease-in-out;
    }
    70%,
    88% {
      transform: translateY(26px);
      opacity: 1;
    }
    100% {
      transform: translateY(26px);
      opacity: 0;
    }
  }

  /* ---- using it: a list on its screen ---- */

  .list {
    position: relative;
    width: 88%;
    display: flex;
    flex-direction: column;
  }

  .list i {
    height: 8px;
    margin: 9px 12px;
    border-radius: 2px;
    background: #55556a;
  }

  /* the row that is picked */
  .pick {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    height: 26px;
    border-left: 3px solid var(--aqua);
    background: rgb(244 244 248 / 14%);
  }

  .pick.moving {
    animation: pick 6s infinite;
  }

  /* down a row at a time, then back up */
  @keyframes pick {
    0%,
    5% {
      transform: translateY(0);
      animation-timing-function: steps(5, jump-none);
    }
    45%,
    55% {
      transform: translateY(104px);
      animation-timing-function: steps(5, jump-none);
    }
    95%,
    100% {
      transform: translateY(0);
    }
  }

  /* ---- scrolling: a thumb goes round the wheel, clockwise for down ---- */

  .orbit {
    position: absolute;
    inset: 0;
    transform: rotate(30deg);
    animation: thumb 6s infinite;
  }

  .thumb {
    left: 50%;
    top: 16px;
    width: 24px;
    height: 24px;
    margin-left: -12px;
    border-radius: 50%;
    background: var(--aqua);
    opacity: 0.85;
  }

  @keyframes thumb {
    0%,
    5% {
      transform: rotate(30deg);
      animation-timing-function: ease-in-out;
    }
    45%,
    55% {
      transform: rotate(330deg);
      animation-timing-function: ease-in-out;
    }
    95%,
    100% {
      transform: rotate(30deg);
    }
  }

  /* ---- locking: the Y2's own countdown, over a dimmed screen ---- */

  /* six seconds: Back goes down, the ring counts 3, 2, 1, HOLD ON shows,
     the list comes back */
  .hold {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 75%);
    font-family: ui-monospace, Menlo, monospace;
    font-weight: 700;
    font-style: normal;
    color: #fff;
    animation: hold-over 6s infinite step-end;
  }

  .down,
  .hold strong {
    grid-area: 1 / 1;
  }

  .down {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    animation: hold-down 6s infinite step-end;
  }

  .count {
    position: relative;
    width: 84px;
    height: 84px;
    display: grid;
    place-items: center;
  }

  .ring {
    position: absolute;
    inset: 0;
    transform: rotate(-90deg);
  }

  .ring circle {
    fill: none;
    stroke-width: 5;
  }

  .track {
    stroke: #444;
  }

  /* the still picture: a third of the way round, on 2 */
  .arc {
    stroke: #fff;
    stroke-dasharray: 157.08;
    stroke-dashoffset: 104.72;
    animation: hold-arc 6s infinite linear;
  }

  .count b {
    grid-area: 1 / 1;
    font-size: 30px;
    line-height: 1;
    opacity: 0;
  }

  .count .n2 {
    opacity: 1;
  }

  .n3 {
    animation: hold-3 6s infinite step-end;
  }

  .count .n2 {
    animation: hold-2 6s infinite step-end;
  }

  .n1 {
    animation: hold-1 6s infinite step-end;
  }

  .hold em {
    font-style: normal;
    font-size: 15px;
    letter-spacing: 0.02em;
  }

  .hold strong {
    font-size: 24px;
    opacity: 0;
    animation: hold-on 6s infinite step-end;
  }

  /* the thumb: down on the menu button while the ring counts, a pulse a
     second going out from it, and a tag that says to keep it there */
  .wheel .press {
    left: 50%;
    top: 16px;
    width: 24px;
    height: 24px;
    margin-left: -12px;
    border-radius: 50%;
    background: var(--aqua);
    opacity: 0.85;
    animation: hold-press 6s infinite;
  }

  /* the still picture: one pulse, part of the way out */
  .press::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 2px solid var(--aqua);
    transform: scale(1.5);
    opacity: 0.5;
    animation: hold-pulse 1s infinite ease-out;
  }

  .wheel .hint {
    left: calc(50% + 24px);
    top: 20px;
    padding: 2px 6px;
    border-radius: 4px;
    background: #101014;
    color: var(--aqua);
    font-size: 10px;
    letter-spacing: 0.08em;
    animation: hold-hint 6s infinite step-end;
  }

  @keyframes hold-press {
    0%,
    5% {
      opacity: 0;
      transform: scale(1.5);
    }
    8%,
    58% {
      opacity: 0.85;
      transform: scale(1);
    }
    63%,
    100% {
      opacity: 0;
      transform: scale(1.5);
    }
  }

  @keyframes hold-hint {
    0% {
      opacity: 0;
    }
    8% {
      opacity: 1;
    }
    58% {
      opacity: 0;
    }
  }

  @keyframes hold-pulse {
    from {
      transform: scale(1);
      opacity: 0.9;
    }
    to {
      transform: scale(2.4);
      opacity: 0;
    }
  }

  @keyframes hold-over {
    0% {
      opacity: 0;
    }
    8% {
      opacity: 1;
    }
    83% {
      opacity: 0;
    }
  }

  @keyframes hold-down {
    0% {
      opacity: 1;
    }
    58% {
      opacity: 0;
    }
  }

  @keyframes hold-arc {
    0%,
    8% {
      stroke-dashoffset: 157.08;
    }
    58%,
    100% {
      stroke-dashoffset: 0;
    }
  }

  @keyframes hold-3 {
    0% {
      opacity: 1;
    }
    24.67% {
      opacity: 0;
    }
  }

  @keyframes hold-2 {
    0% {
      opacity: 0;
    }
    24.67% {
      opacity: 1;
    }
    41.33% {
      opacity: 0;
    }
  }

  @keyframes hold-1 {
    0% {
      opacity: 0;
    }
    41.33% {
      opacity: 1;
    }
    58% {
      opacity: 0;
    }
  }

  @keyframes hold-on {
    0% {
      opacity: 0;
    }
    58% {
      opacity: 1;
    }
    83% {
      opacity: 0;
    }
  }

  /* Still pictures: the card half out, the button marked, the cable in,
     the paperclip in, the thumb on the wheel, the countdown on 2. */
  @media (prefers-reduced-motion: reduce) {
    .card {
      animation: none;
      transform: translateX(-22px);
    }

    .lower,
    .here,
    .said,
    .cable,
    .pin,
    .pick.moving,
    .orbit,
    .y2 .hold,
    .y2 .hold *,
    .y2 .press,
    .y2 .press::after,
    .y2 .hint {
      animation: none;
    }
  }
</style>
