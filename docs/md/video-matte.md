# Video matte

Composite camera or file video over the reactive scene with a **chroma key of any colour** plus an optional **freehand exclude mask**.

## Chroma key

- Pick matte colour (RGB) — not limited to green/blue.
- **Range** — how far from the key colour is keyed out.
- **Softness** — edge feather.
- Eyedropper (Control Matte panel) samples the video frame.

Implemented in `SourceCompositor` / `source_comp.wgsl`.

## Exclude mask

- Freehand paint on an R8 mask (`video/mask.rs`).
- Masked regions stay opaque (not keyed) even if they match chroma — useful for subjects wearing key-adjacent colours.
- Clear / brush size tools in the Matte panel.

## Wizard

**Merge** step configures matte before Start. Settings persist on the project (`SourceCompSettings`).

## Tips

- Light the backdrop evenly; raise range slowly.
- Softness reduces sparkle on hair edges.
- Combine exclude mask with a loose chroma range for difficult wardrobes.
