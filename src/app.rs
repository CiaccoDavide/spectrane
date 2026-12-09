use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::audio::input::{AudioInput, ChannelMode, list_input_devices};
use crate::audio::{AnalysisSettings, Analyzer};
use crate::engine::Engine;
use crate::preset::{Preset, list_presets, presets_dir, sanitize_name};
use crate::record::realtime::{RecordStatus, Recorder};
use crate::render::blit::Blitter;
use crate::render::gpu::Gpu;
use crate::ui::control_panel::{Action, InputInfo, Panel, PanelCtx, RecordInfo, Stats};
use crate::ui::theme;

pub struct LiveOptions {
    pub device: Option<String>,
    pub preset: Option<PathBuf>,
    pub fullscreen: Option<usize>,
    pub hot_reload: bool,
}

pub fn run(opts: LiveOptions) -> Result<()> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App { opts, live: None, error: None };
    event_loop.run_app(&mut app)?;
    match app.error.take() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

struct App {
    opts: LiveOptions,
    live: Option<Live>,
    error: Option<anyhow::Error>,
}

struct WindowSurface {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(device, &self.config);
    }

    fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    fn acquire(&mut self, device: &wgpu::Device) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Some(f),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(device, &self.config);
                None
            }
            _ => None,
        }
    }
}

struct ControlWindow {
    surf: WindowSurface,
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    visible: bool,
}

