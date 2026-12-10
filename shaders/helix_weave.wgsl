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
    let twist = p(1u) * (1.0 + u.misc.z);
    let spin = u.misc.x * p(4u);
    let radius = p(0u);
    let gap = p(2u);
    let thick = 0.012 * p(7u);
    var c = vec3<f32>(0.0);

    for (var s = 0; s < 2; s = s + 1) {
        let side = f32(s) * 2.0 - 1.0;
        for (var i = 0; i < 48; i = i + 1) {
            let t0 = (f32(i) / 48.0) * 2.0 - 1.0;
            let t1 = (f32(i + 1) / 48.0) * 2.0 - 1.0;
            let a0 = t0 * twist * TAU + spin + side * PI;
            let a1 = t1 * twist * TAU + spin + side * PI;
            let p0 = vec2<f32>(cos(a0) * radius * side * gap + side * 0.02, t0 * 0.95);
            let p1 = vec2<f32>(cos(a1) * radius * side * gap + side * 0.02, t1 * 0.95);
            // Project x with depth shade from sin.
            let d0 = vec2<f32>(p0.x * (0.7 + 0.3 * sin(a0)), p0.y);
            let d1 = vec2<f32>(p1.x * (0.7 + 0.3 * sin(a1)), p1.y);
            let d = sd_segment(uv, d0, d1);
            let line = smoothstep(thick * 2.0, 0.0, d);
            c = c + theme_color(p(6u) + f32(s) * 0.2) * line * (0.6 + 0.4 * sin(a0));
        }
    }

    // Rungs between strands.
    let rung_n = i32(clamp(floor(12.0 * p(3u) * gate), 0.0, 16.0));
    for (var i = 0; i < 16; i = i + 1) {
        if (i >= rung_n) { break; }
        let t = (f32(i) / 16.0) * 2.0 - 1.0;
        let a = t * twist * TAU + spin;
        let a2 = a + PI;
        let left = vec2<f32>(cos(a) * radius * gap, t * 0.95);
        let right = vec2<f32>(cos(a2) * radius * (-gap), t * 0.95);
        let d = sd_segment(uv, left * vec2<f32>(0.7 + 0.3 * sin(a), 1.0), right * vec2<f32>(0.7 + 0.3 * sin(a2), 1.0));
        c = c + theme_color(p(6u) + 0.35) * smoothstep(thick * 1.4, 0.0, d) * 0.7;
    }

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
