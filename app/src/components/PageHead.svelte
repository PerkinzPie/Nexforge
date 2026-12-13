<script lang="ts">
  import type { Snippet } from "svelte";
  import { ago, when } from "../lib/format";
  import { store } from "../lib/store.svelte";

  let { title, showCheck = false, children }: { title: string; showCheck?: boolean; children?: Snippet } = $props();
  let now = $state(Date.now());
  $effect(() => {
    if (!showCheck) return;
    const timer = setInterval(() => (now = Date.now()), 30000);
    return () => clearInterval(timer);
  });
</script>

<header class="ph">
  <div>
    <h1 class="h1">{title}</h1>
    {#if showCheck && store.current}
      <div class="check" title={store.checkedAt ? when(store.checkedAt) : undefined}>
        {store.checking ? "Checking for updates…" : store.checkedAt ? "Last checked " + ago(store.checkedAt, now) : "Updates haven’t been checked yet"}
      </div>
    {/if}
  </div>
  {#if children}<div class="acts">{@render children()}</div>{/if}
</header>

<style>
  .ph { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .check { font-size: 13px; color: var(--text-3); margin-top: 4px; }
  .acts { display: flex; align-items: center; gap: 10px; }
</style>
