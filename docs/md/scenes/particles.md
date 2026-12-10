# Particles

Scene **0** · `particles.rs`

## Overview

Curl-noise particle field with soft trails and onset-driven bursts. The classic Spectrane “nebula” look — dense enough for stage backdrops, still readable in studio close-ups when density is dialed down.

## Visual

Demo clip (audio above the silence / presence gate) and a still from the same pass:

<video controls playsinline loop muted poster="../../media/shots/scenes/particles.png" src="../../media/videos/scenes/particles.mp4"></video>

![Particles](../../media/shots/scenes/particles.png)

## Settings

![Settings · Particles](../../media/shots/settings/particles.png)

## Parameters

| Parameter | Default | Min | Max | Default modulation |
|-----------|---------|-----|-----|--------------------|
| field strength | 3.2 | 0 | 10 | Bass ×0.3 (Squared), 50 ms |
| field scale | 0.8 | 0.1 | 2 | — |
| field speed | 0.35 | 0 | 3 | Mid ×0.15, 120 ms |
| drag | 0.8 | 0 | 6 | — |
| burst | 2.5 | 0 | 10 | — |
| attractor radius | 1.6 | 0.2 | 5 | Bass ×0.04, 30 ms |
| attractor strength | 0.8 | 0 | 5 | — |
| spin | 0.25 | -2 | 2 | — |
| particle size | 0.006 | 0.001 | 0.05 | — |
| brightness | 0.5 | 0 | 4 | Rms ×0.08 |
| hue | 0.6 | 0 | 1 | Centroid ×0.25, 400 ms |
| color spread | 0.8 | 0 | 3 | — |
| orbit speed | 0.06 | -1 | 1 | — |
| camera distance | 5.5 | 2 | 14 | — |
| respawn rate | 0.12 | 0 | 2 | — |
| streak | 1 | 0 | 4 | Flux ×0.15, 60 ms |

## Tips

- Pair Onset / Beat with burst size for kick-synced fireworks.
- Presence keeps empty rooms from sparkling when the PA is quiet.
- High trail + heavy bloom post can wash midtones — back off one of them.

---

[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)
