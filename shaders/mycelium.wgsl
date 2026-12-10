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
    let growth = clamp(p(0u) * (0.5 + u.misc.z), 0.05, 1.5);
    let thick = 0.0045 * p(3u);
    var c = vec3<f32>(0.0);

    // Radial hyphae from a few roots, with recursive-ish forks via hash.
    let roots = i32(clamp(floor(4.0 + p(1u) * 6.0), 3.0, 10.0));
    for (var r = 0; r < 10; r = r + 1) {
        if (r >= roots) { break; }
        let seed = f32(r) * 19.7;
        let base_a = seed * 0.37 + u.misc.x * 0.05 * p(7u);
        var pos = vec2<f32>(0.0);
        var ang = base_a;
        let steps = i32(clamp(floor(10.0 + growth * 18.0), 8.0, 28.0));
        for (var s = 0; s < 28; s = s + 1) {
            if (s >= steps) { break; }
            let t = f32(s) / 28.0;
            let turn = (hash11(u32(seed * 10.0 + f32(s) * 3.0)) - 0.5) * p(2u) * 1.4;
            ang = ang + turn;
            let len = 0.035 * (0.7 + hash11(u32(seed + f32(s))) * 0.6) * growth;
            let nxt = pos + vec2<f32>(cos(ang), sin(ang)) * len;
            let d = sd_segment(uv, pos, nxt);
            let line = smoothstep(thick * (1.4 - t * 0.6), 0.0, d);
            let tip = theme_color(p(6u) + t * 0.2);
            c = c + tip * line * (0.35 + t * 0.65);

            // Side branch.
            if (hash11(u32(seed * 5.0 + f32(s) * 7.0)) > 0.62 - p(2u) * 0.2) {
                let bang = ang + (hash11(u32(seed + f32(s) + 9.0)) - 0.5) * 2.2;
                let bnt = pos + vec2<f32>(cos(bang), sin(bang)) * len * 0.7;
                let bd = sd_segment(uv, pos, bnt);
                c = c + tip * smoothstep(thick * 0.9, 0.0, bd) * 0.55;
            }
            pos = nxt;
        }
    }

    // Soft node glow at hash lattice.
    let guv = uv * mix(6.0, 14.0, p(1u)) + u.misc.x * 0.1;
    let cell = floor(guv);
    let fuv = fract(guv) - 0.5;
    let nid = hash21(cell);
    if (nid > 0.72 - growth * 0.15) {
        let glow = smoothstep(0.2, 0.0, length(fuv)) * p(4u);
        c = c + theme_color(p(6u) + 0.3) * glow * 0.5;
    }

    c = c * p(5u) * gate * (0.5 + 0.5 * u.misc.w);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
