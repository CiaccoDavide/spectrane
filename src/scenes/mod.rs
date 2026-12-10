pub mod capillary;
pub mod cel_mesh;
pub mod constellation;
pub mod corrosion;
pub mod feedback;
pub mod fs_core;
pub mod geometry;
pub mod glitch_field;
pub mod glow;
pub mod helix_weave;
pub mod hyper_fold;
pub mod liminal_rooms;
pub mod mirror_abyss;
pub mod mitosis;
pub mod mycelium;
pub mod origami_fold;
pub mod particles;
pub mod phosphor_crt;
pub mod pigment_wash;
pub mod plasma_ribbon;
pub mod rain_glass;
pub mod raymarch;
pub mod sparse_lines;
pub mod spore_field;
pub mod stained_shatter;
pub mod synth_horizon;
pub mod tissue_veil;
pub mod topograph;

use anyhow::Result;
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

use crate::audio::AudioFeatures;
use crate::modulation::ParamSet;
use crate::render::globals::Globals;
use crate::render::pipeline;
use crate::render::post::{tex_pair_bind_group, tex_pair_layout};
use crate::render::shaders::ShaderLibrary;
use crate::render::targets::{HDR_FORMAT, RenderTarget};

/// Everything a scene may need for one frame.
pub struct FrameCtx<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub globals: &'a Globals,
    pub shaders: &'a ShaderLibrary,
    /// Seconds since start. Advances by exactly `dt` per frame (fixed in offline renders).
    pub time: f32,
    pub dt: f32,
    pub frame: u64,
    pub size: (u32, u32),
    /// Offline/export renders: scenes must not trade resolution for speed.
    pub full_res: bool,
}

impl FrameCtx<'_> {
    pub fn aspect(&self) -> f32 {
        self.size.0 as f32 / self.size.1.max(1) as f32
    }
}

pub trait Scene {
    fn name(&self) -> &'static str;
    fn params(&mut self) -> &mut ParamSet;
    /// Called when the render resolution changes.
    fn resize(&mut self, _ctx: &FrameCtx) {}
    /// Rebuilds pipelines from the current on-disk shaders. On error the old pipelines stay.
    fn reload(&mut self, ctx: &FrameCtx) -> Result<()>;
    /// Advances simulation state. `ctx.dt` is fixed in offline mode, which keeps renders deterministic.
    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures);
    /// Renders into an HDR (`Rgba16Float`) target at `ctx.size`.
    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView);
}

pub fn create_scenes(ctx: &FrameCtx) -> Result<Vec<Box<dyn Scene>>> {
    Ok(vec![
        Box::new(particles::Particles::new(ctx)?),
        Box::new(raymarch::Raymarch::new(ctx)?),
        Box::new(geometry::Geometry::new(ctx)?),
        Box::new(feedback::Feedback::new(ctx)?),
        Box::new(glitch_field::GlitchField::new(ctx)?),
        Box::new(synth_horizon::SynthHorizon::new(ctx)?),
        Box::new(liminal_rooms::LiminalRooms::new(ctx)?),
        Box::new(pigment_wash::PigmentWash::new(ctx)?),
        Box::new(cel_mesh::CelMesh::new(ctx)?),
        Box::new(phosphor_crt::PhosphorCRT::new(ctx)?),
        Box::new(sparse_lines::SparseLines::new(ctx)?),
        Box::new(hyper_fold::HyperFold::new(ctx)?),
        Box::new(topograph::Topograph::new(ctx)?),
        Box::new(stained_shatter::StainedShatter::new(ctx)?),
        Box::new(helix_weave::HelixWeave::new(ctx)?),
        Box::new(rain_glass::RainGlass::new(ctx)?),
        Box::new(constellation::Constellation::new(ctx)?),
        Box::new(origami_fold::OrigamiFold::new(ctx)?),
        Box::new(plasma_ribbon::PlasmaRibbon::new(ctx)?),
        Box::new(mirror_abyss::MirrorAbyss::new(ctx)?),
        Box::new(corrosion::Corrosion::new(ctx)?),
        Box::new(mitosis::Mitosis::new(ctx)?),
        Box::new(mycelium::Mycelium::new(ctx)?),
        Box::new(capillary::Capillary::new(ctx)?),
        Box::new(spore_field::SporeField::new(ctx)?),
        Box::new(tissue_veil::TissueVeil::new(ctx)?),
    ])
}

