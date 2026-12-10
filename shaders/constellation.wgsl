#include "common.wgsl"

// Backdrop only: stars and links are instanced glow capsules (see src/scenes/constellation.rs).
struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence_fade();
    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let t = u.misc.x * 0.01 * (0.3 + p(3u));
    var q = uv * 1.6 + vec2<f32>(t, -t * 0.6);
    let warp = vec2<f32>(noise2(q * 1.3 + 4.1), noise2(q * 1.3 - 2.7));
    q = q + warp * 0.35;
    let n = noise2(q) * 0.55 + noise2(q * 2.1 + 9.0) * 0.3 + noise2(q * 4.3 - 3.0) * 0.15;
    let cloud = smoothstep(-0.1, 0.8, n);
    let lane = smoothstep(0.55, 0.0, abs(uv.y + uv.x * 0.25 + warp.y * 0.15));
    var c = theme_color(p(6u) + 0.45 + n * 0.12) * cloud * (0.04 + lane * 0.06);
    c = c + theme_color(p(6u) + 0.6) * 0.012 * (1.0 - length(uv));
    c = c * p(5u) * gate * (0.8 + u.misc.y * 0.6);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
