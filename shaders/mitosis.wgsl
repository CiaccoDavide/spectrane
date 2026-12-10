#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let density = mix(3.0, 8.0, clamp(p(0u), 0.0, 1.0));
    let uv = in.uv * vec2<f32>(audio.aspect, 1.0) * density;
    let cell = floor(uv);
    let fuv = fract(uv) - 0.5;

    let id = hash21(cell);
    let id2 = hash21(cell + 17.0);
    let phase = fract(u.misc.x * 0.15 + id * 3.7);
    // Split amount: param + onset pulse, per-cell staggered.
    let split_t = clamp(p(1u) * (0.35 + u.misc.z) + smoothstep(0.55, 0.95, fract(phase + u.misc.w * 0.2)), 0.0, 1.0);
    let axis = normalize(vec2<f32>(cos(id * TAU), sin(id2 * TAU)));
    let sep = axis * split_t * 0.28 * (0.6 + p(4u));

    let soft = 0.08 * p(7u);
    let r = 0.28 * (0.85 + 0.2 * sin(u.misc.x * 1.3 + id * 6.0)) * (0.7 + p(0u) * 0.3);

    // Two daughter blobs (or one when split≈0).
    let d0 = length(fuv - sep) - r * (1.0 - split_t * 0.15);
    let d1 = length(fuv + sep) - r * (1.0 - split_t * 0.15);
    let d = min(d0, d1);
    // Bridge / pinch during mid-split.
    let bridge = length(fuv - axis * (fuv.x * axis.x + fuv.y * axis.y) * 0.2) - r * 0.35 * (1.0 - abs(split_t - 0.5) * 2.0);
    let body = min(d, mix(d, bridge, smoothstep(0.15, 0.85, split_t) * (1.0 - abs(split_t - 0.5) * 1.5)));

    let fill = smoothstep(soft, -soft * 0.5, body);
    let membrane = smoothstep(soft * 2.5, 0.0, abs(body)) * p(2u);

    let nuc_r = r * 0.28 * p(3u);
    let n0 = smoothstep(nuc_r + soft, nuc_r - soft, length(fuv - sep * 0.6));
    let n1 = smoothstep(nuc_r + soft, nuc_r - soft, length(fuv + sep * 0.6));
    let nuclei = max(n0, n1) * (0.5 + split_t * 0.5);

    let cyto = theme_color(p(6u) + id * 0.15);
    let edge = theme_color(p(6u) + 0.25);
    let nuc_c = theme_color(p(6u) - 0.1);
    var c = cyto * fill * 0.55;
    c = c + edge * membrane * 0.9;
    c = c + nuc_c * nuclei * 0.8;
    c = c * (0.75 + 0.35 * spectrum(id, 0.0));

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