/// Packs resolved params into the `array<vec4<f32>, 4>` every scene uniform starts with.
pub fn pack_params(values: [f32; 16]) -> [[f32; 4]; 4] {
    bytemuck::cast(values)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionStyle {
    Crossfade,
    Dissolve,
    Radial,
    LumaKey,
    GlitchSlice,
    LightLeak,
    Pixelate,
    ZoomBlur,
    Iris,
    ChromaSwipe,
    SpiralWipe,
    MirrorFlip,
    BurnAway,
    WaveRipple,
    DiamondTile,
    FilmStrip,
}

impl TransitionStyle {
    pub const ALL: [TransitionStyle; 16] = [
        TransitionStyle::Crossfade,
        TransitionStyle::Dissolve,
        TransitionStyle::Radial,
        TransitionStyle::LumaKey,
        TransitionStyle::GlitchSlice,
        TransitionStyle::LightLeak,
        TransitionStyle::Pixelate,
        TransitionStyle::ZoomBlur,
        TransitionStyle::Iris,
        TransitionStyle::ChromaSwipe,
        TransitionStyle::SpiralWipe,
        TransitionStyle::MirrorFlip,
        TransitionStyle::BurnAway,
        TransitionStyle::WaveRipple,
        TransitionStyle::DiamondTile,
        TransitionStyle::FilmStrip,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            TransitionStyle::Crossfade => "Crossfade",
            TransitionStyle::Dissolve => "Noise dissolve",
            TransitionStyle::Radial => "Spectral radial",
            TransitionStyle::LumaKey => "Luma key",
            TransitionStyle::GlitchSlice => "Glitch slice",
            TransitionStyle::LightLeak => "Light leak",
            TransitionStyle::Pixelate => "Pixelate",
            TransitionStyle::ZoomBlur => "Zoom blur",
            TransitionStyle::Iris => "Iris",
            TransitionStyle::ChromaSwipe => "Chroma swipe",
            TransitionStyle::SpiralWipe => "Spiral wipe",
            TransitionStyle::MirrorFlip => "Mirror flip",
            TransitionStyle::BurnAway => "Burn away",
            TransitionStyle::WaveRipple => "Wave ripple",
            TransitionStyle::DiamondTile => "Diamond tile",
            TransitionStyle::FilmStrip => "Film strip",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransitionSettings {
    pub duration: f32,
    pub style: TransitionStyle,
    /// Wait for the next tracked beat before starting a requested transition.
    pub on_beat: bool,
    /// Automatically advance to the next scene every `auto_beats` beats.
    pub auto_switch: bool,
    pub auto_beats: u32,
}

impl Default for TransitionSettings {
    fn default() -> Self {
        Self { duration: 2.0, style: TransitionStyle::Dissolve, on_beat: true, auto_switch: false, auto_beats: 32 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MixUniform {
    t: f32,
    style: f32,
    seed: f32,
    _pad: f32,
}

/// Blends two HDR scene renders during a transition.
pub struct Mixer {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
}

impl Mixer {
    pub fn new(device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary) -> Result<Self> {
        let layout = tex_pair_layout(device, "mix");
        let pipeline = Self::build(device, globals, shaders, &layout, false)?;
        let uniform = pipeline::uniform_buffer(device, "mix", std::mem::size_of::<MixUniform>() as u64);
        Ok(Self { layout, pipeline, uniform, bind_group: None })
    }

    fn build(device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary, layout: &wgpu::BindGroupLayout, strict: bool) -> Result<wgpu::RenderPipeline> {
        let module = if strict { shaders.module_strict(device, "mix.wgsl")? } else { shaders.module(device, "mix.wgsl")? };
        let pl = pipeline::layout(device, "mix", &[&globals.layout, layout]);
        crate::render::shaders::validated(device, || pipeline::fullscreen(device, "mix", &module, "fs_mix", &pl, HDR_FORMAT, None))
    }

    pub fn reload(&mut self, device: &wgpu::Device, globals: &Globals, shaders: &ShaderLibrary) {
        match Self::build(device, globals, shaders, &self.layout, true) {
            Ok(p) => self.pipeline = p,
            Err(e) => log::error!("mix reload failed: {e:#}"),
        }
    }

    pub fn bind(&mut self, device: &wgpu::Device, a: &RenderTarget, b: &RenderTarget) {
        self.bind_group = Some(tex_pair_bind_group(device, &self.layout, &a.view, &b.view, &self.uniform));
    }

    pub fn render(&self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, globals: &Globals, t: f32, style: TransitionStyle, seed: f32, target: &wgpu::TextureView) {
        let Some(bg) = &self.bind_group else { return };
        let u = MixUniform { t, style: style as u32 as f32, seed, _pad: 0.0 };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let mut pass = pipeline::pass(enc, "mix", target, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &globals.bind_group, &[]);
        pass.set_bind_group(1, bg, &[]);
        pass.draw(0..3, 0..1);
    }
}
