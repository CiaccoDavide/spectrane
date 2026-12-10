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
  # Still: brightest frame among times where demo audio clears the presence knee.
  python3 - "$ROOT" "$AUD/$audio" "$out" "$shot" "$dur" <<'PY'
import importlib.util, sys
from pathlib import Path
root = Path(sys.argv[1])
spec = importlib.util.spec_from_file_location(
    "shots", root / "scripts" / "render_manual_scene_shots.py"
)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
audio, mp4, shot, dur = Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]), float(sys.argv[5])
t = mod.pick_still_from_video(mp4, audio, dur, shot)
print(f"  still@{t:.2f}s → {shot.name}")
PY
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

# README hero GIF: 2×2 grid × 3 banks (12 looks) + center Ice-HUD panel/spectrum.
python3 "$ROOT/scripts/build_showcase_gif.py"

# Product manual: catalog → settings cards → per-scene demo videos + presence stills → MD pages → HTML.
python3 "$ROOT/scripts/dump_manual_catalog.py"
python3 "$ROOT/scripts/render_settings_cards.py"
python3 "$ROOT/scripts/render_manual_scene_shots.py" --force
python3 "$ROOT/scripts/build_manual_pages.py"
python3 "$ROOT/scripts/build_docs_site.py"

echo "docs media ready under docs/media/{videos,shots} (+ HTML rebuilt)"
