#include "common.wgsl"

// Must match `SimUniform` in src/scenes/particles.rs.
struct Sim {
    p: array<vec4<f32>, 4>,
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    // x: field time, y: burst impulse, z: particle count, w: frame seed
    misc: vec4<f32>,
    // x: projection y scale, y: energy scale for the fraction of particles drawn
    misc2: vec4<f32>,
};

struct Particle {
    pos: vec4<f32>, // xyz position, w life
    vel: vec4<f32>, // xyz velocity, w seed
};

@group(1) @binding(0) var<uniform> sim: Sim;
@group(1) @binding(1) var<storage, read_write> particles: array<Particle>;
@group(1) @binding(2) var<storage, read> particles_ro: array<Particle>;

fn P(i: u32) -> f32 {
    return sim.p[i / 4u][i % 4u];
}

const FIELD_STRENGTH: u32 = 0u;
const FIELD_SCALE: u32 = 1u;
const DRAG: u32 = 3u;
const BURST: u32 = 4u;
const ATTRACT_RADIUS: u32 = 5u;
const ATTRACT_STRENGTH: u32 = 6u;
const SPIN: u32 = 7u;
const SIZE: u32 = 8u;
const BRIGHTNESS: u32 = 9u;
const HUE: u32 = 10u;
const COLOR_SPREAD: u32 = 11u;
const RESPAWN: u32 = 14u;
const STREAK: u32 = 15u;

// ---------------------------------------------------------------- analytic curl noise
// Each potential component is a sum of plane waves, so gradients are exact and cheap,
// and the curl of the potential is a divergence-free flow.

fn wave_grad(p: vec3<f32>, w: vec3<f32>, phase: f32) -> vec3<f32> {
    return w * cos(dot(w, p) + phase) / dot(w, w);
}

fn curl(p: vec3<f32>, t: f32) -> vec3<f32> {
    let gx = wave_grad(p, vec3<f32>(0.0, 1.0, 0.6), t * 0.50)
        + wave_grad(p, vec3<f32>(0.8, 0.0, 1.0), t * 0.81 + 1.7)
        + wave_grad(p, vec3<f32>(1.3, -0.9, 0.4), t * 1.12 + 3.1)
        + wave_grad(p, vec3<f32>(-0.5, 2.1, -1.7), t * 1.43 + 0.4);
    let gy = wave_grad(p, vec3<f32>(1.0, 0.0, 0.7), t * 0.55 + 2.2)
        + wave_grad(p, vec3<f32>(0.3, 0.9, -1.1), t * 0.86 + 0.9)
        + wave_grad(p, vec3<f32>(-1.6, 0.4, 1.2), t * 1.17 + 4.3)
        + wave_grad(p, vec3<f32>(2.2, -1.3, 0.6), t * 1.48 + 2.6);
    let gz = wave_grad(p, vec3<f32>(0.7, 1.0, 0.0), t * 0.60 + 5.1)
        + wave_grad(p, vec3<f32>(-1.1, 0.2, 0.9), t * 0.91 + 3.8)
        + wave_grad(p, vec3<f32>(0.5, -1.5, -1.0), t * 1.22 + 1.2)
        + wave_grad(p, vec3<f32>(1.4, 1.8, -2.0), t * 1.53 + 5.9);
    return vec3<f32>(gz.y - gy.z, gx.z - gz.x, gy.x - gx.y);
}

fn random_unit(h: u32) -> vec3<f32> {
    let u = hash11(h) * 2.0 - 1.0;
    let a = hash11(h * 1664525u + 1013904223u) * TAU;
    let s = sqrt(max(1.0 - u * u, 0.0));
    return vec3<f32>(s * cos(a), u, s * sin(a));
}

