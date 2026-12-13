<script lang="ts">
  import Icon from "./Icon.svelte";
  import NoBuild from "./NoBuild.svelte";
  import SourceTag from "./SourceTag.svelte";
  import ProgressButton from "./ProgressButton.svelte";
  import RowMenu from "./RowMenu.svelte";
  import Tile from "./Tile.svelte";
  import type { Hit } from "../lib/api";
  import { count } from "../lib/format";
  import { clickRow } from "../lib/menu";
  import { store } from "../lib/store.svelte";

  let { hit, onopen, oninstall }: { hit: Hit; onopen: () => void; oninstall: (anyway: boolean) => void } = $props();

  const noBuild = $derived(!hit.forFlavour && !hit.flavourUnknown);
  const busy = $derived(store.busy[hit.spec]);
  const pct = $derived(store.progress[hit.spec]);
  const flavour = $derived(store.snap?.flavourShort ?? "Forever");
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the name button opens it from the keyboard) -->
<div class="card-a" onclick={(e) => clickRow(e, onopen)}>
  <button type="button" class="open" data-row-open aria-label="Details for {hit.name}">
    <Tile name={hit.name} iconUrl={hit.iconUrl} size={52} />
    <span class="t">
      <span class="nl"><span class="n">{hit.name}</span>{#if noBuild}<NoBuild text="No {flavour} build" size={14} />{/if}</span>
      <span class="m">
        {#if hit.authors.length}<span><Icon name="user" size={12} stroke={2.2} />{hit.authors[0]}</span>{/if}
        {#if hit.downloads}<span><Icon name="download" size={12} stroke={2.2} />{count(hit.downloads)}</span>{/if}
        {#if !hit.authors.length && !hit.downloads}<span>{hit.sourceLabel}</span>{/if}
      </span>
    </span>
  </button>
  {#if hit.summary}<p title={hit.summary}>{hit.summary}</p>{/if}
  <div class="a">
    <SourceTag source={hit.source} label={hit.sourceLabel} />
    {#if hit.installed}
      <span class="ok"><Icon name="check" size={15} />Installed</span>
    {:else if noBuild && !busy}
      <RowMenu label="More actions for {hit.name}" items={[{ label: "Install anyway", run: () => oninstall(true), disabled: !store.current }]} />
    {:else}
      <ProgressButton label="Install" {busy} {pct} disabled={!store.current} onclick={() => oninstall(false)} />
    {/if}
  </div>
</div>

<style>
  .card-a { cursor: pointer; display: flex; flex-direction: column; gap: 12px; min-width: 0; padding: 18px; border: 1px solid var(--divider); border-radius: var(--r-md); background: var(--surface); }
  .card-a:hover { background: var(--raised); border-color: var(--border); }
  .open { display: flex; align-items: center; gap: 14px; padding: 0; border: 0; background: none; color: inherit; text-align: left; cursor: pointer; }
  .t { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .n { font-size: 15px; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  p { font-size: 13px; margin: 0; color: var(--text-2); line-height: 1.5; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: anywhere; }
  .nl { display: flex; align-items: center; gap: 6px; }
  .m { display: flex; gap: 12px; font-size: 12px; color: var(--text-2); white-space: nowrap; overflow: hidden; }
  .m > span { display: inline-flex; align-items: center; gap: 4px; }
  .a { display: flex; align-items: center; justify-content: space-between; margin-top: auto; min-height: 32px; }
</style>
