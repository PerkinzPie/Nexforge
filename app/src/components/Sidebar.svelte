<script lang="ts">
  import portal from "../assets/dark-portal.png";
  import Logo from "./Logo.svelte";
  import Icon from "./Icon.svelte";
  import ClientSwitcher from "./ClientSwitcher.svelte";
  import { api } from "../lib/api";
  import { store } from "../lib/store.svelte";

  const nav = [
    { view: "installed", label: "Installed" },
    { view: "updates", label: "Updates" },
    { view: "browse", label: "Browse" },
  ] as const;
  const updates = $derived(store.updates.length);
</script>

<nav aria-label="Main">
  <button type="button" class="logo" aria-label="Nexforge home" onclick={() => (store.view = "installed")}>
    <Logo />
  </button>
  <ClientSwitcher />

  <div class="links">
    {#each nav as n (n.view)}
      <button type="button" class="item" aria-current={store.view === n.view ? "page" : undefined}
        onclick={() => (store.view = n.view)}>
        <Icon name={n.view} size={19} />{n.label}
        {#if n.view === "updates" && updates}<span class="badge">{updates}</span>{/if}
      </button>
    {/each}
    <button type="button" class="item url" aria-label="Install from URL" title="Install from URL" disabled={!store.current} onclick={() => (store.dialog = { kind: "install" })}>
      <Icon name="link" size={18} /><span>Install from URL</span>
    </button>
  </div>

  <div class="art" aria-hidden="true"><img src={portal} alt="" draggable="false" /></div>
  <div class="foot">
    {#if store.newVersion}
      <button type="button" class="item new" onclick={() => api.openUrl(store.newVersion!.url).catch((err) => store.say("err", err.message))}>
        <Icon name="download" size={18} />Get v{store.newVersion.version}
      </button>
    {/if}
    <button type="button" class="item settings" aria-label="Settings" title="Settings" aria-current={store.view === "settings" ? "page" : undefined} onclick={() => (store.view = "settings")}>
      <Icon name="settings" size={19} /><span>Settings</span>
      <span class="ver">v{store.snap?.settings.version}</span>
    </button>
    {#if store.preview}<small title="Run pnpm tauri dev to manage your game files">Preview · Sample data</small>{/if}
  </div>
</nav>

<style>
  nav { width: 226px; flex: none; height: 100%; display: flex; flex-direction: column; padding: 0 16px; background: var(--rail); border-right: 1px solid var(--divider); overflow: auto; }
  button { border: 0; background: none; color: var(--text); cursor: pointer; }
  .logo { display: flex; align-items: center; justify-content: center; padding: 18px 0 20px; }
  .links, .foot { display: grid; gap: 5px; }
  .links { margin-top: 26px; }
  .item { display: flex; gap: 13px; align-items: center; padding: 0 14px; height: 43px; font-size: 14px; font-weight: 600; color: var(--text-2); border-radius: 8px; }
  .item:hover { color: var(--text); background: var(--surface); }
  .item[aria-current] { color: var(--accent-text); background: var(--accent-tint); font-weight: 700; }
  .item.new { color: var(--good); }
  .url { margin-top: 9px; font-size: 13px; }
  .badge, .ver { margin-left: auto; font-size: 12px; font-variant-numeric: tabular-nums; }
  .badge { padding: 2px 7px; background: var(--accent-fill); border-radius: 6px; color: var(--ink); font-weight: 800; }
  .ver, small { color: var(--text-3); font-size: 11px; font-weight: 500; }
  small { margin: 0 14px; }
  .art { flex: 1; min-height: 0; margin: 0 -16px; display: flex; align-items: end; overflow: hidden; pointer-events: none; }
  .art img {
    width: 100%;
    max-height: 100%;
    object-fit: cover;
    object-position: center 56%;
    mask-image: linear-gradient(transparent, #000 38%, #000 72%, transparent);
  }
  .foot { margin: 0 -16px; border-top: 1px solid var(--divider); padding: 12px 16px 19px; }
  @media (max-width: 1100px) {
    nav { width: 198px; padding: 0 12px; }
    .logo { --brand-size: 22px; }
    .art { margin: 0 -12px; }
    .foot { margin: 0 -12px; padding-inline: 12px; }
  }
  @media (max-width: 850px) {
    nav { width: 100%; height: auto; padding: 10px 12px 8px; display: grid; grid-template-columns: minmax(0, 1fr) auto auto; align-items: center; gap: 8px 4px; border-bottom: 1px solid var(--divider); }
    .logo { grid-area: 1/1; padding: 0; justify-content: start; --brand-size: 19px; }
    .foot { display: contents; }
    .art, .ver { display: none; }
    small { grid-area: 1/2; margin: 0 8px; }
    nav :global(.switch) { grid-area: 1/3; width: 165px; }
    .links { display: flex; grid-area: 2/1/3/-1; gap: 4px; margin: 0; padding-right: 104px; }
    .item { height: 34px; font-size: 12px; gap: 6px; padding: 0 9px; }
    .item :global(svg) { width: 16px; }
    .url { margin: 0; }
    .foot .item { grid-area: 2/3; justify-self: end; }
    .foot .new { grid-area: 3/1/4/-1; }
    .badge { padding: 1px 5px; }
  }
  @media (max-width: 620px) {
    .links { padding-right: 36px; }
    .url span, .settings span { display: none; }
    small { grid-area: 1/1; align-self: end; margin: 0 0 0 38px; font-size: 9px; white-space: nowrap; pointer-events: none; }
    nav:has(small) .logo { padding-bottom: 10px; }
    .badge { margin: 0; }
    .links .item:not(.url) :global(svg) { display: none; }
    .links .item { padding: 0 6px; }
    .url { margin-left: auto; }
  }
  @media (max-width: 380px) {
    .logo { --brand-size: 16px; }
    small { margin-left: 26px; }
    nav :global(.switch) { width: 150px; }
    .item { gap: 3px; }
    nav { padding-inline: 6px; }
  }
</style>
