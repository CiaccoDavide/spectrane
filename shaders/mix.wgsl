#include "common.wgsl"

// Must match `MixUniform` in src/scenes/mod.rs.
struct Mix {
    t: f32,
    style: f32,
    seed: f32,
    _pad: f32,
};

@group(1) @binding(0) var tex_a: texture_2d<f32>;
@group(1) @binding(1) var tex_b: texture_2d<f32>;
@group(1) @binding(2) var<uniform> mixu: Mix;

@fragment
fn fs_mix(in: FsOut) -> @location(0) vec4<f32> {
    let a = textureSampleLevel(tex_a, linear_clamp, in.uv, 0.0).rgb;
    let b = textureSampleLevel(tex_b, linear_clamp, in.uv, 0.0).rgb;
    let t = clamp(mixu.t, 0.0, 1.0);
    let style = u32(mixu.style + 0.5);
    var c: vec3<f32>;
    if (style == 0u) {
        // Crossfade.
        c = mix(a, b, smoothstep(0.0, 1.0, t));
    } else if (style == 1u) {
        // Noise dissolve with a glowing, bass-driven edge.
        let p = vec2<f32>(in.uv.x * audio.aspect, in.uv.y) * 3.0;
        let n = fbm3(vec3<f32>(p, mixu.seed), 4) * 0.5 + 0.5;
        let edge = t * 1.3 - 0.15;
        let m = smoothstep(edge - 0.06, edge + 0.06, n);
        let glow = (1.0 - abs(n - edge) / 0.06) * (1.0 + 4.0 * audio.bass);
        c = mix(b, a, m) + spectral(n + audio.time * 0.1, 0.0) * max(glow, 0.0) * 1.5 * (1.0 - abs(t * 2.0 - 1.0));
    } else if (style == 2u) {
        // Radial wipe whose boundary ripples with the spectrum.
        let d = in.uv - 0.5;
        let ang = atan2(d.y, d.x) / TAU + 0.5;
        let r = length(d * vec2<f32>(audio.aspect, 1.0));
        let ripple = spectrum(ang, 0.0) * 0.12;
        let edge = t * 1.2;
        let m = smoothstep(edge - 0.02, edge + 0.02, r + ripple);
        c = mix(b, a, m);
    } else {
        // Luma key: the new scene appears through the darkest parts of the old one first.
        let k = luma(a / (a + 1.0));
        let m = smoothstep(t - 0.1, t + 0.1, k * 0.9 + 0.05);
        c = mix(b, a, select(m, 0.0, t >= 0.999));
    }
    return vec4<f32>(c, 1.0);
}
