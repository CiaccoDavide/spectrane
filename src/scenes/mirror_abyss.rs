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

pub struct MirrorAbyss {
    params: ParamSet,
    core: FsCore,
}

impl MirrorAbyss {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("depth", 0.7, 0.2, 1.5)
            .add("tilt", 0.25, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.2).smooth(50.0))
            .add("pulse", 0.5, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.2).curve(Curve::Squared))
            .add("fog", 0.45, 0.0, 2.0)
            .add("walk", 0.4, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Rms, 0.15))
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.68, 0.0, 1.0)
            .add("reflections", 8.0, 3.0, 14.0);
        let core = FsCore::new(ctx, "mirror_abyss.wgsl", "mirror-abyss", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for MirrorAbyss {
    fn name(&self) -> &'static str {
        "MirrorAbyss"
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
