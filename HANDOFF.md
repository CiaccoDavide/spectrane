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

### Performance / looks pass (2026-12-10)
Mean scene cost at 2560×1440 on M2 Pro went from 13.1 → 4.0 ms/frame (scene + post). Benchmark:
`B=$(ls -t target/release/deps/spectrane-* | rg -v '\.d$' | head -1); $B bench_scenes --ignored --nocapture`
(`SPECTRANE_BENCH_SIZE`, `SPECTRANE_BENCH_FRAMES` override defaults).
- **GlowCore** (`src/scenes/glow.rs`, `shaders/glow.wgsl`): CPU-built instanced additive capsules. Constellation, Capillary, Mycelium, SporeField, HelixWeave and SparseLines draw with it (optional FsCore backdrop) instead of per-pixel loops over every segment.
- **FsCore::with_scale**: renders at reduced resolution plus a Catmull-Rom upscale while live; `FrameCtx.full_res` (set by offline render and Studio) forces full resolution for exports. Used by Raymarch, HyperFold (0.7) and Mitosis (0.75).
- **Particles**: instanced triangle strips with dead-particle culling; live output draws half the simulated particles at double energy (the cost is raster-bound on primitive count); exports draw all 1M.
- **Shader rewrites**: RainGlass (cell-based sliding drops + bokeh lens), Mitosis (3×3 neighbour search, no seams), StainedShatter (exact Voronoi lead lines, fracture lines), Topograph (one height evaluation, pixel-constant contours + index lines), CelMesh (smooth-union metaballs, bounding sphere, halftone backdrop), HyperFold (fixed: attractor was empty, scene rendered black), Dissolve/BurnAway transitions use 2D fBm.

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
./scripts/build_docs_media.sh   # curated clips + all 26 scene videos/stills + HTML
```

### Manual checks
1. Docs search: query “chroma”, “pitch”, “HyperFold” in the HTML search box.
2. Showcase videos play locally under `docs/media/videos/`.
3. Melodic track: Control pitch meter + chroma; bind `EighthBeat` / `Transient` / `Pitch`.

### Notes
- Camera via `nokhwa`; video via `ffmpeg` on PATH.
- `test-media/` remains gitignored scratch.
- Offline render creates `source-comp` pipeline always — keep bind group layout in sync with `shaders/source_comp.wgsl`.
