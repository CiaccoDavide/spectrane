#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn site(c: vec2<f32>, jitter: f32) -> vec2<f32> {
    let o = hash22(c);
    return o + (fract(o.yx * 7.13) - 0.5) * jitter;
}

// Exact distance to the Voronoi border (two-pass), plus the cell id and offset to its site.
fn voronoi(uv: vec2<f32>, jitter: f32) -> vec4<f32> {
    let n = floor(uv);
    let f = fract(uv);
    var md = 8.0;
    var mg = vec2<f32>(0.0);
    var mr = vec2<f32>(0.0);
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = vec2<f32>(f32(i), f32(j));
            let r = g + site(n + g, jitter) - f;
            let d = dot(r, r);
            if (d < md) { md = d; mr = r; mg = g; }
        }
    }
    var border = 8.0;
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = mg + vec2<f32>(f32(i), f32(j));
            let r = g + site(n + g, jitter) - f;
            let dr = r - mr;
            if (dot(dr, dr) > 1e-5) {
                border = min(border, dot(0.5 * (mr + r), normalize(dr)));
            }
        }
    }
    return vec4<f32>(border, hash21(n + mg), mr);
}

// Cheap single-pass F2 - F1 edge estimate, good enough for thin fracture lines.
fn cracks(uv: vec2<f32>) -> f32 {
    let n = floor(uv);
    let f = fract(uv);
    var d1 = 8.0;
    var d2 = 8.0;
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = vec2<f32>(f32(i), f32(j));
            let r = g + hash22(n + g + 51.0) - f;
            let d = dot(r, r);
            if (d < d1) { d2 = d1; d1 = d; } else if (d < d2) { d2 = d; }
        }
    }
    return sqrt(d2) - sqrt(d1);
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }
    let scale = mix(12.0, 4.0, clamp(p(0u), 0.0, 1.0));
    let uv = in.uv * vec2<f32>(audio.aspect, 1.0) * scale;
    let jitter = p(4u) * u.misc.z;
    let v = voronoi(uv, jitter);
    let id = v.y;
    let px = scale / audio.resolution.y;

    // Lead came: dark core with a thin bright bevel on each side.
    let lw = 0.035 * p(3u) + px;
    let lead = smoothstep(lw + px, lw - px, v.x);
    let bevel = smoothstep(lw + px * 3.0, lw, v.x) * (1.0 - lead);

    // Pane: backlit glass with seeds/streaks and a glow strongest at the pane centre.
    let glass = theme_color(p(6u) + id * 0.35);
    let centre_glow = exp(-dot(v.zw, v.zw) * 3.0);
    let streak = noise2(uv * vec2<f32>(3.0, 14.0) + id * 31.0) * 0.5 + 0.5;
    let seeds = smoothstep(0.75, 0.95, noise2(uv * 22.0 + id * 9.0));
    let energy = spectrum(id, 0.0);
    var c = glass * p(7u) * (0.18 + 0.3 * energy + 0.22 * centre_glow) * (0.85 + streak * 0.3);
    c = c + glass * seeds * 0.15;

    // Fractures: a finer voronoi inside each pane, revealed by onsets and the crack amount.
    let crack_amt = clamp(p(1u) * (0.35 + u.misc.w) * step(0.45, fract(id * 7.3 + floor(u.misc.x * 0.5) * 0.37)), 0.0, 1.0);
    var crack = 0.0;
    if (crack_amt > 0.0) {
        crack = smoothstep(px * 6.0, 0.0, cracks(uv * 3.0 + id * 17.0)) * crack_amt;
    }
    c = c * (1.0 - crack * 0.5) + theme_color(p(6u) + id * 0.35 + 0.1) * crack * 0.9;

    c = c * (1.0 + p(2u) * audio.bass * 0.4);
    c = mix(c, theme_color(p(6u) - 0.1) * 0.03, lead);
    c = c + theme_color(p(6u) + 0.05) * bevel * 0.12;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
