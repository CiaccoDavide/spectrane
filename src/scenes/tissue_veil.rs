use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::fs_core::FsCore;
use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{ModSlot, ModSource, ParamSet};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    p: [[f32; 4]; 4],
    misc: [f32; 4],
}

pub struct TissueVeil {
    params: ParamSet,
    core: FsCore,
}

impl TissueVeil {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("thickness", 0.55, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Sustain, 0.4).smooth(100.0))
            .add("undulate", 0.5, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::LfoSlow, 0.25))
            .add("scatter", 0.6, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.2).smooth(80.0))
            .add("veins", 0.35, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.2))
            .add("opacity", 0.7, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Rms, 0.15).smooth(60.0))
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.18, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.2).smooth(150.0))
            .add("folds", 0.45, 0.1, 1.5);
        let core = FsCore::new(ctx, "tissue_veil.wgsl", "tissue-veil", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for TissueVeil {
    fn name(&self) -> &'static str {
        "TissueVeil"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.sustain, f.centroid] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
