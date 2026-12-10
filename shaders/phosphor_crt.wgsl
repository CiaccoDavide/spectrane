#include "common.wgsl"

struct U {
    p: array<vec4<f32>, 4>,
    misc: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: U;

fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn barrel(uv: vec2<f32>, amount: f32) -> vec2<f32> {
    let d = uv - 0.5;
    let r2 = dot(d, d);
    return 0.5 + d * (1.0 + amount * r2);
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) {
        return vec4<f32>(0.0);
    }

    var uv = barrel(in.uv, p(3u));
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return vec4<f32>(0.0);
    }

    // Oscilloscope wave + spectrum bars.
    let wave = 0.5 + sin(uv.x * TAU * 3.0 + audio.time * 4.0) * p(0u) * 0.15
        + (spectrum(uv.x, 0.0) - 0.5) * p(0u) * 0.35;
    let wave_d = abs(uv.y - wave);
    let beam = exp(-wave_d * audio.resolution.y * 0.045) * gate;

    let bar = spectrum(uv.x, 0.0) * p(1u) * 0.45 * gate;
    let bar_mask = step(1.0 - bar, uv.y) * step(uv.y, 1.0);

    var c = theme_color(p(6u)) * (beam * 1.4 + bar_mask * 0.55);
    c = c * p(2u);

    // Rolling bright bar.
    let roll = abs(fract(uv.y + u.misc.x) - 0.5);
    c = c + theme_color(p(6u) + 0.05) * smoothstep(0.04, 0.0, roll) * 0.35 * gate;

    let scan = 0.55 + 0.45 * sin(uv.y * audio.resolution.y * PI);
    c = c * mix(1.0, scan, p(7u));
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
