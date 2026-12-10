#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let scale = mix(4.0, 14.0, clamp(p(7u), 0.0, 1.0));
    var uv = in.uv * vec2<f32>(audio.aspect, 1.0) * scale;
    uv = uv + vec2<f32>(u.misc.x * 0.03, u.misc.x * 0.02);

    // Layered fbm pits.
    var n = 0.0;
    var amp = 0.55;
    var freq = 1.0;
    for (var i = 0; i < 5; i = i + 1) {
        n = n + amp * noise2(uv * freq + vec2<f32>(f32(i) * 3.1, u.misc.x * 0.08));
        amp = amp * 0.5;
        freq = freq * 2.05;
    }
    n = n + u.misc.z * p(2u) * 0.25;
    let pits = p(0u) * (0.7 + u.misc.w);
    let pit = smoothstep(0.35 - pits * 0.25, 0.55 + pits * 0.15, n);

    // Acid veins via warped domain.
    let warp = vec2<f32>(
        noise2(uv * 0.7 + 10.0) - 0.5,
        noise2(uv * 0.7 + 40.0) - 0.5
    ) * p(3u) * 1.4;
    let vein_n = abs(noise2(uv * 2.2 + warp * 3.0) - 0.5);
    let veins = smoothstep(0.08 + p(3u) * 0.05, 0.0, vein_n) * p(3u);

    let metal = theme_color(p(6u) + 0.55) * 0.18;
    let oxide = theme_color(p(6u)) * p(4u);
    let stain = theme_color(p(6u) + 0.12) * p(1u);
    var c = metal;
    c = mix(c, oxide, pit * (0.55 + p(1u) * 0.45));
    c = c + oxide * veins * 0.9;
    c = c + stain * smoothstep(0.2, 0.8, n) * p(1u) * 0.35;
    // Speckle grit.
    c = c + oxide * step(0.92 - p(2u) * 0.1, hash21(floor(uv * 40.0))) * 0.25;

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
