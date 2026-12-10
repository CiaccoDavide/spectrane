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

pub struct Constellation {
    params: ParamSet,
    core: FsCore,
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
        Ok(Self { params, core })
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
