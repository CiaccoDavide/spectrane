#include "common.wgsl"

// Must match `RayUniform` in src/scenes/raymarch.rs.
struct Ray {
    p: array<vec4<f32>, 4>,
    cam_pos: vec4<f32>,
    cam_fwd: vec4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    // x: morph time, y: focal length
    misc: vec4<f32>,
};
@group(1) @binding(0) var<uniform> ray: Ray;

fn P(i: u32) -> f32 {
    return ray.p[i / 4u][i % 4u];
}

const FOLD_A: u32 = 0u;
const FOLD_B: u32 = 1u;
const SCALE: u32 = 2u;
const OFFSET: u32 = 3u;
const ITERATIONS: u32 = 4u;
const STEPS: u32 = 5u;
const GLOW: u32 = 6u;
const FOG: u32 = 7u;
const HUE: u32 = 10u;
const COLOR_SPREAD: u32 = 11u;
const BAND_MORPH: u32 = 12u;
const VARIANT: u32 = 13u;
const TWIST: u32 = 14u;
const BRIGHTNESS: u32 = 15u;

fn band_offset() -> vec3<f32> {
    let m = P(BAND_MORPH);
    return vec3<f32>(
        1.0 + m * (band_at(0.08) - 0.35),
        1.0 + m * (band_at(0.45) - 0.35),
        1.0 + m * (band_at(0.8) - 0.35),
    ) * P(OFFSET);
}

// Kaleidoscopic IFS with octahedral folds and two rotations per iteration.
fn de_kifs(p0: vec3<f32>) -> vec2<f32> {
    var p = p0;
    var s = 1.0;
    var trap = 1e9;
    let sc = P(SCALE);
    let off = band_offset();
    let ra = rot2(P(FOLD_A) + sin(ray.misc.x * 0.3) * 0.1);
    let rb = rot2(P(FOLD_B));
    let iters = i32(P(ITERATIONS));
    for (var i = 0; i < iters; i = i + 1) {
        p = abs(p);
        if (p.x < p.y) { p = vec3<f32>(p.y, p.x, p.z); }
        if (p.x < p.z) { p = vec3<f32>(p.z, p.y, p.x); }
        if (p.y < p.z) { p = vec3<f32>(p.x, p.z, p.y); }
        let xy = ra * p.xy;
        p = vec3<f32>(xy, p.z);
        let yz = rb * p.yz;
        p = vec3<f32>(p.x, yz);
        p = p * sc - off * (sc - 1.0);
        s = s * sc;
        trap = min(trap, dot(p, p));
    }
    return vec2<f32>((length(p) - 1.2) / s, sqrt(trap) * 0.3);
}

