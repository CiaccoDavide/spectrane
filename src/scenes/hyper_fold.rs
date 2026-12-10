use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::fs_core::FsCore;
use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{Curve, ModSlot, ModSource, ParamSet};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    p: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    cam_fwd: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    misc: [f32; 4],
}

pub struct HyperFold {
    params: ParamSet,
    core: FsCore,
    angle: f32,
}

impl HyperFold {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("fold", 1.1, 0.2, 2.5)
            .modulate(ModSlot::new(ModSource::Flux, 0.2).smooth(60.0))
            .add("twist", 0.7, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15).smooth(80.0))
            .add("w4", 0.55, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.18).curve(Curve::Squared))
            .add("glow", 1.3, 0.0, 4.0)
            .add("fog", 0.4, 0.0, 2.0)
            .add("orbit", 0.25, -1.0, 1.0)
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.7, 0.0, 1.0)
            .add("iters", 8.0, 3.0, 14.0)
            .add("steps", 80.0, 24.0, 160.0);
        let core = FsCore::new(ctx, "hyper_fold.wgsl", "hyper-fold", std::mem::size_of::<U>() as u64)?.with_scale(ctx, 0.7)?;
        Ok(Self { params, core, angle: 0.0 })
    }
}

impl Scene for HyperFold {
    fn name(&self) -> &'static str {
        "HyperFold"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.angle += ctx.dt * values[5] * (1.0 + f.flux);
        let dist = 3.6;
        let pos = Vec3::new(self.angle.sin() * dist, 0.35 + (self.angle * 0.6).sin() * 0.4, self.angle.cos() * dist);
        let fwd = (-pos).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let u = U {
            p: pack_params(values),
            cam_pos: [pos.x, pos.y, pos.z, 0.0],
            cam_fwd: [fwd.x, fwd.y, fwd.z, 0.0],
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            misc: [ctx.time, f.flux, f.bass, 0.0],
        };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
