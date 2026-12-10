use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::globals::Globals;
use super::pipeline;
use super::shaders::ShaderLibrary;
use super::targets::{HDR_FORMAT, RenderTarget};
use crate::project::SourceCompSettings;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SourceCompUniform {
    style: f32,
    amount: f32,
    order: f32,
    param_a: f32,
    param_b: f32,
    key_enabled: f32,
    key_range: f32,
    key_soft: f32,
    key_r: f32,
    key_g: f32,
    key_b: f32,
    mask_enabled: f32,
}

/// Composites external video over/under the generated HDR scene before post.
pub struct SourceCompositor {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
    pub enabled: bool,
}

impl SourceCompositor {
    pub fn new(device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary) -> Result<Self> {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("source-comp"),
            entries: &[
                pipeline::texture_entry(0, wgpu::ShaderStages::FRAGMENT),
                pipeline::texture_entry(1, wgpu::ShaderStages::FRAGMENT),
                pipeline::uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
                pipeline::texture_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let uniform = pipeline::uniform_buffer(device, "source-comp", std::mem::size_of::<SourceCompUniform>() as u64);
        let pipeline = Self::build(device, globals, shaders, &layout, false)?;
        Ok(Self { layout, pipeline, uniform, bind_group: None, enabled: false })
    }

    fn build(
        device: &wgpu::Device,
        globals: &Globals,
        shaders: &ShaderLibrary,
        layout: &wgpu::BindGroupLayout,
        strict: bool,
    ) -> Result<wgpu::RenderPipeline> {
        let module = if strict {
            shaders.module_strict(device, "source_comp.wgsl")?
        } else {
            shaders.module(device, "source_comp.wgsl")?
        };
        let pl = pipeline::layout(device, "source-comp", &[&globals.layout, layout]);
        super::shaders::validated(device, || pipeline::fullscreen(device, "source-comp", &module, "fs_comp", &pl, HDR_FORMAT, None))
    }

    pub fn reload(&mut self, device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary) {
        match Self::build(device, globals, shaders, &self.layout, true) {
            Ok(p) => self.pipeline = p,
            Err(e) => log::error!("source_comp reload failed, keeping previous: {e:#}"),
        }
    }

    pub fn bind(
        &mut self,
        device: &wgpu::Device,
        generated: &wgpu::TextureView,
        video: &wgpu::TextureView,
        mask: &wgpu::TextureView,
    ) {
        self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source-comp"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(generated) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(video) },
                wgpu::BindGroupEntry { binding: 2, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(mask) },
            ],
        }));
    }

    pub fn render(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        globals: &Globals,
        settings: &SourceCompSettings,
        target: &wgpu::TextureView,
    ) {
        let Some(bg) = &self.bind_group else { return };
        let [kr, kg, kb] = settings.key_color;
        let u = SourceCompUniform {
            style: settings.style.as_f32(),
            amount: settings.amount,
            order: settings.order.as_f32(),
            param_a: settings.param_a,
            param_b: settings.param_b,
            key_enabled: if settings.key_enabled { 1.0 } else { 0.0 },
            key_range: settings.key_range,
            key_soft: settings.key_soft.max(0.001),
            key_r: kr,
            key_g: kg,
            key_b: kb,
            mask_enabled: if settings.mask_enabled { 1.0 } else { 0.0 },
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let mut pass = pipeline::pass(encoder, "source-comp", target, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &globals.bind_group, &[]);
        pass.set_bind_group(1, bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Placeholder black video texture when no external source is active.
pub fn black_video_texture(device: &wgpu::Device) -> RenderTarget {
    RenderTarget::new(device, "video-black", 4, 4, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
}
