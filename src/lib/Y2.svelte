<script lang="ts">
  // The drawn Y2, with the boot logo turning on its screen the way it will
  // on the real one: once about its upright axis every two seconds.
  let {
    logo,
    alt,
    dropping = false,
  }: { logo: string; alt: string; dropping?: boolean } = $props();
</script>

<div class="y2">
  <div class="screen" class:dropping>
    <img class="logo" data-testid="y2-logo" src={logo} {alt} draggable="false" />
  </div>
  <div class="wheel" aria-hidden="true">
    <span class="t">↩ / ▦</span>
    <span class="l">|◂◂</span>
    <span class="r">▸▸|</span>
    <span class="b">▸II / ■</span>
  </div>
</div>

<style>
  .y2 {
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
</style>