// Mandelbox with a rotation folded into each iteration.
fn de_box(p0: vec3<f32>) -> vec2<f32> {
    let k = 2.6;
    let c = p0 * k;
    var z = c;
    var dr = 1.0;
    var trap = 1e9;
    let sc = -P(SCALE) * 0.95;
    let rot = rot2(P(FOLD_A) * 0.3);
    let off = band_offset();
    let iters = i32(P(ITERATIONS));
    for (var i = 0; i < iters; i = i + 1) {
        z = clamp(z, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - z;
        let r2 = dot(z, z);
        if (r2 < 0.25) {
            z = z * 4.0;
            dr = dr * 4.0;
        } else if (r2 < 1.0) {
            z = z / r2;
            dr = dr / r2;
        }
        let xz = rot * z.xz;
        z = vec3<f32>(xz.x, z.y, xz.y);
        z = z * sc + c * off * 0.5;
        dr = dr * abs(sc) + 1.0;
        trap = min(trap, r2);
    }
    return vec2<f32>(length(z) / abs(dr) / k, sqrt(trap));
}

fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

// Menger sponge with per-iteration rotation.
fn de_menger(p0: vec3<f32>) -> vec2<f32> {
    var p = p0;
    var d = sd_box(p, vec3<f32>(1.0));
    var s = 1.0;
    var trap = 1e9;
    let ra = rot2(P(FOLD_A) * 0.5);
    let iters = min(i32(P(ITERATIONS)), 6);
    for (var i = 0; i < iters; i = i + 1) {
        let a = (p * s) - 2.0 * floor((p * s) / 2.0) - 1.0;
        s = s * 3.0;
        let r = abs(1.0 - 3.0 * abs(a));
        let da = max(r.x, r.y);
        let db = max(r.y, r.z);
        let dc = max(r.z, r.x);
        let c = (min(da, min(db, dc)) - 1.0) / s;
        d = max(d, c);
        trap = min(trap, length(a));
        let xy = ra * p.xy;
        p = vec3<f32>(xy, p.z);
    }
    return vec2<f32>(d, trap);
}

fn map(p_in: vec3<f32>) -> vec2<f32> {
    let tw = P(TWIST) * p_in.y * 0.5;
    let xz = rot2(tw) * p_in.xz;
    let p = vec3<f32>(xz.x, p_in.y, xz.y);
    let v = u32(P(VARIANT) + 0.5);
    if (v == 1u) {
        return de_box(p);
    } else if (v == 2u) {
        return de_menger(p);
    }
    return de_kifs(p);
}

fn normal_at(p: vec3<f32>, eps: f32) -> vec3<f32> {
    let k = vec2<f32>(1.0, -1.0);
    return normalize(
        k.xyy * map(p + k.xyy * eps).x +
        k.yyx * map(p + k.yyx * eps).x +
        k.yxy * map(p + k.yxy * eps).x +
        k.xxx * map(p + k.xxx * eps).x
    );
}

fn background(rd: vec3<f32>) -> vec3<f32> {
    let h = rd.y * 0.5 + 0.5;
    let pr = presence();
    return spectral(P(HUE) + 0.55 + h * 0.2, 0.0) * 0.02 * h * pr + vec3<f32>(0.002, 0.003, 0.006) * mix(0.15, 1.0, pr);
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let uv = (in.uv * 2.0 - 1.0) * vec2<f32>(audio.aspect, -1.0);
    let ro = ray.cam_pos.xyz;
    let rd = normalize(ray.cam_fwd.xyz * ray.misc.y + ray.cam_right.xyz * uv.x + ray.cam_up.xyz * uv.y);

    let steps = i32(P(STEPS));
    // Angular size of one pixel: surface detail below it is not resolved, which keeps the fractal from aliasing.
    let pix = 1.4 / (audio.resolution.y * ray.misc.y * 0.5);
    var t = 0.0;
    var hit = false;
    var glow = 0.0;
    var trap = 0.0;
    var i = 0;
    for (; i < steps; i = i + 1) {
        let h = map(ro + rd * t);
        glow = glow + exp(-h.x * 70.0) * 0.01;
        if (h.x < max(0.0002, pix * t)) {
            hit = true;
            trap = h.y;
            break;
        }
        t = t + h.x * 0.85;
        if (t > 25.0) {
            break;
        }
    }

    let bg = background(rd);
    var c = bg;
    let hue = P(HUE);
    let pr = presence();
    if (hit) {
        let p = ro + rd * t;
        let n = normal_at(p, max(0.0003, pix * t * 0.75));
        // Two-sample occlusion along the normal, sharpened by the march step count.
        let occ = clamp((map(p + n * 0.02).x / 0.02) * 0.5 + (map(p + n * 0.08).x / 0.08) * 0.5, 0.0, 1.0);
        let ao = occ * (1.0 - f32(i) / f32(max(steps, 1)));
        let l = normalize(vec3<f32>(0.5, 0.8, -0.3));
        let diff = max(dot(n, l), 0.0);
        let h = normalize(l - rd);
        let spec = pow(max(dot(n, h), 0.0), 48.0);
        let fres = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
        let albedo = spectral(trap * P(COLOR_SPREAD) + hue, audio.time * 0.01) * mix(0.08, 1.0, pr);
        let rim_col = spectral(hue + 0.45, 0.0);
        let back = max(dot(n, normalize(vec3<f32>(-0.6, -0.2, 0.7))), 0.0);
        c = albedo * (0.05 + diff * 0.75) * ao * ao + rim_col * back * 0.25 * ao * pr + vec3<f32>(spec) * 0.45 * ao * pr + albedo * fres * 0.35;
        // Emissive veins on the orbit trap, pulsing with the highs.
        let vein = smoothstep(0.015, 0.0, abs(fract(trap * 6.0 - audio.time * 0.3) - 0.5) - 0.47);
        c = c + albedo * vein * (0.12 + audio.high * 1.4) * pr;
        c = mix(c, bg, 1.0 - exp(-t * t * P(FOG) * 0.04));
    }
    // Saturating glow: a halo that hugs the surface instead of flooding the frame.
    let g = 1.0 - exp(-glow * 1.5);
    c = c + spectral(hue + 0.3 + g * 0.3, 0.0) * g * P(GLOW) * (0.12 + audio.bass * 0.5) * pr;
    return vec4<f32>(c * P(BRIGHTNESS) * mix(0.05, 1.0, pr), 1.0);
}
