# Raymarch

Scene **1** · `raymarch.rs`

## Overview

Signed-distance fractal worlds (KIFS, Mandelbox, Menger) raymarched in HDR. Deep spatial motion for long pads; fold and scale react strongly to bass and flux.

## Visual

Demo clip (audio above the silence / presence gate) and a still from the same pass:

<video controls playsinline loop muted poster="../../media/shots/scenes/raymarch.png" src="../../media/videos/scenes/raymarch.mp4"></video>

![Raymarch](../../media/shots/scenes/raymarch.png)

## Settings

![Settings · Raymarch](../../media/shots/settings/raymarch.png)

## Parameters

| Parameter | Default | Min | Max | Default modulation |
|-----------|---------|-----|-----|--------------------|
| fold angle A | 0.62 | 0 | 3.14 | Mid ×0.04, 150 ms |
| fold angle B | 1.1 | 0 | 3.14 | BeatSine ×0.015 |
| scale | 2 | 1.2 | 3.2 | Bass ×0.04 (Squared), 60 ms |
| offset | 1 | 0.2 | 2 | — |
| iterations | 8 | 2 | 14 | — |
| steps | 96 | 24 | 200 | — |
| glow | 1 | 0 | 4 | Onset ×0.12 |
| fog | 0.35 | 0 | 2 | — |
| camera speed | 0.15 | -1 | 1 | — |
| camera distance | 2.5 | 1 | 9 | — |
| hue | 0.5 | 0 | 1 | Centroid ×0.25, 400 ms |
| color spread | 1 | 0 | 4 | — |
| band morph | 0.35 | 0 | 1 | — |
| variant | 0 | 0 | 2 | — |
| twist | 0.15 | 0 | 2 | — |
| brightness | 1 | 0 | 4 | — |

## Tips

- Use Bass on fold / scale for club-floor weight.
- Lower step budget visuals come from softer camera speed, not more bloom.
- Flashy transitions (GlitchSlice, Pixelate) cut through dense SDF detail.

---

[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)
