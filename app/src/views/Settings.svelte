<script lang="ts">
  import ClientIcon from "../components/ClientIcon.svelte";
  import Logo from "../components/Logo.svelte";
  import PageHead from "../components/PageHead.svelte";
  import RowMenu from "../components/RowMenu.svelte";
  import SourceTag from "../components/SourceTag.svelte";
  import Icon from "../components/Icon.svelte";
  import wordmark from "../assets/nexabyte-wordmark.svg";
  import { api, type Settings, type SettingsInput } from "../lib/api";
  import { store } from "../lib/store.svelte";

  const s = $derived(store.snap?.settings);

  async function save(patch: Partial<SettingsInput>) {
    if (!s) return;
    const next: SettingsInput = {
      checkOnLaunch: s.checkOnLaunch, autoApply: s.autoApply, keepPreviousVersions: s.keepPreviousVersions,
      selfUpdateCheck: s.selfUpdateCheck, github: s.github, wowinterface: s.wowinterface, curseforge: s.curseforge,
      ...patch,
    };
    try {
      const saved: Settings = await api.saveSettings(next);
      if (store.snap) store.snap.settings = saved;
      await store.load();
    } catch (e) {
      store.say("err", (e as Error).message);
    }
  }

  async function pick(replace: string | null) {
    try {
      const added = await api.addInstallation(replace);
      if (added) {
        store.say("ok", `Added ${added.label} (${added.path}).`);
        await store.load(added.id);
      }
    } catch (e) {
      store.say("err", (e as Error).message);
    }
  }

  async function removeClient(id: string, label: string) {
    try {
      await api.removeInstallation(id);
      await store.load(id === store.current ? null : store.current);
      store.say("ok", `${label} is off the list. Its addons are untouched.`);
    } catch (e) {
      store.say("err", (e as Error).message);
    }
  }

  async function clearKey(name: string) {
    try {
      const saved = await api.clearKey(name);
      if (store.snap) store.snap.settings = saved;
      await store.load();
      store.say("ok", "Key removed.");
    } catch (e) {
      store.say("err", (e as Error).message);
    }
  }

  const open = (what: "log" | "data") => api.open(what).catch((e) => store.say("err", e.message));
</script>

