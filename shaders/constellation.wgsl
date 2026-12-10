#include "common.wgsl"

struct U { p: array<vec4<f32>, 4>, misc: vec4<f32> };
@group(1) @binding(0) var<uniform> u: U;
fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn star_pos(i: f32) -> vec2<f32> {
    let seed = vec2<f32>(i * 0.618, i * 1.732);
    var o = vec2<f32>(hash21(seed), hash21(seed + 4.2)) * 2.0 - 1.0;
    o = o * 0.9;
    o = o + vec2<f32>(sin(u.misc.x * p(3u) + i), cos(u.misc.x * p(3u) * 0.7 + i)) * 0.04 * p(7u);
    return o;
}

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
    let n = i32(clamp(floor(p(0u) * gate * 28.0), 0.0, 32.0));
    let link = p(1u) * (0.7 + audio.mid * 0.6);
    let lw = 0.0015 * p(4u);
    var c = vec3<f32>(0.0);

    for (var i = 0; i < 32; i = i + 1) {
        if (i >= n) { break; }
        let a = star_pos(f32(i));
        let tw = 0.6 + 0.4 * sin(u.misc.x * 5.0 + f32(i) * 2.0) * p(2u);
        let d = length(uv - a);
        c = c + theme_color(p(6u)) * smoothstep(0.012, 0.0, d) * tw;
        for (var j = i + 1; j < 32; j = j + 1) {
            if (j >= n) { break; }
            let b = star_pos(f32(j));
            if (length(a - b) < link) {
                let seg = sd_segment(uv, a, b);
                c = c + theme_color(p(6u) + 0.2) * smoothstep(lw * 2.5, 0.0, seg) * 0.45 * gate;
            }
        }
    }

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
