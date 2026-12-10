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
    let x = h * levels;
    // Screen-space derivatives give the contour gradient from one height evaluation,
    // and keep line width constant in pixels regardless of slope.
    let fw = max(fwidth(x), 1e-4);
    let dist = abs(fract(x + 0.5) - 0.5) / fw;
    let width = 0.6 * p(4u) / max(p(0u), 0.2) + 0.4;
    let line = 1.0 - smoothstep(width, width + 1.2, dist);
    // Every fifth contour is an index line: brighter and heavier, like a printed topo map.
    let index = step(abs(fract(x / 5.0 + 0.1) - 0.1), 0.5 / 5.0 * 0.4);
    let index_line = 1.0 - smoothstep(width * 1.8, width * 1.8 + 1.2, dist);
    let slope = clamp(length(vec2<f32>(dpdx(h), dpdy(h))) * audio.resolution.y * 0.25, 0.0, 1.0);

    let tint = theme_color(p(6u) + h * 0.25);
    var c = tint * line * (0.45 + audio.mid * 0.8);
    c = c + theme_color(p(6u) + 0.1 + h * 0.25) * index_line * index * (0.6 + audio.mid);
    // Hypsometric wash between lines plus slope shading so the relief reads in depth.
    c = c + theme_color(p(6u) + 0.4 + h * 0.15) * (0.015 + h * 0.035) * (1.0 - slope * 0.5);
    c = c + theme_color(p(6u) + 0.4) * slope * 0.12 * gate;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
