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

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// Blob centres and radii are per-frame constants; hoisted out of the march so each step is cheap.
var<private> centers: array<vec4<f32>, 5>;
var<private> blob_count: i32;

fn setup_blobs() {
    let displace = p(0u) * (0.5 + audio.bass);
    blob_count = i32(clamp(p(7u), 1.0, 5.0));
    for (var i = 0; i < 5; i = i + 1) {
        let fi = f32(i);
        let c = vec3<f32>(
            sin(u.misc.x * 0.7 + fi * 2.1) * 0.9,
            cos(u.misc.x * 0.5 + fi * 1.3) * 0.55,
            sin(u.misc.x * 0.4 + fi) * 0.9
        );
        let r = 0.55 + displace * 0.35 * sin(u.misc.x * 2.0 + fi * 3.0 + spectrum(fi * 0.2, 0.0) * 4.0);
        centers[i] = vec4<f32>(c, r);
    }
}

fn sd_blob(pos: vec3<f32>) -> f32 {
    var d = 1e9;
    for (var i = 0; i < 5; i = i + 1) {
        if (i >= blob_count) { break; }
        let b = centers[i];
        // Smooth union: blobs merge like metaballs instead of intersecting with hard creases.
        d = smin(d, length(pos - b.xyz) - b.w, 0.45);
    }
    return d - 0.04;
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

    // Graphic backdrop: soft radial gradient with halftone dots, the classic cel-print feel.
    let r = length(uv);
    let dots_uv = in.uv * vec2<f32>(audio.aspect, 1.0) * 90.0;
    let dot_mask = smoothstep(0.32, 0.22, length(fract(dots_uv) - 0.5)) * smoothstep(0.2, 0.9, r);
    var c = (theme_color(p(6u) + 0.55) * (0.09 - r * 0.05) + theme_color(p(6u) + 0.5) * dot_mask * 0.07) * gate;

    setup_blobs();
    var t = 0.0;
    var hit = 0.0;
    // Bounding sphere: rays that miss it skip the march entirely.
    let bound = 2.6;
    let bb = dot(ro, rd);
    let disc = bb * bb - (dot(ro, ro) - bound * bound);
    if (disc > 0.0) {
        t = max(-bb - sqrt(disc), 0.0);
        let t_far = -bb + sqrt(disc);
        let steps = i32(clamp(p(8u), 16.0, 140.0));
        for (var i = 0; i < 140; i = i + 1) {
            if (i >= steps) { break; }
            let d = sd_blob(ro + rd * t);
            if (d < 0.002 * (1.0 + t)) { hit = 1.0; break; }
            t = t + max(d, 0.005);
            if (t > t_far) { break; }
        }
    }

    if (hit > 0.5) {
        let pos = ro + rd * t;
        let e = 0.004;
        let k = vec2<f32>(1.0, -1.0);
        let nrm = normalize(
            k.xyy * sd_blob(pos + k.xyy * e) +
            k.yyx * sd_blob(pos + k.yyx * e) +
            k.yxy * sd_blob(pos + k.yxy * e) +
            k.xxx * sd_blob(pos + k.xxx * e)
        );
        let l = normalize(vec3<f32>(0.4, 0.8, 0.3));
        let lit = max(dot(nrm, l), 0.0);
        let bands = max(p(1u), 2.0);
        // Anti-aliased band edges: a little smoothing at each step instead of a hard floor.
        let x = lit * bands;
        let cel = (floor(x) + smoothstep(0.94, 1.0, fract(x))) / bands;
        let fill = theme_color(p(6u) + cel * 0.15) * p(3u) * (0.35 + cel * 0.9);
        // Hard-edged specular dot, then ink outline from the silhouette.
        let spec = smoothstep(0.985, 0.99, max(dot(nrm, normalize(l - rd)), 0.0));
        let edge = pow(1.0 - max(dot(nrm, -rd), 0.0), 2.5 * p(2u));
        let ink = smoothstep(0.5, 0.6, edge);
        c = mix(fill + vec3<f32>(spec) * 0.6 * p(3u), theme_color(p(6u) - 0.1) * 0.03, ink);
        c = c * gate;
    }

    c = c * p(5u);
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
