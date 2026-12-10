# Constellation

Scene **16** · `constellation.rs`

## Overview

Star field with mid-energy link lines. Night-sky calm that still reacts when harmony thickens.

## Visual

Demo clip (audio above the silence / presence gate) and a still from the same pass:

<video controls playsinline loop muted poster="../../media/shots/scenes/constellation.png" src="../../media/videos/scenes/constellation.mp4"></video>

![Constellation](../../media/shots/scenes/constellation.png)

## Settings

![Settings · Constellation](../../media/shots/settings/constellation.png)

## Parameters

| Parameter | Default | Min | Max | Default modulation |
|-----------|---------|-----|-----|--------------------|
| stars | 0.6 | 0.1 | 1.5 | Rms ×0.35, 90 ms |
| link distance | 0.35 | 0.1 | 0.9 | Mid ×0.2, 80 ms |
| twinkle | 0.5 | 0 | 2 | High ×0.2 |
| drift | 0.2 | 0 | 1.5 | — |
| line weight | 0.8 | 0.2 | 3 | — |
| brightness | 1.1 | 0 | 3 | — |
| hue | 0.72 | 0 | 1 | Centroid ×0.15, 500 ms |
| parallax | 0.4 | 0 | 2 | — |

## Tips

- Mid / Chroma for link density; Presence for overall fade.
- Slow LFO on drift avoids a frozen sky.
- Crossfade or WaveRipple keep transitions celestial.

---

[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)
