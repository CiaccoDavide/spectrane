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

pub struct Topograph {
    params: ParamSet,
    core: FsCore,
}

impl Topograph {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("ridge density", 0.7, 0.1, 2.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.2).smooth(80.0))
            .add("height", 0.55, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.25).curve(Curve::Squared))
            .add("levels", 8.0, 3.0, 16.0)
            .add("warp", 0.35, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.15).smooth(50.0))
            .add("line weight", 1.0, 0.3, 3.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.42, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.2).smooth(400.0))
            .add("flow", 0.3, 0.0, 2.0);
        let core = FsCore::new(ctx, "topograph.wgsl", "topograph", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for Topograph {
    fn name(&self) -> &'static str {
        "Topograph"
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
