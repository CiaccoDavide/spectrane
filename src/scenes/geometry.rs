use std::collections::HashMap;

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
use crate::render::targets::{DEPTH_FORMAT, HDR_FORMAT, RenderTarget};

const SUBDIVISIONS: u32 = 6;

const ROT_SPEED: usize = 0;
const NOISE_SPEED: usize = 3;
const CAMERA_DIST: usize = 11;
const BEAT_KICK: usize = 12;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GeoUniform {
    p: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    misc: [f32; 4],
}

struct Pipes {
    background: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    aura: wgpu::RenderPipeline,
}

pub struct Geometry {
    params: ParamSet,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    pipes: Pipes,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    depth: RenderTarget,
    spin: f32,
    noise_time: f32,
    kick: f32,
}

impl Geometry {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("rotation speed", 0.15, 0.0, 2.0)
            .add("noise amount", 0.12, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.25).curve(Curve::Squared).smooth(60.0))
            .add("noise frequency", 1.6, 0.3, 6.0)
            .add("noise speed", 0.25, 0.0, 2.0)
            .modulate(ModSlot::new(ModSource::Rms, 0.3))
            .add("spectrum amount", 0.28, 0.0, 1.0)
            .add("scale", 1.0, 0.4, 2.0)
            .modulate(ModSlot::new(ModSource::Beat, 0.04).smooth(40.0))
            .add("hue", 0.55, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.25).smooth(400.0))
            .add("iridescence", 0.8, 0.0, 2.0)
            .add("emission", 1.0, 0.0, 4.0)
            .modulate(ModSlot::new(ModSource::Onset, 0.2))
            .add("fresnel power", 2.5, 0.5, 8.0)
            .add("aura", 0.8, 0.0, 3.0)
            .modulate(ModSlot::new(ModSource::High, 0.25).smooth(80.0))
            .add("camera distance", 4.2, 2.0, 9.0)
            .add("beat kick", 0.5, 0.0, 3.0)
            .add("facets", 0.0, 0.0, 1.0)
            .add("twist", 0.3, 0.0, 3.0)
            .add("background glow", 0.6, 0.0, 2.0);

        let layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("geometry"),
            entries: &[pipeline::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let uniform = pipeline::uniform_buffer(ctx.device, "geometry", std::mem::size_of::<GeoUniform>() as u64);
        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("geometry"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let pipes = Self::build(ctx, &layout, false)?;
        let (verts, idx) = icosphere(SUBDIVISIONS);
        let vertices = ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("icosphere-vertices"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = ctx.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("icosphere-indices"),
            contents: bytemuck::cast_slice(&idx),
            usage: wgpu::BufferUsages::INDEX,
        });
        Ok(Self {
            params,
            layout,
            bind_group,
            uniform,
            pipes,
            vertices,
            indices,
            index_count: idx.len() as u32,
            depth: RenderTarget::depth(ctx.device, ctx.size.0, ctx.size.1),
            spin: 0.0,
            noise_time: 0.0,
            kick: 0.0,
        })
    }

    fn build(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, strict: bool) -> Result<Pipes> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, "geometry.wgsl")? } else { ctx.shaders.module(d, "geometry.wgsl")? };
        let pl = pipeline::layout(d, "geometry", &[&ctx.globals.layout, layout]);
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3],
        };
        let mesh = |label: &str, vs: &str, fs: &str, blend: Option<wgpu::BlendState>, depth_write: bool| {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(vertex_layout.clone())] },
                primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        validated(d, || Pipes {
            background: d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("geometry-bg"),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_fullscreen"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_background"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            }),
            solid: mesh("geometry-solid", "vs_main", "fs_main", None, true),
            aura: mesh("geometry-aura", "vs_aura", "fs_aura", Some(ADDITIVE), false),
        })
    }
}

impl Scene for Geometry {
    fn name(&self) -> &'static str {
        "Geometry"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn resize(&mut self, ctx: &FrameCtx) {
        self.depth = RenderTarget::depth(ctx.device, ctx.size.0, ctx.size.1);
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipes = Self::build(ctx, &self.layout, true)?;
        Ok(())
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let p = |i: usize| values[i];
        self.kick = (self.kick * (-ctx.dt / 0.25).exp()).max(f.beat * p(BEAT_KICK));
        self.spin += ctx.dt * (p(ROT_SPEED) + self.kick * 2.0);
        self.noise_time += ctx.dt * p(NOISE_SPEED);

        let dist = p(CAMERA_DIST);
        let eye = Vec3::new((ctx.time * 0.07).sin() * 0.8, 0.6 + (ctx.time * 0.05).sin() * 0.5, dist);
        let view = look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
        let proj = directx::perspective(0.75, ctx.aspect(), 0.05, 100.0);
        let u = GeoUniform {
            p: pack_params(values),
            view_proj: (proj * view).to_cols_array_2d(),
            eye: [eye.x, eye.y, eye.z, 1.0],
            misc: [self.spin, self.noise_time, 0.35 + (ctx.time * 0.11).sin() * 0.15, 0.0],
        };
        ctx.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("geometry"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth.view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_pipeline(&self.pipes.background);
        pass.draw(0..3, 0..1);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_pipeline(&self.pipes.solid);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        pass.set_pipeline(&self.pipes.aura);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
}

/// Unit icosphere with `n` subdivisions (n = 6 gives 40962 vertices).
fn icosphere(n: u32) -> (Vec<[f32; 3]>, Vec<u32>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut verts: Vec<Vec3> = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .iter()
    .map(|v| Vec3::from_array(*v).normalize())
    .collect();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..n {
        let mut cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut midpoint = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
            let key = (a.min(b), a.max(b));
            *cache.entry(key).or_insert_with(|| {
                verts.push(((verts[a as usize] + verts[b as usize]) * 0.5).normalize());
                verts.len() as u32 - 1
            })
        };
        let mut next = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let ab = midpoint(a, b, &mut verts);
            let bc = midpoint(b, c, &mut verts);
            let ca = midpoint(c, a, &mut verts);
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = next;
    }
    (verts.iter().map(|v| v.to_array()).collect(), faces.into_iter().flatten().collect())
}
