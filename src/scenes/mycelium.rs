use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::fs_core::FsCore;
use super::glow::{Glow, GlowCore, h2};
use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{ModSlot, ModSource, ParamSet};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    p: [[f32; 4]; 4],
    misc: [f32; 4],
}

struct Hypha {
    pos: [f32; 2],
    ang: f32,
    steps: f32,
    dist: f32,
    side: bool,
    seed: u32,
}

pub struct Mycelium {
    params: ParamSet,
    core: FsCore,
    glow: GlowCore,
    stack: Vec<Hypha>,
    growth: f32,
}

impl Mycelium {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("growth", 0.55, 0.05, 1.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.4).smooth(60.0))
            .add("density", 0.5, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Mid, 0.3).smooth(80.0))
            .add("branch", 0.6, 0.1, 1.5)
            .add("thickness", 0.7, 0.2, 2.0)
            .add("glow", 0.45, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::High, 0.2))
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.28, 0.0, 1.0)
            .add("wander", 0.4, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::LfoSlow, 0.2));
        let core = FsCore::new(ctx, "mycelium.wgsl", "mycelium", std::mem::size_of::<U>() as u64)?;
        let glow = GlowCore::new(ctx, "mycelium-glow")?;
        Ok(Self { params, core, glow, stack: Vec::new(), growth: 0.0 })
    }
}

impl Scene for Mycelium {
    fn name(&self) -> &'static str {
        "Mycelium"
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
        self.core.write(ctx.queue, bytemuck::bytes_of(&U { p: pack_params(v), misc: [ctx.time, f.rms, f.flux, f.presence] }));

        let t = ctx.time;
        let gate = f.presence.clamp(0.0, 1.0);
        // Ease growth so flux spikes extend the tips smoothly instead of popping segments in.
        let target = (v[0] * (0.5 + f.flux)).clamp(0.05, 1.5);
        self.growth += (target - self.growth) * (1.0 - (-ctx.dt * 2.5).exp());
        let growth = self.growth;
        let (branch, hue, bright, glow) = (v[2], v[6], v[5] * gate * (0.55 + 0.45 * gate), v[4]);
        let thick = 0.0016 * v[3];
        let step_len = 0.022;
        let half_w = ctx.aspect() * 0.5;
        let roots = (3.0 + v[1] * 5.0).floor().clamp(3.0, 10.0) as u32;
        let wave = (t * 0.25).fract();

        let g = &mut self.glow;
        g.clear();
        self.stack.clear();
        for r in 0..roots {
            let c = [(h2(r, 1) * 2.0 - 1.0) * half_w * 0.75, (h2(r, 2) * 2.0 - 1.0) * 0.36];
            let arms = 3 + (h2(r, 3) * 3.0) as u32;
            for a in 0..arms {
                let ang = (a as f32 + h2(r, a + 10) * 0.6) / arms as f32 * std::f32::consts::TAU + t * 0.01 * v[7];
                self.stack.push(Hypha { pos: c, ang, steps: 8.0 + growth * 22.0, dist: 0.0, side: false, seed: r * 977 + a * 131 + 7 });
            }
            g.push(Glow::point(c, hue + 0.3, 0.5 * bright, thick * 2.5, 0.03 * (0.4 + glow), 0.35 + glow * 0.4).white(0.3));
        }
        let mut budget = 2400;
        while let Some(h) = self.stack.pop() {
            let Hypha { mut pos, mut ang, steps, mut dist, side, seed } = h;
            let full = steps.floor() as u32;
            for s in 0..=full {
                if budget == 0 {
                    break;
                }
                budget -= 1;
                // The last segment grows in fractionally.
                let frac = if s == full { steps.fract() } else { 1.0 };
                if frac <= 0.01 {
                    break;
                }
                ang += (h2(seed, s * 3) - 0.5) * v[7] * 1.1 + (t * 0.3 + seed as f32).sin() * 0.02;
                let l = step_len * (0.7 + h2(seed, s * 3 + 1) * 0.6) * frac;
                let nxt = [pos[0] + ang.cos() * l, pos[1] + ang.sin() * l];
                let age = s as f32 / steps.max(1.0);
                // Nutrient pulse travelling outward from the roots.
                let pulse = (-((dist * 2.2 - wave * 1.4).abs() * 9.0).powi(2)).exp();
                let w = thick * (1.3 - age * 0.7) * if side { 0.65 } else { 1.0 };
                let i = (0.35 + age * 0.4 + pulse * 1.2) * bright;
                g.push(Glow::seg(pos, nxt, hue + age * 0.15, i, w, w * 3.0, 0.4 + glow * 0.5).white(pulse * 0.5));
                if !side && s > 1 && h2(seed, s * 3 + 2) > 0.8 - branch * 0.2 {
                    let dir = if h2(seed, s + 77) > 0.5 { 1.0 } else { -1.0 };
                    self.stack.push(Hypha { pos: nxt, ang: ang + dir * (0.5 + h2(seed, s + 5) * 0.7), steps: (steps - s as f32) * 0.55, dist: dist + l, side: true, seed: seed.wrapping_mul(29).wrapping_add(s) });
                }
                pos = nxt;
                dist += l;
            }
            // Growing tip.
            g.push(Glow::point(pos, hue + 0.2, (0.7 + f.high * 0.8) * bright, thick * 1.4, thick * 6.0 * (1.0 + glow), 0.8).white(0.6));
        }
        g.upload(ctx);
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.glow.draw(ctx, enc, target, Some(&self.core));
    }
}
