#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let density = clamp(p(0u) * gate, 0.0, 1.5);
    let count = i32(clamp(floor(density * 40.0), 0.0, 48.0));
    var distort = vec2<f32>(0.0);
    var drops = 0.0;

    for (var i = 0; i < 48; i = i + 1) {
        if (i >= count) { break; }
        let fi = f32(i);
        let seed = vec2<f32>(fi * 0.71, fi * 1.9);
        let x = hash21(seed);
        let speed = (0.35 + hash21(seed + 1.0) * 0.9) * p(1u);
        let y = fract(hash21(seed + 2.0) - u.misc.x * speed);
        let streak = p(7u) * (0.01 + hash21(seed + 3.0) * 0.03);
        let d = abs(in.uv.x - x) / streak + abs(in.uv.y - y) * 18.0;
        let drop = smoothstep(1.2, 0.0, d);
        drops = drops + drop;
        distort = distort + vec2<f32>(in.uv.x - x, 0.0) * drop * p(2u) * 0.15;
    }

    // Background wash refracted through glass.
    let uv = clamp(in.uv + distort, vec2<f32>(0.0), vec2<f32>(1.0));
    let bg = theme_color(p(6u) + spectrum(uv.x, 0.0) * 0.2 + uv.y * 0.1);
    let glass = bg * (0.25 + p(4u) * 0.2) + theme_color(p(6u) + 0.4) * spectrum(uv.y, 0.0) * 0.35;
    var c = glass;
    c = c + theme_color(p(6u) + 0.1) * drops * 0.55;
    // Onset ripples.
    let rip = sin(length(in.uv - 0.5) * 40.0 - u.misc.x * 8.0) * p(3u) * u.misc.w * 0.15;
    c = c + theme_color(p(6u)) * max(rip, 0.0) * gate;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
