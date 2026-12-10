#include "common.wgsl"

// Must match `GeoUniform` in src/scenes/geometry.rs.
struct Geo {
    p: array<vec4<f32>, 4>,
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    // x: spin angle, y: noise time, z: tilt
    misc: vec4<f32>,
};
@group(1) @binding(0) var<uniform> geo: Geo;

fn P(i: u32) -> f32 {
    return geo.p[i / 4u][i % 4u];
}

const ROT_SPEED: u32 = 0u;
const NOISE_AMOUNT: u32 = 1u;
const NOISE_FREQ: u32 = 2u;
const SPECTRUM_AMOUNT: u32 = 4u;
const SCALE: u32 = 5u;
const HUE: u32 = 6u;
const IRIDESCENCE: u32 = 7u;
const EMISSION: u32 = 8u;
const FRESNEL_POWER: u32 = 9u;
const AURA: u32 = 10u;
const FACETS: u32 = 13u;
const TWIST: u32 = 14u;
const BG_GLOW: u32 = 15u;

fn model(v: vec3<f32>) -> vec3<f32> {
    let a = geo.misc.x;
    let t = geo.misc.z;
    let y = vec3<f32>(cos(a) * v.x + sin(a) * v.z, v.y, -sin(a) * v.x + cos(a) * v.z);
    return vec3<f32>(y.x, cos(t) * y.y - sin(t) * y.z, sin(t) * y.y + cos(t) * y.z);
}

/// Radial displacement: noise plus the spectrogram wrapped around the sphere.
/// Latitude picks the frequency (equator = bass, poles = highs), longitude picks the history.
fn displace(n: vec3<f32>) -> f32 {
    let pr = presence();
    var d = fbm3(n * P(NOISE_FREQ) + vec3<f32>(0.0, geo.misc.y, geo.misc.y * 0.3), 4) * P(NOISE_AMOUNT) * pr;
    let lat = acos(clamp(n.y, -1.0, 1.0)) / PI;
    let freq = abs(lat - 0.5) * 2.0;
    let lon = atan2(n.z, n.x) / TAU + 0.5;
    let age = abs(lon * 2.0 - 1.0) * 0.35;
    d = d + spectrum(freq, age) * P(SPECTRUM_AMOUNT) * pr;
    return d;
}

fn surface(n: vec3<f32>) -> vec3<f32> {
    let tw = P(TWIST) * n.y * (1.0 + audio.bass);
    let r = rot2(tw) * n.xz;
    let q = vec3<f32>(r.x, n.y, r.y);
    return q * (1.0 + displace(n)) * P(SCALE);
}

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) disp: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> VOut {
    let n = normalize(pos);
    let p = surface(n);
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.99);
    let t = normalize(cross(n, up));
    let b = cross(n, t);
    let e = 0.01;
    let p1 = surface(normalize(n + t * e));
    let p2 = surface(normalize(n + b * e));
    var nrm = normalize(cross(p1 - p, p2 - p));
    nrm = select(nrm, -nrm, dot(nrm, n) < 0.0);
    var o: VOut;
    o.world = model(p);
    o.normal = model(nrm);
    o.disp = length(p) / max(P(SCALE), 0.01) - 1.0;
    o.clip = geo.view_proj * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    var nrm = normalize(in.normal);
    let flat_n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    nrm = normalize(mix(nrm, flat_n * sign(dot(flat_n, nrm) + 1e-4), P(FACETS)));
    let v = normalize(geo.eye.xyz - in.world);
    let ndv = clamp(dot(nrm, v), 0.0, 1.0);
    let fres = pow(1.0 - ndv, P(FRESNEL_POWER));

    let pr = presence();
    // Thin-film style iridescence: hue follows view angle and displacement.
    let film = spectral(ndv * 1.6 + in.disp * 2.5 + P(HUE), audio.time * 0.02);
    let base = spectral(in.disp * 1.5 + P(HUE) + 0.5, 0.0) * 0.12;

    let l = normalize(vec3<f32>(0.6, 0.8, 0.4));
    let diff = max(dot(nrm, l), 0.0) * 0.6 + 0.08;
    let h = normalize(l + v);
    let spec = pow(max(dot(nrm, h), 0.0), 80.0) * 1.2;
    var c = base * diff + film * fres * P(IRIDESCENCE) * 1.3 + film * 0.06 + vec3<f32>(spec * 0.7);
    c = c * mix(0.06, 1.0, pr);

    // Glowing contour lines flowing across the displacement field.
    let w = fract(in.disp * 10.0 - audio.time * 0.4);
    let lines = smoothstep(0.05, 0.0, abs(w - 0.5) - 0.45);
    c = c + film * lines * P(EMISSION) * (0.12 + audio.high * 1.1) * pr;
    return vec4<f32>(c, 1.0);
}

// Outer shell drawn additively for a fresnel halo.
@vertex
fn vs_aura(@location(0) pos: vec3<f32>) -> VOut {
    let n = normalize(pos);
    let p = n * P(SCALE) * (1.12 + 0.6 * P(NOISE_AMOUNT) + audio.bass * 0.15);
    var o: VOut;
    o.world = model(p);
    o.normal = model(n);
    o.disp = 0.0;
    o.clip = geo.view_proj * vec4<f32>(o.world, 1.0);
    return o;
}

@fragment
fn fs_aura(in: VOut) -> @location(0) vec4<f32> {
    let v = normalize(geo.eye.xyz - in.world);
    let ndv = clamp(dot(normalize(in.normal), v), 0.0, 1.0);
    let rim = pow(1.0 - ndv, 3.0) * smoothstep(0.0, 0.15, ndv);
    let c = spectral(P(HUE) + 0.15 + ndv * 0.3, audio.time * 0.05) * rim * P(AURA) * presence();
    return vec4<f32>(c, 1.0);
}

// Polar spectrogram behind the sphere: angle = frequency, radius = time.
@fragment
fn fs_background(in: FsOut) -> @location(0) vec4<f32> {
    let d = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let r = length(d);
    let ang = abs(atan2(d.y, d.x)) / PI;
    let s = spectrum(ang, clamp(r * 1.1, 0.0, 1.0));
    let pr = presence();
    var c = vec3<f32>(0.006, 0.008, 0.016) * (1.0 - r) * mix(0.2, 1.0, pr);
    c = c + spectral(ang * 0.5 + P(HUE), 0.0) * s * s * 0.25 * P(BG_GLOW) * smoothstep(0.05, 0.4, r) * pr;
    let cell = floor(in.uv * audio.resolution / 3.0);
    let star = step(0.9985, hash21(cell)) * (0.3 + audio.high) * pr;
    return vec4<f32>(c + vec3<f32>(star * 0.6), 1.0);
}
