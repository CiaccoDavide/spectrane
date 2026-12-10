#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn sd_segment(pt: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = pt - a; let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-5), 0.0, 1.0);
    return length(pa - ba * h);
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) { return vec4<f32>(0.0); }

    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let pulse = 1.0 + p(1u) * (0.15 + u.misc.w * 0.55 + u.misc.z * 0.25);
    let dilate = 0.006 * p(0u) * pulse;
    var c = vec3<f32>(0.0);

    // Space-colonization style: main trunk + recursive forks.
    let trunks = i32(clamp(floor(3.0 + p(7u) * 4.0), 2.0, 7.0));
    for (var t = 0; t < 7; t = t + 1) {
        if (t >= trunks) { break; }
        let seed = f32(t) * 13.1;
        var pos = vec2<f32>((hash11(u32(seed)) - 0.5) * 0.35, -0.55);
        var ang = -PI * 0.5 + (hash11(u32(seed + 1.0)) - 0.5) * 0.6;
        let segs = i32(clamp(floor(12.0 + p(2u) * 14.0), 10.0, 26.0));
        for (var s = 0; s < 26; s = s + 1) {
            if (s >= segs) { break; }
            let gen = f32(s) / 26.0;
            ang = ang + (hash11(u32(seed * 3.0 + f32(s))) - 0.5) * 0.55 * p(2u);
            let len = 0.055 * (1.1 - gen * 0.5);
            let nxt = pos + vec2<f32>(cos(ang), sin(ang)) * len;
            let w = dilate * (1.3 - gen * 0.85) * p(4u);
            let d = sd_segment(uv, pos, nxt);
            let vessel = smoothstep(w * 2.2, 0.0, d);
            // Flow highlight travels along generation with beat phase.
            let flow = 0.55 + 0.45 * sin((gen * 8.0 - p(3u) * 6.0) * TAU);
            let col = theme_color(p(6u) + gen * 0.12);
            c = c + col * vessel * flow;

            // Capillary fork.
            if (hash11(u32(seed + f32(s) * 5.0)) > 0.55 - p(2u) * 0.25) {
                let fang = ang + (hash11(u32(seed + f32(s) + 2.0)) - 0.5) * 1.8;
                let fnxt = pos + vec2<f32>(cos(fang), sin(fang)) * len * 0.75;
                let fd = sd_segment(uv, pos, fnxt);
                c = c + col * smoothstep(w * 1.2, 0.0, fd) * 0.7 * flow;
            }
            pos = nxt;
        }
    }

    // Soft tissue wash behind vessels.
    let wash = noise2(uv * 3.0 + u.misc.x * 0.05) * 0.08 * theme_color(p(6u) + 0.4);
    c = c + wash * p(4u) * 0.5;

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
