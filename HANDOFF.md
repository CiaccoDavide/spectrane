# Handoff & Open Issues

## Current State (2026-12-09, continued)

All planned modules are **implemented**. Polish from the previous handoff is done. Automated coverage is green (**10/10 tests** including a new headless recording roundtrip).

### Done since previous handoff
- Cleared all `cargo build --release` dead_code warnings (wired public APIs into UI / tests; dropped unused `repeat_sampler` / stored `Gpu.instance`).
- `FfmpegWriter::finish` now deletes `.ffmpeg.log` on success (no leftover 67-byte logs).
- Re-rendered `presets/02-mandelbox-pulse.ron` at camera distance `3.3` — framing looks correct.
- `avr devices` works (lists BlackHole / MacBook mic / Teams).
- `avr live --preset presets/01-nebula-silk.ron` launches: Metal GPU, shader hot-reload watcher, preset load, mic open.
- New integration test `record::realtime::tests::records_and_replays_a_short_take`: records WAV + session + muxed `performance.mp4`, then replays session events onto a fresh engine.

### Still worth a quick manual pass
Interactive GUI checks were only partially possible from this agent (live process starts, but computer-use against the bare binary is awkward and the background process often exits when the agent shell ends). Please click through once:

1. **Windows**: Output + Control both visible; Ice HUD theme + fonts load.
2. **Shortcuts**: `1`–`4`, `Space`, `Tab`, `F`/`Esc`, `R`, `P` — and that typing in the preset name field does **not** fire scene shortcuts.
3. **Device / channel switching** from the Control panel.
4. **Fullscreen** on a chosen monitor.
5. **Hot-reload**: edit `shaders/*.wgsl` while live; expect `shaders changed (gen N)` in the log. A syntax error should log and keep the old pipeline.
6. **Live REC**: record ~10s, switch scenes, stop → `recordings/<ts>/performance.*` + `audio.wav` + `session.ron`, then:
   ```bash
   cargo run --release -- render \
     --audio recordings/<ts>/audio.wav \
     --session recordings/<ts>/session.ron \
     --out take-replay.mp4 --size 1280x720 --fps 30
   ```

### Commands
```bash
cargo build --release          # clean, no warnings
cargo test --release           # 10 tests
cargo run --release -- devices
cargo run --release -- live --preset presets/01-nebula-silk.ron
```

### Optional leftovers
- `test-media/` is gitignored scratch from offline verification; delete when done.
- Git repo still not initialized (`gitignore` is ready).
- `FfmpegWriter::finish` returns frame count; offline logs `wrote N` after the writer drains (may still be slightly under `frame_count` if the last ring flush batches oddly — video frame count from ffprobe is authoritative).