struct Live {
    gpu: Gpu,
    output: WindowSurface,
    control: ControlWindow,
    blitter: Blitter,
    blit_size: (u32, u32),
    engine: Engine,
    analyzer: Analyzer,
    input: Option<AudioInput>,
    input_error: Option<String>,
    audio_buf: Vec<f32>,
    peak: f32,
    panel: Panel,
    recorder: Option<Recorder>,
    record_status: RecordStatus,
    finalizers: Vec<std::thread::JoinHandle<()>>,
    last_frame: Instant,
    frame_ms: f32,
    fullscreen: bool,
    preset_cursor: usize,
    adapter_name: String,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.live.is_some() {
            return;
        }
        match Live::new(event_loop, &self.opts) {
            Ok(live) => self.live = Some(live),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(live) = self.live.as_mut() else { return };
        let is_control = id == live.control.surf.window.id();
        if is_control {
            let _ = live.control.state.on_window_event(&live.control.surf.window, &event);
        }
        match event {
            WindowEvent::CloseRequested if is_control => live.set_control_visible(false),
            WindowEvent::CloseRequested => {
                live.shutdown();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                let surf = if is_control { &mut live.control.surf } else { &mut live.output };
                surf.resize(&live.gpu.device, size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if is_control && live.control.ctx.egui_wants_keyboard_input() {
                    return;
                }
                live.shortcut(&event);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(live) = self.live.as_mut() else { return };
        let presented = live.frame();
        // Without a drawable (minimized/occluded) vsync no longer paces us; avoid spinning.
        event_loop.set_control_flow(if presented { ControlFlow::Poll } else { ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(16)) });
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(live) = self.live.as_mut() {
            live.shutdown();
        }
    }
}

impl Live {
    fn new(event_loop: &ActiveEventLoop, opts: &LiveOptions) -> Result<Self> {
        let output_window = Arc::new(event_loop.create_window(
            Window::default_attributes().with_title("AVR · Output   (Tab: controls, F: fullscreen)").with_inner_size(LogicalSize::new(1280.0, 720.0)),
        )?);
        let control_window = Arc::new(event_loop.create_window(
            Window::default_attributes().with_title("AVR · Control").with_inner_size(LogicalSize::new(1180.0, 860.0)),
        )?);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let output_surface = instance.create_surface(output_window.clone())?;
        let control_surface = instance.create_surface(control_window.clone())?;
        let gpu = Gpu::with_instance(instance, Some(&output_surface))?;
        let adapter_name = gpu.adapter.get_info().name;

        let size = output_window.inner_size();
        let config = gpu.surface_config(&output_surface, size.width.max(1), size.height.max(1), true);
        output_surface.configure(&gpu.device, &config);
        let output = WindowSurface { window: output_window, surface: output_surface, config };

        // egui writes gamma-space colors, so the control surface is non-sRGB and never blocks on vsync.
        let size = control_window.inner_size();
        let mut config = gpu.surface_config(&control_surface, size.width.max(1), size.height.max(1), false);
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        control_surface.configure(&gpu.device, &config);
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &control_window,
            Some(control_window.scale_factor() as f32),
            None,
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let renderer = egui_wgpu::Renderer::new(&gpu.device, config.format, egui_wgpu::RendererOptions::default());
        let control = ControlWindow {
            surf: WindowSurface { window: control_window, surface: control_surface, config },
            ctx,
            state,
            renderer,
            visible: true,
        };

        let mut engine = Engine::new(&gpu, output.size(), opts.hot_reload)?;
        let mut blitter = Blitter::new(&gpu.device, &engine.shaders, output.config.format)?;
        blitter.set_source(&gpu.device, &engine.output.view, engine.size());

        let mut analysis = AnalysisSettings::default();
        if let Some(path) = &opts.preset {
            let preset = Preset::load(path)?;
            engine.apply_preset(&preset, true);
            analysis = preset.analysis;
            log::info!("loaded preset '{}'", preset.name);
        }

        let monitors = output.window.available_monitors().enumerate().map(|(i, m)| {
            let s = m.size();
            format!("{} {}x{}", m.name().unwrap_or_else(|| format!("Display {}", i + 1)), s.width, s.height)
        });
        let mut panel = Panel::new(list_input_devices(), list_presets(), monitors.collect());
        panel.device_choice = opts.device.clone();

        let mut live = Self {
            blit_size: engine.size(),
            analyzer: Analyzer::new(48_000, analysis),
            gpu,
            output,
            control,
            blitter,
            engine,
            input: None,
            input_error: None,
            audio_buf: Vec::with_capacity(16_384),
            peak: 0.0,
            panel,
            recorder: None,
            record_status: RecordStatus::default(),
            finalizers: Vec::new(),
            last_frame: Instant::now(),
            frame_ms: 16.0,
            fullscreen: false,
            preset_cursor: 0,
            adapter_name,
        };
        live.open_audio(opts.device.clone(), ChannelMode::MixAll);
        if let Some(m) = opts.fullscreen {
            live.panel.monitor_choice = m.min(live.panel.monitors.len().saturating_sub(1));
            live.set_fullscreen(Some(live.panel.monitor_choice));
        }
        Ok(live)
    }

    /// One full frame: audio, UI, render, present, record. Returns whether the output was presented.
    fn frame(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(1e-4, 0.1);
        self.last_frame = now;
        self.frame_ms += (dt * 1000.0 - self.frame_ms) * 0.05;

        self.audio_buf.clear();
        if let Some(input) = &mut self.input {
            input.drain_into(&mut self.audio_buf);
            self.peak = input.stats.take_peak();
        }
        self.analyzer.push_stereo(&self.audio_buf);
        if let Some(r) = &mut self.recorder {
            r.push_audio(&self.audio_buf);
        }
        let features = *self.analyzer.features();

        let ui_output = self.run_ui(&features);

        if let Some(r) = &mut self.recorder {
            let state = self.engine.capture_preset("session", self.analyzer.settings);
            r.observe(&state, self.engine.target_scene());
        }

        let desired = self.recorder.as_ref().map(|r| r.settings.size).unwrap_or(self.output.size());
        self.engine.resize(desired);
        if self.engine.size() != self.blit_size {
            self.blit_size = self.engine.size();
            self.blitter.set_source(&self.gpu.device, &self.engine.output.view, self.blit_size);
        }

        let device = self.gpu.device.clone();
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.engine.render(&features, dt, &mut enc);
        let mut record_error = None;
        if let Some(r) = &mut self.recorder
            && let Err(e) = r.capture(&device, &mut enc, &self.engine.output.texture)
        {
            record_error = Some(e);
        }
        let frame = self.output.acquire(&device);
        if let Some(f) = &frame {
            let view = f.texture.create_view(&Default::default());
            self.blitter.draw(&mut enc, &view, self.output.size());
            self.output.window.pre_present_notify();
        }
        self.gpu.queue.submit([enc.finish()]);
        let presented = frame.is_some();
        if let Some(f) = frame {
            self.gpu.queue.present(f);
        }
        if let Some(r) = &mut self.recorder
            && let Err(e) = r.after_submit(&device)
        {
            record_error = Some(e);
        }
        if let Some(e) = record_error {
            log::error!("recording error: {e:#}");
            self.record_status.set(format!("Recording failed: {e:#}"));
            self.stop_recording();
        }

        if let Some(out) = ui_output {
            self.paint_ui(out);
        }
        presented
    }

    fn run_ui(&mut self, features: &crate::audio::AudioFeatures) -> Option<egui::FullOutput> {
        if !self.control.visible {
            return None;
        }
        let raw = self.control.state.take_egui_input(&self.control.surf.window);
        let input = InputInfo {
            device: self.input.as_ref().map(|i| i.device_name.as_str()),
            channels: self.input.as_ref().map(|i| i.device_channels).unwrap_or(0),
            sample_rate: self.analyzer.sample_rate(),
            mode: self.input.as_ref().map(|i| i.channel_mode).unwrap_or(ChannelMode::MixAll),
            error: self.input_error.as_deref(),
            peak: self.peak,
            overruns: self.input.as_ref().map(|i| i.stats.overruns.load(std::sync::atomic::Ordering::Relaxed)).unwrap_or(0),
            samples: self.analyzer.samples_seen(),
        };
        let record = match &self.recorder {
            Some(r) => RecordInfo {
                active: true,
                seconds: r.audio_time(),
                frames: r.frames(),
                duplicated: r.duplicated,
                skipped: r.skipped,
                events: r.session_events(),
                dir: Some(r.dir.display().to_string()),
                status: self.record_status.get(),
            },
            None => RecordInfo { active: false, seconds: 0.0, frames: 0, duplicated: 0, skipped: 0, events: 0, dir: None, status: self.record_status.get() },
        };
        let stats = Stats {
            fps: 1000.0 / self.frame_ms.max(0.1),
            frame_ms: self.frame_ms,
            render_size: self.engine.size(),
            adapter: self.adapter_name.clone(),
        };
        let mut actions = Vec::new();
        let ctx = self.control.ctx.clone();
        let full = ctx.run_ui(raw, |ui| {
            actions.extend(self.panel.show(
                ui,
                PanelCtx {
                    engine: &mut self.engine,
                    analysis: &mut self.analyzer.settings,
                    features,
                    input,
                    record: record.clone(),
                    stats: stats.clone(),
                    fullscreen: self.fullscreen,
                },
            ));
        });
        for a in actions {
            self.handle(a);
        }
        Some(full)
    }

    fn paint_ui(&mut self, full: egui::FullOutput) {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let c = &mut self.control;
        c.state.handle_platform_output(&c.surf.window, full.platform_output);
        for (id, deltas) in &full.textures_delta.set {
            for delta in deltas {
                c.renderer.update_texture(device, queue, *id, delta);
            }
        }
        let jobs = c.ctx.tessellate(full.shapes, full.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [c.surf.config.width, c.surf.config.height], pixels_per_point: full.pixels_per_point };
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("egui") });
        let extra = c.renderer.update_buffers(device, queue, &mut enc, &jobs, &screen);
        let frame = c.surf.acquire(device);
        if let Some(f) = &frame {
            let view = f.texture.create_view(&Default::default());
            let bg = theme::BG_0;
            let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: bg.r() as f64 / 255.0, g: bg.g() as f64 / 255.0, b: bg.b() as f64 / 255.0, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            c.renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
            c.surf.window.pre_present_notify();
        }
        queue.submit(extra.into_iter().chain([enc.finish()]));
        if let Some(f) = frame {
            queue.present(f);
        }
        for id in &full.textures_delta.free {
            c.renderer.free_texture(id);
        }
    }

