#!/usr/bin/env python3
"""Generate scene catalog pages + rewrite transitions/post from catalog + blurbs."""
from __future__ import annotations

import json
import re
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "docs" / "manual" / "catalog.json"
BLURBS = ROOT / "docs" / "manual" / "blurbs.yaml"
MD = ROOT / "docs" / "md"
SCENES_DIR = MD / "scenes"


def fmt_num(x: float) -> str:
    if abs(x - round(x)) < 1e-9:
        return str(int(round(x)))
    s = f"{x:.4g}"
    return s


def mod_cell(mods: list[dict]) -> str:
    if not mods:
        return "—"
    parts = []
    for m in mods:
        src = m["source"]
        if m.get("source_arg") is not None:
            src = f"{src}({m['source_arg']})"
        bit = f"{src} ×{fmt_num(m['amount'])}"
        if m.get("curve") and m["curve"] != "Linear":
            bit += f" ({m['curve']})"
        if m.get("smooth_ms"):
            bit += f", {fmt_num(m['smooth_ms'])} ms"
        parts.append(bit)
    return "; ".join(parts)


def load_blurbs() -> dict:
    if BLURBS.exists():
        return yaml.safe_load(BLURBS.read_text(encoding="utf-8")) or {}
    return {}


def scene_overview(sc: dict, blurbs: dict) -> str:
    b = (blurbs.get("scenes") or {}).get(sc["slug"]) or {}
    if b.get("overview"):
        return " ".join(str(b["overview"]).split())
    feel = sc.get("feel") or sc["name"]
    return (
        f"{sc['name']} ({feel}). Audio-reactive GPU look for stage and studio; "
        f"start from hero preset `{sc['preset']}` when available, or `--scene {sc['id']}`."
    )


def scene_tips(sc: dict, blurbs: dict) -> list[str]:
    b = (blurbs.get("scenes") or {}).get(sc["slug"]) or {}
    tips = b.get("tips") or []
    if tips:
        return [str(t).strip() for t in tips]
    # Defaults from first mods
    tips = []
    sources = []
    for p in sc["params"]:
        for m in p.get("mods") or []:
            sources.append(m["source"])
    uniq = []
    for s in sources:
        if s not in uniq:
            uniq.append(s)
    if uniq:
        tips.append(f"Default mods lean on {', '.join(uniq[:4])} — good starting bindings.")
    tips.append("Keep Presence / silence behaviour in mind for empty rooms.")
    if sc.get("preset"):
        tips.append(f"Hero preset: `presets/{sc['preset']}`.")
    return tips[:3]


def write_scene_page(sc: dict, blurbs: dict) -> None:
    slug = sc["slug"]
    tips = scene_tips(sc, blurbs)
    lines = [
        f"# {sc['name']}",
        "",
        f"Scene **{sc['id']}** · `{sc['module']}.rs`",
        "",
        "## Overview",
        "",
        scene_overview(sc, blurbs),
        "",
        "## Visual",
        "",
        "Demo clip (audio above the silence / presence gate) and a still from the same pass:",
        "",
        f'<video controls playsinline loop muted poster="../../media/shots/scenes/{slug}.png" '
        f'src="../../media/videos/scenes/{slug}.mp4"></video>',
        "",
        f"![{sc['name']}](../../media/shots/scenes/{slug}.png)",
        "",
        "## Settings",
        "",
        f"![Settings · {sc['name']}](../../media/shots/settings/{slug}.png)",
        "",
        "## Parameters",
        "",
        "| Parameter | Default | Min | Max | Default modulation |",
        "|-----------|---------|-----|-----|--------------------|",
    ]
    for p in sc["params"]:
        lines.append(
            f"| {p['name']} | {fmt_num(p['default'])} | {fmt_num(p['min'])} | "
            f"{fmt_num(p['max'])} | {mod_cell(p.get('mods') or [])} |"
        )
    lines += ["", "## Tips", ""]
    for t in tips:
        lines.append(f"- {t}")
    lines += [
        "",
        "---",
        "",
        f"[← Scene catalog](../scenes.md) · [Transitions & post](../transitions-and-post.md)",
        "",
    ]
    SCENES_DIR.mkdir(parents=True, exist_ok=True)
    path = SCENES_DIR / f"{slug}.md"
    path.write_text("\n".join(lines), encoding="utf-8")
    print(f"  {path.relative_to(ROOT)}")


