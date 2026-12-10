#include "common.wgsl"

// Instanced additive capsules (segments and points) in scene space:
// x right in -aspect/2..aspect/2, y down in -0.5..0.5. Must match `Glow` in src/scenes/glow.rs.
struct GlowIn {
    // a.xy, b.xy
    @location(0) ab: vec4<f32>,
    // hue, intensity, core width (radius), halo radius
    @location(1) shape: vec4<f32>,
    // halo gain, core whitening, taper (b-end radius scale), unused
    @location(2) extra: vec4<f32>,
};

struct GlowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    // segment length, core radius, halo radius, quad radius
    @location(1) @interpolate(flat) seg: vec4<f32>,
    @location(2) @interpolate(flat) color: vec3<f32>,
    // intensity, halo gain, whitening, taper
    @location(3) @interpolate(flat) gain: vec4<f32>,
};

@vertex
fn vs_glow(@builtin(vertex_index) vi: u32, g: GlowIn) -> GlowOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let corner = corners[vi];
    let px = 1.0 / audio.resolution.y;
    let a = g.ab.xy;
    let b = g.ab.zw;

    // Cores thinner than a pixel alias and shimmer; widen them and dim to conserve energy.
    var w = g.shape.z;
    var intensity = g.shape.y;
    let w_min = 0.7 * px;
    if (w < w_min) {
        intensity = intensity * w / w_min;
        w = w_min;
    }
    let halo = max(g.shape.w, w);
    let reach = select(w, halo * 2.6, g.extra.x > 0.0) + 1.5 * px;

    let ab = b - a;
    let len = length(ab);
    let dir = select(vec2<f32>(1.0, 0.0), ab / max(len, 1e-6), len > 1e-6);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let along = mix(-reach, len + reach, corner.x);
    let across = corner.y * reach;
    let pos = a + dir * along + nrm * across;

    var o: GlowOut;
    o.clip = vec4<f32>(pos.x / audio.aspect * 2.0, -pos.y * 2.0, 0.0, 1.0);
    o.local = vec2<f32>(along, across);
    o.seg = vec4<f32>(len, w, halo, reach);
    o.color = max(theme_color(g.shape.x), vec3<f32>(0.0));
    o.gain = vec4<f32>(intensity, g.extra.x, g.extra.y, g.extra.z);
    return o;
}

@fragment
fn fs_glow(in: GlowOut) -> @location(0) vec4<f32> {
    let len = in.seg.x;
    let t = clamp(in.local.x, 0.0, len);
    let taper = mix(1.0, in.gain.w, select(0.0, t / len, len > 1e-6));
    let d = length(vec2<f32>(in.local.x - t, in.local.y));
    let px = 1.0 / audio.resolution.y;
    let w = in.seg.y * max(taper, 0.05);
    let core = clamp((w - d) / px + 0.5, 0.0, 1.0);
    let h = d / (in.seg.z * max(taper, 0.2));
    // Tight gaussian plus a short inverse-square tail reads as light rather than a blur.
    let halo = (exp(-h * h * 2.2) * 0.75 + 0.25 / (1.0 + h * h * 10.0)) * smoothstep(in.seg.w, in.seg.w * 0.6, d);
    let hot = mix(in.color, vec3<f32>(max(in.color.r, max(in.color.g, in.color.b))), in.gain.z);
    let c = (hot * core + in.color * halo * in.gain.y) * in.gain.x;
    return vec4<f32>(c, 1.0);
}
