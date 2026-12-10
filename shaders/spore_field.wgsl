#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let n_spores = i32(clamp(floor(24.0 + p(0u) * 40.0), 16.0, 64.0));
    var c = vec3<f32>(0.0);
    let burst = p(3u) * (0.4 + u.misc.w);

    for (var i = 0; i < 64; i = i + 1) {
        if (i >= n_spores) { break; }
        let fi = f32(i);
        let seed = fi * 17.13;
        let life = fract(u.misc.x * (0.08 + hash11(u32(seed)) * 0.12) + hash11(u32(seed + 1.0)));
        let ang = hash11(u32(seed + 2.0)) * TAU;
        let rad = hash11(u32(seed + 3.0)) * p(7u) * (0.35 + burst * 0.5);
        var pos = vec2<f32>(cos(ang), sin(ang)) * rad;
        // Drift + lift.
        pos = pos + vec2<f32>(
            sin(u.misc.x * 0.4 + seed) * 0.08,
            life * 0.9 - 0.45 + cos(u.misc.x * 0.3 + seed * 0.2) * 0.05
        ) * p(2u);

        let sz = (0.008 + hash11(u32(seed + 4.0)) * 0.018) * p(1u) * (0.7 + burst * 0.5);
        let d = length(uv - pos);
        let spore = smoothstep(sz, 0.0, d);
        let halo = smoothstep(sz * 4.0, 0.0, d) * 0.25 * p(4u);

        // Short trail opposite drift.
        let trail_dir = normalize(vec2<f32>(-sin(u.misc.x * 0.4 + seed), -0.6) + 1e-4);
        let along = clamp(dot(uv - pos, trail_dir) / (sz * 5.0 * p(4u) + 1e-4), 0.0, 1.0);
        let perp = abs((uv.x - pos.x) * trail_dir.y - (uv.y - pos.y) * trail_dir.x);
        let trail = smoothstep(sz * 1.2, 0.0, perp) * (1.0 - along) * p(4u) * 0.35;

        let col = theme_color(p(6u) + hash11(u32(seed + 5.0)) * 0.2);
        let fade = smoothstep(0.0, 0.15, life) * smoothstep(1.0, 0.75, life);
        c = c + col * (spore + halo + trail) * fade * (0.6 + 0.4 * spectrum(hash11(u32(seed)), 0.0));
    }

    // Soft background haze.
    c = c + theme_color(p(6u) + 0.3) * noise2(uv * 2.0 + u.misc.x * 0.05) * 0.04 * p(4u);

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
