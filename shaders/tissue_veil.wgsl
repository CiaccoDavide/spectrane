#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    var uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    // Membrane undulation.
    let und = p(1u);
    uv = uv + vec2<f32>(
        sin(uv.y * 6.0 + u.misc.x * 0.7) * 0.04,
        cos(uv.x * 5.0 + u.misc.x * 0.5) * 0.035
    ) * und;

    // Folded thickness field.
    let folds = p(7u);
    var h = 0.0;
    var amp = 0.5;
    var fr = 1.5 * folds + 1.0;
    for (var i = 0; i < 4; i = i + 1) {
        h = h + amp * noise2(uv * fr + vec2<f32>(u.misc.x * 0.04, f32(i)));
        amp = amp * 0.5;
        fr = fr * 2.1;
    }
    h = h * p(0u) * (0.7 + u.misc.z * 0.5);

    // Subsurface-ish: brighten where thin, warm where thick.
    let thin = smoothstep(0.7, 0.2, h);
    let thick = smoothstep(0.25, 0.85, h);
    let base = theme_color(p(6u) + u.misc.w * 0.15);
    let deep = theme_color(p(6u) - 0.08);
    let lit = theme_color(p(6u) + 0.22);
    var c = mix(deep, base, thick * 0.7 + 0.3);
    c = c + lit * thin * p(2u) * 0.55;
    // Edge rim from gradient of height.
    let e = 0.01;
    let hx = noise2((uv + vec2<f32>(e, 0.0)) * fr * 0.25) - noise2((uv - vec2<f32>(e, 0.0)) * fr * 0.25);
    let hy = noise2((uv + vec2<f32>(0.0, e)) * fr * 0.25) - noise2((uv - vec2<f32>(0.0, e)) * fr * 0.25);
    let rim = clamp(length(vec2<f32>(hx, hy)) * 8.0, 0.0, 1.0);
    c = c + lit * rim * p(2u) * 0.35;

    // Subtle capillary whisper in the membrane.
    let vein = abs(noise2(uv * 8.0 + u.misc.x * 0.1) - 0.5);
    c = c + deep * smoothstep(0.06, 0.0, vein) * p(3u) * 0.4;

    c = c * p(4u) * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
