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

pub struct SporeField {
    params: ParamSet,
    core: FsCore,
}

impl SporeField {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("count", 0.55, 0.15, 1.5)
            .modulate(ModSlot::new(ModSource::High, 0.3).smooth(70.0))
            .add("size", 0.45, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.15).smooth(90.0))
            .add("drift", 0.5, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.35).smooth(50.0))
            .add("burst", 0.4, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Beat, 0.55).smooth(30.0))
            .add("trail", 0.5, 0.0, 2.0)
            .add("brightness", 1.05, 0.0, 3.0)
            .add("hue", 0.55, 0.0, 1.0)
            .add("spread", 0.6, 0.2, 1.5);
        let core = FsCore::new(ctx, "spore_field.wgsl", "spore-field", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for SporeField {
    fn name(&self) -> &'static str {
        "SporeField"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.flux, f.beat] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