<div class="page">
  <PageHead title="Settings" />

  {#if s}
    <div class="secs narrow">
      <section class="sec">
        <div class="sec-head">
          <h2>Game installations</h2>
          <button type="button" class="btn btn-sm" onclick={() => pick(null)}><Icon name="folder" />Add installation</button>
        </div>
        <div class="group">
        {#each store.snap?.installations ?? [] as i (i.id)}
          <div class="frow">
            <ClientIcon id={i.id} flavour={i.flavour} size={28} />
            <div class="lbl"><span class="t">{i.label} {#if i.id === store.current}<span class="ok"><Icon name="check" size={14} />Selected</span>{/if}</span><span class="mono s">{i.path}</span></div>
            {#if !i.detected}<span class="pill pill-attn">No AddOns folder</span>{/if}
            <button type="button" class="btn btn-sm" onclick={() => pick(i.id)}>Change</button>
            <button type="button" class="btn btn-quiet btn-danger" onclick={() => removeClient(i.id, i.label)}>Remove</button>
          </div>
        {:else}
          <div class="frow"><div class="lbl"><span class="t">No installation found</span></div></div>
        {/each}
        </div>
      </section>

      <section class="sec">
        <h2>Updates</h2>
        <div class="group">
        <label class="frow toggle" for="check-launch">
          <span class="t">Check for updates on launch</span>
          <input id="check-launch" type="checkbox" checked={s.checkOnLaunch} onchange={(e) => save({ checkOnLaunch: e.currentTarget.checked })} />
        </label>
        <label class="frow toggle" for="auto-apply">
          <span class="lbl"><span class="t">Apply updates automatically</span><span class="s">Updates all game clients after each check. Pinned addons stay on their current version.</span></span>
          <input id="auto-apply" type="checkbox" checked={s.autoApply} onchange={(e) => save({ autoApply: e.currentTarget.checked })} />
        </label>
        <label class="frow field" for="keep-versions">
          <span class="t">Keep previous versions</span>
          <input id="keep-versions" type="number" min="1" max="10" value={s.keepPreviousVersions}
            onchange={(e) => save({ keepPreviousVersions: Math.max(1, Math.min(10, Number(e.currentTarget.value) || 1)) })} />
        </label>
        </div>
      </section>

      <section class="sec">
        <h2>Sources</h2>
        <div class="group">
        <div class="frow">
          <label class="lbl" for="src-github"><SourceTag label="GitHub" />
            <span class="s">{s.keyGithub ? "Token saved." : "An optional token increases your hourly request limit."}</span>
          </label>
          {#if s.keyGithub}
            <RowMenu label="GitHub token" items={[{ label: "Replace token", run: () => (store.dialog = { kind: "key", name: "github" }) }, { label: "Remove token", danger: true, run: () => clearKey("github") }]} />
          {:else}
            <button class="btn btn-sm" type="button" onclick={() => (store.dialog = { kind: "key", name: "github" })}>Add token</button>
          {/if}
          <input id="src-github" aria-label="GitHub" type="checkbox" checked={s.github} onchange={(e) => save({ github: e.currentTarget.checked })} />
        </div>
        <label class="frow toggle" for="src-wowi">
          <span class="t"><SourceTag label="WoWInterface" /></span>
          <input id="src-wowi" type="checkbox" checked={s.wowinterface} onchange={(e) => save({ wowinterface: e.currentTarget.checked })} />
        </label>
        <div class="frow">
          <label class="lbl" for="src-cf"><SourceTag label="CurseForge" />
            <span class="s">{s.keyCurseforge ? "Key saved. Some authors restrict third-party downloads." : "Requires a free API key from console.curseforge.com."}</span>
          </label>
          {#if s.keyCurseforge}
            <RowMenu label="CurseForge key" items={[{ label: "Replace key", run: () => (store.dialog = { kind: "key", name: "curseforge" }) }, { label: "Remove key", danger: true, run: () => clearKey("curseforge") }]} />
          {:else}
            <button class="btn btn-sm" type="button" onclick={() => (store.dialog = { kind: "key", name: "curseforge" })}>Add key</button>
          {/if}
          <input id="src-cf" aria-label="CurseForge" type="checkbox" checked={s.curseforge} disabled={!s.keyCurseforge}
            onchange={(e) => save({ curseforge: e.currentTarget.checked })} />
        </div>
        </div>
      </section>

      <section class="sec">
        <h2>Privacy and diagnostics</h2>
        <div class="group">
        <label class="frow toggle" for="self-check">
          <span class="lbl"><span class="t">Check for new versions of Nexforge</span><span class="s">Only checks for a release. You choose when to download it.</span></span>
          <input id="self-check" type="checkbox" checked={s.selfUpdateCheck}
            onchange={(e) => {
              const on = e.currentTarget.checked;
              save({ selfUpdateCheck: on }).then(() => (on ? store.checkSelf() : (store.newVersion = null)));
            }} />
        </label>
        <div class="frow">
          <div class="lbl"><span class="t">Network log</span></div>
          <button type="button" class="btn btn-sm" onclick={() => open("log")}>Open log</button>
        </div>
        <div class="frow">
          <div class="lbl"><span class="t">Data folder</span><span class="mono s">{s.dataDir}</span></div>
          <button type="button" class="btn btn-sm" onclick={() => open("data")}>Open folder</button>
        </div>
        </div>
      </section>

      <!-- About, as a quiet page footer rather than another card. -->
      <footer class="foot">
        <div class="foot-row">
          <Logo />
          <span class="dim fv">Version {s.version}</span>
          <button type="button" class="btn btn-sm btn-quiet" disabled={store.checkingSelf} onclick={() => store.checkSelfNow()}>Check for updates</button>
          <img class="nb" src={wordmark} width="130" height="18" alt="Nexabyte" />
        </div>
        <p class="legal">Not affiliated with Blizzard Entertainment or any game studio. World of Warcraft is a trademark of Blizzard Entertainment, Inc. © 2026 Nexabyte Ltd. Released under the MIT licence.</p>
      </footer>
    </div>
  {/if}
</div>

<style>
  .secs { display: flex; flex-direction: column; gap: 28px; }
  .ok { margin-left: 10px; }
  .toggle { cursor: pointer; }
  .field { cursor: default; }
  .toggle .t, .field .t { margin-right: auto; font-size: 13px; font-weight: 600; }
  input[type="checkbox"] { appearance: none; width: 36px; height: 21px; border-radius: 14px; padding: 3px; background: #4c5567; cursor: pointer; }
  input[type="checkbox"]::before { content: ""; display: block; background: var(--text); width: 15px; height: 15px; border-radius: 50%; transition: transform .16s; }
  input[type="checkbox"]:checked { background: var(--accent-fill); }
  input[type="checkbox"]:checked::before { transform: translateX(15px); background: var(--ink); }
  input[type="checkbox"]:disabled { cursor: default; opacity: .5; }
  @media (forced-colors: active) { input[type="checkbox"] { appearance: auto; } input[type="checkbox"]::before { display: none; } }
  /* A section's own action sits on its heading line, outside the list. */
  .sec-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 0; }
  .sec-head h2 { margin: 0; font-size: 16px; }
  .foot { display: flex; flex-direction: column; gap: 10px; margin-top: 4px; padding: 16px 4px 4px; border-top: 1px solid var(--divider); }
  .foot-row { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .foot-row { --brand-size: 18px; }
  .fv { font-size: 12px; font-variant-numeric: tabular-nums; }
  .nb { margin-left: auto; opacity: 0.8; }
  .legal { margin: 0; max-width: 80ch; font-size: 11px; line-height: 1.5; color: var(--text-3); }
</style>
