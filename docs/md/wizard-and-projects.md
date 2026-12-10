# Wizard & projects

## Modes

| Mode | Input | Typical use |
|------|--------|-------------|
| **Performance** | Live mic (+ optional camera) | Stage / DJ / VJ |
| **Studio** | Audio file (+ optional video file) | Offline design, renders |

Mode is chosen on the first wizard screen and stored on the project.

## Setup wizard (6 steps)

1. **Mode** — Performance vs Studio.
2. **Audio** — mic device or file path; levels.
3. **Video** — camera or file; optional.
4. **Merge** — chroma matte colour, range, softness; exclude-mask tools.
5. **Timeline** — cue list, scene order, transitions.
6. **Review** — summary → Start Performance / Start Studio.

After start, the Control window keeps full editing (params, post, matte, meters).

## Projects

Projects are RON files under `projects/`:

- `projects/01-live-performance.ron` — Performance template
- `projects/02-studio-clip.ron` — Studio template

Open with:

```bash
spectrane live --project projects/01-live-performance.ron
```

A project can hold audio/video paths, source-comp (matte) settings, timeline cues, and references to presets.

## Control window

- **Setup** — wizard / project fields
- **Params** — scene uniforms + modulation
- **Post** — bloom, grain, glitch bank, etc.
- **Matte** — chroma + exclude mask
- **Meters** — audio features live
- **Timeline** — cues and transitions

See [Video matte](video-matte.md) and [Audio & modulation](audio-and-modulation.md).
