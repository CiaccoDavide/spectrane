use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_at_mat4;
use wgpu::util::DeviceExt;

use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{Curve, ModSlot, ModSource, ParamSet};
use crate::render::pipeline::{self, ADDITIVE};
use crate::render::shaders::validated;
use crate::render::targets::HDR_FORMAT;

pub const PARTICLE_COUNT: u32 = 1 << 20;
const WORKGROUP: u32 = 256;

const FIELD_SPEED: usize = 2;
const ORBIT_SPEED: usize = 12;
const CAMERA_DIST: usize = 13;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SimUniform {
    p: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    misc: [f32; 4],
    misc2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Particle {
    pos: [f32; 4],
    vel: [f32; 4],
}

struct Pipes {
    simulate: wgpu::ComputePipeline,
    background: wgpu::RenderPipeline,
    sprites: wgpu::RenderPipeline,
}

pub struct Particles {
    params: ParamSet,
    compute_layout: wgpu::BindGroupLayout,
    render_layout: wgpu::BindGroupLayout,
    compute_bg: wgpu::BindGroup,
    render_bg: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    pipes: Pipes,
    field_time: f32,
    orbit: f32,
    last_onset: u64,
}

impl Particles {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("field strength", 3.2, 0.0, 10.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.3).curve(Curve::Squared).smooth(50.0))
            .add("field scale", 0.8, 0.1, 2.0)
            .add("field speed", 0.35, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.15).smooth(120.0))
            .add("drag", 0.8, 0.0, 6.0)
            .add("burst", 2.5, 0.0, 10.0)
            .add("attractor radius", 1.6, 0.2, 5.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.04).smooth(30.0))
            .add("attractor strength", 0.8, 0.0, 5.0)
            .add("spin", 0.25, -2.0, 2.0)
            .add("particle size", 0.006, 0.001, 0.05)
            .add("brightness", 0.5, 0.0, 4.0)
            .modulate(ModSlot::new(ModSource::Rms, 0.08))
            .add("hue", 0.6, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.25).smooth(400.0))
            .add("color spread", 0.8, 0.0, 3.0)
            .add("orbit speed", 0.06, -1.0, 1.0)
            .add("camera distance", 5.5, 2.0, 14.0)
            .add("respawn rate", 0.12, 0.0, 2.0)
            .add("streak", 1.0, 0.0, 4.0)
            .modulate(ModSlot::new(ModSource::Flux, 0.15).smooth(60.0));

        let d = ctx.device;
        let initial: Vec<Particle> = (0..PARTICLE_COUNT)
            .map(|i| {
                let h = |k: u32| (hash(i.wrapping_mul(4).wrapping_add(k)) as f32) / u32::MAX as f32;
                let u = h(0) * 2.0 - 1.0;
                let a = h(1) * std::f32::consts::TAU;
                let s = (1.0 - u * u).max(0.0).sqrt();
                let r = 1.6 * (0.6 + 0.8 * h(2));
                Particle { pos: [s * a.cos() * r, u * r, s * a.sin() * r, h(3)], vel: [0.0, 0.0, 0.0, h(2)] }
            })
            .collect();
        let buffer = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("particles"),
            contents: bytemuck::cast_slice(&initial),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let uniform = pipeline::uniform_buffer(d, "particles", std::mem::size_of::<SimUniform>() as u64);

        let compute_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles-compute"),
            entries: &[pipeline::uniform_entry(0, wgpu::ShaderStages::COMPUTE), pipeline::storage_entry(1, wgpu::ShaderStages::COMPUTE, false)],
        });
        let render_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles-render"),
            entries: &[pipeline::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT), pipeline::storage_entry(2, wgpu::ShaderStages::VERTEX, true)],
        });
        let compute_bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particles-compute"),
            layout: &compute_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
            ],
        });
        let render_bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particles-render"),
            layout: &render_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: buffer.as_entire_binding() },
            ],
        });
        let pipes = Self::build(ctx, &compute_layout, &render_layout, false)?;
        Ok(Self { params, compute_layout, render_layout, compute_bg, render_bg, uniform, pipes, field_time: 0.0, orbit: 0.0, last_onset: 0 })
    }

    fn build(ctx: &FrameCtx, compute_layout: &wgpu::BindGroupLayout, render_layout: &wgpu::BindGroupLayout, strict: bool) -> Result<Pipes> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, "particles.wgsl")? } else { ctx.shaders.module(d, "particles.wgsl")? };
        let cl = pipeline::layout(d, "particles-compute", &[&ctx.globals.layout, compute_layout]);
        let rl = pipeline::layout(d, "particles-render", &[&ctx.globals.layout, render_layout]);
        validated(d, || Pipes {
            simulate: d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("particles-simulate"),
                layout: Some(&cl),
                module: &module,
                entry_point: Some("cs_simulate"),
                compilation_options: Default::default(),
                cache: None,
            }),
            background: pipeline::fullscreen(d, "particles-bg", &module, "fs_background", &rl, HDR_FORMAT, None),
            sprites: d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("particles-sprites"),
                layout: Some(&rl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_sprite"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_sprite"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(ADDITIVE), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            }),
        })
    }
}

