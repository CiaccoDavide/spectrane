#include "common.wgsl"

// Catmull-Rom upscale of a reduced-resolution scene render (9 bilinear taps).
@group(1) @binding(0) var low: texture_2d<f32>;

fn tap(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(low, linear_clamp, uv, 0.0).rgb;
}

@fragment
fn fs_upscale(in: FsOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(low));
    let sp = in.uv * size;
    let tc = floor(sp - 0.5) + 0.5;
    let f = sp - tc;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let o12 = w2 / w12;
    let t0 = (tc - 1.0) / size;
    let t3 = (tc + 2.0) / size;
    let t12 = (tc + o12) / size;
    var c = vec3<f32>(0.0);
    c = c + tap(vec2<f32>(t0.x, t0.y)) * w0.x * w0.y;
    c = c + tap(vec2<f32>(t12.x, t0.y)) * w12.x * w0.y;
    c = c + tap(vec2<f32>(t3.x, t0.y)) * w3.x * w0.y;
    c = c + tap(vec2<f32>(t0.x, t12.y)) * w0.x * w12.y;
    c = c + tap(vec2<f32>(t12.x, t12.y)) * w12.x * w12.y;
    c = c + tap(vec2<f32>(t3.x, t12.y)) * w3.x * w12.y;
    c = c + tap(vec2<f32>(t0.x, t3.y)) * w0.x * w3.y;
    c = c + tap(vec2<f32>(t12.x, t3.y)) * w12.x * w3.y;
    c = c + tap(vec2<f32>(t3.x, t3.y)) * w3.x * w3.y;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
