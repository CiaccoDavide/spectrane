#include "common.wgsl"

// Must match `MixUniform` in src/scenes/mod.rs.
struct Mix {
    t: f32,
    style: f32,
    seed: f32,
    _pad: f32,
};

@group(1) @binding(0) var tex_a: texture_2d<f32>;
@group(1) @binding(1) var tex_b: texture_2d<f32>;
@group(1) @binding(2) var<uniform> mixu: Mix;

// Transition masks only need 2D noise; the seed just offsets the domain.
fn fbm2(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        sum = sum + amp * noise2(q);
        q = q * 2.03 + vec2<f32>(1.7, 9.2);
        amp = amp * 0.5;
    }
    return sum;
}

@fragment
fn fs_mix(in: FsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let a = textureSampleLevel(tex_a, linear_clamp, uv, 0.0).rgb;
    let b = textureSampleLevel(tex_b, linear_clamp, uv, 0.0).rgb;
    let t = clamp(mixu.t, 0.0, 1.0);
    let style = u32(mixu.style + 0.5);
    var c: vec3<f32>;

    if (style == 0u) {
        c = mix(a, b, smoothstep(0.0, 1.0, t));
    } else if (style == 1u) {
        let p = vec2<f32>(uv.x * audio.aspect, uv.y) * 3.0;
        let n = fbm2(p + mixu.seed * 7.3) * 0.5 + 0.5;
        let edge = t * 1.3 - 0.15;
        let m = smoothstep(edge - 0.06, edge + 0.06, n);
        let glow = (1.0 - abs(n - edge) / 0.06) * (1.0 + 4.0 * audio.bass);
        c = mix(b, a, m) + spectral(n + audio.time * 0.1, 0.0) * max(glow, 0.0) * 1.5 * (1.0 - abs(t * 2.0 - 1.0));
    } else if (style == 2u) {
        let d = uv - 0.5;
        let ang = atan2(d.y, d.x) / TAU + 0.5;
        let r = length(d * vec2<f32>(audio.aspect, 1.0));
        let ripple = spectrum(ang, 0.0) * 0.12;
        let edge = t * 1.2;
        let m = smoothstep(edge - 0.02, edge + 0.02, r + ripple);
        c = mix(b, a, m);
    } else if (style == 3u) {
        let k = luma(a / (a + 1.0));
        let m = smoothstep(t - 0.1, t + 0.1, k * 0.9 + 0.05);
        c = mix(b, a, select(m, 0.0, t >= 0.999));
    } else if (style == 4u) {
        // Glitch slice: horizontal bands offset between A and B.
        let band = floor(uv.y * (18.0 + audio.bass * 24.0));
        let off = (hash11(u32(band) + u32(mixu.seed * 100.0)) - 0.5) * 0.2 * (0.4 + audio.bass);
        let uva = clamp(uv + vec2<f32>(off * (1.0 - t), 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
        let uvb = clamp(uv - vec2<f32>(off * t, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
        let aa = textureSampleLevel(tex_a, linear_clamp, uva, 0.0).rgb;
        let bb = textureSampleLevel(tex_b, linear_clamp, uvb, 0.0).rgb;
        let cut = step(fract(band * 0.17 + mixu.seed), t);
        c = mix(aa, bb, cut);
        c = c + vec3<f32>(off * 2.0, -off, off) * (1.0 - abs(t * 2.0 - 1.0)) * 0.4;
    } else if (style == 5u) {
        // Light leak: warm overexposed wipe from the side.
        let wipe = smoothstep(t - 0.15, t + 0.05, uv.x + uv.y * 0.15);
        let leak = theme_color(0.08 + t * 0.1) * (1.2 + audio.onset) * (1.0 - abs(wipe * 2.0 - 1.0));
        c = mix(a, b, wipe) + leak * 0.85;
    } else if (style == 6u) {
        // Pixelate crush then reveal B.
        let res = mix(8.0, audio.resolution.x, smoothstep(0.35, 1.0, t));
        let cell = floor(uv * res) / res + 0.5 / res;
        let src_uv = select(uv, cell, t < 0.85);
        let aa = textureSampleLevel(tex_a, linear_clamp, src_uv, 0.0).rgb;
        let bb = textureSampleLevel(tex_b, linear_clamp, src_uv, 0.0).rgb;
        c = mix(aa, bb, smoothstep(0.2, 0.9, t));
    } else if (style == 7u) {
        // Zoom blur dissolve.
        let dir = uv - 0.5;
        var aa = vec3<f32>(0.0);
        var bb = vec3<f32>(0.0);
        let n = 8.0;
        for (var i = 0.0; i < n; i = i + 1.0) {
            let f = i / (n - 1.0);
            let sc = 1.0 + (f - 0.5) * 0.35 * (1.0 - abs(t * 2.0 - 1.0));
            let suv = clamp(0.5 + dir * sc, vec2<f32>(0.0), vec2<f32>(1.0));
            aa = aa + textureSampleLevel(tex_a, linear_clamp, suv, 0.0).rgb;
            bb = bb + textureSampleLevel(tex_b, linear_clamp, suv, 0.0).rgb;
        }
        c = mix(aa / n, bb / n, smoothstep(0.0, 1.0, t));
    } else if (style == 8u) {
        // Circular iris.
        let r = length((uv - 0.5) * vec2<f32>(audio.aspect, 1.0));
        let edge = mix(1.2, -0.05, t);
        let m = smoothstep(edge - 0.04, edge + 0.04, r);
        c = mix(b, a, m);
    } else if (style == 9u) {
        // Chroma swipe: R/G/B reveal B at staggered phases.
        let x = uv.x;
        let mr = smoothstep(t - 0.12, t + 0.02, x);
        let mg = smoothstep(t - 0.02, t + 0.12, x);
        let mb = smoothstep(t + 0.05, t + 0.22, x);
        c = vec3<f32>(
            mix(a.r, b.r, mr),
            mix(a.g, b.g, mg),
            mix(a.b, b.b, mb)
        );
    } else if (style == 10u) {
        // Spiral wipe.
        let d = uv - 0.5;
        let ang = atan2(d.y * audio.aspect, d.x) / TAU + 0.5;
        let r = length(d * vec2<f32>(audio.aspect, 1.0));
        let spiral = fract(ang + r * 1.8 + mixu.seed);
        let m = smoothstep(t - 0.08, t + 0.08, spiral);
        c = mix(b, a, m);
    } else if (style == 11u) {
        // Mirror flip: hinged horizontal mirror reveal.
        let hinge = mix(-0.1, 1.1, t);
        let mirrored = vec2<f32>(1.0 - uv.x, uv.y);
        let src_a = textureSampleLevel(tex_a, linear_clamp, select(uv, mirrored, uv.x > hinge), 0.0).rgb;
        let src_b = textureSampleLevel(tex_b, linear_clamp, select(mirrored, uv, uv.x > hinge), 0.0).rgb;
        c = select(src_a, src_b, uv.x > hinge);
    } else if (style == 12u) {
        // Burn away: ember noise eats A into B.
        let n = fbm2(vec2<f32>(uv.x * audio.aspect, uv.y) * 4.0 + mixu.seed * 7.3) * 0.5 + 0.5;
        let edge = t * 1.25;
        let m = smoothstep(edge - 0.08, edge + 0.02, n);
        let ember = theme_color(0.05 + n * 0.1) * (1.0 - abs(n - edge) / 0.1) * (1.0 + audio.onset);
        c = mix(b, a, m) + max(ember, vec3<f32>(0.0)) * (1.0 - abs(t * 2.0 - 1.0));
    } else if (style == 13u) {
        // Wave ripple dissolve.
        let d = length((uv - 0.5) * vec2<f32>(audio.aspect, 1.0));
        let wave = sin(d * 28.0 - t * 14.0) * 0.04 * (1.0 - abs(t * 2.0 - 1.0));
        let m = smoothstep(t - 0.05, t + 0.05, d + wave + 0.1);
        c = mix(b, a, m);
    } else if (style == 14u) {
        // Diamond tile flip.
        let grid = 8.0;
        let cell = floor(uv * grid);
        let local = fract(uv * grid) - 0.5;
        let diamond = abs(local.x) + abs(local.y);
        let delay = hash21(cell) * 0.35;
        let local_t = clamp((t - delay) / 0.65, 0.0, 1.0);
        let m = smoothstep(0.55 - local_t * 0.55, 0.0, diamond);
        c = mix(a, b, m);
    } else {
        // Film strip: vertical frames slide.
        let frames = 5.0;
        let y = uv.y + t * 1.2;
        let frame = floor(y * frames);
        let local_y = fract(y * frames);
        let odd = (u32(frame) & 1u) == 1u;
        let src_uv = vec2<f32>(uv.x, local_y);
        let aa = textureSampleLevel(tex_a, linear_clamp, src_uv, 0.0).rgb;
        let bb = textureSampleLevel(tex_b, linear_clamp, src_uv, 0.0).rgb;
        c = select(aa, bb, odd || t > 0.85);
        let bar = step(0.96, local_y) + step(local_y, 0.04);
        c = mix(c, vec3<f32>(0.0), bar * 0.85);
    }
    return vec4<f32>(c, 1.0);
}
