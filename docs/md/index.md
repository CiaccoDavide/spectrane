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
python3 scripts/build_docs_site.py
```

Open [`../html/index.html`](../html/index.html) for the searchable HTML site.
