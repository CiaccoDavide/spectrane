#include "common.wgsl"

// Must match `PostUniform` in src/render/post.rs.
struct Post {
    threshold: f32,
    knee: f32,
    bloom: f32,
    exposure: f32,
    chroma: f32,
    vignette: f32,
    grain: f32,
    saturation: f32,
    contrast: f32,
    bloom_radius: f32,
    beat_flash: f32,
    _pad: f32,
};

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var src2: texture_2d<f32>;
@group(1) @binding(2) var<uniform> post: Post;

fn src_texel() -> vec2<f32> {
    return 1.0 / vec2<f32>(textureDimensions(src));
}

fn s(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(src, linear_clamp, uv, 0.0).rgb;
}

// 13-tap downsample (Jimenez 2014), offsets in source texels.
fn downsample13(uv: vec2<f32>) -> vec3<f32> {
    let t = src_texel();
    let a = s(uv + t * vec2<f32>(-2.0, -2.0));
    let b = s(uv + t * vec2<f32>(0.0, -2.0));
    let c = s(uv + t * vec2<f32>(2.0, -2.0));
    let d = s(uv + t * vec2<f32>(-2.0, 0.0));
    let e = s(uv);
    let f = s(uv + t * vec2<f32>(2.0, 0.0));
    let g = s(uv + t * vec2<f32>(-2.0, 2.0));
    let h = s(uv + t * vec2<f32>(0.0, 2.0));
    let i = s(uv + t * vec2<f32>(2.0, 2.0));
    let j = s(uv + t * vec2<f32>(-1.0, -1.0));
    let k = s(uv + t * vec2<f32>(1.0, -1.0));
    let l = s(uv + t * vec2<f32>(-1.0, 1.0));
    let m = s(uv + t * vec2<f32>(1.0, 1.0));
    var o = e * 0.125;
    o = o + (a + c + g + i) * 0.03125;
    o = o + (b + d + f + h) * 0.0625;
    o = o + (j + k + l + m) * 0.125;
    return o;
}

fn soft_threshold(c: vec3<f32>) -> vec3<f32> {
    let br = max(c.r, max(c.g, c.b));
    let knee = post.threshold * post.knee + 1e-5;
    var soft = clamp(br - post.threshold + knee, 0.0, 2.0 * knee);
    soft = soft * soft / (4.0 * knee);
    let contrib = max(soft, br - post.threshold) / max(br, 1e-5);
    return c * contrib;
}

@fragment
fn fs_prefilter(in: FsOut) -> @location(0) vec4<f32> {
    let c = min(downsample13(in.uv), vec3<f32>(64.0));
    return vec4<f32>(soft_threshold(c), 1.0);
}

@fragment
fn fs_downsample(in: FsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(downsample13(in.uv), 1.0);
}

// 3x3 tent upsample, blended additively into the next larger mip.
@fragment
fn fs_upsample(in: FsOut) -> @location(0) vec4<f32> {
    let t = src_texel() * post.bloom_radius;
    var o = s(in.uv) * 4.0;
    o = o + (s(in.uv + vec2<f32>(t.x, 0.0)) + s(in.uv - vec2<f32>(t.x, 0.0)) + s(in.uv + vec2<f32>(0.0, t.y)) + s(in.uv - vec2<f32>(0.0, t.y))) * 2.0;
    o = o + s(in.uv + t) + s(in.uv - t) + s(in.uv + vec2<f32>(t.x, -t.y)) + s(in.uv + vec2<f32>(-t.x, t.y));
    return vec4<f32>(o / 16.0, 1.0);
}

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_composite(in: FsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let d = uv - 0.5;
    let ca = post.chroma * 0.006 * (1.0 + 2.0 * audio.onset);
    let r = textureSampleLevel(src, linear_clamp, uv - d * ca, 0.0).r;
    let g = textureSampleLevel(src, linear_clamp, uv, 0.0).g;
    let b = textureSampleLevel(src, linear_clamp, uv + d * ca, 0.0).b;
    var c = vec3<f32>(r, g, b);
    // The upsample chain sums every mip level, so normalize by the pyramid depth.
    c = c + textureSampleLevel(src2, linear_clamp, uv, 0.0).rgb * post.bloom * (1.0 / 6.0);
    c = c * post.exposure * (1.0 + post.beat_flash * audio.beat * 0.6);
    c = aces(c);

    let l = luma(c);
    c = max(mix(vec3<f32>(l), c, post.saturation), vec3<f32>(0.0));
    c = mix(c, c * c * (3.0 - 2.0 * c), post.contrast);

    let vd = length(d * vec2<f32>(audio.aspect, 1.0)) / length(vec2<f32>(audio.aspect, 1.0) * 0.5);
    c = c * mix(1.0, smoothstep(1.15, 0.25, vd), post.vignette);

    // Grain in perceptual (gamma ~2) space: the target is sRGB-encoded, so linear noise would flood the blacks.
    let n = hash21(in.pos.xy + vec2<f32>(audio.frame * 17.0, audio.frame * 31.0)) - 0.5;
    var gc = sqrt(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    gc = gc + n * post.grain * 0.05 * (0.35 + 0.65 * sqrt(l));
    c = gc * gc;
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
