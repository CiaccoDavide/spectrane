#include "common.wgsl"

// Backdrop only: hyphae are instanced glow capsules (see src/scenes/mycelium.rs).
struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence_fade();
    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let q = uv * 3.0 + vec2<f32>(u.misc.x * 0.01, 0.0);
    let soil = noise2(q) * 0.6 + noise2(q * 2.7 + 5.0) * 0.4;
    var c = theme_color(p(6u) + 0.5 + soil * 0.1) * (0.012 + 0.012 * soil) * (1.0 + p(4u) * 0.5);
    c = c * (1.0 - 0.6 * length(uv));
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
