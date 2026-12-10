#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let n = i32(clamp(p(0u), 1.0, 8.0));
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        if (i >= n) { break; }
        let fi = f32(i);
        let phase = u.misc.x * p(4u) + fi * 1.7;
        let y = sin(uv.x * p(2u) + phase) * p(1u) * (0.35 + 0.2 * spectrum(fi * 0.12, 0.0));
        let d = abs(uv.y - y - (fi - f32(n) * 0.5) * 0.12);
        let ribbon = exp(-d * 55.0 / max(p(3u), 0.2));
        let col = theme_color(p(6u) + fi * 0.08 + audio.centroid * 0.15);
        c = c + col * ribbon;
        c = c + col * ribbon * ribbon * p(7u) * 0.6;
    }
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
