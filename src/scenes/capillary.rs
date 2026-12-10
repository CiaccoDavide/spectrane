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

struct Branch {
    pos: [f32; 2],
    ang: f32,
    len: f32,
    width: f32,
    dist: f32,
    depth: u32,
    seed: u32,
}

pub struct Capillary {
    params: ParamSet,
    core: FsCore,
    glow: GlowCore,
    stack: Vec<Branch>,
}

impl Capillary {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("dilate", 0.5, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.35).smooth(50.0))
            .add("pulse", 0.6, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::EighthBeat, 0.55).smooth(25.0))
            .add("branch", 0.55, 0.1, 1.5)
            .add("flow", 0.45, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::BeatPhase, 0.4))
            .add("depth", 0.7, 0.2, 2.0)
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.02, 0.0, 1.0)
            .add("spread", 0.5, 0.15, 1.5);
        let core = FsCore::new(ctx, "capillary.wgsl", "capillary", std::mem::size_of::<U>() as u64)?;
        let glow = GlowCore::new(ctx, "capillary-glow")?;
        Ok(Self { params, core, glow, stack: Vec::new() })
    }
}

impl Scene for Capillary {
    fn name(&self) -> &'static str {
        "Capillary"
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
        self.core.write(ctx.queue, bytemuck::bytes_of(&U { p: pack_params(v), misc: [ctx.time, f.rms, f.beat, f.eighth_beat] }));

        let t = ctx.time;
        let gate = f.presence.clamp(0.0, 1.0);
        let (branch, hue, bright, depth) = (v[2], v[6], v[5] * gate, v[4]);
        let pulse = 1.0 + v[1] * (0.15 + f.eighth_beat * 0.55 + f.beat * 0.25);
        let base_w = 0.0042 * v[0] * pulse * depth;
        let half_w = ctx.aspect() * 0.5;
        let trunks = (3.0 + v[7] * 4.0).floor().clamp(2.0, 7.0) as u32;

        let g = &mut self.glow;
        g.clear();
        self.stack.clear();
        for k in 0..trunks {
            let x = ((k as f32 + 0.5) / trunks as f32 - 0.5) * half_w * 1.6 * v[7].min(1.0).max(0.4) + (h2(k, 1) - 0.5) * 0.12;
            let sway = (t * 0.2 + k as f32).sin() * 0.04;
            self.stack.push(Branch { pos: [x, 0.58], ang: -std::f32::consts::FRAC_PI_2 + (h2(k, 2) - 0.5) * 0.5 + sway, len: 0.06, width: base_w, dist: 0.0, depth: 0, seed: k * 7919 + 13 });
        }
        let mut budget = 1800;
        while let Some(b) = self.stack.pop() {
            let Branch { mut pos, mut ang, len, mut width, mut dist, depth: lvl, seed } = b;
            let segs = (if lvl == 0 { 12.0 + branch * 10.0 } else { 9.0 - lvl as f32 * 2.0 + branch * 4.0 }).max(3.0) as u32;
            for s in 0..segs {
                if budget == 0 {
                    break;
                }
                budget -= 1;
                let wobble = (t * 0.35 + seed as f32 * 0.1 + s as f32 * 0.7).sin() * 0.03;
                ang += (h2(seed, s * 3) - 0.5) * 0.5 * branch + wobble;
                let l = len * (0.85 + h2(seed, s * 3 + 1) * 0.3);
                let nxt = [pos[0] + ang.cos() * l, pos[1] + ang.sin() * l];
                let w_next = width * 0.93;
                // Blood flow: a bright packet travelling up the vessel with the beat phase.
                let flow = 0.5 + 0.5 * ((dist * 7.0 - v[3] * 6.0 - t * 0.6) * std::f32::consts::TAU).sin();
                let level = lvl as f32 / 3.0;
                let i = (0.45 + flow * 0.55) * bright * (1.0 - level * 0.25);
                g.push(Glow::seg(pos, nxt, hue + level * 0.08 + dist * 0.05, i, width, width * 3.5, 0.55).taper(w_next / width.max(1e-6)).white(0.15 * flow));
                if lvl < 3 && h2(seed, s * 3 + 2) > 0.8 - branch * 0.22 + lvl as f32 * 0.06 {
                    let side = if h2(seed, s + 99) > 0.5 { 1.0 } else { -1.0 };
                    self.stack.push(Branch {
                        pos: nxt,
                        ang: ang + side * (0.45 + h2(seed, s + 7) * 0.6),
                        len: len * 0.78,
                        width: width * 0.62,
                        dist: dist + l,
                        depth: lvl + 1,
                        seed: seed.wrapping_mul(31).wrapping_add(s * 17 + 5),
                    });
                }
                pos = nxt;
                width = w_next;
                dist += l;
            }
        }
        g.upload(ctx);
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.glow.draw(ctx, enc, target, Some(&self.core));
    }
}
