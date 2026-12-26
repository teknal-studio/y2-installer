<script lang="ts">
  // What went wrong, and what to do about it.
  import { openReleasePage, type Failure } from "./api";

  let { failure }: { failure: Failure } = $props();
</script>

<div class="failure" role="alert">
  <h2>{failure.title}</h2>
  <p>{failure.body}</p>
  {#if failure.release_help}
    <button type="button" class="link" onclick={openReleasePage}>Open GitHub Releases</button>
  {/if}
</div>

<style>
  .failure {
    border-top: 1px solid var(--line);
    padding-top: 16px;
  }

  h2 {
    font-family: var(--head);
    font-weight: 500;
    font-size: 22px;
    line-height: 1.2;
    margin: 0 0 8px;
  }

  p {
    margin: 0;
    max-width: 44ch;
    color: var(--quiet);
  }

  button {
    margin-top: 8px;
  }
</style>
