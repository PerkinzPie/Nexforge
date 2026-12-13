<script lang="ts">
  import { Tooltip } from "bits-ui";
  import Activity from "./components/Activity.svelte";
  import Dialogs from "./components/Dialogs.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import Toast from "./components/Toast.svelte";
  import { store } from "./lib/store.svelte";
  import Browse from "./views/Browse.svelte";
  import Details from "./views/Details.svelte";
  import Installed from "./views/Installed.svelte";
  import Settings from "./views/Settings.svelte";
  import Updates from "./views/Updates.svelte";
  import Welcome from "./views/Welcome.svelte";

  let filterInput = $state<HTMLInputElement>();
  let searchInput = $state<HTMLInputElement>();

  $effect(() => {
    store.start();
  });

  // Ctrl+F filter/search · Ctrl+R refresh (rescan AddOns, check for updates) · Ctrl+, settings
  function keys(e: KeyboardEvent) {
    if (store.firstRun || store.dialog || !store.snap) return;
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    if (e.key === "f" || e.key === "F") {
      e.preventDefault();
      if (store.view === "installed" && !store.detail) filterInput?.focus();
      else {
        store.view = "browse";
        requestAnimationFrame(() => searchInput?.focus());
      }
    } else if (e.key === "r" || e.key === "R") {
      e.preventDefault();
      store.refresh();
    } else if (e.key === ",") {
      e.preventDefault();
      store.view = "settings";
    }
  }
</script>

<svelte:window onkeydown={keys} />

<Tooltip.Provider delayDuration={300}>
<div class="shell">
  {#if store.snap && !store.firstRun}<Sidebar />{/if}
  <main>
    {#if store.loadError}
      <div class="page"><div class="notice err"><span>{store.loadError}</span></div></div>
    {:else if !store.snap}
      <!-- Local state loads in milliseconds; no spinner. -->
    {:else if store.firstRun}
      <Welcome />
    {:else}
      {#if store.detail}{#key store.detail}<Details target={store.detail} />{/key}{/if}
      <!-- Kept under an open details page, so Back returns to the same
           scroll position, filters and results. -->
      <div class="view" class:under={!!store.detail} inert={!!store.detail}>
        {#if store.view === "installed"}
          <Installed bind:filterInput />
        {:else if store.view === "updates"}
          <Updates />
        {:else if store.view === "browse"}
          <Browse bind:searchInput />
        {:else}
          <Settings />
        {/if}
      </div>
    {/if}
  </main>
</div>

<Dialogs />
<div class="dock" aria-live="polite">
  <Activity />
  <Toast />
</div>
</Tooltip.Provider>

<style>
  .shell { display: flex; height: 100%; }
  main { flex: 1 1 auto; min-width: 0; height: 100%; display: flex; flex-direction: column; }
  .view { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; }
  .view.under { flex: 0 0 0; overflow: hidden; visibility: hidden; }
  .dock { position: fixed; right: 24px; bottom: 24px; z-index: 60; display: flex; flex-direction: column; align-items: flex-end; gap: 10px; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
  @media (max-width: 850px) {
    .shell { flex-direction: column; }
    main { min-height: 0; }
    .dock { right: 12px; bottom: 12px; max-width: calc(100% - 24px); }
  }
</style>
