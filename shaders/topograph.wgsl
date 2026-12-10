#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn height_field(uv: vec2<f32>) -> f32 {
    let warp = vec2<f32>(
        noise2(uv * 2.5 + vec2<f32>(u.misc.x * p(7u) * 0.15, 0.0)),
        noise2(uv * 2.5 + vec2<f32>(3.0, u.misc.x * 0.1))
    ) * p(3u) * 0.15;
    let q = uv + warp;
    let base = fbm3(vec3<f32>(q * 3.0, u.misc.x * 0.05), 4) * 0.5 + 0.5;
    let audio_h = spectrum(q.x, 0.0) * p(1u);
    return base * 0.55 + audio_h * 0.65;
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }
    let uv = in.uv;
    let h = height_field(uv);
    let levels = max(p(2u), 3.0);
    let band = fract(h * levels);
    let e = 1.5 / audio.resolution.y;
    let hx = height_field(uv + vec2<f32>(e, 0.0));
    let hy = height_field(uv + vec2<f32>(0.0, e));
    let grad = length(vec2<f32>(hx - h, hy - h));
    let ridge = smoothstep(0.08 / p(0u), 0.0, abs(band - 0.5) / max(p(4u), 0.2) - grad * 8.0);
    var c = theme_color(p(6u) + h * 0.25) * ridge * (0.6 + audio.mid);
    c = c + theme_color(p(6u) + 0.4) * grad * 4.0 * gate * 0.25;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
