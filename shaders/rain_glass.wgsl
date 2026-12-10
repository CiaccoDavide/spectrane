#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

// One layer of sliding drops: each pixel evaluates only its own grid cell (drops stay inside it).
// Returns refraction offset (xy) and coverage (z).
fn drop_layer(uv: vec2<f32>, scale: f32, t: f32, seed: f32, density: f32) -> vec3<f32> {
    let cell_size = vec2<f32>(1.0, 3.2) / scale;
    var q = uv / cell_size;
    let col = floor(q.x);
    q.y = q.y + hash21(vec2<f32>(col, seed)) * 7.0;
    let id = floor(q);
    let f = fract(q);
    let h = hash21(id + seed);
    if (h > density) {
        return vec3<f32>(0.0);
    }
    // Stick-slip motion: drops hang, then lurch downward.
    let speed = (0.35 + hash21(id + seed + 3.1) * 0.5) * p(1u);
    let ph = fract(t * speed * 0.25 + h * 11.0);
    let y = ph + sin(ph * TAU) * 0.12;
    let x = 0.5 + (hash21(id + seed + 5.7) - 0.5) * 0.5 + sin(y * 9.0 + h * 20.0) * 0.06;
    let aspect = cell_size.y / cell_size.x;
    let r = 0.16 + hash21(id + seed + 8.3) * 0.08;

    // Main drop: slightly pear-shaped, heavier at the leading (lower) edge.
    var dv = (f - vec2<f32>(x, y)) * vec2<f32>(1.0, aspect);
    dv.y = dv.y * (1.0 + clamp(dv.y, -0.2, 0.0) * 1.5);
    let d = length(dv);
    let drop = smoothstep(r, r * 0.82, d);

    // Trail of beads left above the drop.
    let above = smoothstep(y, y - 0.04, f.y) * smoothstep(0.0, y * 0.8 + 0.02, f.y);
    let tx = abs(f.x - x) * aspect;
    let bead_y = fract(f.y * 7.0 * p(7u) + h * 3.0) - 0.5;
    let bead = smoothstep(0.09, 0.05, length(vec2<f32>(tx * 3.5, bead_y * aspect / (7.0 * p(7u)) * 3.5)) * 1.0) * above;
    let streak = smoothstep(0.05, 0.0, tx) * above * 0.25;

    let off = dv * drop * 2.2 + vec2<f32>(f.x - x, bead_y * 0.2) * bead * 0.8;
    return vec3<f32>(off, max(drop, max(bead, streak)));
}

// Small static beads condensed on the glass.
fn static_beads(uv: vec2<f32>, scale: f32, t: f32, density: f32) -> vec3<f32> {
    let q = uv * scale;
    let id = floor(q);
    let f = fract(q) - 0.5;
    let h = hash21(id + 41.0);
    let c = (vec2<f32>(hash21(id + 7.0), hash21(id + 13.0)) - 0.5) * 0.6;
    // Beads slowly appear and evaporate.
    let life = fract(t * 0.05 + h * 9.0);
    let grow = smoothstep(0.0, 0.3, life) * smoothstep(1.0, 0.7, life) * step(h, density * 0.9);
    let r = (0.08 + hash21(id + 3.0) * 0.12) * grow;
    let dv = f - c;
    let m = smoothstep(r, r * 0.6, length(dv));
    return vec3<f32>(dv * m * 1.2, m);
}

// Out-of-focus city lights behind the glass; `blur` widens each light.
fn backdrop(uv: vec2<f32>, blur: f32) -> vec3<f32> {
    var c = theme_color(p(6u) + 0.5 + uv.y * 0.15) * (0.02 + 0.03 * (0.5 - uv.y));
    for (var layer = 0; layer < 2; layer = layer + 1) {
        let s = 5.0 + f32(layer) * 4.0;
        let q = uv * s + vec2<f32>(u.misc.x * 0.01 * (1.0 + f32(layer)), f32(layer) * 3.7);
        let id = floor(q);
        let f = fract(q) - 0.5;
        let h = hash21(id + f32(layer) * 17.0);
        let pos = (vec2<f32>(hash21(id + 2.0), hash21(id + 9.0)) - 0.5) * 0.5;
        let r = 0.12 + h * 0.12;
        let soft = mix(0.02, 0.3, blur);
        let light = smoothstep(r + soft, r - soft * 0.5, length(f - pos));
        let e = spectrum(fract(h * 3.0), 0.0);
        c = c + theme_color(p(6u) + h * 0.3) * light * (0.05 + e * 0.35) * step(0.6, h);
    }
    return c;
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let t = u.misc.x;
    let density = clamp(p(0u) * gate, 0.0, 1.5);
    let l1 = drop_layer(uv, 4.5, t, 1.0, density * 0.8);
    let l2 = drop_layer(uv * 1.3 + 0.37, 8.0, t * 1.1, 7.0, density * 0.6);
    let sb = static_beads(uv, 38.0, t, density);
    let off = l1.xy + l2.xy * 0.6 + sb.xy * 0.5;
    let cover = clamp(l1.z + l2.z + sb.z, 0.0, 1.0);

    // Through a drop the backdrop is in focus and flipped/refracted; elsewhere it is blurred by the glass.
    let refr = p(2u) * (0.06 + u.misc.z * 0.04);
    let blur = mix(p(4u), 0.0, cover);
    var c = backdrop(uv - off * refr * 10.0, blur);
    // Drops catch a rim highlight and darken at their edge so they read against the lights.
    let rim = smoothstep(0.1, 0.45, length(off)) * cover;
    c = c * (1.0 - rim * 0.6) + theme_color(p(6u) + 0.1) * rim * 0.05 + theme_color(p(6u) + 0.5) * cover * 0.015;
    c = c + vec3<f32>(0.6) * smoothstep(0.75, 1.0, cover) * smoothstep(0.02, 0.0, abs(off.y + 0.12)) * 0.04;

    // Onset ripples spreading across the glass.
    let rip = sin(length(uv) * 40.0 - t * 8.0) * p(3u) * u.misc.w * 0.15 * exp(-length(uv) * 1.5);
    c = c + theme_color(p(6u)) * max(rip, 0.0) * 0.4;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
