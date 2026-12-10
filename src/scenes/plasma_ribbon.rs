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

pub struct PlasmaRibbon {
    params: ParamSet,
    core: FsCore,
}

impl PlasmaRibbon {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("ribbons", 4.0, 1.0, 8.0)
            .add("amp", 0.45, 0.1, 1.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.25).curve(Curve::Squared))
            .add("freq", 2.2, 0.5, 6.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.2).smooth(60.0))
            .add("thickness", 0.7, 0.2, 2.0)
            .add("speed", 0.6, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.15))
            .add("brightness", 1.15, 0.0, 3.0)
            .add("hue", 0.78, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.2).smooth(300.0))
            .add("glow", 1.2, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.2));
        let core = FsCore::new(ctx, "plasma_ribbon.wgsl", "plasma-ribbon", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core })
    }
}

impl Scene for PlasmaRibbon {
    fn name(&self) -> &'static str {
        "PlasmaRibbon"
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
