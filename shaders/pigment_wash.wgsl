#include "common.wgsl"

struct U {
    p: array<vec4<f32>, 4>,
    misc: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: U;

fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) {
        return vec4<f32>(0.0);
    }

    let uv = in.uv;
    let dry = u.misc.x;
    let splash = u.misc.y;
    let tooth = noise2(uv * 48.0) * p(1u) * 0.04;
    let flow = vec2<f32>(
        noise2(uv * 3.0 + vec2<f32>(u.misc.z * 0.1, 0.0)),
        noise2(uv * 3.0 + vec2<f32>(2.0, u.misc.z * 0.08))
    ) * p(4u) * 0.08 * (1.0 - dry * 0.7);

    var c = vec3<f32>(0.02, 0.018, 0.015) * (1.0 - gate * 0.5); // paper base fades with silence
    let layers = i32(clamp(p(7u), 1.0, 6.0));
    for (var i = 0; i < 6; i = i + 1) {
        if (i >= layers) { break; }
        let fi = f32(i);
        let seed = vec2<f32>(fi * 1.7, fi * 2.3);
        let center = vec2<f32>(
            hash21(seed + vec2<f32>(floor(audio.time * 0.2), 0.0)),
            hash21(seed + vec2<f32>(0.0, 3.1))
        );
        let pu = uv + flow + tooth - center;
        let d = length(pu * vec2<f32>(audio.aspect, 1.0));
        let bleed = p(0u) * (0.18 + 0.12 * spectrum(fi * 0.17, 0.0));
        let edge = smoothstep(bleed, bleed * 0.35, d);
        let pigment = theme_color(p(6u) + fi * 0.11 + audio.centroid * 0.15);
        let wet = (1.0 - dry) * 0.35 + 0.65;
        c = mix(c, pigment, edge * wet * gate * (0.45 + 0.2 * audio.rms));
    }

    // Onset splatters.
    if (splash > 0.05) {
        let n = hash21(floor(uv * 40.0) + vec2<f32>(splash * 20.0, audio.frame));
        if (n > 0.82) {
            c = mix(c, theme_color(p(6u) + 0.25), splash * gate);
        }
    }

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
