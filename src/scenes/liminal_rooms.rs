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

pub struct LiminalRooms {
    params: ParamSet,
    core: FsCore,
    cam_z: f32,
}

impl LiminalRooms {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("corridor width", 1.4, 0.6, 3.0)
            .add("walk speed", 0.55, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.15).curve(Curve::Squared))
            .add("light flicker", 0.45, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.2).smooth(50.0))
            .add("fog", 0.55, 0.0, 2.0)
            .add("door density", 0.5, 0.0, 1.5)
            .add("brightness", 1.0, 0.0, 3.0)
            .add("hue", 0.55, 0.0, 1.0)
            .add("ceiling height", 1.2, 0.6, 2.5)
            .add("steps", 64.0, 24.0, 120.0);
        let core = FsCore::new(ctx, "liminal_rooms.wgsl", "liminal-rooms", std::mem::size_of::<U>() as u64)?;
        Ok(Self { params, core, cam_z: 0.0 })
    }
}

impl Scene for LiminalRooms {
    fn name(&self) -> &'static str {
        "LiminalRooms"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.core.reload(ctx)
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        self.cam_z += ctx.dt * values[1] * (0.4 + f.rms);
        let pos = Vec3::new(0.0, 0.15, self.cam_z);
        let fwd = Vec3::new((self.cam_z * 0.05).sin() * 0.08, 0.0, 1.0).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let u = U {
            p: pack_params(values),
            cam_pos: [pos.x, pos.y, pos.z, 0.0],
            cam_fwd: [fwd.x, fwd.y, fwd.z, 0.0],
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            misc: [ctx.time, f.presence, f.onset, 0.0],
        };
        self.core.write(ctx.queue, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.core.draw(ctx, enc, target);
    }
}
