<script lang="ts">
  // An action button that becomes its own progress bar while the job runs:
  // Keep the action visible while the size is unknown or files unpack.
  let {
    label,
    busy = null,
    pct = null,
    ghost = false,
    disabled = false,
    onclick,
  }: {
    label: string;
    busy?: string | null;
    pct?: number | null;
    ghost?: boolean;
    disabled?: boolean;
    onclick: () => void;
  } = $props();

  const text = $derived(
    !busy ? label : pct == null || pct >= 100 ? `${busy}…` : `${pct}%`,
  );
</script>

{#if busy}
  <span class="pb" role="progressbar" aria-label={busy} aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct ?? undefined}>
    <span class="fill" class:indeterminate={pct == null || pct >= 100} style:width="{pct == null || pct >= 100 ? 100 : Math.max(4, pct)}%"></span>
    <span class="txt">{text}</span>
  </span>
{:else}
  <button type="button" class="btn pbtn" class:btn-row={!ghost} class:btn-ghost={ghost} {disabled} {onclick}>{label}</button>
{/if}

<style>
  /* The button and its progress bar are the same fixed width, so nothing
     around them moves as an install runs ("Update" → 34%). */
  .pbtn { width: 96px; }
  .pb { position: relative; display: inline-flex; align-items: center; justify-content: center; width: 96px; height: 32px; padding: 0 6px; border-radius: var(--r-sm); background: var(--accent-tint); overflow: hidden; }
  .fill { position: absolute; inset: 0 auto 0 0; background: #8b3d51; transition: width 0.15s linear; }
  /* Size unknown, or unpacking: the full fill breathes (the same motion as
     every other progress bar), so filling up flows straight into it. */
  .fill.indeterminate { animation: breathe 1.2s ease-in-out infinite alternate; }
  .txt { position: relative; white-space: nowrap; font-size: 12px; font-weight: 700; color: var(--text); font-variant-numeric: tabular-nums; }
  @media (prefers-reduced-motion: reduce) { .fill.indeterminate { animation: none; opacity: 0.7; } }
</style>
