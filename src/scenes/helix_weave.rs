use anyhow::Result;

use super::glow::{Glow, GlowCore, h2};
use super::{FrameCtx, Scene};
use crate::audio::AudioFeatures;
use crate::modulation::{ModSlot, ModSource, ParamSet};

const STRAND_SEGS: u32 = 160;
const MAX_RUNGS: u32 = 28;
const CAMERA: f32 = 2.4;

pub struct HelixWeave {
    params: ParamSet,
    glow: GlowCore,
    spin: f32,
}

impl HelixWeave {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("radius", 0.35, 0.1, 1.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.12).smooth(60.0))
            .add("twist", 1.2, 0.2, 4.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.3).smooth(40.0))
            .add("strand gap", 0.22, 0.05, 0.8)
            .add("rungs", 0.7, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15))
            .add("spin", 0.45, -2.0, 2.0)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.05))
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.62, 0.0, 1.0)
            .add("thickness", 1.0, 0.3, 3.0);
        let glow = GlowCore::new(ctx, "helix-glow")?;
        Ok(Self { params, glow, spin: 0.0 })
    }
}

impl Scene for HelixWeave {
    fn name(&self) -> &'static str {
        "HelixWeave"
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
        self.spin += ctx.dt * v[4];
        let gate = f.presence.clamp(0.0, 1.0);
        let (radius, twist, gap, rungs, hue, bright, thick) = (v[0] * 0.42, v[1] * (1.0 + f.flux * 0.5), v[2], v[3], v[6], v[5] * gate, v[7]);
        // Second strand offset < PI gives the major/minor groove asymmetry of real DNA.
        let offset = std::f32::consts::PI * (1.0 - gap * 0.6);
        let tilt = 0.32 + (t * 0.11).sin() * 0.08;
        let roll = (t * 0.07).sin() * 0.18;
        let (st, ct, sr, cr) = (tilt.sin(), tilt.cos(), roll.sin(), roll.cos());

        // Helix-space (angle, height) to screen point plus depth 0 (far) .. 1 (near).
        let project = |a: f32, y: f32| -> ([f32; 2], f32) {
            let (x, z) = (a.cos() * radius, a.sin() * radius);
            let (y1, z1) = (y * ct - z * st, y * st + z * ct);
            let (x2, y2) = (x * cr - y1 * sr, x * sr + y1 * cr);
            let k = CAMERA / (CAMERA + z1);
            ([x2 * k, y2 * k], (0.5 - z1 / (radius * 2.0 + 1e-4)).clamp(0.0, 1.0))
        };
        let angle = |y: f32, strand: f32| y * twist * std::f32::consts::TAU + self.spin + strand * offset;

        let g = &mut self.glow;
        g.clear();
        let w = 0.0024 * thick;
        for s in 0..2 {
            let mut prev = project(angle(-0.62, s as f32), -0.62);
            for i in 1..=STRAND_SEGS {
                let y = -0.62 + 1.24 * i as f32 / STRAND_SEGS as f32;
                let cur = project(angle(y, s as f32), y);
                let depth = (prev.1 + cur.1) * 0.5;
                let shade = 0.25 + depth * 0.75;
                g.push(Glow::seg(prev.0, cur.0, hue + s as f32 * 0.18 + depth * 0.06, shade * bright, w * (0.55 + depth * 0.6), w * 4.0, 0.5).white(depth * 0.3));
                prev = cur;
            }
        }
        // Base pairs: each rung is two half-bonds in the two strand colours.
        let n = ((rungs * 14.0 * gate).floor() as u32).min(MAX_RUNGS);
        for i in 0..n {
            let y = -0.6 + 1.2 * (i as f32 + 0.5) / n as f32;
            let (a, da) = project(angle(y, 0.0), y);
            let (b, db) = project(angle(y, 1.0), y);
            let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            let depth = (da + db) * 0.5;
            let flash = 1.0 + f.onset * 1.5 * h2(i, 3);
            let k = (0.2 + depth * 0.5) * bright * flash * (0.7 + f.mid * 0.6);
            let pair = h2(i, 1) > 0.5;
            let (h0, h1) = if pair { (hue + 0.35, hue + 0.55) } else { (hue + 0.55, hue + 0.35) };
            g.push(Glow::seg(a, mid, h0, k, w * 0.5, w * 2.5, 0.4));
            g.push(Glow::seg(mid, b, h1, k, w * 0.5, w * 2.5, 0.4));
        }
        // Dust drifting around the helix gives the depth something to read against.
        for i in 0..90u32 {
            let y = ((h2(i, 7) + t * 0.01 * (1.0 + h2(i, 8))).fract()) * 1.3 - 0.65;
            let (p, depth) = project(h2(i, 9) * 40.0 + t * 0.2, y);
            let p = [p[0] * (1.6 + h2(i, 10) * 1.6), p[1]];
            g.push(Glow::point(p, hue + 0.3, 0.12 * bright * (0.3 + depth), 0.0008, 0.004, 0.6));
        }
        g.upload(ctx);
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.glow.draw(ctx, enc, target, None);
    }
}
