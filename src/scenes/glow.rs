//! Instanced additive glow capsules: line/point scenes build geometry on the CPU each frame,
//! so each primitive only shades the pixels it covers instead of every pixel looping over every primitive.

use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::FrameCtx;
use super::fs_core::FsCore;
use crate::render::pipeline::{self, ADDITIVE};
use crate::render::shaders::validated;
use crate::render::targets::HDR_FORMAT;

/// One capsule from `a` to `b` (equal for a point) in scene space:
/// x in -aspect/2..aspect/2, y down in -0.5..0.5. Must match `GlowIn` in shaders/glow.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Glow {
    pub ab: [f32; 4],
    /// hue (theme palette t), intensity, core radius, halo radius
    pub shape: [f32; 4],
    /// halo gain, core whitening, taper toward `b`, unused
    pub extra: [f32; 4],
}

impl Glow {
    pub fn seg(a: [f32; 2], b: [f32; 2], hue: f32, intensity: f32, width: f32, halo: f32, halo_gain: f32) -> Self {
        Self { ab: [a[0], a[1], b[0], b[1]], shape: [hue, intensity, width, halo], extra: [halo_gain, 0.0, 1.0, 0.0] }
    }

    pub fn point(p: [f32; 2], hue: f32, intensity: f32, width: f32, halo: f32, halo_gain: f32) -> Self {
        Self::seg(p, p, hue, intensity, width, halo, halo_gain)
    }

    pub fn white(mut self, w: f32) -> Self {
        self.extra[1] = w;
        self
    }

    pub fn taper(mut self, t: f32) -> Self {
        self.extra[2] = t;
        self
    }
}

const STRIDE: u64 = std::mem::size_of::<Glow>() as u64;

pub struct GlowCore {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    capacity: usize,
    count: u32,
    pub items: Vec<Glow>,
    label: &'static str,
}

impl GlowCore {
    pub fn new(ctx: &FrameCtx, label: &'static str) -> Result<Self> {
        let pipeline = Self::build(ctx, label, false)?;
        let capacity = 1024;
        let buffer = Self::alloc(ctx.device, label, capacity);
        Ok(Self { pipeline, buffer, capacity, count: 0, items: Vec::with_capacity(capacity), label })
    }

    fn alloc(device: &wgpu::Device, label: &str, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: capacity as u64 * STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn build(ctx: &FrameCtx, label: &str, strict: bool) -> Result<wgpu::RenderPipeline> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, "glow.wgsl")? } else { ctx.shaders.module(d, "glow.wgsl")? };
        let pl = pipeline::layout(d, label, &[&ctx.globals.layout]);
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        validated(d, || {
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_glow"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: STRIDE, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_glow"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(ADDITIVE), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    pub fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipeline = Self::build(ctx, self.label, true)?;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn push(&mut self, g: Glow) {
        if g.shape[1] > 1e-4 {
            self.items.push(g);
        }
    }

    pub fn upload(&mut self, ctx: &FrameCtx) {
        if self.items.len() > self.capacity {
            self.capacity = self.items.len().next_power_of_two();
            self.buffer = Self::alloc(ctx.device, self.label, self.capacity);
        }
        if !self.items.is_empty() {
            ctx.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.items));
        }
        self.count = self.items.len() as u32;
    }

    /// Clears `target`, draws the optional fullscreen backdrop, then the glow instances on top.
    pub fn draw(&self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, backdrop: Option<&FsCore>) {
        let mut pass = pipeline::pass(enc, self.label, target, Some(wgpu::Color::BLACK));
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        if let Some(bg) = backdrop {
            pass.set_pipeline(&bg.pipeline);
            pass.set_bind_group(1, &bg.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if self.count > 0 {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.buffer.slice(..self.count as u64 * STRIDE));
            pass.draw(0..6, 0..self.count);
        }
    }
}

pub fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277803737);
    (word >> 22) ^ word
}

/// Uniform 0..1 from an integer seed (same mapping as `hash11` in common.wgsl).
pub fn h11(x: u32) -> f32 {
    pcg(x) as f32 / u32::MAX as f32
}

/// Two decorrelated hashes of `(a, b)`.
pub fn h2(a: u32, b: u32) -> f32 {
    h11(a.wrapping_mul(1597334677) ^ pcg(b))
}

/// Spectrum magnitude at x in 0..1 from the analyzer's 128 log bins.
pub fn spectrum_at(spec: &[f32; 128], x: f32) -> f32 {
    let p = x.clamp(0.0, 1.0) * 127.0;
    let i = p.floor() as usize;
    let j = (i + 1).min(127);
    spec[i] + (spec[j] - spec[i]) * p.fract()
}
