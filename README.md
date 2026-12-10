# Spectrane

Native **audio-reactive visuals** — live performance, studio timelines, and frame-perfect offline video. Rust · wgpu · Metal.

![Spectrane showcase](docs/media/shots/showcase.gif)

Rust · wgpu (Metal) · live + offline · 26 scenes · chroma matte

## Quick start

```bash
cargo build --release
brew install ffmpeg   # if needed
cargo run --release -- live
```

Offline trailer:

```bash
cargo run --release -- render \
  --audio docs/media/audio/full-mix.wav \
  --preset presets/01-nebula-silk.ron \
  --out /tmp/spectrane-trailer.mp4 \
  --size 1280x720 --fps 30 --duration 10
```

## Documentation

**[Full documentation (searchable HTML)](docs/html/index.html)** · [Markdown sources](docs/md/) · [Showcase clips](docs/html/showcase.html)

Regenerate docs media + site:

```bash
python3 scripts/gen_showcase_audio.py
./scripts/build_docs_media.sh
python3 scripts/build_docs_site.py
```

## Highlights

| | |
|--|--|
| **Scenes** | 26 GPU engines — particles, organic pack (corrosion, mitosis, mycelium…), HyperFold, CRT, and more → [Scenes](docs/md/scenes.md) |
| **Audio** | Beat subdivisions, chroma/key, YIN pitch, transient/sustain, flatness → [Audio](docs/md/audio-and-modulation.md) |
| **Matte** | Any-colour chroma key + freehand exclude mask → [Video matte](docs/md/video-matte.md) |
| **Wizard** | Performance vs Studio setup → [Wizard](docs/md/wizard-and-projects.md) |
| **Post** | 16 transitions + glitch/post bank → [Transitions](docs/md/transitions-and-post.md) |
| **Export** | Live record or offline `spectrane render` → [Recording](docs/md/recording-and-export.md) |

## Shortcuts (live)

| Key | Action |
|-----|--------|
| `1`–`9` | Scenes (more via Control) |
| `Space` | Next cue / scene |
| `P` / `T` | Cycle presets / themes |
| `R` | Record |
| `F` | Fullscreen |
| `Tab` | Control window |
| `Esc` | Exit fullscreen / Setup |

Full table: [Shortcuts](docs/md/shortcuts.md).

## Requirements

- macOS with Metal
- Rust toolchain
- `ffmpeg` on `PATH`

```bash
cargo test --release
cargo run --release -- devices
```

Deep architecture and crate notes live in [docs/md/architecture.md](docs/md/architecture.md). Contributor handoff: [HANDOFF.md](HANDOFF.md).
