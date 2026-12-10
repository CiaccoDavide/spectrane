#!/usr/bin/env python3
"""Parse Spectrane scene Rust sources into docs/manual/catalog.json."""
from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCENES_DIR = ROOT / "src" / "scenes"
MOD_RS = SCENES_DIR / "mod.rs"
OUT = ROOT / "docs" / "manual" / "catalog.json"

# Order matches create_scenes() — kept explicit for stable ids.
SCENE_ORDER = [
    ("particles", "Particles"),
    ("raymarch", "Raymarch"),
    ("geometry", "Geometry"),
    ("feedback", "Feedback"),
    ("glitch_field", "GlitchField"),
    ("synth_horizon", "SynthHorizon"),
    ("liminal_rooms", "LiminalRooms"),
    ("pigment_wash", "PigmentWash"),
    ("cel_mesh", "CelMesh"),
    ("phosphor_crt", "PhosphorCRT"),
    ("sparse_lines", "SparseLines"),
    ("hyper_fold", "HyperFold"),
    ("topograph", "Topograph"),
    ("stained_shatter", "StainedShatter"),
    ("helix_weave", "HelixWeave"),
    ("rain_glass", "RainGlass"),
    ("constellation", "Constellation"),
    ("origami_fold", "OrigamiFold"),
    ("plasma_ribbon", "PlasmaRibbon"),
    ("mirror_abyss", "MirrorAbyss"),
    ("corrosion", "Corrosion"),
    ("mitosis", "Mitosis"),
    ("mycelium", "Mycelium"),
    ("capillary", "Capillary"),
    ("spore_field", "SporeField"),
    ("tissue_veil", "TissueVeil"),
]

# Hero preset when available (for offline shots).
PRESET_FOR_SCENE = {
    "Particles": "01-nebula-silk.ron",
    "Raymarch": "02-mandelbox-pulse.ron",
    "Geometry": "05-autopilot-set.ron",
    "Feedback": "04-kaleido-ink.ron",
    "GlitchField": "09-glitch-signal.ron",
    "SynthHorizon": "10-miami-horizon.ron",
    "LiminalRooms": "11-liminal-mono.ron",
    "PigmentWash": "12-pigment-paper.ron",
    "CelMesh": "13-cel-sunset.ron",
    "PhosphorCRT": "14-amber-crt.ron",
    "SparseLines": "15-sparse-steel.ron",
    "HyperFold": "16-hyper-violet.ron",
    "Topograph": "17-topo-ridge.ron",
    "StainedShatter": "18-stained-pulse.ron",
    "HelixWeave": "19-helix-weave.ron",
    "RainGlass": "20-rain-glass.ron",
    "Constellation": "21-constellation-night.ron",
    "OrigamiFold": "22-origami-open.ron",
    "PlasmaRibbon": "23-plasma-flow.ron",
    "MirrorAbyss": "24-mirror-abyss.ron",
    "Corrosion": "25-corrosion-oxide.ron",
    "Mitosis": "26-mitosis-pulse.ron",
    "Mycelium": "27-mycelium-dark.ron",
    "Capillary": "28-capillary-flow.ron",
    "SporeField": "29-spore-drift.ron",
    "TissueVeil": "30-tissue-veil.ron",
}

