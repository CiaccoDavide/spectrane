use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::fs_core::FsCore;
use super::glow::{Glow, GlowCore, h2, spectrum_at};
use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{ModSlot, ModSource, ParamSet};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    p: [[f32; 4]; 4],
    misc: [f32; 4],
}

pub struct SporeField {
    params: ParamSet,
    core: FsCore,
    glow: GlowCore,
    burst: f32,
}

impl SporeField {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("count", 0.55, 0.15, 1.5)
            .modulate(ModSlot::new(ModSource::High, 0.3).smooth(70.0))
            .add("size", 0.45, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.15).smooth(90.0))
            .add("drift", 0.5, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.35).smooth(50.0))
            .add("burst", 0.4, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Beat, 0.55).smooth(30.0))
            .add("trail", 0.5, 0.0, 2.0)
            .add("brightness", 1.05, 0.0, 3.0)
            .add("hue", 0.55, 0.0, 1.0)
            .add("spread", 0.6, 0.2, 1.5);
        let core = FsCore::new(ctx, "spore_field.wgsl", "spore-field", std::mem::size_of::<U>() as u64)?;
        let glow = GlowCore::new(ctx, "spore-glow")?;
        Ok(Self { params, core, glow, burst: 0.0 })
    }
}

/// Spore `i` position at time `t`: rises through its life while wobbling, pushed outward by bursts.
fn spore_pos(i: u32, t: f32, drift: f32, spread: f32, burst: f32, half_w: f32) -> ([f32; 2], f32) {
    let speed = 0.05 + h2(i, 1) * 0.07;
    let life = (t * speed + h2(i, 2)).fract();
    let ang = h2(i, 3) * std::f32::consts::TAU;
    let rad = h2(i, 4).sqrt() * spread * (0.55 + burst * 0.35);
    let seed = i as f32 * 1.37;
    let x = ang.cos() * rad * half_w * 1.7 + (t * 0.4 * (0.3 + drift) + seed).sin() * 0.06 * drift;
    let y = ang.sin() * rad * 0.7 + (0.5 - life) * 0.9 * (0.4 + drift * 0.6) + (t * 0.3 + seed * 0.2).cos() * 0.03;
    ([x, y], life)
}

impl Scene for SporeField {
    fn name(&self) -> &'static str {
        "SporeField"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)?;
        self.glow.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let v = self.params.resolve(f, ctx.time, ctx.dt);
        self.core.write(ctx.queue, bytemuck::bytes_of(&U { p: pack_params(v), misc: [ctx.time, f.rms, f.flux, f.beat] }));

        let t = ctx.time;
        let gate = f.presence.clamp(0.0, 1.0);
        let target = v[3] * (0.4 + f.beat);
        self.burst += (target - self.burst) * (1.0 - (-ctx.dt * if target > self.burst { 14.0 } else { 2.0 }).exp());
        let (size, drift, trail, hue, bright, spread) = (v[1], v[2], v[4], v[6], v[5] * gate, v[7]);
        let half_w = ctx.aspect() * 0.5;
        let n = ((40.0 + v[0] * 90.0) as u32).min(180);

        let g = &mut self.glow;
        g.clear();
        for i in 0..n {
            let (p, life) = spore_pos(i, t, drift, spread, self.burst, half_w);
            let fade = smooth(0.0, 0.15, life) * (1.0 - smooth(0.75, 1.0, life));
            if fade <= 0.0 {
                continue;
            }
            let s = spectrum_at(&f.spectrum, h2(i, 6));
            let r = (0.0022 + h2(i, 7) * 0.004) * size * (0.8 + self.burst * 0.4);
            let i_core = fade * (0.6 + s * 0.8) * bright;
            let col = hue + h2(i, 8) * 0.2;
            if trail > 0.01 {
                let (q, _) = spore_pos(i, t - 0.35 * trail, drift, spread, self.burst, half_w);
                g.push(Glow::seg(p, q, col + 0.05, i_core * 0.35, r * 0.7, r * 2.5, 0.4).taper(0.1));
            }
            g.push(Glow::point(p, col, i_core, r, r * 5.0, 0.55).white(0.55));
        }
        g.upload(ctx);
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.glow.draw(ctx, enc, target, Some(&self.core));
    }
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
