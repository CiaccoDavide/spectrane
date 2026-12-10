#include "common.wgsl"

// Backdrop only: spores are instanced glow capsules (see src/scenes/spore_field.rs).
struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence_fade();
    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let t = u.misc.x * 0.03;
    let q = uv * 1.8 + vec2<f32>(0.0, t);
    let haze = noise2(q + noise2(q * 0.7 - 2.0) * 0.8) * 0.5 + 0.5;
    var c = theme_color(p(6u) + 0.3 + haze * 0.1) * haze * 0.03 * (0.6 + p(4u) * 0.4);
    c = c + theme_color(p(6u) + 0.15) * 0.02 * exp(-dot(uv, uv) * 3.0) * (1.0 + u.misc.w);
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