    fn handle(&mut self, action: Action) {
        match action {
            Action::SelectScene(i) => self.engine.select(i),
            Action::NextScene => self.engine.next_scene(),
            Action::OpenAudio { device, mode } => self.open_audio(device, mode),
            Action::RefreshDevices => self.panel.devices = list_input_devices(),
            Action::Fullscreen(m) => self.set_fullscreen(m),
            Action::StartRecording => self.start_recording(),
            Action::StopRecording => self.stop_recording(),
            Action::SavePreset(name) => {
                if let Err(e) = self.save_preset(&name) {
                    log::error!("saving preset: {e:#}");
                    self.record_status.set(format!("Preset save failed: {e:#}"));
                }
            }
            Action::LoadPreset(path) => self.load_preset(&path),
            Action::RefreshPresets => self.panel.presets = list_presets(),
        }
    }

    fn shortcut(&mut self, event: &KeyEvent) {
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        match &event.logical_key {
            Key::Named(NamedKey::Space) => self.engine.next_scene(),
            Key::Named(NamedKey::Tab) => self.set_control_visible(!self.control.visible),
            Key::Named(NamedKey::Escape) => self.set_fullscreen(None),
            Key::Character(c) => match c.to_lowercase().as_str() {
                d @ ("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9") => self.engine.select(d.parse::<usize>().unwrap() - 1),
                "f" => self.set_fullscreen(if self.fullscreen { None } else { Some(self.panel.monitor_choice) }),
                "r" => {
                    if self.recorder.is_some() {
                        self.stop_recording()
                    } else {
                        self.start_recording()
                    }
                }
                "p" => self.cycle_preset(),
                _ => {}
            },
            _ => {}
        }
    }

