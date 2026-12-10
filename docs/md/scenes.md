# Scenes

Twenty-six GPU scenes. Each implements the shared `Scene` trait and reads `AudioUniform` + time.

| # | Name | Feel |
|---|------|------|
| 0 | Particles | Curl-noise particles + onset bursts |
| 1 | Raymarch | KIFS / Mandelbox / Menger SDF worlds |
| 2 | Geometry | Displaced icosphere + spectrogram normals |
| 3 | Feedback | Ping-pong HDR warp / kaleido / spectrum paint |
| 4 | GlitchField | Block scramble, RGB split, datamosh |
| 5 | SynthHorizon | Perspective grid, sun disc, chrome hills |
| 6 | LiminalRooms | Empty fluorescent corridors (presence → dark) |
| 7 | PigmentWash | Watercolour bleed / paper tooth |
| 8 | CelMesh | Soft blobs with cel bands + ink |
| 9 | PhosphorCRT | CRT wave/spectrum, scan roll, barrel |
| 10 | SparseLines | Minimal stroke field; RMS scales density |
| 11 | HyperFold | 4D-projected non-Euclidean folds |
| 12 | Topograph | Spectrum heightfield contour ridges |
| 13 | StainedShatter | Voronoi glass that cracks on onset |
| 14 | HelixWeave | Double helix twisted by flux |
| 15 | RainGlass | Refractive rain from highs |
| 16 | Constellation | Star field with mid-energy links |
| 17 | OrigamiFold | Paper crease planes on beat |
| 18 | PlasmaRibbon | Flowing plasma ribbons |
| 19 | MirrorAbyss | Recursive mirror tunnel |
| 20 | Corrosion | Rust pits / acid veins eating a metal plate |
| 21 | Mitosis | Soft cells pinching and splitting on onset |
| 22 | Mycelium | Branching hyphae network across dark field |
| 23 | Capillary | Vein tree with beat-pulsed flow |
| 24 | SporeField | Floating spores with soft trails / bursts |
| 25 | TissueVeil | Translucent membrane, subsurface scatter |

## Usage

- Live: cycle scenes from Control, keys, or timeline cues.
- Offline: pick a look via preset RON, or `--scene 20` … `25`.
- Transitions: see [Transitions & post](transitions-and-post.md).

## Shots

Screenshots (after `scripts/build_docs_media.sh`):

![Particles / nebula](../media/shots/particles-nebula.png)

![SynthHorizon](../media/shots/synth-horizon.png)

![GlitchField](../media/shots/glitch-field.png)

![HyperFold](../media/shots/hyperfold.png)

![PhosphorCRT](../media/shots/phosphor-crt.png)

![SparseLines](../media/shots/sparse-lines.png)

Full motion clips: [Showcase](showcase.md).
