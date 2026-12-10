# Getting started

## Requirements

- macOS with Metal (primary target)
- Rust toolchain (`cargo`)
- `ffmpeg` on `PATH` (`brew install ffmpeg`) for recording and offline render

## Build

```bash
cargo build --release
cargo test --release
```

Binary: `target/release/spectrane`.

## First live session

```bash
cargo run --release -- live
```

1. Control opens in **Setup**.
2. Walk the wizard: Mode → Audio → Video → Merge → Timeline → Review.
3. Choose **Start Performance** (mic) or **Start Studio** (files).
4. Output window shows the reactive look; Control edits params, post, matte.

Useful flags:

```bash
cargo run --release -- live --device "Scarlett" --preset presets/01-nebula-silk.ron
cargo run --release -- live --project projects/01-live-performance.ron
```

List devices:

```bash
cargo run --release -- devices
```

## First offline render

```bash
cargo run --release -- render \
  --audio docs/media/audio/full-mix.wav \
  --preset presets/01-nebula-silk.ron \
  --out /tmp/spectrane-demo.mp4 \
  --size 1280x720 --fps 30 --duration 8
```

Audio can be wav/flac/mp3/m4a/ogg. Use `--start` / `--duration` to trim.

## Next steps

- [Wizard & projects](wizard-and-projects.md)
- [Shortcuts](shortcuts.md)
- [Showcase](showcase.md)
