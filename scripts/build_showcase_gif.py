#!/usr/bin/env python3
"""Build README showcase.gif: 2×2 scene grid, 3 banks (12 looks), center Ice-HUD panel + spectrum."""
from __future__ import annotations

import argparse
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
AUD = ROOT / "docs" / "media" / "audio" / "full-mix.wav"
TILE_DIR = ROOT / "docs" / "media" / "videos" / "showcase-tiles"
SHOT = ROOT / "docs" / "media" / "shots"
OUT_GIF = SHOT / "showcase.gif"
BIN = ROOT / "target" / "release" / "spectrane"

# Ice HUD
BG0 = (0x07, 0x09, 0x0C, 240)
BG1 = (0x0C, 0x10, 0x16, 245)
ACCENT = (0x7E, 0xB6, 0xFF, 255)
ICE = (0xC9, 0xD4, 0xE0, 255)
MUTED = (0x7A, 0x87, 0x99, 255)
LINE = (0xC9, 0xD4, 0xE0, 55)
WARN = (0xC9, 0xA8, 0x6A, 255)

TILE_W, TILE_H = 480, 270
BANK_W, BANK_H = TILE_W * 2, TILE_H * 2  # 960×540
DUR = 2.5
FPS_RENDER = 30
FPS_GIF = 10
PANEL_W, PANEL_H = 280, 320

BANKS = [
    [
        ("b1-tl", "01-nebula-silk.ron"),
        ("b1-tr", "09-glitch-signal.ron"),
        ("b1-bl", "10-miami-horizon.ron"),
        ("b1-br", "16-hyper-violet.ron"),
    ],
    [
        ("b2-tl", "25-corrosion-oxide.ron"),
        ("b2-tr", "26-mitosis-pulse.ron"),
        ("b2-bl", "27-mycelium-dark.ron"),
        ("b2-br", "28-capillary-flow.ron"),
    ],
    [
        ("b3-tl", "14-amber-crt.ron"),
        ("b3-tr", "29-spore-drift.ron"),
        ("b3-bl", "30-tissue-veil.ron"),
        ("b3-br", "19-helix-weave.ron"),
    ],
]


def run(cmd: list[str], **kw) -> None:
    print(" ", " ".join(str(c) for c in cmd[:8]), "…" if len(cmd) > 8 else "")
    subprocess.run(cmd, check=True, **kw)


def ensure_binary(force_build: bool) -> None:
    if force_build or not BIN.is_file():
        print("→ cargo build --release")
        run(["cargo", "build", "--release"], cwd=ROOT)


def render_tile(name: str, preset: str, force: bool) -> Path:
    out = TILE_DIR / f"{name}.mp4"
    if out.exists() and not force:
        return out
    preset_path = ROOT / "presets" / preset
    print(f"→ render {name} ({preset})")
    run(
        [
            str(BIN),
            "render",
            "--audio",
            str(AUD),
            "--preset",
            str(preset_path),
            "--out",
            str(out),
            "--size",
            f"{TILE_W}x{TILE_H}",
            "--fps",
            str(FPS_RENDER),
            "--duration",
            str(DUR),
            "--crf",
            "26",
            "--codec",
            "h264",
        ]
    )
    return out


def xstack_bank(bank_idx: int, tiles: list[Path], force: bool) -> Path:
    out = TILE_DIR / f"bank-{bank_idx}.mp4"
    if out.exists() and not force:
        return out
    # TL TR BL BR
    layout = f"0_0|w0_0|0_h0|w0_h0"
    print(f"→ xstack bank {bank_idx}")
    run(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-i",
            str(tiles[0]),
            "-i",
            str(tiles[1]),
            "-i",
            str(tiles[2]),
            "-i",
            str(tiles[3]),
            "-filter_complex",
            f"xstack=inputs=4:layout={layout}:fill=black",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "23",
            str(out),
        ]
    )
    return out


def concat_banks(banks: list[Path], force: bool) -> Path:
    out = TILE_DIR / "master.mp4"
    if out.exists() and not force:
        return out
    lst = TILE_DIR / "concat.txt"
    lst.write_text("".join(f"file '{p.resolve()}'\n" for p in banks), encoding="utf-8")
    print("→ concat banks")
    run(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            str(lst),
            "-c",
            "copy",
            str(out),
        ]
    )
    return out


