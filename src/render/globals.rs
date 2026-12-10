use bytemuck::{Pod, Zeroable};

use crate::audio::AudioFeatures;
use crate::audio::features::{CHROMA_BINS, NUM_BANDS, SPECTRUM_BINS, WAVE_LEN};
use crate::theme::{Theme, ThemeUniform};

pub const SPECTRUM_HISTORY: usize = 128;

/// GPU mirror of the `Audio` struct in shaders/common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct AudioUniform {
    pub time: f32,
    pub dt: f32,
    pub rms: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub centroid: f32,
    pub flux: f32,
    pub onset: f32,
    pub beat: f32,
    pub beat_phase: f32,
    pub bpm: f32,
    pub resolution: [f32; 2],
    pub frame: f32,
    pub aspect: f32,
    pub bands: [f32; NUM_BANDS],
    pub wave: [f32; WAVE_LEN],
    /// Trailing music features (must stay 16-byte aligned as a block before chroma).
    pub presence: f32,
    pub beat_confidence: f32,
    pub half_phase: f32,
    pub eighth_phase: f32,
    pub half_beat: f32,
    pub eighth_beat: f32,
    pub transient: f32,
    pub sustain: f32,
    pub flatness: f32,
    pub f0_norm: f32,
    pub voiced: f32,
    pub key: f32,
    pub chroma: [f32; CHROMA_BINS],
}

/// Bind group 0 shared by every pipeline: audio, spectrogram, sampler, and colour theme.
pub struct Globals {
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    theme_uniform: wgpu::Buffer,
    spectrum_tex: wgpu::Texture,
    history: Vec<u8>,
}

impl Globals {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("audio-uniform"),
            size: std::mem::size_of::<AudioUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let theme_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("theme-uniform"),
            size: std::mem::size_of::<ThemeUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spectrum_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("spectrogram"),
            size: wgpu::Extent3d { width: SPECTRUM_BINS as u32, height: SPECTRUM_HISTORY as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sampler = linear_sampler(device, wgpu::AddressMode::ClampToEdge);
        let view = spectrum_tex.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: theme_uniform.as_entire_binding() },
            ],
        });
        Self {
            layout,
            bind_group,
            uniform,
            theme_uniform,
            spectrum_tex,
            history: vec![0; SPECTRUM_BINS * SPECTRUM_HISTORY],
        }
    }

    pub fn upload_theme(&self, queue: &wgpu::Queue, theme: &Theme) {
        let u = theme.to_uniform();
        queue.write_buffer(&self.theme_uniform, 0, bytemuck::bytes_of(&u));
    }

    pub fn update(&mut self, queue: &wgpu::Queue, f: &AudioFeatures, time: f32, dt: f32, frame: u64, size: (u32, u32)) {
        let u = AudioUniform {
            time,
            dt,
            rms: f.rms,
            bass: f.bass,
            mid: f.mid,
            high: f.high,
            centroid: f.centroid,
            flux: f.flux,
            onset: f.onset,
            beat: f.beat,
            beat_phase: f.beat_phase,
            bpm: f.bpm,
            resolution: [size.0 as f32, size.1 as f32],
            frame: frame as f32,
            aspect: size.0 as f32 / size.1.max(1) as f32,
            bands: f.bands,
            wave: f.wave,
            presence: f.presence,
            beat_confidence: f.beat_confidence,
            half_phase: f.half_phase,
            eighth_phase: f.eighth_phase,
            half_beat: f.half_beat,
            eighth_beat: f.eighth_beat,
            transient: f.transient,
            sustain: f.sustain,
            flatness: f.flatness,
            f0_norm: f.f0_norm,
            voiced: f.voiced,
            key: f.key,
            chroma: f.chroma,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));

        // Scroll the spectrogram down one row and write the newest spectrum at the top.
        self.history.copy_within(0..SPECTRUM_BINS * (SPECTRUM_HISTORY - 1), SPECTRUM_BINS);
        for (dst, &v) in self.history[..SPECTRUM_BINS].iter_mut().zip(&f.spectrum) {
            *dst = (v.clamp(0.0, 1.0) * 255.0) as u8;
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.spectrum_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &self.history,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SPECTRUM_BINS as u32), rows_per_image: None },
            wgpu::Extent3d { width: SPECTRUM_BINS as u32, height: SPECTRUM_HISTORY as u32, depth_or_array_layers: 1 },
        );
    }
}

pub fn linear_sampler(device: &wgpu::Device, mode: wgpu::AddressMode) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("linear"),
        address_mode_u: mode,
        address_mode_v: mode,
        address_mode_w: mode,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}
