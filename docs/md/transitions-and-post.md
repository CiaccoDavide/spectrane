# Transitions & post

## Post FX

Post FX run after scene mix in `shaders/post.wgsl`. Nineteen knobs cover grade (exposure, contrast, saturation), bloom, optical effects, and stylistic overlays (glitch, scanlines, kaleidoscope, frost). Defaults favour luminous HDR looks; stylistic knobs start at zero so scenes read clean until you push them.

![Post FX settings](../media/shots/settings/post.png)

| Control | Default | Min | Max | What it does |
|---------|---------|-----|-----|--------------|
| exposure | 1 | 0.1 | 4 | Overall output exposure after tonemap. |
| contrast | 0.25 | 0 | 1 | Midtone contrast pivot. |
| bloom | 0.9 | 0 | 3 | HDR bloom mix after the mip pyramid. |
| saturation | 1.1 | 0 | 2 | Colour saturation after grade. |
| bloom threshold | 0.8 | 0 | 4 | Luma threshold that feeds bloom. |
| chromatic | 0.6 | 0 | 3 | Beat-linked chromatic aberration. |
| bloom knee | 0.6 | 0 | 1 | Soft knee around the bloom threshold. |
| vignette | 0.5 | 0 | 1.5 | Edge darkening. |
| bloom radius | 1 | 0.2 | 2 | Bloom filter spread. |
| grain | 0.2 | 0 | 1.5 | Film grain overlay. |
| beat flash | 0.15 | 0 | 1 | Exposure kick on tracked beats. |
| glitch | 0 | 0 | 1 | Block RGB offsets and row tear (also reacts to flux). |
| scanlines | 0 | 0 | 1 | CRT horizontal scanlines. |
| posterize | 0 | 0 | 1 | Colour banding amount. |
| rgb split | 0 | 0 | 1 | Static RGB channel separation. |
| kaleidoscope | 0 | 0 | 1 | Segmented kaleidoscope fold. |
| edge ink | 0 | 0 | 1 | Sobel ink outline mix. |
| swirl | 0 | 0 | 1 | Radial swirl warp around centre. |
| frost | 0 | 0 | 1 | Soft frost / diffusion haze. |

### Post tips

- Dial bloom threshold / knee before raising bloom amount — avoids milky midtones.
- Scene glitch + post glitch stack; prefer one source of tear.
- Themes adjust post saturation/contrast lightly without rewriting these knobs.

## Transitions

Sixteen `TransitionStyle` variants in `shaders/mix.wgsl`. Cue duration, style, and optional on-beat trigger from Timeline / project settings. Prefer styles that echo the leaving or entering look (warp → ZoomBlur, CRT → GlitchSlice).

![Transition styles](../media/shots/settings/transitions.png)

| # | Style | Control label | Character |
|---|-------|---------------|-----------|
| 0 | `Crossfade` | Crossfade | Smooth linear blend — the neutral default between any two looks. |
| 1 | `Dissolve` | Noise dissolve | FBM noise edge with spectral glow; organic and forgiving. |
| 2 | `Radial` | Spectral radial | Spectral radial wipe — energy expands from centre. |
| 3 | `LumaKey` | Luma key | Bright parts of A reveal B; great when A has hot highlights. |
| 4 | `GlitchSlice` | Glitch slice | Horizontal band offsets and RGB tear — digital cut language. |
| 5 | `LightLeak` | Light leak | Warm side wipe with flare; cinematic / sunset friendly. |
| 6 | `Pixelate` | Pixelate | Resolution crush then reveal; game / VHS adjacent. |
| 7 | `ZoomBlur` | Zoom blur | Radial zoom-blur dissolve; continues tunnel / warp motion. |
| 8 | `Iris` | Iris | Circular iris wipe; classic and calm. |
| 9 | `ChromaSwipe` | Chroma swipe | Staggered R/G/B channel wipe; soft chromatic drama. |
| 10 | `SpiralWipe` | Spiral wipe | Angle + radius spiral reveal; busy but distinctive. |
| 11 | `MirrorFlip` | Mirror flip | Hinged horizontal mirror flip; origami / symmetry rhyme. |
| 12 | `BurnAway` | Burn away | Ember noise eats A into B; fire and corrosion adjacent. |
| 13 | `WaveRipple` | Wave ripple | Concentric wave dissolve; water and rain rhyme. |
| 14 | `DiamondTile` | Diamond tile | Delayed diamond grid flip; geometric / topo adjacent. |
| 15 | `FilmStrip` | Film strip | Vertical frame slide with film bars; editorial / trailer cuts. |

### Transition tips

- On-beat transitions land cleaner when Beat confidence is high.
- Short durations (0.4–0.8s) for club cuts; 1.5–3s for ambient morphs.
- SpiralWipe / DiamondTile are busy — avoid stacking with heavy post kaleidoscope.

## Tips

- Heavy glitch post + GlitchField scene = stacked digital look; dial one down for clarity.
- Drive cues from the **Timeline** panel; duration and style are per cue.
- Themes layer colour without rewriting post knobs — see [Presets & themes](presets-and-themes.md).
