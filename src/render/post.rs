use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use super::globals::Globals;
use super::pipeline::{self, ADDITIVE};
use super::shaders::ShaderLibrary;
use super::targets::{HDR_FORMAT, OUTPUT_FORMAT, RenderTarget};

const BLOOM_MIPS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PostSettings {
    pub bloom: f32,
    pub threshold: f32,
    pub knee: f32,
    pub bloom_radius: f32,
    pub exposure: f32,
    pub chroma: f32,
    pub vignette: f32,
    pub grain: f32,
    pub saturation: f32,
    pub contrast: f32,
    /// Exposure kick on each tracked beat.
    pub beat_flash: f32,
    /// Block RGB offsets + row tear (also reacts to flux).
    pub glitch: f32,
    /// CRT horizontal scanlines.
    pub scanlines: f32,
    /// Colour banding amount (0 = off).
    pub posterize: f32,
    /// Static RGB channel separation (on top of beat chroma).
    pub rgb_split: f32,
    /// Segmented kaleidoscope fold (0 = off).
    pub kaleidoscope: f32,
    /// Sobel ink outline mix.
    pub edge_ink: f32,
    /// Radial swirl warp around centre.
    pub swirl: f32,
    /// Soft frost / diffusion haze.
    pub frost: f32,
}

impl Default for PostSettings {
    fn default() -> Self {
        Self {
            bloom: 0.9,
            threshold: 0.8,
            knee: 0.6,
            bloom_radius: 1.0,
            exposure: 1.0,
            chroma: 0.6,
            vignette: 0.5,
            grain: 0.2,
            saturation: 1.1,
            contrast: 0.25,
            beat_flash: 0.15,
            glitch: 0.0,
            scanlines: 0.0,
            posterize: 0.0,
            rgb_split: 0.0,
            kaleidoscope: 0.0,
            edge_ink: 0.0,
            swirl: 0.0,
            frost: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostUniform {
    threshold: f32,
    knee: f32,
    bloom: f32,
    exposure: f32,
    chroma: f32,
    vignette: f32,
    grain: f32,
    saturation: f32,
    contrast: f32,
    bloom_radius: f32,
    beat_flash: f32,
    glitch: f32,
    scanlines: f32,
    posterize: f32,
    rgb_split: f32,
    kaleidoscope: f32,
    edge_ink: f32,
    swirl: f32,
    frost: f32,
    _pad: f32,
}

struct Pipelines {
    prefilter: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
}

struct Bindings {
    mips: Vec<RenderTarget>,
    prefilter: wgpu::BindGroup,
    down: Vec<wgpu::BindGroup>,
    up: Vec<wgpu::BindGroup>,
    composite: wgpu::BindGroup,
}

/// Bloom pyramid plus the composite pass that tonemaps the HDR frame into the output texture.
pub struct Post {
    pub layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    pipelines: Pipelines,
    bindings: Bindings,
    dummy: RenderTarget,
}

impl Post {
    pub fn new(device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary, input: &wgpu::TextureView, size: (u32, u32)) -> Result<Self> {
        let layout = tex_pair_layout(device, "post");
        let uniform = pipeline::uniform_buffer(device, "post", std::mem::size_of::<PostUniform>() as u64);
        let pipelines = Self::build(device, globals, shaders, &layout, false)?;
        let dummy = RenderTarget::hdr(device, "post-dummy", 1, 1);
        let bindings = Self::bind(device, &layout, &uniform, &dummy, input, size);
        Ok(Self { layout, uniform, pipelines, bindings, dummy })
    }

    fn build(device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary, layout: &wgpu::BindGroupLayout, strict: bool) -> Result<Pipelines> {
        let module = if strict { shaders.module_strict(device, "post.wgsl")? } else { shaders.module(device, "post.wgsl")? };
        let pl = pipeline::layout(device, "post", &[&globals.layout, layout]);
        super::shaders::validated(device, || Pipelines {
            prefilter: pipeline::fullscreen(device, "bloom-prefilter", &module, "fs_prefilter", &pl, HDR_FORMAT, None),
            down: pipeline::fullscreen(device, "bloom-down", &module, "fs_downsample", &pl, HDR_FORMAT, None),
            up: pipeline::fullscreen(device, "bloom-up", &module, "fs_upsample", &pl, HDR_FORMAT, Some(ADDITIVE)),
            composite: pipeline::fullscreen(device, "composite", &module, "fs_composite", &pl, OUTPUT_FORMAT, None),
        })
    }

    pub fn reload(&mut self, device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary) {
        match Self::build(device, globals, shaders, &self.layout, true) {
            Ok(p) => self.pipelines = p,
            Err(e) => log::error!("post reload failed, keeping previous pipeline: {e:#}"),
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, input: &wgpu::TextureView, size: (u32, u32)) {
        self.bindings = Self::bind(device, &self.layout, &self.uniform, &self.dummy, input, size);
    }

    fn bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniform: &wgpu::Buffer, dummy: &RenderTarget, input: &wgpu::TextureView, size: (u32, u32)) -> Bindings {
        let mips: Vec<RenderTarget> = (0..BLOOM_MIPS)
            .map(|i| RenderTarget::hdr(device, &format!("bloom-{i}"), (size.0 >> (i + 1)).max(1), (size.1 >> (i + 1)).max(1)))
            .collect();
        let bg = |a: &wgpu::TextureView, b: &wgpu::TextureView| tex_pair_bind_group(device, layout, a, b, uniform);
        Bindings {
            prefilter: bg(input, &dummy.view),
            down: (1..BLOOM_MIPS).map(|i| bg(&mips[i - 1].view, &dummy.view)).collect(),
            up: (0..BLOOM_MIPS - 1).map(|i| bg(&mips[i + 1].view, &dummy.view)).collect(),
            composite: bg(input, &mips[0].view),
            mips,
        }
    }

    pub fn render(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, globals: &Globals, settings: &PostSettings, output: &wgpu::TextureView) {
        let s = settings;
        let u = PostUniform {
            threshold: s.threshold,
            knee: s.knee,
            bloom: s.bloom,
            exposure: s.exposure,
            chroma: s.chroma,
            vignette: s.vignette,
            grain: s.grain,
            saturation: s.saturation,
            contrast: s.contrast,
            bloom_radius: s.bloom_radius,
            beat_flash: s.beat_flash,
            glitch: s.glitch,
            scanlines: s.scanlines,
            posterize: s.posterize,
            rgb_split: s.rgb_split,
            kaleidoscope: s.kaleidoscope,
            edge_ink: s.edge_ink,
            swirl: s.swirl,
            frost: s.frost,
            _pad: 0.0,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let b = &self.bindings;
        let p = &self.pipelines;
        let draw = |encoder: &mut wgpu::CommandEncoder, label: &str, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, target: &wgpu::TextureView, clear: bool| {
            let mut pass = pipeline::pass(encoder, label, target, clear.then_some(wgpu::Color::BLACK));
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &globals.bind_group, &[]);
            pass.set_bind_group(1, bg, &[]);
            pass.draw(0..3, 0..1);
        };
        if s.bloom > 0.0 {
            draw(encoder, "bloom-prefilter", &p.prefilter, &b.prefilter, &b.mips[0].view, true);
            for i in 1..BLOOM_MIPS {
                draw(encoder, "bloom-down", &p.down, &b.down[i - 1], &b.mips[i].view, true);
            }
            for i in (0..BLOOM_MIPS - 1).rev() {
                draw(encoder, "bloom-up", &p.up, &b.up[i], &b.mips[i].view, false);
            }
        } else {
            pipeline::pass(encoder, "bloom-clear", &b.mips[0].view, Some(wgpu::Color::BLACK));
        }
        draw(encoder, "composite", &p.composite, &b.composite, output, true);
    }
}

/// Layout shared by post, transition and feedback passes: two textures and a uniform.
pub fn tex_pair_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    let fs = wgpu::ShaderStages::FRAGMENT;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[pipeline::texture_entry(0, fs), pipeline::texture_entry(1, fs), pipeline::uniform_entry(2, fs)],
    })
}

pub fn tex_pair_bind_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, a: &wgpu::TextureView, b: &wgpu::TextureView, uniform: &wgpu::Buffer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) },
            wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
        ],
    })
}
