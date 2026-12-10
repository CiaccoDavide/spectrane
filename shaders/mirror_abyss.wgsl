#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    var uv = in.uv - 0.5;
    uv.x = uv.x * audio.aspect;
    let tilt = p(1u) * (0.5 + u.misc.z);
    let walk = u.misc.x * p(4u) * 0.25;
    var c = vec3<f32>(0.0);
    var atten = 1.0;
    let reflections = i32(clamp(p(7u), 3.0, 14.0));

    for (var i = 0; i < 14; i = i + 1) {
        if (i >= reflections) { break; }
        let z = (f32(i) + fract(walk)) / max(p(0u), 0.2);
        let scale = 1.0 / (0.35 + z);
        var puv = uv * scale;
        puv.y = puv.y + tilt * 0.15 * f32(i);
        // Mirror fold.
        puv = abs(fract(puv * 0.5 + 0.5) * 2.0 - 1.0) - 0.5;
        let frame = max(abs(puv.x), abs(puv.y));
        let portal = smoothstep(0.48, 0.42, frame);
        let pulse = 0.6 + 0.4 * sin(z * 6.0 + u.misc.x * 2.0 + p(2u) * audio.bass * 4.0);
        let col = theme_color(p(6u) + f32(i) * 0.05 + spectrum(frame, 0.0) * 0.1);
        c = c + col * portal * atten * pulse;
        // Edge highlight.
        c = c + col * smoothstep(0.02, 0.0, abs(frame - 0.45)) * atten * 0.8;
        atten = atten * mix(0.72, 0.55, clamp(p(3u), 0.0, 1.0));
    }

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
