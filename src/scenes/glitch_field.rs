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

pub struct GlitchField {
    params: ParamSet,
    core: FsCore,
    scramble: f32,
}

impl GlitchField {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("block size", 0.45, 0.05, 1.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.2).curve(Curve::Squared))
            .add("rgb split", 0.55, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.25).smooth(40.0))
            .add("scramble", 0.7, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.4))
            .add("trail", 0.55, 0.0, 1.0)
            .add("noise", 0.35, 0.0, 1.5)
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.1, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.2).smooth(300.0))
            .add("density", 1.0, 0.0, 2.0);
        let core = FsCore::new(ctx, "glitch_field.wgsl", "glitch-field", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core, scramble: 0.0 })
    }
}

impl Scene for GlitchField {
    fn name(&self) -> &'static str {
        "GlitchField"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.scramble = (self.scramble * (-ctx.dt / 0.18).exp()).max(f.onset * values[2]);
        let u = U { p: pack_params(values), misc: [self.scramble, f.flux, ctx.time, 0.0] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
