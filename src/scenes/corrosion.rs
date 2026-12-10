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

pub struct Corrosion {
    params: ParamSet,
    core: FsCore,
}

impl Corrosion {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("pits", 0.55, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Transient, 0.45).smooth(30.0))
            .add("spread", 0.4, 0.0, 1.2)
            .modulate(ModSlot::new(ModSource::Sustain, 0.35).smooth(120.0))
            .add("rough", 0.5, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Flatness, 0.5).smooth(80.0))
            .add("veins", 0.65, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.25).smooth(50.0))
            .add("oxide", 0.7, 0.0, 2.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.08, 0.0, 1.0)
            .add("scale", 0.55, 0.15, 1.5);
        let core = FsCore::new(ctx, "corrosion.wgsl", "corrosion", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for Corrosion {
    fn name(&self) -> &'static str {
        "Corrosion"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.flatness, f.transient] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
