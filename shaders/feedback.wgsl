#include "common.wgsl"

// Must match `FbUniform` in src/scenes/feedback.rs.
struct Fb {
    p: array<vec4<f32>, 4>,
    // x: flow time, y: zoom kick, z: per-frame rotation, w: invert flash
    misc: vec4<f32>,
    // x: per-frame zoom factor, y: per-frame decay, z: per-frame hue drift
    misc2: vec4<f32>,
};

@group(1) @binding(0) var prev_tex: texture_2d<f32>;
@group(1) @binding(1) var unused_tex: texture_2d<f32>;
@group(1) @binding(2) var<uniform> fb: Fb;

fn P(i: u32) -> f32 {
    return fb.p[i / 4u][i % 4u];
}

const FLOW: u32 = 2u;
const FLOW_SCALE: u32 = 3u;
const RING_RADIUS: u32 = 6u;
const RING: u32 = 7u;
const WAVE: u32 = 8u;
const SEGMENTS: u32 = 9u;
const BRIGHTNESS: u32 = 11u;
const SATURATION: u32 = 12u;
const INVERT: u32 = 13u;
const HUE: u32 = 14u;
const INK_WIDTH: u32 = 15u;

fn kaleido(q: vec2<f32>, segments: f32) -> vec2<f32> {
    if (segments < 2.0) {
        return q;
    }
    let k = TAU / segments;
    var a = atan2(q.y, q.x);
    a = a - k * floor(a / k);
    a = abs(a - k * 0.5);
    return length(q) * vec2<f32>(cos(a), sin(a));
}

@fragment
fn fs_feedback(in: FsOut) -> @location(0) vec4<f32> {
    let aspect = vec2<f32>(audio.aspect, 1.0);
    let q = (in.uv - 0.5) * aspect;

    // Where this pixel was last frame: zoom, rotate, then drift along a flow field.
    let kq = kaleido(q, P(SEGMENTS));
    var pq = rot2(fb.misc.z) * kq * fb.misc2.x;
    let fs = P(FLOW_SCALE);
    let t = fb.misc.x;
    let flow = vec2<f32>(noise2(pq * fs + vec2<f32>(t, 0.0)), noise2(pq * fs + vec2<f32>(17.3, -t)));
    pq = pq + flow * P(FLOW) * 0.004;
    // Mirror outside the frame so kaleidoscope folds never pull in black corners.
    let puv = 1.0 - abs(1.0 - fract((pq / aspect + 0.5) * 0.5) * 2.0);
    var prev = textureSampleLevel(prev_tex, linear_clamp, puv, 0.0).rgb;
    // Soft knee keeps the zoom's fixed point from integrating to white.
    prev = prev / (1.0 + 0.12 * luma(prev));
    let pr = presence();
    // Silence drains the feedback buffer toward black.
    let decay = fb.misc2.y * mix(0.82, 1.0, pr);
    prev = hue_rotate(prev, fb.misc2.z) * decay;

    // New ink: a ring whose radius follows the spectrum around its circumference.
    let r = length(kq);
    let a = atan2(kq.y, kq.x) / TAU + 0.5;
    let ang = abs(a * 2.0 - 1.0);
    let s = spectrum(ang, 0.0);
    let sr = P(RING_RADIUS) * (1.0 + s * 0.7);
    let w = 0.0035 * P(INK_WIDTH);
    let ring = exp(-pow((r - sr) / w, 2.0)) * (0.2 + s * 2.5) * P(RING) * pr;

    // The waveform as a bright horizontal trace.
    let wy = 0.5 + wave_at(in.uv.x) * 0.18;
    let wline = exp(-pow((in.uv.y - wy) / (w * 0.8), 2.0)) * P(WAVE) * (0.2 + audio.rms) * pr;

    let hue = P(HUE);
    var ink = spectral(ang * 0.6 + hue + t * 0.03, 0.0) * ring;
    ink = ink + spectral(hue + 0.5 + in.uv.x * 0.3, 0.0) * wline;
    ink = ink + spectral(hue + 0.2, 0.0) * exp(-r * r * 60.0) * audio.onset * 1.5 * P(RING) * pr;

    // Max-compositing bounds ink that stays in place (it cannot integrate frame over frame),
    // while ink that moves with the warp still leaves full-strength trails.
    let out = max(prev, ink) + ink * 0.04;
    return vec4<f32>(min(out, vec3<f32>(8.0)), 1.0);
}

@fragment
fn fs_present(in: FsOut) -> @location(0) vec4<f32> {
    var c = textureSampleLevel(prev_tex, linear_clamp, in.uv, 0.0).rgb * P(BRIGHTNESS) * mix(0.05, 1.0, presence());
    // Inversion is display-only; feeding it back would leave a permanent grey wash.
    c = mix(c, max(vec3<f32>(1.0) - c / (1.0 + c), vec3<f32>(0.0)) * 0.8, fb.misc.w * P(INVERT));
    let l = luma(c);
    return vec4<f32>(max(mix(vec3<f32>(l), c, P(SATURATION)), vec3<f32>(0.0)), 1.0);
}
