#!/usr/bin/env python3
"""Render a demo MP4 + mid-presence PNG for every scene.

Videos land in docs/media/videos/scenes/<slug>.mp4.
Stills land in docs/media/shots/scenes/<slug>.png, grabbed at a time when the
demo audio is clearly above the analyzer silence / presence knee (not black).
"""
from __future__ import annotations

import json
import struct
import subprocess
import sys
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "docs" / "manual" / "catalog.json"
AUD = ROOT / "docs" / "media" / "audio"
SHOT_DIR = ROOT / "docs" / "media" / "shots" / "scenes"
VID_DIR = ROOT / "docs" / "media" / "videos" / "scenes"
BIN = ROOT / "target" / "release" / "spectrane"

# Prefer audio that matches the look; fall back to kick-pulse.
AUDIO_FOR = {
    "GlitchField": "noise-glitch.wav",
    "SynthHorizon": "pad-swell.wav",
    "LiminalRooms": "pad-swell.wav",
    "PigmentWash": "pad-swell.wav",
    "PhosphorCRT": "bass-drone.wav",
    "SparseLines": "bass-drone.wav",
    "HyperFold": "melody-arp.wav",
    "RainGlass": "pad-swell.wav",
    "Constellation": "pad-swell.wav",
    "Mycelium": "bass-drone.wav",
    "TissueVeil": "pad-swell.wav",
    "Particles": "full-mix.wav",
    "Raymarch": "full-mix.wav",
    "Feedback": "melody-arp.wav",
    "CelMesh": "kick-pulse.wav",
    "Mitosis": "kick-pulse.wav",
    "Capillary": "kick-pulse.wav",
    "SporeField": "kick-pulse.wav",
    "StainedShatter": "kick-pulse.wav",
}

DUR = 5.0
# Analyzer defaults: silence −45 dBFS, presence full by −33 dBFS.
SILENCE_DB = -45.0
PRESENCE_FULL_DB = -33.0
# Prefer a still after the presence envelope has had time to attack.
MIN_STILL_S = 0.8


def load_mono(path: Path) -> tuple[list[float], int]:
    with wave.open(str(path), "rb") as w:
        ch, sw, sr, nf = w.getnchannels(), w.getsampwidth(), w.getframerate(), w.getnframes()
        raw = w.readframes(nf)
    if sw != 2:
        raise SystemExit(f"expected 16-bit WAV: {path}")
    n = nf * ch
    samples = struct.unpack(f"<{n}h", raw)
    if ch == 1:
        mono = [s / 32768.0 for s in samples]
    else:
        mono = [(samples[i] + samples[i + 1]) * 0.5 / 32768.0 for i in range(0, n, 2)]
    return mono, sr


def rms_db(mono: list[float], sr: int, t: float, win: float = 0.12) -> float:
    import math

    a = max(0, int((t - win * 0.5) * sr))
    b = min(len(mono), int((t + win * 0.5) * sr))
    if b <= a:
        return -120.0
    acc = sum(x * x for x in mono[a:b]) / (b - a)
    return 20.0 * math.log10(max(acc, 1e-12) ** 0.5)


def loud_candidates(audio: Path, duration: float) -> list[float]:
    """Timestamps where demo audio clears the presence knee, spaced ~0.25s apart."""
    mono, sr = load_mono(audio)
    audio_dur = len(mono) / sr
    end = min(duration, audio_dur) - 0.15
    if end <= MIN_STILL_S:
        return [max(0.5, duration * 0.5)]

    step = 0.05
    loud: list[tuple[float, float]] = []
    t = MIN_STILL_S
    peak_db = -120.0
    while t <= end:
        db = rms_db(mono, sr, t)
        peak_db = max(peak_db, db)
        if db >= PRESENCE_FULL_DB:
            loud.append((db, t))
        t += step

    if peak_db < SILENCE_DB + 3.0:
        print(f"  warn: peak audio {peak_db:.1f} dBFS near silence in {audio.name}")
    elif peak_db < PRESENCE_FULL_DB:
        print(f"  note: peak audio {peak_db:.1f} dBFS (presence not fully open) in {audio.name}")

    if not loud:
        # Fall back to the single loudest sample even if below full presence.
        best_t = MIN_STILL_S
        best_db = -120.0
        t = MIN_STILL_S
        while t <= end:
            db = rms_db(mono, sr, t)
            if db > best_db:
                best_db, best_t = db, t
            t += step
        return [round(best_t, 3)]

    # Walk time order, keep ~0.25s spacing among loud frames (cap 24 probes).
    picked: list[float] = []
    last = -999.0
    for _db, t in sorted(loud, key=lambda x: x[1]):
        if t - last >= 0.25:
            picked.append(round(t, 3))
            last = t
        if len(picked) >= 24:
            break
    return picked


