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

    let block = mix(80.0, 8.0, clamp(p(0u), 0.0, 1.0));
    let cell = floor(in.uv * vec2<f32>(block * audio.aspect, block));
    let scramble = u.misc.x * p(2u);
    let j = (hash21(cell + vec2<f32>(floor(audio.time * 8.0), scramble * 10.0)) - 0.5) * scramble * 0.25;
    var uv = clamp(in.uv + vec2<f32>(j, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));

    let band = floor(uv.y * 32.0);
    let tear = (hash11(u32(band) + u32(audio.frame)) - 0.5) * scramble * 0.12 * gate;
    uv.x = fract(uv.x + tear);

    let split = p(1u) * 0.035 * (0.4 + audio.flux) * gate;
    let sx = spectrum(uv.x, 0.0);
    let sy = spectrum(1.0 - uv.y, 0.0);
    let energy = (sx + sy) * 0.5 * p(7u) * gate;

    let mosaic = theme_color(hash21(cell) + p(6u) + audio.centroid * 0.2);
    let mask = step(1.0 - clamp(p(7u), 0.0, 1.0) * gate * (0.35 + energy), hash21(cell + vec2<f32>(scramble, 0.0)));
    var c = mosaic * energy * (1.0 + scramble) * mask;
    c = vec3<f32>(
        theme_color(p(6u) + energy + 0.08).r * c.r * (1.0 + split * 12.0),
        c.g,
        theme_color(p(6u) + energy - 0.08).b * c.b * (1.0 - split * 4.0)
    );
    // Horizontal RGB slice offset for a datamosh trail feel.
    let trail = theme_color(p(6u) + 0.3) * spectrum(fract(uv.x + split * 4.0), 0.0) * p(3u) * gate;
    c = c + trail * 0.7;
    c = c + (hash21(in.pos.xy + audio.time) - 0.5) * p(4u) * 0.15 * gate;
    c = c * p(5u) * gate;
    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
