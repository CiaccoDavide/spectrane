#include "common.wgsl"

// Must match `SourceCompUniform` in src/render/source_comp.rs.
struct Comp {
    style: f32,
    amount: f32,
    order: f32,
    param_a: f32,
    param_b: f32,
    key_enabled: f32,
    key_range: f32,
    key_soft: f32,
    key_r: f32,
    key_g: f32,
    key_b: f32,
    mask_enabled: f32,
};

@group(1) @binding(0) var gen_tex: texture_2d<f32>;
@group(1) @binding(1) var vid_tex: texture_2d<f32>;
@group(1) @binding(2) var<uniform> comp: Comp;
@group(1) @binding(3) var mask_tex: texture_2d<f32>;

fn gen_sample(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(gen_tex, linear_clamp, uv, 0.0).rgb;
}

fn vid_sample(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(vid_tex, linear_clamp, uv, 0.0).rgb;
}

fn mask_sample(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(mask_tex, linear_clamp, uv, 0.0).r;
}

fn screen_blend(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return 1.0 - (1.0 - a) * (1.0 - b);
}

fn sobel_edge(uv: vec2<f32>) -> f32 {
    let t = 1.0 / vec2<f32>(textureDimensions(vid_tex));
    let tl = luma(vid_sample(uv + t * vec2<f32>(-1.0, -1.0)));
    let tc = luma(vid_sample(uv + t * vec2<f32>(0.0, -1.0)));
    let tr = luma(vid_sample(uv + t * vec2<f32>(1.0, -1.0)));
    let ml = luma(vid_sample(uv + t * vec2<f32>(-1.0, 0.0)));
    let mr = luma(vid_sample(uv + t * vec2<f32>(1.0, 0.0)));
    let bl = luma(vid_sample(uv + t * vec2<f32>(-1.0, 1.0)));
    let bc = luma(vid_sample(uv + t * vec2<f32>(0.0, 1.0)));
    let br = luma(vid_sample(uv + t * vec2<f32>(1.0, 1.0)));
    let gx = -tl - 2.0 * ml - bl + tr + 2.0 * mr + br;
    let gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
    return clamp(length(vec2<f32>(gx, gy)), 0.0, 1.0);
}

fn kaleido_uv(uv: vec2<f32>, segments: f32) -> vec2<f32> {
    let aspect = vec2<f32>(audio.aspect, 1.0);
    var q = (uv - 0.5) * aspect;
    let k = max(segments, 2.0);
    let step = TAU / k;
    var a = atan2(q.y, q.x);
    a = a - step * floor(a / step);
    a = abs(a - step * 0.5);
    q = length(q) * vec2<f32>(cos(a), sin(a));
    return q / aspect + 0.5;
}

/// Video keep-alpha: 1 = show video contribution, 0 = fall back to generated.
fn video_alpha(v: vec3<f32>, uv: vec2<f32>) -> f32 {
    var a = 1.0;
    if (comp.key_enabled > 0.5) {
        let key = vec3<f32>(comp.key_r, comp.key_g, comp.key_b);
        let d = distance(v, key);
        let soft = max(comp.key_soft, 0.001);
        // Near key colour → transparent (a→0).
        a = a * smoothstep(comp.key_range, comp.key_range + soft, d);
    }
    if (comp.mask_enabled > 0.5) {
        // White keeps, black excludes.
        a = a * mask_sample(uv);
    }
    return clamp(a, 0.0, 1.0);
}

@fragment
fn fs_comp(in: FsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let amt = clamp(comp.amount, 0.0, 1.0);
    let style = u32(comp.style + 0.5);
    let gen_over = comp.order > 0.5;

    var g = gen_sample(uv);
    var v = vid_sample(uv);
    var outc = g;

    if (style == 0u) {
        outc = select(mix(g, v, amt), mix(v, g, amt), gen_over);
    } else if (style == 1u) {
        let lit = screen_blend(min(g, vec3<f32>(1.0)), v * amt);
        outc = mix(g, lit, amt);
    } else if (style == 2u) {
        outc = mix(g, g * mix(vec3<f32>(1.0), v, amt), amt);
    } else if (style == 3u) {
        let k = 1.0 - smoothstep(amt * 0.4, amt * 0.4 + comp.param_a * 0.5 + 0.05, luma(v));
        outc = mix(v, g, k);
    } else if (style == 4u) {
        let k = 1.0 - smoothstep(amt * 0.4, amt * 0.4 + comp.param_a * 0.5 + 0.05, luma(g / (g + 1.0)));
        outc = mix(g, v, k * amt);
    } else if (style == 5u) {
        let ang = abs(atan2(uv.y - 0.5, (uv.x - 0.5) * audio.aspect)) / PI;
        let s = spectrum(ang, 0.0);
        let m = smoothstep(0.1, 0.1 + comp.param_a, s) * amt;
        outc = mix(g, v, m);
    } else if (style == 6u) {
        let warp = (luma(g / (g + 1.0)) - 0.5) * (0.02 + amt * 0.08) * (0.5 + audio.flux + audio.bass) * (0.5 + comp.param_a);
        let uvd = clamp(uv + vec2<f32>(warp, -warp * 0.6), vec2<f32>(0.0), vec2<f32>(1.0));
        v = vid_sample(uvd);
        outc = mix(g, v, amt);
    } else if (style == 7u) {
        let ang = comp.param_b * TAU;
        let dir = vec2<f32>(cos(ang), sin(ang));
        let p = dot(uv - 0.5, dir) * 0.5 + 0.5;
        let edge = fract(audio.beat_phase + amt * 0.5);
        let soft = 0.02 + comp.param_a * 0.08;
        let m = smoothstep(edge - soft, edge + soft, p);
        outc = mix(g, v, m);
    } else if (style == 8u) {
        let e = sobel_edge(uv);
        let m = smoothstep(0.05, 0.05 + comp.param_a * 0.4, e) * amt;
        outc = mix(v * 0.35, g, m) + g * e * 0.35 * amt;
    } else if (style == 9u) {
        let grey = vec3<f32>(luma(v));
        let accent = theme_color(audio.centroid * 0.5 + audio.time * 0.02) * (0.2 + audio.mid + audio.high);
        outc = mix(g, grey + accent * amt, amt * (0.4 + audio.presence * 0.6));
    } else if (style == 10u) {
        let segs = 4.0 + floor(comp.param_b * 8.0);
        let kuv = kaleido_uv(uv, segs);
        v = vid_sample(clamp(kuv, vec2<f32>(0.0), vec2<f32>(1.0)));
        outc = mix(g, v, amt * presence());
    } else {
        let levels = 2.0 + floor(comp.param_b * 6.0);
        let a = floor(g * levels) / levels;
        let b = floor(v * levels) / levels;
        let n = hash21(in.pos.xy + vec2<f32>(audio.frame)) - 0.5;
        let m = smoothstep(0.45 - comp.param_a * 0.2, 0.55 + comp.param_a * 0.2, luma(v) + n * 0.08);
        outc = mix(a, b, m * amt);
        outc = outc + n * 0.04 * amt;
    }

    // Chroma key + freehand exclude: fall back to generated where video is keyed/masked out.
    let vid_a = video_alpha(v, uv);
    outc = mix(g, outc, vid_a);

    return vec4<f32>(outc, 1.0);
}
