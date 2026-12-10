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

pub struct StainedShatter {
    params: ParamSet,
    core: FsCore,
}

impl StainedShatter {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("cells", 0.55, 0.15, 1.5)
            .add("crack", 0.4, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.55))
            .add("glow", 1.0, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.15).curve(Curve::Squared))
            .add("edge", 1.1, 0.2, 3.0)
            .add("jitter", 0.2, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.1))
            .add("brightness", 1.05, 0.0, 3.0)
            .add("hue", 0.15, 0.0, 1.0)
            .add("saturation", 1.2, 0.0, 2.0);
        let core = FsCore::new(ctx, "stained_shatter.wgsl", "stained-shatter", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for StainedShatter {
    fn name(&self) -> &'static str {
        "StainedShatter"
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