def write_scenes_index(cat: dict, blurbs: dict) -> None:
    lines = [
        "# Scenes",
        "",
        "Twenty-six GPU scenes. Each implements the shared `Scene` trait and reads "
        "`AudioUniform` + time. Open a page for the demo video, hero still (grabbed while "
        "audio is above the silence / presence gate), settings card, and full parameter table.",
        "",
        "## Catalog",
        "",
        "| # | Scene | Feel | Manual |",
        "|---|-------|------|--------|",
    ]
    for sc in cat["scenes"]:
        lines.append(
            f"| {sc['id']} | [{sc['name']}](scenes/{sc['slug']}.md) | {sc.get('feel', '')} | "
            f"[Open](scenes/{sc['slug']}.md) |"
        )
    lines += [
        "",
        "## Gallery",
        "",
    ]
    for sc in cat["scenes"]:
        slug = sc["slug"]
        lines += [
            f"### [{sc['name']}](scenes/{slug}.md)",
            "",
            f"{sc.get('feel', '')}",
            "",
            f'<video controls playsinline loop muted poster="../media/shots/scenes/{slug}.png" '
            f'src="../media/videos/scenes/{slug}.mp4"></video>',
            "",
            f"![{sc['name']}](../media/shots/scenes/{slug}.png)",
            "",
        ]
    lines += [
        "## Usage",
        "",
        "- Live: cycle scenes from Control, keys, or timeline cues.",
        "- Offline: pick a look via preset RON, or `--scene 0` … `25`.",
        "- Transitions & grade: [Transitions & post](transitions-and-post.md).",
        "",
        "Curated longer clips: [Showcase](showcase.md).",
        "",
    ]
    (MD / "scenes.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"  docs/md/scenes.md")


def write_transitions_post(cat: dict, blurbs: dict) -> None:
    post_b = blurbs.get("post") or {}
    tr_b = blurbs.get("transitions") or {}
    overview_post = " ".join(str(post_b.get("overview") or (
        "Post FX run after mix. Nineteen knobs cover grade, bloom, and stylistic overlays."
    )).split())
    overview_tr = " ".join(str(tr_b.get("overview") or (
        "Sixteen TransitionStyle variants drive scene crossfades."
    )).split())

    lines = [
        "# Transitions & post",
        "",
        "## Post FX",
        "",
        overview_post,
        "",
        "![Post FX settings](../media/shots/settings/post.png)",
        "",
        "| Control | Default | Min | Max | What it does |",
        "|---------|---------|-----|-----|--------------|",
    ]
    for p in cat["post"]:
        lines.append(
            f"| {p['label']} | {fmt_num(p['default'])} | {fmt_num(p['min'])} | "
            f"{fmt_num(p['max'])} | {p.get('blurb', '')} |"
        )
    tips_post = post_b.get("tips") or []
    if tips_post:
        lines += ["", "### Post tips", ""]
        for t in tips_post:
            lines.append(f"- {t}")

    lines += [
        "",
        "## Transitions",
        "",
        overview_tr,
        "",
        "![Transition styles](../media/shots/settings/transitions.png)",
        "",
        "| # | Style | Control label | Character |",
        "|---|-------|---------------|-----------|",
    ]
    for t in cat["transitions"]:
        extra = tr_b.get(t["name"]) or {}
        char = " ".join(str(extra.get("overview") or t.get("blurb", "")).split())
        lines.append(f"| {t['id']} | `{t['name']}` | {t['label']} | {char} |")

    tips_tr = tr_b.get("tips") or []
    if tips_tr:
        lines += ["", "### Transition tips", ""]
        for t in tips_tr:
            lines.append(f"- {t}")

    lines += [
        "",
        "## Tips",
        "",
        "- Heavy glitch post + GlitchField scene = stacked digital look; dial one down for clarity.",
        "- Drive cues from the **Timeline** panel; duration and style are per cue.",
        "- Themes layer colour without rewriting post knobs — see [Presets & themes](presets-and-themes.md).",
        "",
    ]
    (MD / "transitions-and-post.md").write_text("\n".join(lines), encoding="utf-8")
    print("  docs/md/transitions-and-post.md")


def main() -> None:
    cat = json.loads(CATALOG.read_text(encoding="utf-8"))
    blurbs = load_blurbs()
    write_scenes_index(cat, blurbs)
    for sc in cat["scenes"]:
        write_scene_page(sc, blurbs)
    write_transitions_post(cat, blurbs)
    print("manual pages ready")


if __name__ == "__main__":
    main()
