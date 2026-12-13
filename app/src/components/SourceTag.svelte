<script lang="ts">
  let { source, label, muted = false }: { source?: string | null; label: string; muted?: boolean } = $props();
  const host = $derived(source ?? label.toLowerCase());
</script>

<span class="source" class:muted>
  {#if !muted}
    <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      {#if host === "github"}
        <path d="M12 1a11 11 0 0 0-3.46 21.44c.55.1.75-.24.75-.53v-2.05c-3.07.67-3.72-1.3-3.72-1.3-.5-1.27-1.22-1.61-1.22-1.61-1-.69.07-.68.07-.68 1.1.08 1.69 1.14 1.69 1.14.98 1.69 2.58 1.2 3.21.92.1-.71.39-1.2.7-1.48-2.45-.28-5.02-1.22-5.02-5.44 0-1.2.43-2.19 1.13-2.96-.11-.28-.49-1.4.11-2.92 0 0 .93-.3 3.03 1.13A10.6 10.6 0 0 1 12 6.29c.94 0 1.88.13 2.76.37 2.1-1.43 3.02-1.13 3.02-1.13.6 1.52.22 2.64.11 2.92.71.77 1.13 1.76 1.13 2.96 0 4.23-2.58 5.16-5.03 5.43.4.35.75 1.02.75 2.06v3.01c0 .3.2.64.76.53A11 11 0 0 0 12 1Z"/>
      {:else if host === "curseforge"}
        <path fill="#ff824f" d="M1 6h5V4h17l-2 5h-3l-2 4-2 1 3 6H7l3-6Q3 13 1 6Z"/>
      {:else if host === "wowinterface"}
        <circle cx="12" cy="12" r="10" stroke="#e4b966" fill="#283e60" stroke-width="2"/>
        <path d="m6 7 3 10 3-8 3 8 3-10" fill="none" stroke="#ffcf73" stroke-width="2"/>
      {:else}
        <path d="M10 3H2v18h20V6h-9Z" fill="none" stroke="currentColor" stroke-width="2"/>
      {/if}
    </svg>
  {/if}
  {label}
</span>

<style>
  .source { display: inline-flex; align-items: center; gap: 8px; color: var(--text-soft); font-size: 12px; font-weight: 600; white-space: nowrap; vertical-align: middle; }
  .muted { color: var(--text-3); }
</style>
