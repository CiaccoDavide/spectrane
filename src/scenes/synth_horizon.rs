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

pub struct SynthHorizon {
    params: ParamSet,
    core: FsCore,
    grid_phase: f32,
}

impl SynthHorizon {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("sun size", 0.22, 0.05, 0.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.12).curve(Curve::Squared).smooth(50.0))
            .add("grid speed", 0.55, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.08))
            .add("hill height", 0.35, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15).smooth(100.0))
            .add("glow", 1.2, 0.0, 3.0)
            .add("perspective", 1.4, 0.6, 3.0)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.85, 0.0, 1.0)
            .add("line weight", 1.0, 0.3, 3.0);
        let core = FsCore::new(ctx, "synth_horizon.wgsl", "synth-horizon", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core, grid_phase: 0.0 })
    }
}

impl Scene for SynthHorizon {
    fn name(&self) -> &'static str {
        "SynthHorizon"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.grid_phase += ctx.dt * values[1] * (1.0 + f.beat * 2.0);
        let u = U { p: pack_params(values), misc: [self.grid_phase, f.bass, f.beat, 0.0] };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