def load_mono_wav(path: Path) -> tuple[np.ndarray, int]:
    with wave.open(str(path), "rb") as w:
        nch = w.getnchannels()
        sw = w.getsampwidth()
        sr = w.getframerate()
        n = w.getnframes()
        raw = w.readframes(n)
    if sw == 2:
        data = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
    elif sw == 4:
        data = np.frombuffer(raw, dtype=np.int32).astype(np.float32) / 2147483648.0
    else:
        data = np.frombuffer(raw, dtype=np.uint8).astype(np.float32) / 128.0 - 1.0
    if nch > 1:
        data = data.reshape(-1, nch).mean(axis=1)
    return data, sr


def band_energies(chunk: np.ndarray, n_bars: int = 32) -> np.ndarray:
    if chunk.size < 64:
        return np.zeros(n_bars, dtype=np.float32)
    # Hann window
    win = np.hanning(chunk.size).astype(np.float32)
    spec = np.abs(np.fft.rfft(chunk * win))
    spec = np.maximum(spec, 1e-8)
    # Log-ish grouping
    freqs = len(spec)
    edges = np.geomspace(1, max(freqs - 1, 2), n_bars + 1).astype(int)
    edges = np.clip(edges, 0, freqs)
    out = np.zeros(n_bars, dtype=np.float32)
    for i in range(n_bars):
        a, b = edges[i], max(edges[i + 1], edges[i] + 1)
        out[i] = float(np.mean(spec[a:b]))
    # Normalize with soft knee
    peak = float(out.max()) + 1e-8
    out = np.clip(out / peak, 0.0, 1.0)
    out = np.power(out, 0.55)
    return out