impl Particles {
    /// Sprites drawn this frame. Raster cost is dominated by primitive count, so live output
    /// draws half the (fully simulated) particles at double energy; exports draw them all.
    fn drawn(&self, ctx: &FrameCtx) -> u32 {
        if ctx.full_res { PARTICLE_COUNT } else { PARTICLE_COUNT / 2 }
    }
}

impl Scene for Particles {
    fn name(&self) -> &'static str {
        "Particles"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipes = Self::build(ctx, &self.compute_layout, &self.render_layout, true)?;
        Ok(())
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let p = |i: usize| values[i];
        self.field_time += ctx.dt * p(FIELD_SPEED);
        self.orbit += ctx.dt * p(ORBIT_SPEED);
        let burst = if f.onset_count != self.last_onset {
            self.last_onset = f.onset_count;
            0.5 + f.flux
        } else {
            0.0
        };

        let dist = p(CAMERA_DIST);
        let eye = Vec3::new(self.orbit.sin() * dist, (ctx.time * 0.09).sin() * dist * 0.3, self.orbit.cos() * dist);
        let view = look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
        let proj = directx::perspective(0.8, ctx.aspect(), 0.05, 100.0);
        let inv = view.inverse();
        let right = inv.x_axis.truncate();
        let up = inv.y_axis.truncate();
        let u = SimUniform {
            p: pack_params(values),
            view_proj: (proj * view).to_cols_array_2d(),
            cam_right: [right.x, right.y, right.z, 0.0],
            cam_up: [up.x, up.y, up.z, 0.0],
            misc: [self.field_time, burst, PARTICLE_COUNT as f32, (ctx.frame % 65536) as f32],
            misc2: [proj.y_axis.y, PARTICLE_COUNT as f32 / self.drawn(ctx) as f32, 0.0, 0.0],
        };
        ctx.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("particles-simulate"), timestamp_writes: None });
            pass.set_pipeline(&self.pipes.simulate);
            pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
            pass.set_bind_group(1, &self.compute_bg, &[]);
            pass.dispatch_workgroups(PARTICLE_COUNT.div_ceil(WORKGROUP), 1, 1);
        }
        let mut pass = pipeline::pass(enc, "particles", target, Some(wgpu::Color::BLACK));
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        pass.set_bind_group(1, &self.render_bg, &[]);
        pass.set_pipeline(&self.pipes.background);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.pipes.sprites);
        pass.draw(0..4, 0..self.drawn(ctx));
    }
}

fn hash(v: u32) -> u32 {
    let state = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277803737);
    (word >> 22) ^ word
}
