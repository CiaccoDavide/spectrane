use anyhow::Result;

use super::globals::linear_sampler;
use super::pipeline;
use super::shaders::ShaderLibrary;

/// Draws a texture onto a surface, letterboxed to preserve its aspect ratio.
pub struct Blitter {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    bind_group: Option<(wgpu::BindGroup, (u32, u32))>,
}

impl Blitter {
    pub fn new(device: &wgpu::Device, shaders: &ShaderLibrary, format: wgpu::TextureFormat) -> Result<Self> {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit"),
            entries: &[pipeline::texture_entry(0, fs), pipeline::sampler_entry(1, fs)],
        });
        let module = shaders.module(device, "blit.wgsl")?;
        let pl = pipeline::layout(device, "blit", &[&layout]);
        let pipeline = pipeline::fullscreen(device, "blit", &module, "fs_blit", &pl, format, None);
        Ok(Self { layout, pipeline, sampler: linear_sampler(device, wgpu::AddressMode::ClampToEdge), bind_group: None })
    }

    /// Rebinds the source; call whenever the source texture is recreated.
    pub fn set_source(&mut self, device: &wgpu::Device, view: &wgpu::TextureView, size: (u32, u32)) {
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blit"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        self.bind_group = Some((bg, size));
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, target_size: (u32, u32)) {
        let Some((bg, src)) = &self.bind_group else { return };
        let mut pass = pipeline::pass(encoder, "blit", target, Some(wgpu::Color::BLACK));
        let (tw, th) = (target_size.0 as f32, target_size.1 as f32);
        let scale = (tw / src.0 as f32).min(th / src.1 as f32);
        let (w, h) = (src.0 as f32 * scale, src.1 as f32 * scale);
        pass.set_viewport((tw - w) * 0.5, (th - h) * 0.5, w, h, 0.0, 1.0);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bg, &[]);
        pass.draw(0..3, 0..1);
    }
}
