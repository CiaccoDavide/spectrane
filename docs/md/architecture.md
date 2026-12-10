# Architecture

## High level

```
Audio (mic|file) → Analyzer → AudioFeatures → AudioUniform (GPU)
Video (cam|file) → SourceCompositor (chroma + exclude mask)
Scenes (×26) → Mix (transition) → Post → Present / Encode
Control UI (egui) ⇄ Engine state / project / presets
```

## Crates / modules (sketch)

| Area | Location (approx.) |
|------|--------------------|
| Binary CLI | `spectrane` crate — `live`, `render`, `devices` |
| Analyzer | hop STFT, YIN, chroma, beat subdivisions |
| Scenes | `Scene` trait, `create_scenes`, WGSL per look |
| Mix | `TransitionStyle`, `mix.wgsl` |
| Post | `PostSettings`, `post.wgsl` |
| Matte | `SourceCompSettings`, `source_comp.wgsl`, `video/mask.rs` |
| Modulation | `ModSource` bindings on params |
| Presets / themes | RON under `presets/`, theme layer |
| Projects | RON under `projects/`, wizard state |

## Live vs render

| | Live | Render |
|--|------|--------|
| Audio | cpal mic (or file in Studio) | Decoded file, clocked |
| Present | wgpu surface | Offscreen → ffmpeg |
| UI | Control + output windows | Headless |

Both share analyzer → GPU feature path so offline demos match live behaviour for the same audio.

## Colour / silence

- Colour theory helpers drive harmonious palettes.
- Near-silence collapses energy → dark frame (no idle sparkle).
