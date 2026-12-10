#include "common.wgsl"

struct U {
    p: array<vec4<f32>, 4>,
    misc: vec4<f32>,
};

@group(1) @binding(0) var<uniform> u: U;

fn p(i: u32) -> f32 { return u.p[i / 4u][i % 4u]; }

@fragment
fn fs_main(in: FsOut) -> @location(0) vec4<f32> {
    let gate = presence();
    if (gate < 0.01) {
        return vec4<f32>(0.0);
    }

    let uv = in.uv;
    let horizon = 0.52;
    var c = vec3<f32>(0.0);

    // Sky gradient + sun disc.
    if (uv.y < horizon) {
        let sky_t = 1.0 - uv.y / horizon;
        c = mix(theme_color(p(6u) + 0.15), theme_color(p(6u) - 0.1) * 0.15, sky_t);
        let sun_p = vec2<f32>(0.5, horizon - 0.08);
        let sun_r = p(0u) * (0.85 + u.misc.y * 0.4);
        let sd = length((uv - sun_p) * vec2<f32>(audio.aspect, 1.0));
        let sun = smoothstep(sun_r, sun_r * 0.55, sd);
        let glow = exp(-sd * 6.0) * p(3u);
        // Banded sun stripes.
        let bands = step(0.45, fract((uv.y - sun_p.y) * 28.0));
        c = c + theme_color(p(6u) + 0.05) * (sun * bands + glow * 0.6) * gate;
    } else {
        // Perspective grid floor.
        let persp = p(4u);
        let py = (uv.y - horizon) / (1.0 - horizon);
        let z = py * persp + 0.02;
        let x = (uv.x - 0.5) * audio.aspect / z;
        let gy = fract(1.0 / z + u.misc.x);
        let gx = fract(x * 0.85);
        let lw = 0.012 * p(7u) / z;
        let line = max(smoothstep(lw, 0.0, abs(gx - 0.5) * 2.0), smoothstep(lw * 1.4, 0.0, abs(gy - 0.5) * 2.0));
        let fog = exp(-py * 2.2);
        c = theme_color(p(6u) + 0.55) * line * fog * (0.55 + audio.mid * 0.6) * gate;

        // Chrome hills silhouette.
        let hill = p(2u) * (0.12 + 0.08 * sin(x * 0.55) + 0.05 * sin(x * 1.7 + audio.time));
        let hill_y = horizon + hill * (1.0 - horizon);
        if (uv.y < hill_y) {
            let chrome = theme_color(p(6u) + 0.4 + spectrum(uv.x, 0.0) * 0.1);
            c = mix(c, chrome * (0.4 + 0.6 * gate), smoothstep(hill_y, hill_y - 0.01, uv.y));
        }
    }

    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
