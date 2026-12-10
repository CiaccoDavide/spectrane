# Presets & themes

## Presets (30)

RON files under `presets/` encode scene choice, param values, modulation, and often a colour story.

| Preset | Scene |
|--------|-------|
| `01-nebula-silk.ron` | Particles |
| `02-mandelbox-pulse.ron` | Raymarch |
| `03-menger-cathedral.ron` | Raymarch |
| `04-kaleido-ink.ron` | Feedback |
| `05-autopilot-set.ron` | Geometry |
| `06-nebula-ember.ron` | Particles |
| `07-nebula-sunset.ron` | Particles |
| `08-silk-presence.ron` | Particles |
| `09-glitch-signal.ron` | GlitchField |
| `10-miami-horizon.ron` | SynthHorizon |
| `11-liminal-mono.ron` | LiminalRooms |
| `12-pigment-paper.ron` | PigmentWash |
| `13-cel-sunset.ron` | CelMesh |
| `14-amber-crt.ron` | PhosphorCRT |
| `15-sparse-steel.ron` | SparseLines |
| `16-hyper-violet.ron` | HyperFold |
| `17-topo-ridge.ron` | Topograph |
| `18-stained-pulse.ron` | StainedShatter |
| `19-helix-weave.ron` | HelixWeave |
| `20-rain-glass.ron` | RainGlass |
| `21-constellation-night.ron` | Constellation |
| `22-origami-open.ron` | OrigamiFold |
| `23-plasma-flow.ron` | PlasmaRibbon |
| `24-mirror-abyss.ron` | MirrorAbyss |
| `25-corrosion-oxide.ron` | Corrosion |
| `26-mitosis-pulse.ron` | Mitosis |
| `27-mycelium-dark.ron` | Mycelium |
| `28-capillary-flow.ron` | Capillary |
| `29-spore-drift.ron` | SporeField |
| `30-tissue-veil.ron` | TissueVeil |

Load live:

```bash
spectrane live --preset presets/01-nebula-silk.ron
```

Cycle with keyboard **P** (next preset) when bound in the live window. Scene manuals link the hero preset for each look — see [Scenes](scenes.md).

## Themes (12)

Themes are a **colour / grade layer on top of presets**, not a full preset replace. Swap theme with **T** without losing param/mod bindings.

| Theme file | Name |
|------------|------|
| `themes/default.ron` | default |
| `themes/amber-terminal.ron` | amber-terminal |
| `themes/ember.ron` | ember |
| `themes/ink-lime.ron` | ink-lime |
| `themes/miami-night.ron` | miami-night |
| `themes/mono-steel.ron` | mono-steel |
| `themes/paper-ink.ron` | paper-ink |
| `themes/signal-corrupt.ron` | signal-corrupt |
| `themes/stained-nocturne.ron` | stained-nocturne |
| `themes/sunset-triad.ron` | sunset-triad |
| `themes/topo-mist.ron` | topo-mist |
| `themes/violet-jade.ron` | violet-jade |

Harmony modes (Analogous, Complementary, Triadic, Split complementary, Monochrome) derive secondary / accent hues from the primary.

## Layering mental model

1. Scene graph + params (preset)
2. Theme colours / grade
3. Post FX bank
4. Video matte (if any)

See [Transitions & post](transitions-and-post.md).