FEEL = {
    "Particles": "Curl-noise particles + onset bursts",
    "Raymarch": "KIFS / Mandelbox / Menger SDF worlds",
    "Geometry": "Displaced icosphere + spectrogram normals",
    "Feedback": "Ping-pong HDR warp / kaleido / spectrum paint",
    "GlitchField": "Block scramble, RGB split, datamosh",
    "SynthHorizon": "Perspective grid, sun disc, chrome hills",
    "LiminalRooms": "Empty fluorescent corridors (presence → dark)",
    "PigmentWash": "Watercolour bleed / paper tooth",
    "CelMesh": "Soft blobs with cel bands + ink",
    "PhosphorCRT": "CRT wave/spectrum, scan roll, barrel",
    "SparseLines": "Minimal stroke field; RMS scales density",
    "HyperFold": "4D-projected non-Euclidean folds",
    "Topograph": "Spectrum heightfield contour ridges",
    "StainedShatter": "Voronoi glass that cracks on onset",
    "HelixWeave": "Double helix twisted by flux",
    "RainGlass": "Refractive rain from highs",
    "Constellation": "Star field with mid-energy links",
    "OrigamiFold": "Paper crease planes on beat",
    "PlasmaRibbon": "Flowing plasma ribbons",
    "MirrorAbyss": "Recursive mirror tunnel",
    "Corrosion": "Rust pits / acid veins eating a metal plate",
    "Mitosis": "Soft cells pinching and splitting on onset",
    "Mycelium": "Branching hyphae network across dark field",
    "Capillary": "Vein tree with beat-pulsed flow",
    "SporeField": "Floating spores with soft trails / bursts",
    "TissueVeil": "Translucent membrane, subsurface scatter",
}

