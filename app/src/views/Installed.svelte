<script lang="ts">
  import { Tabs, mergeProps } from "bits-ui";
  import { untrack } from "svelte";
  import Icon from "../components/Icon.svelte";
  import Tip from "../components/Tip.svelte";
  import PageHead from "../components/PageHead.svelte";
  import UpdateActions from "../components/UpdateActions.svelte";
  import ProgressButton from "../components/ProgressButton.svelte";
  import RowMenu from "../components/RowMenu.svelte";
  import SourceTag from "../components/SourceTag.svelte";
  import Tile from "../components/Tile.svelte";
  import type { Addon } from "../lib/api";
  import { longDate, plural, when } from "../lib/format";
  import { addonMenu, clickRow, openDetails } from "../lib/menu";
  import { store, type InstalledTab } from "../lib/store.svelte";

  let { filterInput = $bindable() }: { filterInput?: HTMLInputElement } = $props();

  function resolveSource(addon: Addon) {
    if (addon.source === "curseforge" && !store.snap?.settings.keyCurseforge) {
      store.dialog = { kind: "key", name: "curseforge" };
    } else {
      store.view = "settings";
    }
  }

  const flavour = $derived(store.snap?.flavourShort ?? "Forever");

  // Counts are the filters: All · Updates · Issues (no source, needs key, no build, check failed) · Pinned · Disabled.
  const tabs = $derived<{ id: InstalledTab; label: string; n: number | null; tone?: string }[]>([
    { id: "all", label: "All", n: store.addons.length },
    { id: "updates", label: "Updates", n: store.checkedAt ? store.updates.length : null, tone: "var(--accent-text)" },
    { id: "attention", label: "Issues", n: store.attentionCount, tone: "var(--attention)" },
    { id: "pinned", label: "Pinned", n: store.pinnedCount },
    { id: "disabled", label: "Disabled", n: store.disabledCount },
  ]);

  let order = $state<"status" | "name" | "source">("status");
  let descending = $state(false);
  function sortBy(key: typeof order) {
    descending = order === key && !descending;
    order = key;
  }

  const shown = $derived.by(() => {
    const q = store.filter.trim().toLowerCase();
    const list = store.addons
      .filter((a) => store.inTab(a, store.tab))
      .filter((a) => !q || a.name.toLowerCase().includes(q) || a.folders.some((f) => f.toLowerCase().includes(q)) || (a.author ?? "").toLowerCase().includes(q));
    // Things to do first, then the rest by name, in the order of the last
    // check: rows never jump while updates run.
    const rank = (a: Addon) => ranks[a.id] ?? 3;
    return list.sort((x, y) => {
      const primary = order === "status" ? rank(x) - rank(y)
        : order === "source" ? x.sourceLabel.localeCompare(y.sourceLabel) : x.name.localeCompare(y.name);
      return (descending ? -primary : primary) || x.name.localeCompare(y.name);
    });
  });

  // Ranks are taken when a check finishes or the list of addons changes, not
  // as each update starts and ends.
  let ranks = $state<Record<string, number>>({});
  // Deriveds, so a fresh snapshot with the same client and addons (as after
  // every update) does not count as a change.
  const members = $derived(store.addons.map((a) => a.id).sort().join("|"));
  const client = $derived(store.current);
  $effect(() => {
    void store.checkedAt;
    void client;
    void members;
    untrack(() => {
      const r: Record<string, number> = {};
      for (const a of store.addons) {
        const k = store.status(a.id)?.kind;
        r[a.id] = k === "available" ? 1 : store.needsLook(a) ? 2 : 3;
      }
      ranks = r;
    });
  });

</script>

