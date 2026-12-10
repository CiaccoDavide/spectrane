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

pub struct CelMesh {
    params: ParamSet,
    core: FsCore,
    angle: f32,
}

impl CelMesh {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("displace", 0.35, 0.0, 1.5)
            .modulate(ModSlot::new(ModSource::Bass, 0.25).curve(Curve::Squared))
            .add("bands", 4.0, 2.0, 8.0)
            .add("ink width", 1.2, 0.3, 4.0)
            .add("fill", 1.0, 0.0, 2.0)
            .add("orbit", 0.4, -2.0, 2.0)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.05))
            .add("brightness", 1.1, 0.0, 3.0)
            .add("hue", 0.08, 0.0, 1.0)
            .add("blob count", 3.0, 1.0, 5.0)
            .add("steps", 72.0, 24.0, 140.0);
        let core = FsCore::new(ctx, "cel_mesh.wgsl", "cel-mesh", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core, angle: 0.0 })
    }
}

impl Scene for CelMesh {
    fn name(&self) -> &'static str {
        "CelMesh"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.angle += ctx.dt * values[4];
        let dist = 3.2;
        let pos = Vec3::new(self.angle.sin() * dist, 0.6, self.angle.cos() * dist);
        let fwd = (-pos).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let u = U {
            p: pack_params(values),
            cam_pos: [pos.x, pos.y, pos.z, 0.0],
            cam_fwd: [fwd.x, fwd.y, fwd.z, 0.0],
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            misc: [ctx.time, f.onset, f.bass, 0.0],
        };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
