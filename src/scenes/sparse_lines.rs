use anyhow::Result;

use super::glow::{Glow, GlowCore, h2, spectrum_at};
use super::{FrameCtx, Scene};
use crate::audio::AudioFeatures;
use crate::modulation::{Curve, ModSlot, ModSource, ParamSet};

const MAX_LINES: u32 = 48;

pub struct SparseLines {
    params: ParamSet,
    glow: GlowCore,
}

impl SparseLines {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("density", 0.45, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Rms, 0.55).curve(Curve::Squared).smooth(80.0))
            .add("length", 0.55, 0.1, 2.0)
            .add("weight", 0.8, 0.1, 3.0)
            .add("jitter", 0.2, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.15).smooth(40.0))
            .add("drift", 0.25, 0.0, 2.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.5, 0.0, 1.0)
            .add("angle", 0.15, -1.0, 1.0)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.05));
        let glow = GlowCore::new(ctx, "sparse-lines-glow")?;
        Ok(Self { params, glow })
    }
}

impl Scene for SparseLines {
    fn name(&self) -> &'static str {
        "SparseLines"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.glow.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let v = self.params.resolve(f, ctx.time, ctx.dt);
        let t = ctx.time;
        let gate = f.presence.clamp(0.0, 1.0);
        // Fractional density fades the newest line in instead of popping it.
        let density = (v[0] * gate).clamp(0.0, 1.5) * 28.0;
        let n = (density.ceil() as u32).min(MAX_LINES);
        let (len, weight, jitter, drift, bright, hue) = (v[1] * 0.35, 0.0011 * v[2], v[3], v[4], v[5] * gate, v[6]);
        let ang0 = v[7] * std::f32::consts::PI;
        let half_w = ctx.aspect() * 0.5;

        let g = &mut self.glow;
        g.clear();
        for i in 0..n {
            let fi = i as f32;
            let appear = (density - fi).clamp(0.0, 1.0);
            let ox = (h2(i, 1) * 2.0 - 1.0) * half_w * 0.95 + (t * drift + fi).sin() * jitter * 0.05;
            let oy = (h2(i, 2) * 2.0 - 1.0) * 0.46 + (t * drift * 0.7 + fi).cos() * jitter * 0.05;
            let s = spectrum_at(&f.spectrum, fi / MAX_LINES as f32);
            let ang = ang0 + (h2(i, 3) - 0.5) * 0.8 + s * 0.5;
            let dir = [ang.cos(), ang.sin()];
            let (l0, l1) = (len * (0.4 + h2(i, 4) * 0.6), len * (0.4 + h2(i, 5) * 0.6));
            let a = [ox - dir[0] * l0, oy - dir[1] * l0];
            let b = [ox + dir[0] * l1, oy + dir[1] * l1];
            g.push(Glow::seg(a, b, hue + fi * 0.02, (0.9 + s * 0.6) * appear * bright, weight, weight * 5.0, 0.22).white(0.35));
        }
        g.upload(ctx);
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.glow.draw(ctx, enc, target, None);
    }
}
