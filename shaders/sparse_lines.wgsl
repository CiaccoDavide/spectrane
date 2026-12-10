#include "common.wgsl"

struct U {
    p: array<vec4<f32>, 4>,
    misc: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: U;

fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn sd_segment(pt: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = pt - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h);
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) {
        return vec4<f32>(0.0);
    }

    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let density = clamp(p(0u) * gate, 0.0, 1.5);
    let count = i32(clamp(floor(density * 28.0), 0.0, 36.0));
    var c = vec3<f32>(0.0);
    let ang0 = p(7u) * PI;
    let len = p(1u) * 0.35;
    let weight = 0.0018 * p(2u);

    for (var i = 0; i < 36; i = i + 1) {
        if (i >= count) { break; }
        let fi = f32(i);
        let seed = vec2<f32>(fi * 0.37, fi * 1.13);
        var origin = vec2<f32>(hash21(seed), hash21(seed + 2.1)) * 2.0 - 1.0;
        origin = origin * 0.85;
        origin = origin + vec2<f32>(
            sin(u.misc.x * p(4u) + fi) * p(3u) * 0.05,
            cos(u.misc.x * p(4u) * 0.7 + fi) * p(3u) * 0.05
        );
        let ang = ang0 + (hash21(seed + 4.0) - 0.5) * 0.8 + spectrum(fi / 36.0, 0.0) * 0.5;
        let dir = vec2<f32>(cos(ang), sin(ang));
        let a = origin - dir * len * (0.4 + hash21(seed + 1.0) * 0.6);
        let b = origin + dir * len * (0.4 + hash21(seed + 3.0) * 0.6);
        let d = sd_segment(uv, a, b);
        let line = smoothstep(weight * 2.5, 0.0, d);
        c = c + theme_color(p(6u) + fi * 0.02) * line;
    }

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