<div class="page">
  <PageHead title="Installed addons" showCheck><UpdateActions /></PageHead>

  {#if !store.snap?.installations.length}
    <div class="notice attn">
      <Icon name="warn" size={16} />
      <span>No WoW installation found. <a href="#settings" onclick={(e) => { e.preventDefault(); store.view = "settings"; }}>Add one</a></span>
    </div>
  {:else if store.snap && !store.snap.addonsDirExists}
    <div class="notice attn"><Icon name="warn" size={16} /><span>No AddOns folder yet. Start the game once.</span></div>
  {/if}

  {#if store.snap?.stateError}
    <div class="notice err">
      <Icon name="warn" size={16} />
      <span class="grow">{store.snap.stateError}</span>
      <button type="button" class="btn btn-sm" onclick={() => store.resetState()}>Re-read AddOns</button>
    </div>
  {/if}

  {#each store.sourceErrors as e (e.source)}
    <div class="notice err"><Icon name="warn" size={16} /><span>{#if !e.message.startsWith(e.sourceLabel)}<strong>{e.sourceLabel}:</strong> {/if}{e.message}</span></div>
  {/each}

  <Tabs.Root value={store.tab} onValueChange={(v) => (store.tab = v as InstalledTab)} class="list">
    <div class="tabs">
      <Tabs.List class="tablist" aria-label="Show addons">
        {#each tabs as t (t.id)}
          <Tabs.Trigger value={t.id}>
            {#snippet child({ props })}
              <button {...props} type="button" class="tab" class:on={store.tab === t.id}>
                {t.label}
                {#if t.n !== null}<span class="n" style:color={t.n > 0 && t.tone ? t.tone : null}>{t.n}</span>{/if}
              </button>
            {/snippet}
          </Tabs.Trigger>
        {/each}
      </Tabs.List>
      <div class="tools">
        <div class="search">
          <label for="filter" class="sr">Filter installed addons</label>
          <Icon name="search" size={15} colour="var(--text-3)" />
          <input id="filter" type="search" placeholder="Search installed addons" bind:value={store.filter} bind:this={filterInput} />
          {#if !store.filter}<kbd>Ctrl F</kbd>{/if}
        </div>
      </div>
    </div>
    <Tabs.Content value={store.tab}>
    {#if shown.length}
      <table aria-label="Installed addons">
        {#snippet heading(key: typeof order, label: string)}
          <th scope="col" aria-sort={order === key ? (descending ? "descending" : "ascending") : undefined}>
            <button type="button" class="sort" onclick={() => sortBy(key)}>
              {label}
              {#if order === key}<span aria-hidden="true">{descending ? "↓" : "↑"}</span>{/if}
            </button>
          </th>
        {/snippet}
        <!-- Fixed column widths: a status changing (Update → progress → Up to
             date) never resizes the columns. -->
        <colgroup><col /><col class="c-ver" /><col class="c-src" /><col class="c-st" /><col class="c-act" /></colgroup>
        <thead>
          <tr>
            {@render heading("name", "Addon")}
            <th scope="col">Version</th>
            {@render heading("source", "Source")}
            {@render heading("status", "Status")}
            <th scope="col"><span class="sr">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          {#each shown as a (a.id)}
            {@const s = store.status(a.id)}
            {@const busy = store.busy[a.id]}
            {@const pct = store.progress[a.id]}
            {@const next = !a.disabled && s?.release && (s.kind === "available" || s.kind === "pinned") ? s.release.version : null}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (the name button opens it from the keyboard) -->
            <tr class="open-row" class:off={a.disabled} onclick={(e) => clickRow(e, () => openDetails(a))}>
              <td>
                <button type="button" class="who" data-row-open aria-label="Details for {a.name}">
                  <Tile name={a.name} iconUrl={a.iconUrl} size={40} unknown={!a.managed} />
                  <span class="names">
                    <span class="n" title={a.name}>{a.name}</span>
                    <span class="dim small" title={plural(a.folders.length, "folder")}><span class="compact-version">{a.version}{next && !a.pinned ? ` → ${next}` : ""} · </span>{a.managed && a.author ? a.author : plural(a.folders.length, "folder")}</span>
                  </span>
                </button>
              </td>
              <td>
                <div class="ver">
                  <span class="num" title={[a.version, next].filter(Boolean).join(" → ")} class:dim={!a.managed}>
                    {a.version || "–"}
                    {#if next && !a.pinned}<span class="dim">→</span> <strong>{next}</strong>{/if}
                    {#if a.pinned && next}<span class="dim">· {next} held</span>{:else if a.skippedVersion && s?.kind === "skipped"}<span class="dim">· {a.skippedVersion} skipped</span>{/if}
                  </span>
                </div>
              </td>
              <td><SourceTag source={a.source} label={a.sourceLabel} /></td>
              <td class="st">
                {#if busy === "Updating" || busy === "Installing"}
                  <ProgressButton label="Update" {busy} {pct} onclick={() => {}} />
                {:else if busy}
                  <span class="dim state">{busy}…</span>
                {:else if a.disabled}
                  <span class="quiet">Disabled</span>
                {:else if a.id in store.updatedNow}
                  <!-- Stays until the next check (see inTab), saying when. -->
                  <span class="done"><span class="ok"><Icon name="check" size={14} stroke={2.6} />Updated</span>{#if a.installedAt}<span class="dim small">{when(a.installedAt)}</span>{/if}</span>
                {:else if !a.managed}
                  <button type="button" class="btn btn-sm ident" onclick={() => (store.dialog = { kind: "install", adopt: a })}>Identify</button>
                {:else if a.pinned}
                  <span class="pin"><Icon name="pin" size={14} stroke={2.2} />Pinned</span>
                {:else if s?.kind === "available" && store.failed[a.id]}
                  <!-- The update failed: the reason is on the button, which tries again. -->
                  <Tip text={store.failed[a.id]}>
                    {#snippet children({ props })}
                      <button {...mergeProps(props, { onclick: () => store.update(a.id) })} type="button" class="warn"><Icon name="warn" size={12} stroke={2.4} />Retry</button>
                    {/snippet}
                  </Tip>
                {:else if s?.kind === "available"}
                  <ProgressButton label="Update" busy={null} onclick={() => store.update(a.id)} />
                {:else if s?.kind === "no_build"}
                  <button type="button" class="warn" data-row-open title="May not load in {flavour}"><Icon name="alert" size={14} />No build</button>
                {:else if s?.kind === "failed"}
                  <Tip text={s.message}>
                    {#snippet children({ props })}
                      <button {...props} type="button" class="warn" data-row-open><Icon name="warn" size={12} stroke={2.4} />Check failed</button>
                    {/snippet}
                  </Tip>
                {:else if s?.kind === "unavailable"}

                  <Tip text={s.message}>
                    {#snippet children({ props })}
                      <button {...mergeProps(props, { onclick: () => resolveSource(a) })} type="button" class="warn"><Icon name="warn" size={12} stroke={2.4} />{a.source === "curseforge" && !store.snap?.settings.keyCurseforge ? "Add key" : "Source off"}</button>
                    {/snippet}
                  </Tip>
                {:else if s?.kind === "up_to_date" || s?.kind === "skipped"}
                  {#if a.installedAt}
                    <Tip text="{a.kept.length ? 'Updated' : 'Installed'} {longDate(a.installedAt)}">
                      {#snippet children({ props })}
                        <span {...props} class="quiet dated"><Icon name="check" size={15} colour="var(--good)" />Up to date</span>
                      {/snippet}
                    </Tip>
                  {:else}
                    <span class="quiet"><Icon name="check" size={15} colour="var(--good)" />Up to date</span>
                  {/if}
                {:else if a.flavourMismatch}
                  <button type="button" class="warn" data-row-open title="May not load in {flavour}"><Icon name="alert" size={14} />No build</button>
                {:else}
                  {#if store.checking}<span class="skel pillskel" aria-label="Checking"></span>{:else}<span class="quiet">Not checked</span>{/if}
                {/if}
              </td>
              <td class="actions"><RowMenu label="More actions for {a.name}" items={addonMenu(a)} /></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if store.filter}
      <div class="empty">
        No matching addons in this view.
        <button class="btn" type="button" onclick={() => { store.query = store.filter; store.view = "browse"; }}>Search in Browse</button>
      </div>
    {:else if store.tab === "updates"}
      <div class="empty">{!store.checkedAt ? "Not checked yet." : (store.unchecked ?? "All up to date.")}</div>
    {:else if store.tab !== "all"}
      <div class="empty">{store.tab === "pinned" ? "No addons pinned. Use an addon’s menu to keep its current version." : store.tab === "disabled" ? "No disabled addons. You can disable an addon from its menu." : "No issues found."}</div>
    {:else if store.current && store.snap?.addonsDirExists}
      <div class="empty">No addons yet. <a href="#browse" onclick={(e) => { e.preventDefault(); store.view = "browse"; }}>Browse</a></div>
    {/if}
    </Tabs.Content>
  </Tabs.Root>
</div>

<style>
  .tabs { display: flex; flex-wrap: wrap-reverse; align-items: center; justify-content: space-between; gap: 12px; padding-bottom: 14px; }
  :global(.tablist) { display: flex; gap: 4px; flex-wrap: wrap; }
  .tab { display: inline-flex; align-items: center; gap: 7px; height: 36px; padding: 0 12px; border: none; background: none; border-radius: var(--r-sm); color: var(--text-2); font: 600 13px var(--sans); cursor: pointer; }
  .tab:hover { background: var(--surface); color: var(--text); }
  .tab .n { font-size: 12px; color: var(--text-3); font-variant-numeric: tabular-nums; }
  .tab.on { background: var(--raised); color: var(--text); box-shadow: inset 0 0 0 1px var(--border); }
  .tab.on .n { color: var(--text-soft); }
  .tools { width: 270px; }
  table { table-layout: fixed; border-spacing: 0; border-collapse: separate; border: 1px solid var(--divider); border-radius: var(--r-md); background: var(--surface); }
  th { position: sticky; top: 0; z-index: 1; height: 41px; padding: 0 10px; background: #212734; color: var(--text-2); border-color: var(--border); font-size: 12px; }
  th:first-child, td:first-child { padding-left: 18px; }
  th:first-child { border-top-left-radius: var(--r-md); }
  th:last-child { border-top-right-radius: var(--r-md); }
  th:nth-child(4), td.st { text-align: center; }
  .sort { display: inline-flex; align-items: center; padding: 0; gap: 6px; height: 32px; background: none; border: none; color: inherit; font: inherit; cursor: pointer; }
  .sort:hover { color: var(--text); }
  .sort span { font-size: 15px; }
  td { height: 66px; padding: 0 10px; }
  .c-ver { width: 23%; }
  .c-src { width: 19%; }
  .c-st { width: 144px; }
  .c-act { width: 54px; }
  .names .n, .names .small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .who { max-width: 100%; display: flex; align-items: center; gap: 13px; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .open-row { cursor: pointer; }
  .open-row:hover, .open-row:focus-within { background: var(--raised); }
  .off td:not(.st):not(.actions) { opacity: .65; }
  .quiet { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; color: var(--text-2); }
  .dated { cursor: help; }
  .ident { width: 96px; }
  .pillskel { display: block; width: 76px; height: 14px; margin: 0 auto; }
  .names { display: flex; flex-direction: column; gap: 2px; min-width: 0; line-height: 1.35; }
  .n { font-size: 14px; font-weight: 700; }
  .num { font-size: 13px; }
  .ver .num { display: block; overflow-wrap: anywhere; line-height: 1.6; }
  .ver .dim { margin-inline: 4px; }
  .ver strong { color: var(--accent-text); font-weight: 700; }
  .small { font-size: 12px; color: var(--text-3); }
  .state { font-size: 12px; font-weight: 600; }
  .done { display: inline-flex; flex-direction: column; align-items: center; line-height: 1.35; }
  @media (max-width: 1100px) {
    .tab { padding: 0 8px; }
    .tools { width: 230px; }
    kbd { display: none; }
    .c-ver { width: 20%; }
    .c-src { width: 130px; }
    .c-st { width: 124px; }
    .names .n { font-size: 13px; }
    .ver .num { font-size: 12px; }
    .ver .dim { margin-inline: 1px; }
    th:first-child, td:first-child { padding-left: 12px; }
    .c-act { width: 44px; }
    td, th { padding-inline: 6px; }
    .who { gap: 9px; }
  }
  .compact-version { display: none; }
  @media (max-width: 715px) {
    .tools { width: 100%; }
    .c-src, tr > :nth-child(3) { display: none; }
    .c-ver { width: 24%; }
    .tab { padding: 0 6px; gap: 5px; }
  }
  @media (max-width: 560px) {
    .compact-version { display: inline; }
    .c-ver, tr > :nth-child(2) { display: none; }
    .c-act { width: 36px; }
    .c-st { width: 113px; }
    td.actions { padding: 0 4px 0 0; }
    .names .n { white-space: normal; overflow-wrap: anywhere; }
    .names .small { max-width: 100%; }
    .who { gap: 8px; }
    .tab { font-size: 12px; }
    .tabs { gap: 8px; }
  }
</style>
