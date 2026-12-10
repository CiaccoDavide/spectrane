# GlitchField

Scene **4** · `glitch_field.rs`

## Overview

Block scramble, RGB split, and datamosh energy. Digital-corruption language that reads instantly on LED walls and in short-form video cuts.

## Visual

Demo clip (audio above the silence / presence gate) and a still from the same pass:

<video controls playsinline loop muted poster="../../media/shots/scenes/glitch-field.png" src="../../media/videos/scenes/glitch-field.mp4"></video>

![GlitchField](../../media/shots/scenes/glitch-field.png)

## Settings

![Settings · GlitchField](../../media/shots/settings/glitch-field.png)

## Parameters

| Parameter | Default | Min | Max | Default modulation |
|-----------|---------|-----|-----|--------------------|
| block size | 0.45 | 0.05 | 1 | Bass ×0.2 (Squared) |
| rgb split | 0.55 | 0 | 2 | Flux ×0.25, 40 ms |
| scramble | 0.7 | 0 | 2 | Onset ×0.4 |
| trail | 0.55 | 0 | 1 | — |
| noise | 0.35 | 0 | 1.5 | — |
| brightness | 1.1 | 0 | 3 | — |
| hue | 0.1 | 0 | 1 | Centroid ×0.2, 300 ms |
| density | 1 | 0 | 2 | — |

## Tips

- Onset scramble + Flux RGB split is the default punchy pairing.
- Keep post glitch low when the scene is already tearing hard.
- Noise / industrial audio makes the look feel intentional, not random.

---

[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)
