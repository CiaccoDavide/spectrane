# Feedback

Scene **3** · `feedback.rs`

## Overview

Ping-pong HDR feedback with warp, kaleidoscope, and spectrum paint. Builds history over time — ideal for long builds and ambient sets.

## Visual

Demo clip (audio above the silence / presence gate) and a still from the same pass:

<video controls playsinline loop muted poster="../../media/shots/scenes/feedback.png" src="../../media/videos/scenes/feedback.mp4"></video>

![Feedback](../../media/shots/scenes/feedback.png)

## Settings

![Settings · Feedback](../../media/shots/settings/feedback.png)

## Parameters

| Parameter | Default | Min | Max | Default modulation |
|-----------|---------|-----|-----|--------------------|
| zoom | 0.8 | -3 | 4 | Bass ×0.12 (Squared) |
| rotate | 0.35 | -3 | 3 | BeatSine ×0.04 |
| flow | 1 | 0 | 6 | Mid ×0.1, 80 ms |
| flow scale | 3 | 0.5 | 12 | — |
| decay | 0.955 | 0.8 | 0.995 | — |
| hue drift | 0.4 | -3 | 3 | — |
| ring radius | 0.22 | 0.03 | 0.6 | Bass ×0.03, 30 ms |
| ring amount | 1 | 0 | 4 | — |
| wave amount | 0.6 | 0 | 4 | — |
| kaleido segments | 6 | 0 | 16 | — |
| onset kick | 1 | 0 | 4 | — |
| brightness | 1 | 0 | 4 | — |
| saturation | 1.1 | 0 | 2 | — |
| invert flash | 0 | 0 | 1 | — |
| hue | 0 | 0 | 1 | Centroid ×0.3, 500 ms |
| ink width | 1 | 0.3 | 5 | — |

## Tips

- Flux and Onset keep the buffer from freezing into a still.
- Clear / decay params matter more than flashy post here.
- Stacking kaleidoscope post on top of Feedback can over-fold — pick one.

---

[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)
