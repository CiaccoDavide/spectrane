# Recording & export

## Live record

From a running live session, start/stop recording (see [Shortcuts](shortcuts.md)). Output is an H.264 (or configured) video via ffmpeg, capturing the composited frame.

Requires `ffmpeg` on `PATH`.

## Offline render

Deterministic path — same engine, file audio, no window:

```bash
spectrane render \
  --audio path/to/track.wav \
  --preset presets/01-nebula-silk.ron \
  --out out.mp4 \
  --size 1920x1080 \
  --fps 60 \
  --duration 30
```

Optional: `--start` (seconds into audio), `--project` for project-driven settings.

Docs media uses this path:

```bash
./scripts/build_docs_media.sh
```

## Export project

Save Control state / wizard fields back to a `.ron` project for reload with `spectrane live --project …`.

## Formats

- Audio in: wav, flac, mp3, m4a, ogg (via decoding stack)
- Video out: mp4 (ffmpeg)
- Stills: extract with ffmpeg from renders (docs pipeline)
