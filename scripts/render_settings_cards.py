#!/usr/bin/env python3
"""Render Ice-HUD settings cards for each scene (+ post FX card) from catalog.json."""
from __future__ import annotations

import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "docs" / "manual" / "catalog.json"
OUT_DIR = ROOT / "docs" / "media" / "shots" / "settings"

BG0 = (0x07, 0x09, 0x0C, 255)
BG1 = (0x0C, 0x10, 0x16, 255)
ACCENT = (0x7E, 0xB6, 0xFF, 255)
ICE = (0xC9, 0xD4, 0xE0, 255)
MUTED = (0x7A, 0x87, 0x99, 255)
LINE = (0xC9, 0xD4, 0xE0, 60)
WARN = (0xC9, 0xA8, 0x6A, 255)


def font(size: int) -> ImageFont.ImageFont:
    for path in (
        ROOT / "assets" / "fonts" / "JetBrainsMono-Regular.ttf",
        ROOT / "assets" / "fonts" / "Exo2.ttf",
        Path("/System/Library/Fonts/Menlo.ttc"),
    ):
        if path.exists():
            try:
                return ImageFont.truetype(str(path), size=size)
            except OSError:
                continue
    return ImageFont.load_default()


def draw_card(title: str, subtitle: str, rows: list[tuple[str, str, str]]) -> Image.Image:
    """rows: (name, range_text, mod_text)"""
    pad = 16
    row_h = 22
    header_h = 56
    w = 720
    h = header_h + pad + len(rows) * row_h + pad + 8
    img = Image.new("RGBA", (w, h), BG0)
    d = ImageDraw.Draw(img)
    d.rectangle([1, 1, w - 2, h - 2], outline=LINE, width=1)
    # corner ticks
    t = 12
    for x0, y0, dx, dy in (
        (1, 1, t, 0), (1, 1, 0, t),
        (w - 2, 1, -t, 0), (w - 2, 1, 0, t),
        (1, h - 2, t, 0), (1, h - 2, 0, -t),
        (w - 2, h - 2, -t, 0), (w - 2, h - 2, 0, -t),
    ):
        d.line([(x0, y0), (x0 + dx, y0 + dy)], fill=ACCENT, width=1)

    fb, fl, fm = font(15), font(10), font(11)
    d.text((pad, 12), title, fill=ACCENT, font=fb)
    d.text((pad, 34), subtitle, fill=MUTED, font=fl)

    y = header_h
    d.line([(pad, y - 6), (w - pad, y - 6)], fill=LINE, width=1)
    for name, rng, mod in rows:
        d.text((pad, y), name.upper(), fill=ICE, font=fm)
        d.text((220, y), rng, fill=MUTED, font=fm)
        if mod:
            d.text((420, y), mod, fill=WARN, font=fl)
        y += row_h
    return img


def main() -> None:
    cat = json.loads(CATALOG.read_text(encoding="utf-8"))
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    for sc in cat["scenes"]:
        rows = []
        for p in sc["params"]:
            rng = f"{p['default']:g}  [{p['min']:g} … {p['max']:g}]"
            mods = []
            for m in p.get("mods") or []:
                src = m["source"]
                if m.get("source_arg") is not None:
                    src = f"{src}({m['source_arg']})"
                mods.append(f"MOD {src} ×{m['amount']:g}")
            rows.append((p["name"], rng, " · ".join(mods)))
        img = draw_card(
            f"SPECTRANE · {sc['name']}",
            f"PARAMETERS  ·  SCENE {sc['id']:02d}  ·  {len(rows)} CONTROLS",
            rows,
        )
        out = OUT_DIR / f"{sc['slug']}.png"
        img.convert("RGB").save(out)
        print(" ", out.name)

    # Post card
    rows = []
    for p in cat["post"]:
        rows.append((p["label"], f"{p['default']:g}  [{p['min']:g} … {p['max']:g}]", ""))
    img = draw_card("SPECTRANE · POST FX", f"GRADE & EFFECTS  ·  {len(rows)} CONTROLS", rows)
    img.convert("RGB").save(OUT_DIR / "post.png")
    print("  post.png")

    # Transitions card (list)
    rows = [(t["label"], t["name"], f"id {t['id']}") for t in cat["transitions"]]
    img = draw_card("SPECTRANE · TRANSITIONS", f"{len(rows)} STYLES", rows)
    img.convert("RGB").save(OUT_DIR / "transitions.png")
    print("  transitions.png")
    print(f"wrote cards → {OUT_DIR}")


if __name__ == "__main__":
    main()
