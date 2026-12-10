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

pub struct RainGlass {
    params: ParamSet,
    core: FsCore,
}

impl RainGlass {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("density", 0.55, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::High, 0.4).smooth(70.0))
            .add("speed", 0.8, 0.1, 3.0)
            .add("refraction", 0.45, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.15))
            .add("ripple", 0.5, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.3))
            .add("blur glass", 0.35, 0.0, 1.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.55, 0.0, 1.0)
            .add("streak", 1.0, 0.3, 3.0);
        let core = FsCore::new(ctx, "rain_glass.wgsl", "rain-glass", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for RainGlass {
    fn name(&self) -> &'static str {
        "RainGlass"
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
