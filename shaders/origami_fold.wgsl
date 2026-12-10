#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    var uv = in.uv - 0.5;
    let ang = u.misc.x * p(4u) * 0.4;
    let ca = cos(ang); let sa = sin(ang);
    uv = vec2<f32>(uv.x * ca - uv.y * sa, uv.x * sa + uv.y * ca);
    uv.x = uv.x * audio.aspect;

    let folds = max(p(0u), 2.0);
    let open = clamp(p(1u) * (0.6 + audio.beat * 0.5), 0.0, 1.5);
    // Triangular fold mask via absolute saw.
    let cell = abs(fract(uv.x * folds + uv.y * 0.5) - 0.5);
    let crease = smoothstep(0.02 * p(2u), 0.0, abs(cell - mix(0.25, 0.05, clamp(open, 0.0, 1.0))));
    let face = smoothstep(0.35, 0.0, cell);
    let shade = mix(0.35, 1.0, face) * (0.7 + 0.3 * sign(uv.y + cell));
    let grain = noise2(in.uv * 90.0) * p(7u) * 0.08;
    var c = theme_color(p(6u) + cell * 0.15) * shade * p(3u);
    c = c + theme_color(p(6u) - 0.05) * crease * 0.9;
    c = c + grain;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
