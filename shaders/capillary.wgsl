#include "common.wgsl"

// Backdrop only: vessels are instanced glow capsules (see src/scenes/capillary.rs).
struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence_fade();
    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let t = u.misc.x * 0.04;
    let q = uv * 2.2 + vec2<f32>(0.0, t);
    let n = noise2(q + noise2(q * 1.7 + 3.0) * 0.6) * 0.6 + noise2(q * 4.0 - t) * 0.4;
    // Tissue sheen that breathes with the pulse.
    let breathe = 0.8 + 0.4 * u.misc.w;
    var c = theme_color(p(6u) + 0.05 + n * 0.08) * (0.03 + 0.03 * n) * breathe;
    c = c * (1.0 - 0.5 * length(uv * vec2<f32>(0.8, 1.2))) * p(4u);
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
