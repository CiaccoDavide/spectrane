#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn voronoi(uv: vec2<f32>) -> vec3<f32> {
    let n = floor(uv);
    let f = fract(uv);
    var md = 8.0;
    var md2 = 8.0;
    var id = vec2<f32>(0.0);
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let g = vec2<f32>(f32(i), f32(j));
            let o = vec2<f32>(hash21(n + g), hash21(n + g + 19.0));
            let jitter = o + (vec2<f32>(hash21(n + g + 3.0), hash21(n + g + 7.0)) - 0.5) * p(4u) * u.misc.z;
            let r = g + jitter - f;
            let d = dot(r, r);
            if (d < md) { md2 = md; md = d; id = n + g; }
            else if (d < md2) { md2 = d; }
        }
    }
    return vec3<f32>(sqrt(md), sqrt(md2) - sqrt(md), hash21(id));
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }
    let scale = mix(12.0, 4.0, clamp(p(0u), 0.0, 1.0));
    let v = voronoi(in.uv * vec2<f32>(audio.aspect, 1.0) * scale);
    let glass = theme_color(p(6u) + v.z * 0.35);
    let edge = smoothstep(0.04 * p(3u), 0.0, v.y);
    let crack = step(0.92 - p(1u) * 0.3 * (0.4 + u.misc.w), hash21(floor(in.uv * 60.0) + u.misc.w));
    var c = glass * p(7u) * (0.55 + 0.45 * spectrum(v.z, 0.0));
    c = mix(c, theme_color(p(6u) - 0.1) * 0.05, edge);
    c = c + glass * crack * p(1u) * 0.8;
    c = c * (1.0 + p(2u) * audio.bass * 0.4);
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
