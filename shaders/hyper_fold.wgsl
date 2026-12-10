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
    // KIFS needs a scale near 2: below ~1.6 the attractor collapses and nothing is hit.
    let fold = 1.6 + p(0u) * 0.5;
    let twist = p(1u);
    let iters = i32(clamp(p(8u), 3.0, 14.0));
    for (var i = 0; i < 14; i = i + 1) {
        if (i >= iters) { break; }
        p4 = abs(p4);
        if (p4.x < p4.y) { p4 = vec4<f32>(p4.y, p4.x, p4.z, p4.w); }
        if (p4.x < p4.z) { p4 = vec4<f32>(p4.z, p4.y, p4.x, p4.w); }
        if (p4.y < p4.w) { p4 = vec4<f32>(p4.x, p4.w, p4.z, p4.y); }
        // Per-fold rotation above ~0.9 rad scatters the attractor into empty space.
        let a = (twist + u.misc.y * 0.5) * 0.3;
        let ca = cos(a);
        let sa = sin(a);
        let xz = vec2<f32>(p4.x * ca - p4.z * sa, p4.x * sa + p4.z * ca);
        p4 = vec4<f32>(xz.x, p4.y, xz.y, p4.w);
        p4 = p4 * fold - vec4<f32>(1.0, 1.0, 1.0, 0.6) * (fold - 1.0);
        s = s * fold;
        trap = min(trap, length(p4.xyz));
    }
    let q = abs(p4.xyz) - vec3<f32>(1.0);
    let box = length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
    return vec2<f32>(box / s, trap);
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
    var near = 0.0;
    let steps = i32(clamp(p(9u), 16.0, 160.0));
    // Stop once the surface is inside one pixel's cone: cheaper and less aliasing on grazing folds.
    let pix = 1.5 / audio.resolution.y;
    var i = 0;
    for (; i < 160; i = i + 1) {
        if (i >= steps) { break; }
        let m = de_hyper(ro + rd * t);
        trap = m.y;
        near = near + exp(-m.x * 60.0) * 0.015;
        if (m.x < max(0.0008, pix * t)) { hit = 1.0; break; }
        t = t + clamp(m.x * 0.9, 0.004, 0.4);
        if (t > 18.0) { break; }
    }

    var c = vec3<f32>(0.0);
    if (hit > 0.5) {
        let pos = ro + rd * t;
        let e = max(0.002, pix * t);
        let k = vec2<f32>(1.0, -1.0);
        let n = normalize(
            k.xyy * de_hyper(pos + k.xyy * e).x +
            k.yyx * de_hyper(pos + k.yyx * e).x +
            k.yxy * de_hyper(pos + k.yxy * e).x +
            k.xxx * de_hyper(pos + k.xxx * e).x
        );
        let ao = 1.0 - f32(i) / f32(max(steps, 1));
        let fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
        let l = normalize(vec3<f32>(0.4, 0.7, -0.5));
        let diff = max(dot(n, l), 0.0);
        let spec = pow(max(dot(n, normalize(l - rd)), 0.0), 32.0);
        let col = theme_color(p(7u) + trap * 0.35 + fres * 0.2);
        let glow = exp(-trap * 2.0) * p(3u);
        let fog = exp(-t * p(4u) * 0.12);
        c = (col * (0.12 + diff * 0.7) * ao * ao + theme_color(p(7u) + 0.45) * fres * 0.6 * ao + vec3<f32>(spec) * 0.35 * ao + theme_color(p(7u) + 0.4) * glow * 0.6) * fog * gate;
    } else {
        c = theme_color(p(7u) + 0.6) * 0.03 * gate * exp(-length(uv) * 1.5);
    }
    // Soft halo where rays skim the fold without hitting it.
    let halo = 1.0 - exp(-near);
    c = c + theme_color(p(7u) + 0.3 + halo * 0.2) * halo * 0.35 * p(3u) * gate;

    c = c * p(6u);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
