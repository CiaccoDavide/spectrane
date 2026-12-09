# AVR — Native Audio-Visual Engine (Rust + wgpu)

Real-time and offline audio-reactive visual engine built with Rust, `wgpu` (Metal), `winit`, `egui`, `cpal`, and `ffmpeg`.

## Quick Start

```bash
# Build release binary
cargo build --release

# List audio input devices and channel counts
cargo run --release -- devices

# Run live (Output + Control windows)
cargo run --release -- live
cargo run --release -- live --device "Scarlett" --preset presets/01-nebula-silk.ron --fullscreen 1

# Offline frame-perfect render (e.g. 4K60 for YouTube)
cargo run --release -- render \
  --audio path/to/track.wav \
  --out output.mp4 \
  --size 3840x2160 --fps 60 \
  --preset presets/01-nebula-silk.ron

# Re-render a live take at 4K using its recorded audio + session events
cargo run --release -- render \
  --audio recordings/<timestamp>/audio.wav \
  --session recordings/<timestamp>/session.ron \
  --out take-4k.mp4 --size 3840x2160 --fps 60
```

Requires `ffmpeg` on `PATH` (`brew install ffmpeg`) for recording and offline rendering.

## Live Shortcuts

| Key | Action |
|---|---|
| `1`–`4` | Select scene (1: Particles, 2: Raymarch, 3: Geometry, 4: Feedback) |
| `Space` | Transition to next scene |
| `F` | Toggle fullscreen on selected monitor |
| `Esc` | Exit fullscreen |
| `Tab` | Show/hide Control window |
| `R` | Start/stop recording |
| `P` | Cycle presets |

## Architecture

- **Pure Audio Analyzer (`src/audio/analyzer.rs`)**: Fixed-hop FFT (`FFT_SIZE = 2048`, `HOP_SIZE = 512`), 64 log bands, 128-bin fine spectrum, AGC + 3 dB/oct tilt, spectral centroid, log-flux onset detection, autocorrelation BPM tracker (70–180 BPM) + phase-locked beat oscillator. Pure function of audio samples so live and offline modes produce identical features.
- **Audio Input (`src/audio/input.rs`)**: `cpal` capture widened to max interface channels, channel routing (`MixAll`, `Mono(ch)`, `Stereo(ch)`), lock-free `rtrb` ring buffer.
- **Modulation Matrix (`src/modulation.rs`)**: Up to 16 params per scene (`ParamSet`), each with arbitrary `ModSlot`s (source, amount, curve, smoothing ms). Uploaded as `array<vec4<f32>, 4>` to every scene shader.
- **Render Core (`src/render/`)**:
  - Group 0 `Globals`: `AudioUniform` + 128×128 `R8Unorm` scrolling spectrogram texture + linear clamp sampler.
  - HDR (`Rgba16Float`) scene targets → `Mixer` (Crossfade, Dissolve, Radial, LumaKey) → 6-mip bloom + ACES tonemap/chroma/vignette/grain/beat-flash `Post` → `Rgba8UnormSrgb` output (`COPY_SRC`) → letterboxed `Blitter` to surface.
  - `ShaderLibrary` (`src/render/shaders.rs`): `#include "common.wgsl"`, embedded fallback, `notify` hot-reload with wgpu error scopes (keeps previous pipeline on compile error).
- **Scenes (`src/scenes/` + `shaders/`)**:
  1. `Particles` (`particles.rs` / `particles.wgsl`): 1M (`1<<20`) GPU compute curl-noise particles, onset bursts, velocity-streaked additive billboards.
  2. `Raymarch` (`raymarch.rs` / `raymarch.wgsl`): KIFS / Mandelbox / Menger SDF worlds, band-driven folds, pixel-footprint AA, orbit-trap coloring, emissive veins.
  3. `Geometry` (`geometry.rs` / `geometry.wgsl`): 6-subdivision icosphere displaced by fbm + spectrogram, finite-difference normals, iridescent fresnel, additive aura, polar-spectrogram background.
  4. `Feedback` (`feedback.rs` / `feedback.wgsl`): Ping-pong HDR warp (kaleidoscope, zoom, rotate, flow, hue drift, decay) + spectrum ring & waveform painting.
- **Recording (`src/record/`)**:
  - `readback.rs`: 3-slot async GPU readback ring (256-byte row alignment stripping).
  - `ffmpeg.rs`: `H264`, `Hevc`, `Prores`, `H264Hw`, `HevcHw` (VideoToolbox) with BT.709 tagging, threaded writer, muxer.
  - `session.rs`: Diff-based `SessionRecorder` & `SessionPlayer` keyed to audio clock.
  - `realtime.rs`: Audio-clock-paced live capture (`video` + `audio.wav` + `session.ron`, background mux).
  - `offline.rs`: Headless `Gpu::new(None)`, `symphonia` decode, centered analysis window (`t*sr + FFT_SIZE/2`), fixed `dt`, direct audio mux.
- **Control UI (`src/ui/`)**: Separate `egui` window styled with Ice HUD theme (`theme.rs`, fonts in `assets/fonts/`).

## Tests

```bash
cargo test --release
```

Note: GPU tests (`renders_every_scene_and_transition`, `example_presets_reference_real_params`) require Metal/GPU access and skip gracefully if no adapter is available.
