<script lang="ts">
  // "Refresh" (look at AddOns again, then check for updates) and "Update
  // all", identical on Installed and Updates.
  import Icon from "./Icon.svelte";
  import { store } from "../lib/store.svelte";

  const updatable = $derived(store.updates.filter((a) => !a.pinned));
</script>

<button type="button" class="btn" title="Rescan addons and check for updates (Ctrl+R)" disabled={store.checking || !store.current} onclick={() => store.refresh()}>
  <span class:spin={store.checking}><Icon name="refresh" size={16} /></span>Refresh
</button>
<button type="button" class="btn all" class:btn-primary={updatable.length > 0} onclick={() => store.updateAll()} disabled={!updatable.length || store.updatingAll}>
  <Icon name="download" size={15} stroke={2.4} />{updatable.length ? `Update all (${updatable.length})` : "Update all"}
</button>

<style>
  .all { min-width: 140px; font-variant-numeric: tabular-nums; }
  span { display: flex; }
  .spin { animation: spin 1s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
