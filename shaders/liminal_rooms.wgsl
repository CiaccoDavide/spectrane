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

fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

fn map_scene(pos: vec3<f32>) -> f32 {
    let w = p(0u);
    let h = p(7u);
    // Infinite corridor shell (negative space = walkable).
    let hall = -sd_box(vec3<f32>(pos.x, pos.y, 0.0), vec3<f32>(w, h, 1000.0));
    // Periodic door recesses.
    let cell = 4.0;
    let local_z = pos.z - cell * round(pos.z / cell);
    let door = sd_box(vec3<f32>(abs(pos.x) - w, pos.y + 0.2, local_z), vec3<f32>(0.35 * p(4u), 0.7, 0.55));
    return min(hall, door);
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
    let steps = i32(clamp(p(8u), 16.0, 120.0));
    for (var i = 0; i < 120; i = i + 1) {
        if (i >= steps) { break; }
        let d = map_scene(ro + rd * t);
        if (d < 0.002) { hit = 1.0; break; }
        t = t + max(d, 0.01);
        if (t > 40.0) { break; }
    }

    var c = vec3<f32>(0.0);
    if (hit > 0.5) {
        let pos = ro + rd * t;
        let e = 0.01;
        let n = normalize(vec3<f32>(
            map_scene(pos + vec3<f32>(e, 0.0, 0.0)) - map_scene(pos - vec3<f32>(e, 0.0, 0.0)),
            map_scene(pos + vec3<f32>(0.0, e, 0.0)) - map_scene(pos - vec3<f32>(0.0, e, 0.0)),
            map_scene(pos + vec3<f32>(0.0, 0.0, e)) - map_scene(pos - vec3<f32>(0.0, 0.0, e))
        ));
        // Soft fluorescent overhead.
        let flicker = 0.85 + 0.15 * sin(u.misc.x * 11.0 + pos.z) * p(2u) * (0.5 + audio.flux);
        let light = max(dot(n, normalize(vec3<f32>(0.0, 1.0, 0.2))), 0.0) * flicker;
        let ambient = 0.12 + 0.08 * gate;
        let fog_amt = 1.0 - exp(-t * p(3u) * 0.08);
        let wall = theme_color(p(6u) + 0.4) * 0.35 + vec3<f32>(0.55, 0.58, 0.52) * 0.25;
        c = wall * (ambient + light * 0.9);
        c = mix(c, theme_color(p(6u)) * 0.08, fog_amt);
        // Presence collapses the corridor into dark.
        c = c * gate;
    }

    c = c * p(5u);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