    fn open_audio(&mut self, device: Option<String>, mode: ChannelMode) {
        if self.recorder.is_some() {
            log::warn!("stop the recording before switching audio input");
            return;
        }
        self.input = None;
        match AudioInput::open(device.as_deref(), mode) {
            Ok(input) => {
                if input.sample_rate != self.analyzer.sample_rate() {
                    self.analyzer = Analyzer::new(input.sample_rate, self.analyzer.settings);
                }
                self.panel.device_choice = device;
                self.panel.mode_choice = input.channel_mode;
                self.input = Some(input);
                self.input_error = None;
            }
            Err(e) => {
                log::error!("audio input: {e:#}");
                self.input_error = Some(format!("{e:#}"));
            }
        }
    }

    fn set_fullscreen(&mut self, monitor: Option<usize>) {
        let window = &self.output.window;
        match monitor {
            Some(i) => {
                let m = window.available_monitors().nth(i).or_else(|| window.current_monitor());
                window.set_fullscreen(Some(Fullscreen::Borderless(m)));
                window.set_cursor_visible(false);
                self.fullscreen = true;
            }
            None => {
                window.set_fullscreen(None);
                window.set_cursor_visible(true);
                self.fullscreen = false;
            }
        }
    }

    fn set_control_visible(&mut self, visible: bool) {
        self.control.visible = visible;
        self.control.surf.window.set_visible(visible);
        if visible {
            self.control.surf.window.focus_window();
        } else {
            self.output.window.focus_window();
        }
    }

    fn start_recording(&mut self) {
        if self.recorder.is_some() {
            return;
        }
        if self.input.is_none() {
            self.record_status.set("Cannot record: no audio input is open");
            return;
        }
        let initial = self.engine.capture_preset("session", self.analyzer.settings);
        match Recorder::start(&self.gpu.device, self.panel.record, self.analyzer.sample_rate(), initial, self.engine.target_scene()) {
            Ok(r) => {
                self.record_status.set(format!("Recording to {}", r.dir.display()));
                self.recorder = Some(r);
            }
            Err(e) => {
                log::error!("start recording: {e:#}");
                self.record_status.set(format!("Recording failed: {e:#}"));
            }
        }
    }

    fn stop_recording(&mut self) {
        let Some(r) = self.recorder.take() else { return };
        match r.stop(&self.gpu.device, self.record_status.clone()) {
            Ok(handle) => self.finalizers.push(handle),
            Err(e) => {
                log::error!("stop recording: {e:#}");
                self.record_status.set(format!("Recording failed: {e:#}"));
            }
        }
    }

    fn save_preset(&mut self, name: &str) -> Result<()> {
        let dir = presets_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let path = dir.join(format!("{}.ron", sanitize_name(name)));
        self.engine.capture_preset(name, self.analyzer.settings).save(&path)?;
        log::info!("saved preset {}", path.display());
        self.panel.presets = list_presets();
        Ok(())
    }

    fn load_preset(&mut self, path: &std::path::Path) {
        match Preset::load(path) {
            Ok(p) => {
                self.engine.apply_preset(&p, false);
                self.analyzer.settings = p.analysis;
                log::info!("loaded preset '{}'", p.name);
            }
            Err(e) => log::error!("loading preset: {e:#}"),
        }
    }

    fn cycle_preset(&mut self) {
        self.panel.presets = list_presets();
        if self.panel.presets.is_empty() {
            return;
        }
        self.preset_cursor %= self.panel.presets.len();
        let path = self.panel.presets[self.preset_cursor].clone();
        self.preset_cursor += 1;
        if let Some(stem) = path.file_stem() {
            self.panel.preset_name = stem.to_string_lossy().to_string();
        }
        self.load_preset(&path);
    }

    /// Stops any recording and waits for pending encodes so no take is lost on quit.
    fn shutdown(&mut self) {
        self.stop_recording();
        if !self.finalizers.is_empty() {
            log::info!("waiting for recordings to finish encoding…");
        }
        for h in self.finalizers.drain(..) {
            let _ = h.join();
        }
    }
}
