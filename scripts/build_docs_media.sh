#!/usr/bin/env bash
# Offline-render curated Spectrane showcase videos + PNG stills for documentation.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

BIN="${SPECTRANE:-target/release/spectrane}"
AUD="$ROOT/docs/media/audio"
VID="$ROOT/docs/media/videos"
SHOT="$ROOT/docs/media/shots"
mkdir -p "$VID" "$SHOT"

echo "building release binary…"
cargo build --release
BIN="$ROOT/target/release/spectrane"

if [[ ! -f "$AUD/kick-pulse.wav" ]]; then
  python3 scripts/gen_showcase_audio.py
fi

render() {
  local name="$1" audio="$2" preset="$3" dur="${4:-8}"
  local out="$VID/${name}.mp4"
  local shot="$SHOT/${name}.png"
  echo "→ $name ($dur s)"
  "$BIN" render \
    --audio "$AUD/$audio" \
    --preset "presets/$preset" \
    --out "$out" \
    --size 1280x720 \
    --fps 30 \
    --duration "$dur" \
    --crf 23 \
    --codec h264
  local mid
  mid="$(python3 -c "print(max(0.5, float('$dur') * 0.45))")"
  ffmpeg -y -loglevel error -ss "$mid" -i "$out" -frames:v 1 "$shot"
}

# Curated showcase set from the docs plan.
render "particles-nebula"      "kick-pulse.wav"   "01-nebula-silk.ron"    8
render "particles-trailer"     "full-mix.wav"     "01-nebula-silk.ron"    10
render "synth-horizon"         "pad-swell.wav"    "10-miami-horizon.ron"  8
render "glitch-field"          "noise-glitch.wav" "09-glitch-signal.ron"  8
render "hyperfold"             "melody-arp.wav"   "16-hyper-violet.ron"   8
render "phosphor-crt"          "bass-drone.wav"   "14-amber-crt.ron"      8
render "sparse-lines"          "bass-drone.wav"   "15-sparse-steel.ron"   8
render "liminal-rooms"         "pad-swell.wav"    "11-liminal-mono.ron"   8

# Extra stills from other hero presets (short renders for shots + short clips).
render "pigment-wash"          "pad-swell.wav"    "12-pigment-paper.ron"  6
render "cel-mesh"              "kick-pulse.wav"   "13-cel-sunset.ron"     6

# README hero GIF from particles trailer (~2.5s, 480w, palette-optimized).
TRAILER="$VID/particles-trailer.mp4"
GIF="$SHOT/showcase.gif"
if [[ -f "$TRAILER" ]]; then
  echo "→ showcase.gif"
  PAL="$(mktemp -t spectrane-gif-palette).png"
  ffmpeg -y -loglevel error -ss 1.2 -t 2.5 -i "$TRAILER" \
    -vf "fps=10,scale=480:-1:flags=lanczos,palettegen=max_colors=128:stats_mode=diff" \
    "$PAL"
  ffmpeg -y -loglevel error -ss 1.2 -t 2.5 -i "$TRAILER" -i "$PAL" \
    -filter_complex "[0:v]fps=10,scale=480:-1:flags=lanczos[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle" \
    "$GIF"
  rm -f "$PAL"
else
  echo "skip showcase.gif (missing $TRAILER)"
fi

echo "docs media ready under docs/media/{videos,shots}"
