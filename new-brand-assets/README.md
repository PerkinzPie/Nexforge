# Nexforge — Puzzle Anvil brand kit

This directory preserves the earlier puzzle anvil artwork for reference. The current app uses the [coral hammer](../app/src/assets/brand/nexforge.svg) and [custom lettering](../app/src/components/Logo.svelte).

## Master artwork

The attached, user-approved **Interlocking two-tone puzzle anvil** is the master.
The silhouette and internal puzzle connection were not reconstructed or redesigned.
Exports preserve source pixels. Detached transparent-edge generation artefacts were removed.

## Assets

- `nexforge-icon-light-{size}.png`: transparent icon for light backgrounds.
- `nexforge-icon-dark-{size}.png`: same source image with subtle steel-grey outer stroke for dark backgrounds.
- `nexforge.ico`: Windows multi-resolution icon (outlined version).
- `nexforge-icon-light.svg` / `nexforge-icon-dark.svg`: SVG containers embedding the exact raster artwork.
- `nexforge-wordmark-*-template.svg`: master artwork alongside live Space Grotesk text, for integration testing.

**Important:** These SVGs are raster-embedded, not infinitely sharp vector path tracings. They preserve the approved art faithfully. Use the 1024px PNG for higher-resolution sources; for true editable vector outlines, manually trace and review against the master.

## Brand tokens

- Coral accent: `#D74653`
- Dark UI background: `#151B24`
- Wordmark text: `#EDEEF0`
- Wordmark font: Space Grotesk SemiBold (600), uppercase, about 2% tracking.

## Theme usage

- Light theme: unoutlined icon.
- Dark theme: thin-outlined icon.
- Windows `.ico`: outlined version to improve contrast across desktop themes.
- At 16px, the internal puzzle detail is necessarily reduced; always inspect on real taskbar.

## Next step

The combined wordmark SVGs are **templates**: they use live text and need Space Grotesk installed or loaded in the app. They are not production-ready outlined typography; this avoids substituting a different font.
