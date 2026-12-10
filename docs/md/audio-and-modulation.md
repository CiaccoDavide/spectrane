# Audio & modulation

## Pipeline

Mic or file → hop STFT analyzer → `AudioFeatures` → GPU `AudioUniform` → scene shaders + `ModSource` bindings.

## Feature set

| Feature | Role |
|---------|------|
| Level / bands | Broadband + low/mid/high energy |
| Beat / eighth / sixteenth | Subdivision envelopes |
| Beat confidence | Stability of tempo estimate |
| Transient / sustain | Attack vs body |
| Spectral flatness | Tonal vs noise |
| Spectral flux | Frame-to-frame change |
| Pitch (YIN F0) | Fundamental estimate |
| Chroma / key | 12-bin chroma + key hint |
| Presence | Absolute-level presence gate (silence → dark) |

Meters in Control mirror these values live.

## ModSource (Control labels)

Params bind to these sources with amount, curve, and optional smoothing. Labels match the Control modulation picker.

| Source | Control label | Role |
|--------|---------------|------|
| `Rms` | RMS | Overall loudness |
| `Bass` | Bass | Low-band energy |
| `Mid` | Mid | Mid-band energy |
| `High` | High | High-band energy |
| `Centroid` | Brightness | Spectral centroid (dark ↔ bright) |
| `Flux` | Flux | Frame-to-frame spectral change |
| `Onset` | Onset | Transient / note-onset impulse |
| `Beat` | Beat | Tracked beat impulse |
| `BeatPhase` | Beat phase | Sawtooth 0..1 across each beat |
| `BeatSine` | Beat sine | Smooth sine locked to the beat |
| `BarPhase` | Bar phase | Sawtooth across a 4-beat bar |
| `BeatRandom` | Beat random | New random 0..1 each beat |
| `BeatConfidence` | Beat conf | Tempo tracker confidence |
| `HalfPhase` | Half phase | Sawtooth across a half beat |
| `EighthPhase` | Eighth phase | Sawtooth across an eighth note |
| `HalfBeat` | Half beat | Impulse on every half beat |
| `EighthBeat` | Eighth beat | Impulse on every eighth |
| `Transient` | Transient | Attack / hit energy |
| `Sustain` | Sustain | Pad / drone energy when flux is low |
| `Flatness` | Flatness | 0 = tonal, 1 = noise-like |
| `Pitch` | Pitch | Log-mapped F0 (gate with Voiced) |
| `Voiced` | Voiced | Pitch periodicity confidence |
| `Key` | Key | Dominant pitch class 0..1 |
| `LfoSlow` | LFO slow | Slow sine ~0.05 Hz |
| `LfoFast` | LFO fast | Faster sine ~0.5 Hz |
| `Presence` | Presence | Absolute-level presence gate |
| `Band(n)` | Band N | A single analysis band (0..63) |
| `Chroma(n)` | Chroma X | A single chroma bin (C..B) |

Curves: Linear, Squared, Sqrt, Smooth, Invert, Gate.

Use cases:

- Kick → particle size / bloom (`Beat`, `Transient`)
- Pad → soft bloom / fog (`Sustain`, `Presence`)
- Glitch looks → `Flatness`, `Flux`
- Pitch-aware colour → `Pitch` / `Chroma`

Per-scene default bindings are listed on each [scene manual](scenes.md) page.

## Silence

Near-silence drives the look toward dark / idle so empty rooms do not sparkle. `Presence` is the primary gate for that behaviour.

## Offline

`spectrane render` feeds the same analyzer from decoded audio frames — features match live paths for the same file.
