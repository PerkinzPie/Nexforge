<script lang="ts">
  // Install from URL / Identify source / Remove / API key / Install anyway.
  // Bits UI Dialog: focus trap, Escape, click-outside and screen-reader roles.
  import { Dialog } from "bits-ui";
  import { untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import { api } from "../lib/api";
  import { store } from "../lib/store.svelte";

  let value = $state("");
  let working = $state(false);
  let error = $state<string | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let cancel = $state<HTMLButtonElement | null>(null);

  const d = $derived(store.dialog);

  /** The job key of an install the dialog is waiting on. */
  let watching = $state<string | null>(null);
  // Progress has moved off 0: the link was good and the download is running.
  $effect(() => {
    if (watching && store.dialog?.kind === "install" && watching in store.progress && store.progress[watching] !== 0) store.dialog = null;
  });
  const flavour = $derived(store.snap?.flavourShort ?? "Forever");

  // Reset when a dialog opens (not when the snapshot behind it is re-read,
  // which would wipe what was typed).
  $effect(() => {
    if (!d) return;
    untrack(() => {
      error = null;
      working = false;
      value = d.kind === "install" ? (d.initial ?? suggestion(d.adopt)) : "";
    });
  });

  // Nothing to type (Remove, Install anyway): focus Cancel, so Enter never
  // runs the action unread (HIG: a destructive button is never the default).
  function initialFocus(e: Event) {
    e.preventDefault();
    (input ?? cancel)?.focus();
  }

  function suggestion(a: typeof store.addons[number] | undefined): string {
    if (!a) return "";
    // A host ID from the addon's own TOC is the best first guess.
    const known = a.knownIds.find(([s]) => s !== "wago" && (s !== "curseforge" || store.snap?.sourcesOn.includes("curseforge")));
    return known ? `${known[0]}:${known[1]}` : "";
  }

  function close() {
    if (!working) store.dialog = null;
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    // Keep our own copy: closing the dialog clears `store.dialog` (and `d`).
    const cur = store.dialog;
    if (!cur || working) return;
    working = true;
    error = null;
    try {
      if (cur.kind === "install") {
        const spec = value.trim();
        if (!spec) throw new Error("Paste a link or type an addon name.");
        // Stay open while the link is looked up; `started` closes the
        // dialog once the download begins.
        let failed: string | null = null;
        watching = cur.adopt?.id ?? spec;
        const ok = await store.install(spec, cur.adopt ?? null, false, cur.adopt?.name ?? spec, (m) => (failed = m));
        watching = null;
        const open = store.dialog === cur;
        if (ok) {
          if (open) store.dialog = null;
        } else if (failed && (failed as string).includes("No release of")) {
          store.dialog = { kind: "anyway", spec, name: cur.adopt?.name ?? spec, adopt: cur.adopt };
        } else if (failed) {
          if (open) error = failed;
          else store.say("err", failed);
        }
        return;
      }
      if (cur.kind === "anyway") {
        store.dialog = null;
        await store.install(cur.spec, cur.adopt ?? null, true, cur.name);
        return;
      }
      if (cur.kind === "remove") {
        store.dialog = null;
        await store.remove(cur.addon);
        return;
      }
      if (cur.kind === "key") {
        const s = await api.setKey(cur.name, value);
        if (store.snap) store.snap.settings = s;
        store.dialog = null;
        store.say("ok", cur.name === "curseforge" ? "CurseForge key saved." : "GitHub token saved.");
        await store.load();
        // Addons waiting on the key get checked now, not at the next Refresh.
        void store.check();
      }
    } catch (err) {
      // Errors after the dialog closed still reach the player.
      if (store.dialog) error = (err as Error).message;
      else store.say("err", (err as Error).message);
    } finally {
      working = false;
    }
  }
</script>

<Dialog.Root bind:open={() => !!store.dialog, (v) => { if (!v) close(); }}>
  <Dialog.Portal>
  <Dialog.Overlay class="scrim" />
  {#if d}
  <Dialog.Content class="dlg-layer" onOpenAutoFocus={initialFocus}>
    <form class="dlg" onsubmit={submit}>
      <div class="head">
        <Dialog.Title level={2} class="dlg-title">
          {#if d.kind === "install"}{d.adopt ? `${d.adopt.managed ? "Change" : "Identify"} source for ${d.adopt.name}` : "Install from URL"}
          {:else if d.kind === "remove"}Remove {d.addon.name}?
          {:else if d.kind === "key"}{d.name === "curseforge" ? "CurseForge API key" : "GitHub token"}
          {:else}No {flavour} build listed{/if}
        </Dialog.Title>
        <button type="button" class="btn btn-icon" aria-label="Close" onclick={close}><Icon name="x" /></button>
      </div>

      {#if d.kind === "install"}
        <p class="dim">Enter an addon link, name or CurseForge project ID to install it for {store.installation?.label ?? flavour}.</p>
        {#if d.adopt}
          <p class="dim">Replaces {d.adopt.folders.length === 1 ? d.adopt.folders[0] : `all ${d.adopt.folders.length} ${d.adopt.name} folders`}. You can roll back afterwards.</p>
        {/if}
        <label class="sr" for="dlg-in">Address or name</label>
        <input id="dlg-in" class="text-input" bind:this={input} bind:value placeholder="https://github.com/owner/repo" autocomplete="off" spellcheck="false" />
      {:else if d.kind === "remove"}
        <p class="dim">Deletes {d.addon.folders.join(", ")}. Your addon settings are kept.</p>
      {:else if d.kind === "key"}
        <p class="dim">{d.name === "curseforge" ? "Enter your API key from console.curseforge.com." : "An optional token increases your GitHub request limit."} Saved in Windows Credential Manager.</p>
        <label class="sr" for="dlg-key">Key</label>
        <input id="dlg-key" class="text-input" type="password" bind:this={input} bind:value autocomplete="off" spellcheck="false" />
      {:else}
        <p class="dim">{d.name} may not load in {flavour}.</p>
      {/if}

      {#if error}<p class="err" role="alert">{error}</p>{/if}

      <div class="actions">
        <button type="button" class="btn" bind:this={cancel} onclick={close} disabled={working}>Cancel</button>
        <button type="submit" class="btn" class:btn-primary={d.kind !== "remove"} class:btn-danger={d.kind === "remove"} disabled={working || ((d.kind === "install" || d.kind === "key") && !value.trim())}>
          {#if working}Working…{:else if d.kind === "install"}Install{:else if d.kind === "remove"}Remove{:else if d.kind === "key"}Save key{:else}Install anyway{/if}
        </button>
      </div>
    </form>
  </Dialog.Content>
  {/if}
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.scrim) { position: fixed; inset: 0; z-index: 50; background: rgba(0, 0, 0, 0.6); }
  :global(.dlg-layer) { position: fixed; z-index: 51; left: 50%; top: 50%; transform: translate(-50%, -50%); max-height: 90vh; overflow: auto; border-radius: var(--r-lg); box-shadow: 0 24px 80px #070a12aa; width: 520px; max-width: calc(100% - 48px); outline: none; }
  .dlg { width: 100%; max-width: 100%; display: flex; flex-direction: column; gap: 16px; padding: 24px; overflow-wrap: anywhere; border-radius: var(--r-lg); border: 1px solid var(--border); background: var(--surface); }
  .head { display: flex; align-items: center; gap: 12px; }
  :global(.dlg-title) { margin: 0 auto 0 0; font-size: 20px; font-family: var(--display); font-weight: 700; }
  p { margin: 0; line-height: 1.4; }
  .err { color: var(--accent-text); font-weight: 600; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 4px; }
</style>
