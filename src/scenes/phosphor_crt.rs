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

pub struct PhosphorCRT {
    params: ParamSet,
    core: FsCore,
    roll: f32,
}

impl PhosphorCRT {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("wave amp", 0.35, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.2).curve(Curve::Squared))
            .add("spectrum height", 0.55, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15).smooth(60.0))
            .add("bloom", 1.1, 0.0, 3.0)
            .add("barrel", 0.18, 0.0, 0.6)
            .add("roll speed", 0.25, 0.0, 2.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.12, 0.0, 1.0)
            .add("scan weight", 0.55, 0.0, 1.5);
        let core = FsCore::new(ctx, "phosphor_crt.wgsl", "phosphor-crt", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core, roll: 0.0 })
    }
}

impl Scene for PhosphorCRT {
    fn name(&self) -> &'static str {
        "PhosphorCRT"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.roll = (self.roll + ctx.dt * values[4]).rem_euclid(1.0);
        let u = U { p: pack_params(values), misc: [self.roll, f.rms, ctx.time, 0.0] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
