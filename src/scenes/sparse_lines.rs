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

pub struct SparseLines {
    params: ParamSet,
    core: FsCore,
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
        let core = FsCore::new(ctx, "sparse_lines.wgsl", "sparse-lines", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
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
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.presence, 0.0] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
