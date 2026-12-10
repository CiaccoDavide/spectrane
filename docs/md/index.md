# Spectrane Documentation

**Spectrane** is a native audio-reactive visual engine: live performance, studio timelines, and frame-perfect offline video — built in Rust on `wgpu` (Metal).

## Watch

Hero trailer (Particles · nebula-silk · full synth mix):

![Particles trailer](../media/shots/particles-trailer.png)

<video src="../media/videos/particles-trailer.mp4" controls playsinline poster="../media/shots/particles-trailer.png"></video>

More clips on the [Showcase](showcase.md) page.

## Start here

1. [Getting started](getting-started.md) — install, first live session, first offline render  
2. [Wizard & projects](wizard-and-projects.md) — Performance vs Studio  
3. [Scenes](scenes.md) — all twenty-six look engines  
4. [Audio & modulation](audio-and-modulation.md) — music-aware analysis  

## Product manual

| Chapter | Contents |
|---------|----------|
| [Scene catalog](scenes.md) | All 26 looks — still, settings card, parameter tables |
| [Post FX](transitions-and-post.md#post-fx) | 19 grade & effect knobs |
| [Transitions](transitions-and-post.md#transitions) | 16 `TransitionStyle` variants |
| [ModSource reference](audio-and-modulation.md#modsource-control-labels) | Full Control label list |
| [Presets & themes](presets-and-themes.md) | 30 presets × scene, 12 themes |

Regenerate catalog pages after scene edits:

```bash
python3 scripts/dump_manual_catalog.py
python3 scripts/render_settings_cards.py
python3 scripts/render_manual_scene_shots.py
python3 scripts/build_manual_pages.py
python3 scripts/build_docs_site.py
```

## Product map

| Area | Docs |
|------|------|
| Visual engines | [Scenes](scenes.md), [Transitions & post](transitions-and-post.md) |
| Sound → motion | [Audio & modulation](audio-and-modulation.md) |
| Camera / file video | [Video matte](video-matte.md) |
| Looks library | [Presets & themes](presets-and-themes.md) |
| Capture | [Recording & export](recording-and-export.md) |
| Internals | [Architecture](architecture.md) |
| Keys | [Shortcuts](shortcuts.md) |

## Build docs media

```bash
python3 scripts/gen_showcase_audio.py
./scripts/build_docs_media.sh
python3 scripts/build_manual_pages.py
python3 scripts/build_docs_site.py
```

Open [`../html/index.html`](../html/index.html) for the searchable HTML site.
