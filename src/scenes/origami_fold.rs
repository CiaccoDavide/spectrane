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

pub struct OrigamiFold {
    params: ParamSet,
    core: FsCore,
}

impl OrigamiFold {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("folds", 5.0, 2.0, 10.0)
            .add("open", 0.45, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.25))
            .add("crease", 0.7, 0.1, 2.0)
            .add("shade", 0.8, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.15).curve(Curve::Squared))
            .add("spin", 0.15, -1.0, 1.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.08, 0.0, 1.0)
            .add("paper grain", 0.35, 0.0, 1.5);
        let core = FsCore::new(ctx, "origami_fold.wgsl", "origami-fold", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for OrigamiFold {
    fn name(&self) -> &'static str {
        "OrigamiFold"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.flux, f.onset] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
