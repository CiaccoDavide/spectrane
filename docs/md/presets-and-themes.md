# Presets & themes

## Presets

RON files under `presets/` encode scene choice, param values, modulation, and often a colour story.

Examples:

- `01-nebula-silk.ron` — Particles, soft nebula
- `09-glitch-signal.ron` — GlitchField
- `10-miami-horizon.ron` — SynthHorizon
- `14-amber-crt.ron` — PhosphorCRT
- `15-sparse-steel.ron` — SparseLines
- `16-hyper-violet.ron` — HyperFold

Load live:

```bash
spectrane live --preset presets/01-nebula-silk.ron
```

Cycle with keyboard **P** (next preset) when bound in the live window.

## Themes

Themes are a **colour / grade layer on top of presets**, not a full preset replace. Swap theme with **T** without losing param/mod bindings.

This keeps “look library” (presets) separate from “palette shift” (themes).

## Layering mental model

1. Scene graph + params (preset)
2. Theme colours / grade
3. Post FX bank
4. Video matte (if any)

See [Transitions & post](transitions-and-post.md).
