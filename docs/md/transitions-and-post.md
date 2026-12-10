# Transitions & post

## Transitions (16)

Crossfades between scenes use `TransitionStyle` and `shaders/mix.wgsl`.

| Style | Character |
|-------|-----------|
| Crossfade | Linear blend |
| WipeLeft / WipeRight | Hard directional wipe |
| WipeUp / WipeDown | Vertical wipe |
| CircleIn / CircleOut | Radial iris |
| Pixelate | Block dissolve |
| GlitchCut | Tear / RGB offset cut |
| ZoomBlur | Motion zoom mix |
| FlashWhite / FlashBlack | Strobe flash |
| SlideLeft / SlideRight | Sliding panels |
| MorphNoise | Noise-driven morph |
| SoftLight | Soft-light composite mix |

Drive from the **Timeline** panel or project cues. Duration and style are per cue.

## Post FX bank

`PostSettings` → `shaders/post.wgsl` after mix:

- Bloom / threshold / intensity
- Grain / vignette
- Chromatic aberration
- Glitch strip (block, tear, RGB split) — shares language with GlitchField
- Colour grade / lift-gamma-gain style knobs where exposed

Post is a **layer on top of any scene**, independent of preset colours (themes layer similarly — see [Presets & themes](presets-and-themes.md)).

## Tips

- Heavy glitch post + GlitchField scene = stacked digital look; dial one down for clarity.
- Flash transitions pair well with kick-driven cues (beat / transient sources).
