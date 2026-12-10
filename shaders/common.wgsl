// Shared prelude, included by every scene and post shader.
// Must match `AudioUniform` in src/render/globals.rs.
struct Audio {
    time: f32,
    dt: f32,
    rms: f32,
    bass: f32,
    mid: f32,
    high: f32,
    centroid: f32,
    flux: f32,
    onset: f32,
    beat: f32,
    beat_phase: f32,
    bpm: f32,
    resolution: vec2<f32>,
    frame: f32,
    aspect: f32,
    bands: array<vec4<f32>, 16>,
    wave: array<vec4<f32>, 32>,
    presence: f32,
    beat_confidence: f32,
    half_phase: f32,
    eighth_phase: f32,
    half_beat: f32,
    eighth_beat: f32,
    transient: f32,
    sustain: f32,
    flatness: f32,
    f0_norm: f32,
    voiced: f32,
    key: f32,
    chroma: array<vec4<f32>, 3>,
};

// Must match `ThemeUniform` in src/theme.rs.
struct ThemePalette {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    d: vec4<f32>,
    post_saturation: f32,
    post_contrast: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> audio: Audio;
// x: 128 log-frequency bins (low to high), y: history (0 = newest row, 1 = ~2 s ago).
@group(0) @binding(1) var spectrum_tex: texture_2d<f32>;
@group(0) @binding(2) var linear_clamp: sampler;
@group(0) @binding(3) var<uniform> theme: ThemePalette;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;

fn band(i: u32) -> f32 {
    let j = min(i, 63u);
    return audio.bands[j / 4u][j % 4u];
}

/// Interpolated band value at x in 0..1 (low to high frequencies).
fn band_at(x: f32) -> f32 {
    let p = clamp(x, 0.0, 1.0) * 63.0;
    let i = u32(floor(p));
    return mix(band(i), band(i + 1u), fract(p));
}

fn wave_sample(i: u32) -> f32 {
    let j = min(i, 127u);
    return audio.wave[j / 4u][j % 4u];
}

/// Interpolated waveform at x in 0..1, about -1..1.
fn wave_at(x: f32) -> f32 {
    let p = clamp(x, 0.0, 1.0) * 127.0;
    let i = u32(floor(p));
    return mix(wave_sample(i), wave_sample(i + 1u), fract(p));
}

/// Spectrogram lookup: x = frequency 0..1, age = 0 (now) .. 1 (oldest).
fn spectrum(x: f32, age: f32) -> f32 {
    return textureSampleLevel(spectrum_tex, linear_clamp, vec2<f32>(x, age), 0.0).r;
}

fn chroma(i: u32) -> f32 {
    let j = min(i, 11u);
    return audio.chroma[j / 4u][j % 4u];
}

/// Pitch-class energy at x in 0..1 (wraps the octave).
fn chroma_at(x: f32) -> f32 {
    let p = fract(x) * 12.0;
    let i = u32(floor(p));
    return mix(chroma(i), chroma((i + 1u) % 12u), fract(p));
}

// ---------------------------------------------------------------- fullscreen triangle

struct FsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vi: u32) -> FsOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    var o: FsOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

// ---------------------------------------------------------------- hashing and noise

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn hash11(x: u32) -> f32 {
    return f32(pcg(x)) / 4294967295.0;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)));
    return hash11(q.x * 1597334677u ^ pcg(q.y));
}

/// Two independent hashes of a cell for three PCG rounds (vs four via hash21 twice).
fn hash22(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<u32>(vec2<i32>(floor(p)));
    let a = pcg(q.x * 1597334677u ^ pcg(q.y));
    return vec2<f32>(f32(a), f32(pcg(a))) / 4294967295.0;
}

fn hash3(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(floor(p)));
    return hash11(pcg(q.x) ^ pcg(q.y * 1597334677u) ^ pcg(q.z * 3812015801u));
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash3(i);
    let b = hash3(i + vec3<f32>(1.0, 0.0, 0.0));
    let c = hash3(i + vec3<f32>(0.0, 1.0, 0.0));
    let d = hash3(i + vec3<f32>(1.0, 1.0, 0.0));
    let e = hash3(i + vec3<f32>(0.0, 0.0, 1.0));
    let g = hash3(i + vec3<f32>(1.0, 0.0, 1.0));
    let h = hash3(i + vec3<f32>(0.0, 1.0, 1.0));
    let k = hash3(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(mix(mix(a, b, u.x), mix(c, d, u.x), u.y), mix(mix(e, g, u.x), mix(h, k, u.x), u.y), u.z) * 2.0 - 1.0;
}

fn fbm3(p: vec3<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < octaves; i = i + 1) {
        sum = sum + amp * noise3(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        amp = amp * 0.5;
    }
    return sum;
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 2.0 - 1.0;
}

// ---------------------------------------------------------------- color and transforms

/// Absolute-level presence gate (0 = silence / empty, 1 = full scene).
fn presence() -> f32 {
    return audio.presence;
}

/// Soft presence used for fades that should stay near-black until sound arrives.
fn presence_fade() -> f32 {
    return smoothstep(0.02, 0.25, audio.presence);
}

/// Inigo Quilez cosine palette.
fn palette(t: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    return a + b * cos(TAU * (c * t + d));
}

/// Theme-constrained colour. `hue` is an offset within the active theme, not a free rainbow spin.
fn theme_color(t: f32) -> vec3<f32> {
    return palette(t, theme.a.xyz, theme.b.xyz, theme.c.xyz, theme.d.xyz);
}

/// Compatibility wrapper: scene `hue` params become offsets inside the theme gamut.
fn spectral(t: f32, hue: f32) -> vec3<f32> {
    return theme_color(t + hue);
}

fn hue_rotate(c: vec3<f32>, angle: f32) -> vec3<f32> {
    let k = vec3<f32>(0.57735);
    let ca = cos(angle);
    return c * ca + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - ca);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn rot2(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, s, -s, c);
}
