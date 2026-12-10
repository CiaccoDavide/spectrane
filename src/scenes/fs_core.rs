//! Shared fullscreen-triangle scene plumbing (uniform + pipeline + draw).

use anyhow::Result;

use super::FrameCtx;
use crate::render::pipeline;
use crate::render::shaders::validated;
use crate::render::targets::{HDR_FORMAT, RenderTarget};

/// Reduced-resolution render target plus the Catmull-Rom pass that scales it back up.
struct Scaled {
    scale: f32,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    target: Option<(RenderTarget, wgpu::BindGroup)>,
}

pub struct FsCore {
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    pub uniform: wgpu::Buffer,
    pub pipeline: wgpu::RenderPipeline,
    shader: &'static str,
    label: &'static str,
    scaled: Option<Scaled>,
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
        Ok(Self { layout, bind_group, uniform, pipeline, shader, label, scaled: None })
    }

    /// Renders live at `scale` of the output resolution and upscales; offline renders (`ctx.full_res`) stay at 1.0.
    pub fn with_scale(mut self, ctx: &FrameCtx, scale: f32) -> Result<Self> {
        let layout = ctx.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("upscale"),
            entries: &[pipeline::texture_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let pipeline = Self::build_upscale(ctx, &layout, false)?;
        self.scaled = Some(Scaled { scale: scale.clamp(0.25, 1.0), layout, pipeline, target: None });
        Ok(self)
    }

    fn build(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, shader: &str, label: &str, strict: bool) -> Result<wgpu::RenderPipeline> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, shader)? } else { ctx.shaders.module(d, shader)? };
        let pl = pipeline::layout(d, label, &[&ctx.globals.layout, layout]);
        validated(d, || pipeline::fullscreen(d, label, &module, "fs_main", &pl, HDR_FORMAT, None))
    }

    fn build_upscale(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, strict: bool) -> Result<wgpu::RenderPipeline> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, "upscale.wgsl")? } else { ctx.shaders.module(d, "upscale.wgsl")? };
        let pl = pipeline::layout(d, "upscale", &[&ctx.globals.layout, layout]);
        validated(d, || pipeline::fullscreen(d, "upscale", &module, "fs_upscale", &pl, HDR_FORMAT, None))
    }

    pub fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipeline = Self::build(ctx, &self.layout, self.shader, self.label, true)?;
        if let Some(s) = &mut self.scaled {
            s.pipeline = Self::build_upscale(ctx, &s.layout, true)?;
        }
        Ok(())
    }

    pub fn write(&self, queue: &wgpu::Queue, bytes: &[u8]) {
        queue.write_buffer(&self.uniform, 0, bytes);
    }

    fn draw_into(&self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = pipeline::pass(enc, self.label, target, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn draw(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let Some(s) = self.scaled.as_mut().filter(|s| !ctx.full_res && s.scale < 0.99) else {
            self.draw_into(ctx, enc, target);
            return;
        };
        let want = (((ctx.size.0 as f32 * s.scale) as u32).max(16), ((ctx.size.1 as f32 * s.scale) as u32).max(16));
        if s.target.as_ref().map(|(t, _)| t.size()) != Some(want) {
            let t = RenderTarget::hdr(ctx.device, "scene-low", want.0, want.1);
            let bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("upscale"),
                layout: &s.layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&t.view) }],
            });
            s.target = Some((t, bg));
        }
        let s = self.scaled.as_ref().unwrap();
        let (low, bg) = s.target.as_ref().unwrap();
        self.draw_into(ctx, enc, &low.view);
        let mut pass = pipeline::pass(enc, "upscale", target, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&s.pipeline);
        pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
        pass.set_bind_group(1, bg, &[]);
        pass.draw(0..3, 0..1);
    }
}
