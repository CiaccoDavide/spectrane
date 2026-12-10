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
| Presence | Mid “forward” energy |

Meters in Control mirror these values live.

## ModSource

Params can bind to modulation sources (level, bands, beat subdivisions, transient, sustain, flatness, flux, pitch, chroma aggregates, presence, etc.). Amount + curve live on the binding.

Use cases:

- Kick → particle size / bloom (`beat`, `transient`)
- Pad → soft bloom / fog (`sustain`, `presence`)
- Glitch looks → `flatness`, `flux`
- Pitch-aware colour → `pitch` / chroma

## Silence

Near-silence drives the look toward dark / idle so empty rooms do not sparkle.

## Offline

`spectrane render` feeds the same analyzer from decoded audio frames — features match live paths for the same file.
