# Handoff & Open Issues

## Current State (2026-12-10, organic scene pack)

### Shipped
- **Organic pack** (scenes 20–25): Corrosion, Mitosis, Mycelium, Capillary, SporeField, TissueVeil + presets `25`–`30`.
- **Brand**: **Spectrane** (binary `spectrane`). Former working name AVR retired.
- **App icon**: `assets/icon/icon-1024.png` → `icon-256.png` (window embed) + `spectrane.icns` via `scripts/build_app_icon.sh`.
- **README showcase GIF**: `docs/media/shots/showcase.gif` — 2×2 grid × 3 banks (12 looks) + center Ice-HUD panel/spectrum via `scripts/build_showcase_gif.py`.
- **Docs site**: Markdown under `docs/md/`, searchable HTML via `scripts/build_docs_site.py` → `docs/html/`.
- **Showcase media**: `scripts/gen_showcase_audio.py` + `scripts/build_docs_media.sh` (synth WAVs → `spectrane render` → MP4/PNG/GIF).
- **Music analysis**: beat confidence, half/eighth, transient/sustain, chroma/key, YIN F0, flatness on GPU + ModSource.
- Prior: 26 scenes, 16 transitions, video chroma key + freehand exclude mask, wizard / Performance / Studio.

### Docs entry
Open [`docs/html/index.html`](docs/html/index.html) (or [`docs/index.html`](docs/index.html) redirect). Product overview: [`README.md`](README.md).

```bash
python3 scripts/gen_showcase_audio.py
./scripts/build_docs_media.sh    # needs GPU; rebuilds release binary + showcase.gif
python3 scripts/build_docs_site.py
./scripts/build_app_icon.sh      # refresh .icns / icon-256 from icon-1024.png
```

### Commands
```bash
cargo build --release
cargo test --release
cargo run --release -- live
# binary: target/release/spectrane
```

### Manual checks
1. Docs search: query “chroma”, “pitch”, “HyperFold” in the HTML search box.
2. Showcase videos play locally under `docs/media/videos/`.
3. Melodic track: Control pitch meter + chroma; bind `EighthBeat` / `Transient` / `Pitch`.

### Notes
- Camera via `nokhwa`; video via `ffmpeg` on PATH.
- `test-media/` remains gitignored scratch.
- Offline render creates `source-comp` pipeline always — keep bind group layout in sync with `shaders/source_comp.wgsl`.
