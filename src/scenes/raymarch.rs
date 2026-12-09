use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{Curve, ModSlot, ModSource, ParamSet};
use crate::render::pipeline;
use crate::render::shaders::validated;
use crate::render::targets::HDR_FORMAT;

const CAMERA_SPEED: usize = 8;
const CAMERA_DIST: usize = 9;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RayUniform {
    p: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    cam_fwd: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    misc: [f32; 4],
}

pub struct Raymarch {
    params: ParamSet,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    cam_angle: f32,
    morph_time: f32,
    zoom_kick: f32,
}

impl Raymarch {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("fold angle A", 0.62, 0.0, 3.14)
            .modulate(ModSlot::new(ModSource::Mid, 0.04).smooth(150.0))
            .add("fold angle B", 1.1, 0.0, 3.14)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.015))
            .add("scale", 2.0, 1.2, 3.2)
            .modulate(ModSlot::new(ModSource::Bass, 0.04).curve(Curve::Squared).smooth(60.0))
            .add("offset", 1.0, 0.2, 2.0)
            .add_int("iterations", 8.0, 2.0, 14.0)
            .add_int("steps", 96.0, 24.0, 200.0)
            .add("glow", 1.0, 0.0, 4.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.12))
            .add("fog", 0.35, 0.0, 2.0)
            .add("camera speed", 0.15, -1.0, 1.0)
            .add("camera distance", 2.5, 1.0, 9.0)
            .add("hue", 0.5, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.25).smooth(400.0))
            .add("color spread", 1.0, 0.0, 4.0)
            .add("band morph", 0.35, 0.0, 1.0)
            .add_int("variant", 0.0, 0.0, 2.0)
            .add("twist", 0.15, 0.0, 2.0)
            .add("brightness", 1.0, 0.0, 4.0);

        let layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("raymarch"),
            entries: &[pipeline::uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let uniform = pipeline::uniform_buffer(ctx.device, "raymarch", std::mem::size_of::<RayUniform>() as u64);
        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("raymarch"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let pipeline = Self::build(ctx, &layout, false)?;
        Ok(Self { params, layout, bind_group, uniform, pipeline, cam_angle: 0.0, morph_time: 0.0, zoom_kick: 0.0 })
    }

    fn build(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, strict: bool) -> Result<wgpu::RenderPipeline> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, "raymarch.wgsl")? } else { ctx.shaders.module(d, "raymarch.wgsl")? };
        let pl = pipeline::layout(d, "raymarch", &[&ctx.globals.layout, layout]);
        validated(d, || pipeline::fullscreen(d, "raymarch", &module, "fs_main", &pl, HDR_FORMAT, None))
    }
}

impl Scene for Raymarch {
    fn name(&self) -> &'static str {
        "Raymarch"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipeline = Self::build(ctx, &self.layout, true)?;
        Ok(())
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let p = |i: usize| values[i];
        self.zoom_kick = (self.zoom_kick * (-ctx.dt / 0.3).exp()).max(f.beat);
        self.cam_angle += ctx.dt * p(CAMERA_SPEED) * (1.0 + self.zoom_kick * 1.5);
        self.morph_time += ctx.dt * (0.3 + f.rms);

        let a = self.cam_angle;
        let dist = p(CAMERA_DIST) * (1.0 - self.zoom_kick * 0.06);
        let pos = Vec3::new(a.sin() * dist, (a * 0.7).sin() * dist * 0.45, a.cos() * dist);
        let fwd = (-pos).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let u = RayUniform {
            p: pack_params(values),
            cam_pos: [pos.x, pos.y, pos.z, 0.0],
            cam_fwd: [fwd.x, fwd.y, fwd.z, 0.0],
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            misc: [self.morph_time, 1.8, 0.0, 0.0],
        };
        ctx.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = pipeline::pass(enc, "raymarch", target, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
