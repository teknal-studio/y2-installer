<script lang="ts">
  // Screen 4: it's on the Y2. What the user does next, in order.
  import { done, logoStep } from "./copy";
  import Frame from "./Frame.svelte";

  /** The user's logo as the Y2 shows it, or null for ours. */
  let { preview }: { preview: string | null } = $props();
</script>

<Frame logo={preview ?? undefined} logoAlt={preview ? logoStep.yourLogoAlt : undefined} show="pin">
  <section>
    <h2>{done.title}</h2>
    <ol>
      {#each done.steps as step}
        <li>{step}</li>
      {/each}
    </ol>
  </section>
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
    display: flex;
    align-items: center;
    gap: 12px;
  }

  /* the same tick as a ticked box on the first screen */
  h2::before {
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
</style>
