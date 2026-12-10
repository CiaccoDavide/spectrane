use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::fs_core::FsCore;
use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{Curve, ModSlot, ModSource, ParamSet};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    p: [[f32; 4]; 4],
    misc: [f32; 4],
}

pub struct PigmentWash {
    params: ParamSet,
    core: FsCore,
    dry: f32,
    splash: f32,
}

impl PigmentWash {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("bleed", 0.65, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15).smooth(120.0))
            .add("paper tooth", 0.45, 0.0, 1.5)
            .add("splatter", 0.8, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.5))
            .add("dry speed", 0.35, 0.05, 2.0)
            .add("flow", 0.5, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.1).curve(Curve::Squared))
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.08, 0.0, 1.0)
            .add("layers", 3.0, 1.0, 6.0);
        let core = FsCore::new(ctx, "pigment_wash.wgsl", "pigment-wash", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core, dry: 0.0, splash: 0.0 })
    }
}

impl Scene for PigmentWash {
    fn name(&self) -> &'static str {
        "PigmentWash"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.splash = (self.splash * (-ctx.dt / 0.25).exp()).max(f.onset * values[2]);
        self.dry = (self.dry + ctx.dt * values[3] * (0.2 + f.rms)).min(1.0);
        if f.onset > 0.5 {
            self.dry *= 0.4;
        }
        let u = U { p: pack_params(values), misc: [self.dry, self.splash, ctx.time, 0.0] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
