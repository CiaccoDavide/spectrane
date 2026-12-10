# SparseLines

Scene **10** · `sparse_lines.rs`

## Overview

Minimal stroke field where RMS scales density. Negative space is the point — elegant for techno and modern classical.

## Visual

Demo clip (audio above the silence / presence gate) and a still from the same pass:

<video controls playsinline loop muted poster="../../media/shots/scenes/sparse-lines.png" src="../../media/videos/scenes/sparse-lines.mp4"></video>

![SparseLines](../../media/shots/scenes/sparse-lines.png)

## Settings

![Settings · SparseLines](../../media/shots/settings/sparse-lines.png)

## Parameters

| Parameter | Default | Min | Max | Default modulation |
|-----------|---------|-----|-----|--------------------|
| density | 0.45 | 0 | 1.5 | Rms ×0.55 (Squared), 80 ms |
| length | 0.55 | 0.1 | 2 | — |
| weight | 0.8 | 0.1 | 3 | — |
| jitter | 0.2 | 0 | 1 | Flux ×0.15, 40 ms |
| drift | 0.25 | 0 | 2 | — |
| brightness | 1 | 0 | 3 | — |
| hue | 0.5 | 0 | 1 | — |
| angle | 0.15 | -1 | 1 | BeatSine ×0.05 |

## Tips

- Keep post grain low so lines stay surgical.
- Mono-steel theme preserves the industrial palette.
- Half / eighth beat mods add rhythmic tick without filling the frame.

---

[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)
