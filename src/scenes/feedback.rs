use anyhow::Result;
use bytemuck::{Pod, Zeroable};

use super::{FrameCtx, Scene, pack_params};
use crate::audio::AudioFeatures;
use crate::modulation::{Curve, ModSlot, ModSource, ParamSet};
use crate::render::pipeline;
use crate::render::post::{tex_pair_bind_group, tex_pair_layout};
use crate::render::shaders::validated;
use crate::render::targets::{HDR_FORMAT, PingPong};

const ZOOM: usize = 0;
const ROTATE: usize = 1;
const DECAY: usize = 4;
const HUE_DRIFT: usize = 5;
const ONSET_KICK: usize = 10;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FbUniform {
    p: [[f32; 4]; 4],
    misc: [f32; 4],
    misc2: [f32; 4],
}

struct Pipes {
    feedback: wgpu::RenderPipeline,
    present: wgpu::RenderPipeline,
}

pub struct Feedback {
    params: ParamSet,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    pipes: Pipes,
    buffers: PingPong,
    bind_groups: [wgpu::BindGroup; 2],
    flow_time: f32,
    kick: f32,
    invert: f32,
    last_onset: u64,
}

impl Feedback {
    pub fn new(ctx: &FrameCtx) -> Result<Self> {
        let params = ParamSet::new()
            .add("zoom", 0.8, -3.0, 4.0)
            .modulate(ModSlot::new(ModSource::Bass, 0.12).curve(Curve::Squared))
            .add("rotate", 0.35, -3.0, 3.0)
            .modulate(ModSlot::new(ModSource::BeatSine, 0.04))
            .add("flow", 1.0, 0.0, 6.0)
            .modulate(ModSlot::new(ModSource::Mid, 0.1).smooth(80.0))
            .add("flow scale", 3.0, 0.5, 12.0)
            .add("decay", 0.955, 0.8, 0.995)
            .add("hue drift", 0.4, -3.0, 3.0)
            .add("ring radius", 0.22, 0.03, 0.6)
            .modulate(ModSlot::new(ModSource::Bass, 0.03).smooth(30.0))
            .add("ring amount", 1.0, 0.0, 4.0)
            .add("wave amount", 0.6, 0.0, 4.0)
            .add_int("kaleido segments", 6.0, 0.0, 16.0)
            .add("onset kick", 1.0, 0.0, 4.0)
            .add("brightness", 1.0, 0.0, 4.0)
            .add("saturation", 1.1, 0.0, 2.0)
            .add("invert flash", 0.0, 0.0, 1.0)
            .add("hue", 0.0, 0.0, 1.0)
            .modulate(ModSlot::new(ModSource::Centroid, 0.3).smooth(500.0))
            .add("ink width", 1.0, 0.3, 5.0);

        let layout = tex_pair_layout(ctx.device, "feedback");
        let uniform = pipeline::uniform_buffer(ctx.device, "feedback", std::mem::size_of::<FbUniform>() as u64);
        let pipes = Self::build(ctx, &layout, false)?;
        let buffers = PingPong::new(ctx.device, "feedback", ctx.size.0, ctx.size.1);
        let bind_groups = Self::bind(ctx, &layout, &uniform, &buffers);
        Ok(Self { params, layout, uniform, pipes, buffers, bind_groups, flow_time: 0.0, kick: 0.0, invert: 0.0, last_onset: 0 })
    }

    fn bind(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, uniform: &wgpu::Buffer, pp: &PingPong) -> [wgpu::BindGroup; 2] {
        let bg = |i: usize| tex_pair_bind_group(ctx.device, layout, &pp.targets[i].view, &pp.targets[i].view, uniform);
        [bg(0), bg(1)]
    }

    fn build(ctx: &FrameCtx, layout: &wgpu::BindGroupLayout, strict: bool) -> Result<Pipes> {
        let d = ctx.device;
        let module = if strict { ctx.shaders.module_strict(d, "feedback.wgsl")? } else { ctx.shaders.module(d, "feedback.wgsl")? };
        let pl = pipeline::layout(d, "feedback", &[&ctx.globals.layout, layout]);
        validated(d, || Pipes {
            feedback: pipeline::fullscreen(d, "feedback", &module, "fs_feedback", &pl, HDR_FORMAT, None),
            present: pipeline::fullscreen(d, "feedback-present", &module, "fs_present", &pl, HDR_FORMAT, None),
        })
    }
}

impl Scene for Feedback {
    fn name(&self) -> &'static str {
        "Feedback"
    }

    fn params(&mut self) -> &mut ParamSet {
        &mut self.params
    }

    fn resize(&mut self, ctx: &FrameCtx) {
        self.buffers = PingPong::new(ctx.device, "feedback", ctx.size.0, ctx.size.1);
        self.bind_groups = Self::bind(ctx, &self.layout, &self.uniform, &self.buffers);
    }

    fn reload(&mut self, ctx: &FrameCtx) -> Result<()> {
        self.pipes = Self::build(ctx, &self.layout, true)?;
        Ok(())
    }

    fn update(&mut self, ctx: &FrameCtx, f: &AudioFeatures) {
        let values = self.params.resolve(f, ctx.time, ctx.dt);
        let p = |i: usize| values[i];
        let dt = ctx.dt;
        let frames = dt * 60.0;
        if f.onset_count != self.last_onset {
            self.last_onset = f.onset_count;
            self.kick = self.kick.max(p(ONSET_KICK));
            if f.flux > 0.6 {
                self.invert = 1.0;
            }
        }
        self.kick *= (-dt / 0.2).exp();
        self.invert *= (-dt / 0.08).exp();
        self.flow_time += dt * 0.4;

        // Per-frame warps are derived from per-second rates so the look is frame-rate independent.
        let zoom = (-(p(ZOOM) * (1.0 + self.kick)) * dt * 1.2).exp();
        let rotate = p(ROTATE) * dt * 0.6;
        let decay = p(DECAY).powf(frames);
        let hue = p(HUE_DRIFT) * dt * 1.2;
        let u = FbUniform {
            p: pack_params(values),
            misc: [self.flow_time, self.kick, rotate, self.invert],
            misc2: [zoom, decay, hue, 0.0],
        };
        ctx.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    fn render(&mut self, ctx: &FrameCtx, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        {
            let mut pass = pipeline::pass(enc, "feedback", &self.buffers.write().view, Some(wgpu::Color::BLACK));
            pass.set_pipeline(&self.pipes.feedback);
            pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
            pass.set_bind_group(1, &self.bind_groups[self.buffers.current], &[]);
            pass.draw(0..3, 0..1);
        }
        self.buffers.swap();
        debug_assert_eq!(self.buffers.read().size(), ctx.size);
        {
            let mut pass = pipeline::pass(enc, "feedback-present", target, Some(wgpu::Color::BLACK));
            pass.set_pipeline(&self.pipes.present);
            pass.set_bind_group(0, &ctx.globals.bind_group, &[]);
            pass.set_bind_group(1, &self.bind_groups[self.buffers.current], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
