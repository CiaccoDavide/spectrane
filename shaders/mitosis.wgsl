#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let density = mix(3.0, 8.0, clamp(p(0u), 0.0, 1.0));
    let t = u.misc.x;
    let uv = in.uv * vec2<f32>(audio.aspect, 1.0) * density;
    let base = floor(uv);
    let soft = 0.06 * p(7u);

    var body = 1e3;
    var nuc = 1e3;
    var best = 1e3;
    var best_id = 0.0;
    var best_split = 0.0;
    // Cells may drift and split across their borders, so each pixel searches the 3x3 neighbourhood.
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let ids = hash22(cell);
            let id = ids.x;
            let id2 = ids.y;
            let wander = vec2<f32>(sin(t * 0.21 * p(4u) + id * 40.0), cos(t * 0.17 * p(4u) + id2 * 40.0)) * 0.18 * p(4u);
            let centre = cell + 0.5 + (vec2<f32>(id, id2) - 0.5) * 0.35 + wander;
            let phase = fract(t * 0.15 + id * 3.7);
            let split_t = clamp(p(1u) * (0.35 + u.misc.z) + smoothstep(0.55, 0.95, fract(phase + u.misc.w * 0.2)), 0.0, 1.0);
            let ang = id * TAU + t * 0.05;
            let axis = vec2<f32>(cos(ang), sin(ang));
            let sep = axis * split_t * 0.24;
            let r = 0.27 * (0.88 + 0.12 * sin(t * 1.3 + id * 6.0)) * (1.0 - split_t * 0.18);
            let q = uv - centre;
            let d0 = length(q - sep) - r;
            let d1 = length(q + sep) - r;
            // Cleavage furrow: daughters stay joined by a pinching neck until split completes.
            let neck = mix(0.12, 0.0, smoothstep(0.6, 1.0, split_t));
            let d = smin(d0, d1, neck + 0.01);
            body = smin(body, d, 0.08);
            let nr = r * 0.32 * p(3u);
            nuc = min(nuc, min(length(q - sep * 0.75), length(q + sep * 0.75)) - nr);
            if (d < best) {
                best = d;
                best_id = id;
                best_split = split_t;
            }
        }
    }

    let fill = smoothstep(soft, -soft, body);
    let membrane = smoothstep(soft * 3.0, 0.0, abs(body)) * p(2u);
    // Darker cytoplasm towards the edge gives each cell volume.
    let depth = smoothstep(0.0, -0.25, body);
    let nuclei = smoothstep(soft, -soft, nuc) * (0.55 + best_split * 0.45);
    let nuc_rim = smoothstep(soft * 2.0, 0.0, abs(nuc)) * 0.5;
    let grain = noise2(uv * 9.0 + t * 0.2) * 0.5 + 0.5;

    let cyto = theme_color(p(6u) + best_id * 0.15);
    let edge = theme_color(p(6u) + 0.25);
    let nuc_c = theme_color(p(6u) - 0.1);
    var c = cyto * fill * (0.25 + depth * 0.35) * (0.8 + grain * 0.4);
    c = c + edge * membrane * 0.85;
    c = c + nuc_c * (nuclei * 0.8 + nuc_rim * fill);
    c = c * (0.75 + 0.35 * spectrum(best_id, 0.0));
    c = c + edge * 0.015 * (1.0 - fill);

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
