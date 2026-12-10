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

const MAX_STARS: usize = 72;
const DUST: u32 = 260;

pub struct Constellation {
    params: ParamSet,
    core: FsCore,
    glow: GlowCore,
    stars: Vec<[f32; 3]>,
}

impl Constellation {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("stars", 0.6, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Rms, 0.35).smooth(90.0))
            .add("link distance", 0.35, 0.1, 0.9)
            .modulate(ModSlot::new(ModSource::Mid, 0.2).smooth(80.0))
            .add("twinkle", 0.5, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::High, 0.2))
            .add("drift", 0.2, 0.0, 1.5)
            .add("line weight", 0.8, 0.2, 3.0)
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.72, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.15).smooth(500.0))
            .add("parallax", 0.4, 0.0, 2.0);
        let core = FsCore::new(ctx, "constellation.wgsl", "constellation", std::mem::size_of::<U>() as u64)?;
        let glow = GlowCore::new(ctx, "constellation-glow")?;
        Ok(Self { params, core, glow, stars: Vec::with_capacity(MAX_STARS) })
    }
}

impl Scene for Constellation {
    fn name(&self) -> &'static str {
        "Constellation"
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
        self.core.write(ctx.queue, bytemuck::bytes_of(&U { p: pack_params(v), misc: [ctx.time, f.rms, f.flux, f.onset] }));

        let t = ctx.time;
        let gate = f.presence.clamp(0.0, 1.0);
        let half_w = ctx.aspect() * 0.5;
        let (hue, bright, weight) = (v[6], v[5] * gate, v[4]);
        let cam = [(t * 0.05 * (0.3 + v[3])).sin() * 0.06 * v[7], (t * 0.037 * (0.3 + v[3])).cos() * 0.04 * v[7]];
        let g = &mut self.glow;
        g.clear();

        // Far dust: tiny, dim, moves least with the camera.
        for i in 0..DUST {
            let z = 0.15 + h2(i, 91) * 0.4;
            let x = (h2(i, 1) * 2.0 - 1.0) * (half_w + 0.05) + cam[0] * z;
            let y = (h2(i, 2) * 2.0 - 1.0) * 0.55 + cam[1] * z;
            let tw = 0.65 + 0.35 * (t * (1.5 + h2(i, 3) * 3.0) + h2(i, 4) * 40.0).sin() * v[2].min(1.0);
            let s = spectrum_at(&f.spectrum, h2(i, 5));
            g.push(Glow::point([x, y], hue + 0.5 + h2(i, 6) * 0.15, (0.35 + s * 0.6) * tw * z * bright, 0.0008, 0.0035, 0.6).white(0.5));
        }

        // Linked stars.
        let n = ((v[0] * gate * 30.0).floor() as usize).min(MAX_STARS);
        self.stars.clear();
        for i in 0..n as u32 {
            let z = 0.8 + h2(i, 17) * 0.5;
            let wander = 0.04 * (0.4 + v[3]);
            let x = (h2(i, 11) * 2.0 - 1.0) * half_w * 1.02 + (t * v[3] * 0.3 + i as f32).sin() * wander + cam[0] * z;
            let y = (h2(i, 12) * 2.0 - 1.0) * 0.52 + (t * v[3] * 0.21 + i as f32 * 1.7).cos() * wander + cam[1] * z;
            self.stars.push([x, y, z]);
        }
        // Each star links to its nearest neighbours within reach: reads as constellations, not a mesh.
        let link = v[1] * (0.7 + f.mid * 0.6);
        let lw = 0.0011 * weight;
        let mut pairs: Vec<(usize, usize, f32)> = Vec::new();
        for i in 0..self.stars.len() {
            let a = self.stars[i];
            let mut near: Vec<(usize, f32)> = (0..self.stars.len())
                .filter(|&j| j != i)
                .map(|j| (j, ((a[0] - self.stars[j][0]).powi(2) + (a[1] - self.stars[j][1]).powi(2)).sqrt()))
                .filter(|&(_, d)| d < link)
                .collect();
            near.sort_by(|x, y| x.1.total_cmp(&y.1));
            for &(j, d) in near.iter().take(3) {
                let (lo, hi) = (i.min(j), i.max(j));
                if !pairs.iter().any(|&(a, b, _)| a == lo && b == hi) {
                    pairs.push((lo, hi, d));
                }
            }
        }
        {
            for &(i, j, d) in &pairs {
                let (a, b) = (self.stars[i], self.stars[j]);
                let fade = (1.0 - d / link).powf(1.5);
                let k = h2(i as u32, j as u32);
                g.push(Glow::seg([a[0], a[1]], [b[0], b[1]], hue + 0.2, fade * (0.35 + f.mid * 0.5) * bright, lw, lw * 4.0, 0.5));
                // A signal pulse travelling along the link.
                let s = (t * (0.25 + k * 0.4) + k * 7.0).fract();
                let p = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
                g.push(Glow::point(p, hue + 0.3, fade * (0.4 + f.mid) * bright, lw * 1.6, lw * 7.0, 0.8).white(0.4));
            }
        }
        for (i, s) in self.stars.iter().enumerate() {
            let i = i as u32;
            let tw = 1.0 + v[2] * 0.5 * (t * (2.0 + h2(i, 21) * 4.0) + h2(i, 22) * 30.0).sin();
            let big = h2(i, 23);
            let flare = if big > 0.75 { 1.0 + f.onset * 2.5 } else { 1.0 + f.onset * 0.6 };
            let size = 0.0016 + big * 0.0022;
            g.push(Glow::point([s[0], s[1]], hue, (0.9 + f.high) * tw.max(0.1) * flare * bright, size * s[2], size * 6.0 * flare.sqrt(), 0.9).white(0.65));
        }
        g.upload(ctx);
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.glow.draw(ctx, enc, target, Some(&self.core));
    }
}
