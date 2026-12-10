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

pub struct Mitosis {
    params: ParamSet,
    core: FsCore,
}

impl Mitosis {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("cells", 0.45, 0.15, 1.2)
            .modulate(ModSlot::new(ModSource::Bass, 0.2).smooth(80.0))
            .add("split", 0.5, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Onset, 0.7).smooth(20.0))
            .add("membrane", 0.7, 0.1, 2.0)
            .add("nucleus", 0.55, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Beat, 0.25).smooth(40.0))
            .add("drift", 0.35, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.15))
            .add("brightness", 1.05, 0.0, 3.0)
            .add("hue", 0.42, 0.0, 1.0)
            .add("soft", 0.65, 0.1, 1.5);
        let core = FsCore::new(ctx, "mitosis.wgsl", "mitosis", std::mem::size_of::<U>() as u64)?.with_scale(ctx, 0.75)?;
        Ok(Self { params, core })
    }
}

impl Scene for Mitosis {
    fn name(&self) -> &'static str {
        "Mitosis"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let u = U { p: pack_params(values), misc: [ctx.time, f.rms, f.onset, f.beat] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