def frame_mean(path: Path) -> float:
    from PIL import Image

    im = Image.open(path).convert("L")
    w, h = im.size
    c = im.crop((w // 4, h // 4, 3 * w // 4, 3 * h // 4))
    px = list(c.get_flattened_data()) if hasattr(c, "get_flattened_data") else list(c.getdata())
    return sum(px) / max(len(px), 1)


def pick_still_from_video(mp4: Path, audio: Path, duration: float, out_png: Path) -> float:
    """Grab the brightest decode among loud-audio candidate times."""
    import tempfile

    cands = loud_candidates(audio, duration)
    best_t = cands[0]
    best_mean = -1.0
    with tempfile.TemporaryDirectory(prefix="spectrane-still-") as tmp:
        for t in cands:
            probe = Path(tmp) / f"{t:.3f}.png"
            subprocess.check_call(
                [
                    "ffmpeg",
                    "-y",
                    "-loglevel",
                    "error",
                    "-ss",
                    str(t),
                    "-i",
                    str(mp4),
                    "-frames:v",
                    "1",
                    str(probe),
                ]
            )
            mean = frame_mean(probe)
            if mean > best_mean:
                best_mean = mean
                best_t = t
                probe.replace(out_png)
    if best_mean < 8.0:
        print(f"  warn: brightest loud frame mean={best_mean:.1f} still looks empty")
    return best_t


def main() -> None:
    force = "--force" in sys.argv
    if not BIN.exists():
        subprocess.check_call(["cargo", "build", "--release"], cwd=ROOT)
    if not (AUD / "kick-pulse.wav").exists():
        subprocess.check_call([sys.executable, str(ROOT / "scripts" / "gen_showcase_audio.py")], cwd=ROOT)

    cat = json.loads(CATALOG.read_text(encoding="utf-8"))
    SHOT_DIR.mkdir(parents=True, exist_ok=True)
    VID_DIR.mkdir(parents=True, exist_ok=True)

    for sc in cat["scenes"]:
        slug = sc["slug"]
        out_png = SHOT_DIR / f"{slug}.png"
        out_mp4 = VID_DIR / f"{slug}.mp4"
        if out_png.exists() and out_mp4.exists() and not force:
            print(f"  skip {slug} (exists)")
            continue

        preset = sc.get("preset")
        audio_name = AUDIO_FOR.get(sc["name"], "kick-pulse.wav")
        audio_path = AUD / audio_name

        cmd = [
            str(BIN),
            "render",
            "--audio",
            str(audio_path),
            "--out",
            str(out_mp4),
            "--size",
            "1280x720",
            "--fps",
            "30",
            "--duration",
            str(DUR),
            "--crf",
            "23",
            "--codec",
            "h264",
        ]
        if preset:
            cmd.extend(["--preset", f"presets/{preset}"])
        else:
            cmd.extend(["--scene", str(sc["id"])])

        print(f"→ {sc['id']:02d} {sc['name']} ({audio_name})")
        subprocess.check_call(cmd, cwd=ROOT)
        still_t = pick_still_from_video(out_mp4, audio_path, DUR, out_png)
        print(f"  wrote {out_mp4.relative_to(ROOT)} + still@{still_t:.2f}s → {out_png.relative_to(ROOT)}")

    print(f"scene videos → {VID_DIR}")
    print(f"scene shots  → {SHOT_DIR}")


if __name__ == "__main__":
    main()
