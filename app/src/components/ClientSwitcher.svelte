<script lang="ts">
  import { DropdownMenu } from "bits-ui";
  import ClientIcon from "./ClientIcon.svelte";
  import Icon from "./Icon.svelte";
  import { store } from "../lib/store.svelte";

  const inst = $derived(store.installation);

  function selectClient(id: string) {
    if (id === store.current) return;
    store.detail = null;
    store.filter = "";
    store.switchTo(id);
  }
</script>

{#if inst}
  <DropdownMenu.Root>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <button {...props} type="button" class="switch" aria-label="Game client, currently {inst.label}">
          <ClientIcon id={inst.id} flavour={inst.flavour} size={30} />
          <span class="client"><span>Game client</span><strong>{inst.label}</strong></span>
          <Icon name="chevrons" size={14} colour="var(--text-2)" />
        </button>
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content class="dd" align="start" sideOffset={4} collisionPadding={8}>
        <DropdownMenu.RadioGroup value={inst.id} onValueChange={selectClient}>
          {#each store.snap?.installations ?? [] as i (i.id)}
            <DropdownMenu.RadioItem value={i.id} class="dd-item">
              {#snippet children({ checked })}
                <ClientIcon id={i.id} flavour={i.flavour} size={20} />{i.label}
                {#if checked}<span class="cur"><Icon name="check" size={14} stroke={2.6} /></span>{/if}
              {/snippet}
            </DropdownMenu.RadioItem>
          {/each}
        </DropdownMenu.RadioGroup>
        <DropdownMenu.Separator class="dd-sep" />
        <DropdownMenu.Item class="dd-item" onSelect={() => (store.view = "settings")}>Add or change installations</DropdownMenu.Item>
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  </DropdownMenu.Root>
{:else}
  <button type="button" class="switch" onclick={() => (store.view = "settings")}><Icon name="folder" />Add game client</button>
{/if}

<style>
  .switch { display: flex; align-items: center; width: 100%; gap: 11px; padding: 12px; border: 1px solid var(--border); border-radius: 10px; background: var(--surface); color: inherit; text-align: left; cursor: pointer; font-weight: 600; }
  .switch:hover, .switch[data-state="open"] { background: var(--raised); border-color: var(--text-3); }
  .client { flex: 1; min-width: 0; color: var(--text-2); font-size: 11px; font-weight: 500; }
  strong { display: block; margin-top: 2px; color: var(--text); font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  @media (max-width: 1100px) {
    .switch { padding: 10px 8px; gap: 7px; }
    strong { font-size: 13px; }
  }
  @media (max-width: 850px) {
    .switch { padding: 5px 8px; }
    .client span { display: none; }
    strong { margin-top: 0; }
  }
</style>