def meter_levels(chunk: np.ndarray) -> dict[str, float]:
    if chunk.size == 0:
        return {"peak": 0.0, "bass": 0.0, "mid": 0.0, "high": 0.0}
    peak = float(np.sqrt(np.mean(chunk * chunk)))
    # crude band splits via FFT
    win = np.hanning(chunk.size).astype(np.float32)
    spec = np.abs(np.fft.rfft(chunk * win))
    n = len(spec)
    bass = float(np.mean(spec[1 : max(2, n // 12)]))
    mid = float(np.mean(spec[n // 12 : n // 3]))
    high = float(np.mean(spec[n // 3 :]))
    mx = max(bass, mid, high, 1e-8)
    return {
        "peak": min(1.0, peak * 3.5),
        "bass": min(1.0, (bass / mx) ** 0.7),
        "mid": min(1.0, (mid / mx) ** 0.7),
        "high": min(1.0, (high / mx) ** 0.7),
    }


def font(size: int) -> ImageFont.ImageFont:
    for path in (
        ROOT / "assets" / "fonts" / "JetBrainsMono-Regular.ttf",
        ROOT / "assets" / "fonts" / "Exo2.ttf",
        Path("/System/Library/Fonts/Menlo.ttc"),
        Path("/Library/Fonts/Arial.ttf"),
    ):
        if path.exists():
            try:
                return ImageFont.truetype(str(path), size=size)
            except OSError:
                continue
    return ImageFont.load_default()


def draw_panel(meters: dict[str, float], spectrum: np.ndarray, bank: int, t_label: str) -> Image.Image:
    img = Image.new("RGBA", (PANEL_W, PANEL_H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Panel body with corner ticks
    margin = 2
    d.rectangle([margin, margin, PANEL_W - 1 - margin, PANEL_H - 1 - margin], fill=BG0, outline=LINE, width=1)
    tick = 10
    for x0, y0, dx, dy in (
        (margin, margin, tick, 0),
        (margin, margin, 0, tick),
        (PANEL_W - 1 - margin, margin, -tick, 0),
        (PANEL_W - 1 - margin, margin, 0, tick),
        (margin, PANEL_H - 1 - margin, tick, 0),
        (margin, PANEL_H - 1 - margin, 0, -tick),
        (PANEL_W - 1 - margin, PANEL_H - 1 - margin, -tick, 0),
        (PANEL_W - 1 - margin, PANEL_H - 1 - margin, 0, -tick),
    ):
        d.line([(x0, y0), (x0 + dx, y0 + dy)], fill=ACCENT, width=1)

    f_brand = font(14)
    f_label = font(9)
    f_mono = font(10)
    d.text((14, 12), "SPECTRANE", fill=ACCENT, font=f_brand)
    d.text((14, 30), "CONTROL  ·  LIVE", fill=MUTED, font=f_label)

    # Settings block
    y = 48
    d.rectangle([12, y, PANEL_W - 12, y + 78], fill=BG1, outline=LINE, width=1)
    d.text((18, y + 6), "SETTINGS", fill=MUTED, font=f_label)
    scenes = [
        "Particles·Glitch·Horizon·HyperFold",
        "Corrosion·Mitosis·Mycelium·Capillary",
        "CRT·Spores·Tissue·Helix",
    ]
    rows = [
        ("SCENE", scenes[bank % 3]),
        ("BLOOM", f"{0.55 + 0.15 * meters['mid']:.2f}"),
        ("PRESENCE", f"{meters['peak']:.2f}"),
        ("THEME", ("ember", "violet-jade", "amber-terminal")[bank % 3]),
    ]
    yy = y + 22
    for label, val in rows:
        d.text((18, yy), label, fill=MUTED, font=f_label)
        d.text((78, yy), val, fill=ICE, font=f_mono)
        yy += 14

    # Meters
    y = 138
    d.text((14, y), "LEVELS", fill=MUTED, font=f_label)
    y += 16
    for name, key, col in (
        ("PEAK", "peak", ACCENT),
        ("BASS", "bass", ACCENT),
        ("MID", "mid", ICE),
        ("HIGH", "high", WARN),
    ):
        d.text((14, y), name, fill=MUTED, font=f_label)
        bx0, bx1 = 58, PANEL_W - 16
        d.rectangle([bx0, y + 2, bx1, y + 10], outline=LINE, width=1)
        fill_w = int((bx1 - bx0 - 2) * meters[key])
        if fill_w > 0:
            d.rectangle([bx0 + 1, y + 3, bx0 + 1 + fill_w, y + 9], fill=col)
        y += 16

    # Spectrum
    y += 4
    d.text((14, y), "SPECTRUM", fill=MUTED, font=f_label)
    y += 14
    sx0, sy0 = 14, y
    sx1, sy1 = PANEL_W - 14, PANEL_H - 28
    d.rectangle([sx0, sy0, sx1, sy1], fill=BG1, outline=LINE, width=1)
    n = len(spectrum)
    inner_w = sx1 - sx0 - 4
    inner_h = sy1 - sy0 - 4
    bar_w = max(2, inner_w // n - 1)
    for i, v in enumerate(spectrum):
        h = int(inner_h * float(v))
        x = sx0 + 2 + i * (bar_w + 1)
        if h > 0:
            d.rectangle([x, sy1 - 2 - h, x + bar_w - 1, sy1 - 2], fill=ACCENT)

    d.text((14, PANEL_H - 20), t_label, fill=MUTED, font=f_label)
    return img


def extract_frames(master: Path, work: Path) -> list[Path]:
    work.mkdir(parents=True, exist_ok=True)
    pattern = work / "frame_%04d.png"
    # Clear old
    for p in work.glob("frame_*.png"):
        p.unlink()
    print("→ extract frames @", FPS_GIF, "fps")
    run(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-i",
            str(master),
            "-vf",
            f"fps={FPS_GIF}",
            str(pattern),
        ]
    )
    return sorted(work.glob("frame_*.png"))


def compose_gif(frames: list[Path], samples: np.ndarray, sr: int, force: bool) -> None:
    SHOT.mkdir(parents=True, exist_ok=True)
    composed_dir = TILE_DIR / "gif-frames"
    composed_dir.mkdir(parents=True, exist_ok=True)
    for p in composed_dir.glob("*.png"):
        p.unlink()

    total_dur = DUR * 3
    hop = sr / FPS_GIF
    win = int(sr * 0.05)  # 50 ms analysis window
    px = (BANK_W - PANEL_W) // 2
    py = (BANK_H - PANEL_H) // 2

    print(f"→ compose {len(frames)} overlay frames")
    out_paths: list[Path] = []
    for i, fp in enumerate(frames):
        t = i / FPS_GIF
        bank = min(2, int(t // DUR))
        center = int(t * sr)
        a = max(0, center - win // 2)
        b = min(len(samples), a + win)
        chunk = samples[a:b]
        if chunk.size < win // 2:
            chunk = np.zeros(win, dtype=np.float32)
        meters = meter_levels(chunk)
        spec = band_energies(chunk, 28)
        panel = draw_panel(meters, spec, bank, f"BANK {bank + 1}/3  ·  {t:0.1f}s")

        base = Image.open(fp).convert("RGBA")
        if base.size != (BANK_W, BANK_H):
            base = base.resize((BANK_W, BANK_H), Image.Resampling.LANCZOS)
        # Subtle dim behind panel
        shade = Image.new("RGBA", base.size, (0, 0, 0, 0))
        sd = ImageDraw.Draw(shade)
        sd.rectangle([px - 4, py - 4, px + PANEL_W + 4, py + PANEL_H + 4], fill=(0, 0, 0, 90))
        base = Image.alpha_composite(base, shade)
        base.paste(panel, (px, py), panel)
        out = composed_dir / f"c_{i:04d}.png"
        base.convert("RGB").save(out)
        out_paths.append(out)

    # Palette GIF via ffmpeg
    pal = TILE_DIR / "showcase-palette.png"
    print("→ encode showcase.gif")
    # scale slightly if needed to control size — keep 960 wide
    run(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-framerate",
            str(FPS_GIF),
            "-i",
            str(composed_dir / "c_%04d.png"),
            "-vf",
            "palettegen=max_colors=128:stats_mode=diff",
            str(pal),
        ]
    )
    run(
        [
            "ffmpeg",
            "-y",
            "-loglevel",
            "error",
            "-framerate",
            str(FPS_GIF),
            "-i",
            str(composed_dir / "c_%04d.png"),
            "-i",
            str(pal),
            "-lavfi",
            "paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
            "-loop",
            "0",
            str(OUT_GIF),
        ]
    )
    size_mb = OUT_GIF.stat().st_size / (1024 * 1024)
    print(f"wrote {OUT_GIF} ({size_mb:.2f} MB)")
    if size_mb > 5.0:
        print("size high — re-encoding at 640 width / 8 fps")
        tmp = TILE_DIR / "showcase-scaled.gif"
        run(
            [
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-i",
                str(OUT_GIF),
                "-vf",
                "fps=8,scale=640:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=64:stats_mode=single[p];[s1][p]paletteuse=dither=bayer:bayer_scale=5",
                str(tmp),
            ]
        )
        tmp.replace(OUT_GIF)
        print(f"rewrote {OUT_GIF} ({OUT_GIF.stat().st_size / (1024 * 1024):.2f} MB)")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--force", action="store_true", help="re-render tiles and rebuild everything")
    ap.add_argument("--skip-render", action="store_true", help="reuse existing tile mp4s")
    args = ap.parse_args()

    if not AUD.exists():
        print("missing", AUD, file=sys.stderr)
        print("run: python3 scripts/gen_showcase_audio.py", file=sys.stderr)
        return 1

    TILE_DIR.mkdir(parents=True, exist_ok=True)
    ensure_binary(force_build=False)

    force = args.force
    bank_paths: list[Path] = []
    for bi, bank in enumerate(BANKS):
        tiles: list[Path] = []
        for name, preset in bank:
            if args.skip_render:
                p = TILE_DIR / f"{name}.mp4"
                if not p.exists():
                    print("missing tile", p, file=sys.stderr)
                    return 1
                tiles.append(p)
            else:
                tiles.append(render_tile(name, preset, force))
        bank_paths.append(xstack_bank(bi, tiles, force))

    master = concat_banks(bank_paths, force)
    frames = extract_frames(master, TILE_DIR / "raw-frames")
    samples, sr = load_mono_wav(AUD)
    compose_gif(frames, samples, sr, force)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
