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

pub struct Mycelium {
    params: ParamSet,
    core: FsCore,
}

impl Mycelium {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("growth", 0.55, 0.05, 1.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.4).smooth(60.0))
            .add("density", 0.5, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Mid, 0.3).smooth(80.0))
            .add("branch", 0.6, 0.1, 1.5)
            .add("thickness", 0.7, 0.2, 2.0)
            .add("glow", 0.45, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::High, 0.2))
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.28, 0.0, 1.0)
            .add("wander", 0.4, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::LfoSlow, 0.2));
        let core = FsCore::new(ctx, "mycelium.wgsl", "mycelium", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for Mycelium {
    fn name(&self) -> &'static str {
        "Mycelium"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.flux, f.presence] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
