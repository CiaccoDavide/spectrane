//! Shared fullscreen-triangle scene plumbing (uniform + pipeline + draw).

use anyhow::Result;

use super::FrameCtx;
use crate::render::pipeline;
use crate::render::shaders::validated;
use crate::render::targets::HDR_FORMAT;

pub struct FsCore {
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    pub uniform: wgpu::Buffer,
    pub pipeline: wgpu::RenderPipeline,
    shader: &'static str,
    label: &'static str,
}

impl FsCore {
    pub fn new(ctx: &FrameCtx, shader: &'static str, label: &'static str, uniform_size: u64) -> Result<Self> {
        let layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[pipeline::uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let uniform = pipeline::uniform_buffer(ctx.device, label, uniform_size);
        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let pipeline = Self::build(ctx, &layout, shader, label, false)?;
        Ok(Self { layout, bind_group, uniform, pipeline, shader, label })
    }

    fn build(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, shader: &str, label: &str, strict: bool) -> Result<wgpu::RenderPipeline> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, shader)? } else { ctx.shaders.module(d, shader)? };
        let pl = pipeline::layout(d, label, &[&ctx.globals.layout, layout]);
        validated(d, || pipeline::fullscreen(d, label, &module, "fs_main", &pl, HDR_FORMAT, None))
    }

    pub fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipeline = Self::build(ctx, &self.layout, self.shader, self.label, true)?;
        Ok(())
    }

    pub fn write(&self, queue: &wgpu::Queue, bytes: &[u8]) {
        queue.write_buffer(&self.uniform, 0, bytes);
    }

    pub fn draw(&self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = pipeline::pass(enc, self.label, target, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
