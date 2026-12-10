#include "common.wgsl"

struct U {
    p: array<vec4<f32>, 4>,
    cam_pos: vec4<f32>,
    cam_fwd: vec4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    misc: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: U;

fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

fn sd_blob(pos: vec3<f32>) -> f32 {
    let displace = p(0u) * (0.5 + audio.bass);
    var d = 1e9;
    let n = i32(clamp(p(7u), 1.0, 5.0));
    for (var i = 0; i < 5; i = i + 1) {
        if (i >= n) { break; }
        let fi = f32(i);
        let center = vec3<f32>(
            sin(u.misc.x * 0.7 + fi * 2.1) * 0.9,
            cos(u.misc.x * 0.5 + fi * 1.3) * 0.55,
            sin(u.misc.x * 0.4 + fi) * 0.9
        );
        let r = 0.55 + displace * 0.35 * sin(u.misc.x * 2.0 + fi * 3.0 + spectrum(fi * 0.2, 0.0) * 4.0);
        d = min(d, length(pos - center) - r);
    }
    // Soft union inflate.
    return d - 0.08;
}

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.02) {
        return vec4<f32>(0.0);
    }

    let uv = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let ro = u.cam_pos.xyz;
    let rd = normalize(u.cam_fwd.xyz + uv.x * u.cam_right.xyz + uv.y * u.cam_up.xyz);

    var t = 0.0;
    var hit = 0.0;
    let steps = i32(clamp(p(8u), 16.0, 140.0));
    for (var i = 0; i < 140; i = i + 1) {
        if (i >= steps) { break; }
        let d = sd_blob(ro + rd * t);
        if (d < 0.002) { hit = 1.0; break; }
        t = t + max(d, 0.01);
        if (t > 20.0) { break; }
    }

    var c = theme_color(p(6u) + 0.55) * 0.04 * gate; // flat backdrop wash
    if (hit > 0.5) {
        let pos = ro + rd * t;
        let e = 0.008;
        let nrm = normalize(vec3<f32>(
            sd_blob(pos + vec3<f32>(e, 0.0, 0.0)) - sd_blob(pos - vec3<f32>(e, 0.0, 0.0)),
            sd_blob(pos + vec3<f32>(0.0, e, 0.0)) - sd_blob(pos - vec3<f32>(0.0, e, 0.0)),
            sd_blob(pos + vec3<f32>(0.0, 0.0, e)) - sd_blob(pos - vec3<f32>(0.0, 0.0, e))
        ));
        let lit = max(dot(nrm, normalize(vec3<f32>(0.4, 0.8, 0.3))), 0.0);
        let bands = max(p(1u), 2.0);
        let cel = floor(lit * bands) / bands;
        let fill = theme_color(p(6u) + cel * 0.15) * p(3u);
        // Ink outline via depth/normal edge.
        let edge = pow(1.0 - max(dot(nrm, -rd), 0.0), 2.5 * p(2u));
        let ink = smoothstep(0.35, 0.85, edge);
        c = mix(fill, theme_color(p(6u) - 0.1) * 0.05, ink);
        c = c * gate;
    }

    c = c * p(5u);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