@compute @workgroup_size(256)
fn cs_simulate(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= u32(sim.misc.z)) {
        return;
    }
    var pt = particles[i];
    var pos = pt.pos.xyz;
    var life = pt.pos.w;
    var vel = pt.vel.xyz;
    let seed = pt.vel.w;
    let dt = min(audio.dt, 0.05);

    life = life - dt * P(RESPAWN) * (0.5 + hash11(i));
    if (life <= 0.0 || length(pos) > 14.0) {
        let h = pcg(i ^ (u32(sim.misc.w) * 2654435761u));
        let dir = random_unit(h);
        pos = dir * P(ATTRACT_RADIUS) * (0.85 + 0.3 * hash11(h ^ 0x9e3779b9u));
        vel = dir * 0.05;
        life = 1.0;
    }

    let pr = presence();
    let r = length(pos);
    let dir = pos / max(r, 1e-4);
    // Quiet audio collapses the field: weaker curl/burst, stronger drag, tighter attractor.
    let attract_r = P(ATTRACT_RADIUS) * mix(0.15, 1.0, pr);
    vel = vel + curl(pos * P(FIELD_SCALE), sim.misc.x) * P(FIELD_STRENGTH) * pr * dt;
    vel = vel - dir * (r - attract_r) * (P(ATTRACT_STRENGTH) + (1.0 - pr) * 2.5) * dt;
    vel = vel + dir * sim.misc.y * P(BURST) * pr * (0.4 + hash11(i * 7u + 3u));
    vel = vel + cross(vec3<f32>(0.0, 1.0, 0.0), pos) * P(SPIN) * pr * dt;
    vel = vel * exp(-(P(DRAG) + (1.0 - pr) * 4.0) * dt);
    pos = pos + vel * dt;

    particles[i] = Particle(vec4<f32>(pos, life), vec4<f32>(vel, seed));
}

// ---------------------------------------------------------------- rendering

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) color: vec3<f32>,
};

@vertex
fn vs_sprite(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    // Triangle-strip quad: 4 vertices per instance instead of 6.
    let corner = vec2<f32>(f32(vi & 1u) * 2.0 - 1.0, f32(vi >> 1u) * 2.0 - 1.0);
    let pt = particles_ro[ii];
    let center = sim.view_proj * vec4<f32>(pt.pos.xyz, 1.0);

    let pr = presence();
    let fade = smoothstep(0.0, 0.15, pt.pos.w) * smoothstep(1.0, 0.9, pt.pos.w);
    var o: VOut;
    // Invisible or behind-camera particles collapse to a zero-area quad and cost no fragments.
    if (fade * pr < 1e-3 || center.w < 0.05) {
        o.clip = vec4<f32>(-2.0, -2.0, 0.0, 1.0);
        o.corner = corner;
        o.color = vec3<f32>(0.0);
        return o;
    }
    // Keep sprites at least ~1.2 px wide; shrink brightness to conserve energy instead.
    var size = P(SIZE) * mix(0.25, 1.0, pr);
    let px = size * sim.misc2.x / max(center.w, 1e-3) * audio.resolution.y * 0.5;
    let min_px = 1.2;
    var energy = 1.0;
    if (px < min_px) {
        energy = (px / min_px) * (px / min_px);
        size = size * min_px / max(px, 1e-4);
    }
    // Stretch each sprite along its on-screen velocity so the flow reads as filaments;
    // brightness is divided by the stretch so total energy stays constant.
    let vel = pt.vel.xyz;
    let speed = length(vel);
    let v2 = vec2<f32>(dot(vel, sim.cam_right.xyz), dot(vel, sim.cam_up.xyz));
    let v2len = length(v2);
    let d = select(vec2<f32>(1.0, 0.0), v2 / max(v2len, 1e-5), v2len > 1e-5);
    let along = sim.cam_right.xyz * d.x + sim.cam_up.xyz * d.y;
    let across = sim.cam_right.xyz * -d.y + sim.cam_up.xyz * d.x;
    let stretch = 1.0 + v2len * P(STREAK) * pr * 0.06 / max(size, 1e-5);
    let world = pt.pos.xyz + along * (corner.x * size * stretch) + across * (corner.y * size);

    var color = spectral(P(HUE) + speed * P(COLOR_SPREAD) * 0.15 + pt.pos.w * 0.15, 0.0);
    color = color * (0.3 + speed * 0.45);
    let sparkle = step(0.996, hash11(ii * 31u + 7u)) * audio.high * 2.5 * pr;

    o.clip = sim.view_proj * vec4<f32>(world, 1.0);
    o.corner = corner;
    o.color = color * (P(BRIGHTNESS) + sparkle) * fade * energy / stretch * pr * sim.misc2.y;
    return o;
}

@fragment
fn fs_sprite(in: VOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.corner, in.corner);
    // Polynomial falloff, close to exp(-4 r^2) but cheaper and exactly zero at the quad edge.
    let k = max(1.0 - r2, 0.0);
    let a = k * k * k;
    return vec4<f32>(in.color * a, 1.0);
}

@fragment
fn fs_background(in: FsOut) -> @location(0) vec4<f32> {
    let d = (in.uv - 0.5) * vec2<f32>(audio.aspect, 1.0);
    let glow = exp(-dot(d, d) * 3.0) * (0.015 + audio.bass * 0.03) * presence();
    return vec4<f32>(spectral(P(HUE) + 0.5, 0.0) * glow, 1.0);
}
