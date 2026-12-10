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

pub struct HelixWeave {
    params: ParamSet,
    core: FsCore,
}

impl HelixWeave {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("radius", 0.35, 0.1, 1.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.12).smooth(60.0))
            .add("twist", 1.2, 0.2, 4.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.3).smooth(40.0))
            .add("strand gap", 0.22, 0.05, 0.8)
            .add("rungs", 0.7, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15))
            .add("spin", 0.45, -2.0, 2.0)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.05))
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.62, 0.0, 1.0)
            .add("thickness", 1.0, 0.3, 3.0);
        let core = FsCore::new(ctx, "helix_weave.wgsl", "helix-weave", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for HelixWeave {
    fn name(&self) -> &'static str {
        "HelixWeave"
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