# Mirrors src/render/post.rs + control_panel ranges (docs/manual source).
POST_KNOBS = [
    {"name": "exposure", "label": "exposure", "default": 1.0, "min": 0.1, "max": 4.0, "blurb": "Overall output exposure after tonemap."},
    {"name": "contrast", "label": "contrast", "default": 0.25, "min": 0.0, "max": 1.0, "blurb": "Midtone contrast pivot."},
    {"name": "bloom", "label": "bloom", "default": 0.9, "min": 0.0, "max": 3.0, "blurb": "HDR bloom mix after the mip pyramid."},
    {"name": "saturation", "label": "saturation", "default": 1.1, "min": 0.0, "max": 2.0, "blurb": "Colour saturation after grade."},
    {"name": "threshold", "label": "bloom threshold", "default": 0.8, "min": 0.0, "max": 4.0, "blurb": "Luma threshold that feeds bloom."},
    {"name": "chroma", "label": "chromatic", "default": 0.6, "min": 0.0, "max": 3.0, "blurb": "Beat-linked chromatic aberration."},
    {"name": "knee", "label": "bloom knee", "default": 0.6, "min": 0.0, "max": 1.0, "blurb": "Soft knee around the bloom threshold."},
    {"name": "vignette", "label": "vignette", "default": 0.5, "min": 0.0, "max": 1.5, "blurb": "Edge darkening."},
    {"name": "bloom_radius", "label": "bloom radius", "default": 1.0, "min": 0.2, "max": 2.0, "blurb": "Bloom filter spread."},
    {"name": "grain", "label": "grain", "default": 0.2, "min": 0.0, "max": 1.5, "blurb": "Film grain overlay."},
    {"name": "beat_flash", "label": "beat flash", "default": 0.15, "min": 0.0, "max": 1.0, "blurb": "Exposure kick on tracked beats."},
    {"name": "glitch", "label": "glitch", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Block RGB offsets and row tear (also reacts to flux)."},
    {"name": "scanlines", "label": "scanlines", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "CRT horizontal scanlines."},
    {"name": "posterize", "label": "posterize", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Colour banding amount."},
    {"name": "rgb_split", "label": "rgb split", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Static RGB channel separation."},
    {"name": "kaleidoscope", "label": "kaleidoscope", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Segmented kaleidoscope fold."},
    {"name": "edge_ink", "label": "edge ink", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Sobel ink outline mix."},
    {"name": "swirl", "label": "swirl", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Radial swirl warp around centre."},
    {"name": "frost", "label": "frost", "default": 0.0, "min": 0.0, "max": 1.0, "blurb": "Soft frost / diffusion haze."},
]

TRANSITIONS = [
    {"id": 0, "name": "Crossfade", "label": "Crossfade", "blurb": "Smooth linear blend between scenes."},
    {"id": 1, "name": "Dissolve", "label": "Noise dissolve", "blurb": "FBM noise edge with spectral glow."},
    {"id": 2, "name": "Radial", "label": "Spectral radial", "blurb": "Radial wipe with spectrum ripple."},
    {"id": 3, "name": "LumaKey", "label": "Luma key", "blurb": "Luma of scene A reveals scene B."},
    {"id": 4, "name": "GlitchSlice", "label": "Glitch slice", "blurb": "Horizontal band offsets and RGB tear."},
    {"id": 5, "name": "LightLeak", "label": "Light leak", "blurb": "Warm side wipe with light-leak flare."},
    {"id": 6, "name": "Pixelate", "label": "Pixelate", "blurb": "Resolution crush then reveal."},
    {"id": 7, "name": "ZoomBlur", "label": "Zoom blur", "blurb": "Radial zoom-blur dissolve."},
    {"id": 8, "name": "Iris", "label": "Iris", "blurb": "Circular iris wipe."},
    {"id": 9, "name": "ChromaSwipe", "label": "Chroma swipe", "blurb": "Staggered R/G/B channel wipe."},
    {"id": 10, "name": "SpiralWipe", "label": "Spiral wipe", "blurb": "Angle + radius spiral reveal."},
    {"id": 11, "name": "MirrorFlip", "label": "Mirror flip", "blurb": "Hinged horizontal mirror flip."},
    {"id": 12, "name": "BurnAway", "label": "Burn away", "blurb": "Ember noise eats A into B."},
    {"id": 13, "name": "WaveRipple", "label": "Wave ripple", "blurb": "Concentric wave dissolve."},
    {"id": 14, "name": "DiamondTile", "label": "Diamond tile", "blurb": "Delayed diamond grid flip."},
    {"id": 15, "name": "FilmStrip", "label": "Film strip", "blurb": "Vertical frame slide with film bars."},
]

MOD_SOURCES = [
    {"name": "Rms", "label": "RMS", "blurb": "Overall loudness."},
    {"name": "Bass", "label": "Bass", "blurb": "Low-band energy."},
    {"name": "Mid", "label": "Mid", "blurb": "Mid-band energy."},
    {"name": "High", "label": "High", "blurb": "High-band energy."},
    {"name": "Centroid", "label": "Brightness", "blurb": "Spectral centroid (dark ↔ bright)."},
    {"name": "Flux", "label": "Flux", "blurb": "Frame-to-frame spectral change."},
    {"name": "Onset", "label": "Onset", "blurb": "Transient / note-onset impulse."},
    {"name": "Beat", "label": "Beat", "blurb": "Tracked beat impulse."},
    {"name": "BeatPhase", "label": "Beat phase", "blurb": "Sawtooth 0..1 across each beat."},
    {"name": "BeatSine", "label": "Beat sine", "blurb": "Smooth sine locked to the beat."},
    {"name": "BarPhase", "label": "Bar phase", "blurb": "Sawtooth across a 4-beat bar."},
    {"name": "BeatRandom", "label": "Beat random", "blurb": "New random 0..1 each beat."},
    {"name": "BeatConfidence", "label": "Beat conf", "blurb": "Tempo tracker confidence."},
    {"name": "HalfPhase", "label": "Half phase", "blurb": "Sawtooth across a half beat."},
    {"name": "EighthPhase", "label": "Eighth phase", "blurb": "Sawtooth across an eighth note."},
    {"name": "HalfBeat", "label": "Half beat", "blurb": "Impulse on every half beat."},
    {"name": "EighthBeat", "label": "Eighth beat", "blurb": "Impulse on every eighth."},
    {"name": "Transient", "label": "Transient", "blurb": "Attack / hit energy."},
    {"name": "Sustain", "label": "Sustain", "blurb": "Pad / drone energy when flux is low."},
    {"name": "Flatness", "label": "Flatness", "blurb": "0 = tonal, 1 = noise-like."},
    {"name": "Pitch", "label": "Pitch", "blurb": "Log-mapped F0 (gate with Voiced)."},
    {"name": "Voiced", "label": "Voiced", "blurb": "Pitch periodicity confidence."},
    {"name": "Key", "label": "Key", "blurb": "Dominant pitch class 0..1."},
    {"name": "LfoSlow", "label": "LFO slow", "blurb": "Slow sine ~0.05 Hz."},
    {"name": "LfoFast", "label": "LFO fast", "blurb": "Faster sine ~0.5 Hz."},
    {"name": "Presence", "label": "Presence", "blurb": "Absolute-level presence gate (silence → dark)."},
    {"name": "Band", "label": "Band N", "blurb": "A single analysis band (0..63)."},
    {"name": "Chroma", "label": "Chroma X", "blurb": "A single chroma bin (C..B)."},
]


def slugify(name: str) -> str:
    s = re.sub(r"([a-z])([A-Z])", r"\1-\2", name)
    return s.lower().replace("_", "-")


def parse_params(src: str) -> list[dict]:
    """Walk ParamSet builder chain; attach modulates to the preceding .add."""
    # Find the ParamSet::new() ... block roughly
    m = re.search(r"ParamSet::new\(\)(?P<body>.*?);", src, re.S)
    if not m:
        return []
    body = m.group("body")
    params: list[dict] = []
    # Split on .add( or .add_int(
    parts = re.split(r"\.(add_int|add)\(", body)
    # parts[0] empty-ish, then pairs (kind, args...)
    i = 1
    while i < len(parts) - 1:
        kind = parts[i]
        args_and_rest = parts[i + 1]
        # args until matching close for this call — take until first ).modulate or ).add or end
        # Simpler: first line-ish args: "name", def, min, max)
        am = re.match(
            r'\s*"([^"]+)"\s*,\s*([-\d.]+)\s*,\s*([-\d.]+)\s*,\s*([-\d.]+)\s*\)(?P<tail>.*)',
            args_and_rest,
            re.S,
        )
        if not am:
            i += 2
            continue
        name, default, mn, mx = am.group(1), float(am.group(2)), float(am.group(3)), float(am.group(4))
        tail = am.group("tail")
        cut = re.search(r"\.(add_int|add)\(", tail)
        region = tail[: cut.start()] if cut else tail
        mods = []
        for mm in re.finditer(
            r"\.modulate\(\s*ModSlot::new\(\s*ModSource::(\w+)(?:\((\d+)\))?\s*,\s*([-\d.]+)\s*\)"
            r"(?:\.curve\(Curve::(\w+)\))?"
            r"(?:\.smooth\(([-\d.]+)\))?",
            region,
        ):
            mods.append(
                {
                    "source": mm.group(1),
                    "source_arg": int(mm.group(2)) if mm.group(2) else None,
                    "amount": float(mm.group(3)),
                    "curve": mm.group(4) or "Linear",
                    "smooth_ms": float(mm.group(5)) if mm.group(5) else 0.0,
                }
            )
        params.append(
            {
                "name": name,
                "default": default,
                "min": mn,
                "max": mx,
                "integer": kind == "add_int",
                "mods": mods,
            }
        )
        i += 2
    return params


def main() -> None:
    scenes = []
    for idx, (module, expected_name) in enumerate(SCENE_ORDER):
        path = SCENES_DIR / f"{module}.rs"
        text = path.read_text(encoding="utf-8")
        nm = re.search(r'fn name\(&self\) -> &\'static str \{\s*"([^"]+)"', text)
        name = nm.group(1) if nm else expected_name
        slug = slugify(name)
        params = parse_params(text)
        scenes.append(
            {
                "id": idx,
                "module": module,
                "name": name,
                "slug": slug,
                "feel": FEEL.get(name, ""),
                "preset": PRESET_FOR_SCENE.get(name),
                "params": params,
            }
        )
        print(f"  {idx:2d} {name:16s} {len(params):2d} params → {slug}")

    catalog = {
        "scenes": scenes,
        "post": POST_KNOBS,
        "transitions": TRANSITIONS,
        "mod_sources": MOD_SOURCES,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(catalog, indent=2), encoding="utf-8")
    print(f"wrote {OUT} ({len(scenes)} scenes, {sum(len(s['params']) for s in scenes)} params)")


if __name__ == "__main__":
    main()
