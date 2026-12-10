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

// 4D fold projected to 3D — flux twists the W slice.
fn de_hyper(p0: vec3<f32>) -> vec2<f32> {
    var p4 = vec4<f32>(p0, p(2u) * sin(u.misc.x * 0.4 + u.misc.y));
    var s = 1.0;
    var trap = 1e9;
    let fold = p(0u);
    let twist = p(1u);
    let iters = i32(clamp(p(8u), 3.0, 14.0));
    for (var i = 0; i < 14; i = i + 1) {
        if (i >= iters) { break; }
        p4 = abs(p4);
        if (p4.x < p4.y) { p4 = vec4<f32>(p4.y, p4.x, p4.z, p4.w); }
        if (p4.x < p4.z) { p4 = vec4<f32>(p4.z, p4.y, p4.x, p4.w); }
        if (p4.y < p4.w) { p4 = vec4<f32>(p4.x, p4.w, p4.z, p4.y); }
        let a = twist + u.misc.y * 0.5;
        let ca = cos(a);
        let sa = sin(a);
        let xz = vec2<f32>(p4.x * ca - p4.z * sa, p4.x * sa + p4.z * ca);
        p4 = vec4<f32>(xz.x, p4.y, xz.y, p4.w);
        p4 = p4 * fold - vec4<f32>(1.0, 1.0, 1.0, 0.6) * (fold - 1.0);
        s = s * fold;
        trap = min(trap, length(p4.xyz));
    }
    return vec2<f32>((length(p4.xyz) - 0.9) / s, trap);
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
    var trap = 1.0;
    var hit = 0.0;
    let steps = i32(clamp(p(9u), 16.0, 160.0));
    for (var i = 0; i < 160; i = i + 1) {
        if (i >= steps) { break; }
        let m = de_hyper(ro + rd * t);
        trap = m.y;
        if (m.x < 0.0015) { hit = 1.0; break; }
        t = t + clamp(m.x, 0.008, 0.4);
        if (t > 18.0) { break; }
    }

    var c = vec3<f32>(0.0);
    if (hit > 0.5) {
        let pos = ro + rd * t;
        let e = 0.006;
        let n = normalize(vec3<f32>(
            de_hyper(pos + vec3<f32>(e, 0.0, 0.0)).x - de_hyper(pos - vec3<f32>(e, 0.0, 0.0)).x,
            de_hyper(pos + vec3<f32>(0.0, e, 0.0)).x - de_hyper(pos - vec3<f32>(0.0, e, 0.0)).x,
            de_hyper(pos + vec3<f32>(0.0, 0.0, e)).x - de_hyper(pos - vec3<f32>(0.0, 0.0, e)).x
        ));
        let fres = pow(1.0 - max(dot(n, -rd), 0.0), 2.0);
        let col = theme_color(p(7u) + trap * 0.35 + fres * 0.2);
        let glow = exp(-trap * 2.0) * p(3u);
        let fog = exp(-t * p(4u) * 0.12);
        c = (col * (0.35 + fres) + theme_color(p(7u) + 0.4) * glow) * fog * gate;
    } else {
        c = theme_color(p(7u) + 0.6) * 0.03 * gate * exp(-length(uv) * 1.5);
    }

    c = c * p(6u);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
