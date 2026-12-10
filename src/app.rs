use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Icon, Window, WindowId};

use crate::audio::input::{AudioInput, ChannelMode, list_input_devices};
use crate::audio::{AnalysisSettings, Analyzer};
use crate::engine::Engine;
use crate::preset::{Preset, list_presets, presets_dir, sanitize_name};
use crate::project::{AudioSource, Project, SessionMode, VideoSource, projects_dir};
use crate::record::realtime::{RecordStatus, Recorder};
use crate::render::blit::Blitter;
use crate::render::gpu::Gpu;
use crate::studio::{StudioTransport, export_project};
use crate::theme::{Theme, list_themes, themes_dir};
use crate::timeline::TimelinePlayer;
use crate::ui::control_panel::{Action, InputInfo, Panel, PanelCtx, RecordInfo, Stats};
use crate::ui::theme;
use crate::ui::wizard::{Wizard, WizardAction, WizardStep};
use crate::video::{CameraCapture, VideoFileDecoder, VideoTexture, list_cameras};

pub struct LiveOptions {
    pub device: Option<String>,
    pub preset: Option<PathBuf>,
    pub project: Option<PathBuf>,
    pub fullscreen: Option<usize>,
    pub hot_reload: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppPhase {
    Setup,
    Running,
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
    wizard: Wizard,
    phase: AppPhase,
    timeline: TimelinePlayer,
    studio: Option<StudioTransport>,
    camera: Option<CameraCapture>,
    video_file: Option<VideoFileDecoder>,
    video_tex: VideoTexture,
    video_frame_i: u64,
    /// Downscaled RGBA preview for matte UI (width, height, pixels).
    video_preview: Option<(u32, u32, Vec<u8>)>,
    cue_started: Instant,
    recorder: Option<Recorder>,
    record_status: RecordStatus,
    finalizers: Vec<std::thread::JoinHandle<()>>,
    last_frame: Instant,
    frame_ms: f32,
    fullscreen: bool,
    preset_cursor: usize,
    theme_cursor: usize,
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

fn load_window_icon() -> Option<Icon> {
    const BYTES: &[u8] = include_bytes!("../assets/icon/icon-256.png");
    let img = image::load_from_memory(BYTES).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

impl Live {
    fn new(event_loop: &ActiveEventLoop, opts: &LiveOptions) -> Result<Self> {
        let icon = load_window_icon();
        let output_window = Arc::new(event_loop.create_window(
            Window::default_attributes()
                .with_title("Spectrane · Output   (Tab: controls, F: fullscreen)")
                .with_inner_size(LogicalSize::new(1280.0, 720.0))
                .with_window_icon(icon.clone()),
        )?);
        let control_window = Arc::new(event_loop.create_window(
            Window::default_attributes()
                .with_title("Spectrane · Control")
                .with_inner_size(LogicalSize::new(1180.0, 860.0))
                .with_window_icon(icon),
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
        let mut project = Project::default();
        if let Some(path) = &opts.project {
            project = Project::load(path)?;
            analysis = project.analysis;
            log::info!("loaded project '{}'", project.name);
        } else if let Some(path) = &opts.preset {
            let preset = Preset::load(path)?;
            engine.apply_preset(&preset, true);
            analysis = preset.analysis;
            project.timeline.looks[0].preset = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| preset.name.clone());
            project.theme = preset.theme.clone();
            log::info!("seeded project from preset '{}'", preset.name);
        }
        if let Some(dev) = &opts.device {
            project.audio = AudioSource::Device { name: Some(dev.clone()), mode: ChannelMode::MixAll };
        }

        let monitors = output.window.available_monitors().enumerate().map(|(i, m)| {
            let s = m.size();
            format!("{} {}x{}", m.name().unwrap_or_else(|| format!("Display {}", i + 1)), s.width, s.height)
        });
        let devices = list_input_devices();
        let cameras = list_cameras();
        let mut panel = Panel::new(devices.clone(), list_presets(), list_themes(), monitors.collect());
        panel.device_choice = opts.device.clone();
        let wizard = Wizard::new(devices, cameras, project);
        let video_tex = VideoTexture::new(&gpu.device, 64, 64);
        video_tex.clear_black(&gpu.queue);

        let live = Self {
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
            wizard,
            phase: AppPhase::Setup,
            timeline: TimelinePlayer::new(),
            studio: None,
            camera: None,
            video_file: None,
            video_tex,
            video_frame_i: 0,
            video_preview: None,
            cue_started: Instant::now(),
            recorder: None,
            record_status: RecordStatus::default(),
            finalizers: Vec::new(),
            last_frame: Instant::now(),
            frame_ms: 16.0,
            fullscreen: false,
            preset_cursor: 0,
            theme_cursor: 0,
            adapter_name,
        };
        if let Some(m) = opts.fullscreen {
            // Fullscreen applied after Start; remember choice.
            let _ = m;
        }
        Ok(live)
    }

    /// One full frame: audio, UI, render, present, record. Returns whether the output was presented.
    fn frame(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(1e-4, 0.1);
        self.last_frame = now;
        self.frame_ms += (dt * 1000.0 - self.frame_ms) * 0.05;

        let features = if self.phase == AppPhase::Running {
            self.tick_audio(dt);
            self.tick_video();
            self.tick_timeline(dt);
            *self.analyzer.features()
        } else {
            crate::audio::AudioFeatures::default()
        };

        let ui_output = self.run_ui(&features);

        let presented = if self.phase == AppPhase::Running {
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
            presented
        } else {
            // Setup: keep Output dark / last clear, still present so the window stays alive.
            let device = self.gpu.device.clone();
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("idle") });
            let frame = self.output.acquire(&device);
            if let Some(f) = &frame {
                let view = f.texture.create_view(&Default::default());
                {
                    let _pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("idle-clear"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.02, g: 0.025, b: 0.03, a: 1.0 }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                }
                self.output.window.pre_present_notify();
            }
            self.gpu.queue.submit([enc.finish()]);
            let presented = frame.is_some();
            if let Some(f) = frame {
                self.gpu.queue.present(f);
            }
            presented
        };

        if let Some(out) = ui_output {
            self.paint_ui(out);
        }
        presented
    }

    fn tick_audio(&mut self, dt: f32) {
        self.audio_buf.clear();
        if let Some(studio) = &mut self.studio {
            studio.tick(dt, &mut self.analyzer);
            self.peak = self.analyzer.features().peak;
        } else {
            if let Some(input) = &mut self.input {
                input.drain_into(&mut self.audio_buf);
                self.peak = input.stats.take_peak();
            }
            self.analyzer.push_stereo(&self.audio_buf);
            if let Some(r) = &mut self.recorder {
                r.push_audio(&self.audio_buf);
            }
        }
    }

    fn tick_video(&mut self) {
        if let Some(cam) = &self.camera {
            let frame = cam.latest();
            if frame.width > 0 && frame.height > 0 && !frame.rgba.is_empty() {
                self.video_tex.ensure_size(&self.gpu.device, frame.width, frame.height);
                self.video_tex.upload_rgba(&self.gpu.queue, frame.width, frame.height, &frame.rgba);
                self.engine.bind_video_view(self.video_tex.view());
                self.video_preview = Some(downsample_rgba(frame.width, frame.height, &frame.rgba, 320));
            }
        } else if let Some(dec) = &mut self.video_file {
            if let Ok(Some(rgba)) = dec.next_frame() {
                let (w, h) = dec.size();
                self.video_tex.ensure_size(&self.gpu.device, w, h);
                self.video_tex.upload_rgba(&self.gpu.queue, w, h, &rgba);
                self.engine.bind_video_view(self.video_tex.view());
                self.video_preview = Some(downsample_rgba(w, h, &rgba, 320));
                self.video_frame_i += 1;
            }
        }
    }

    fn tick_timeline(&mut self, dt: f32) {
        let project = &self.wizard.project;
        match project.mode {
            SessionMode::Studio => {
                let t = self.studio.as_ref().map(|s| s.t).unwrap_or(0.0);
                if let Err(e) = self.timeline.apply_at(&project.timeline, t, &mut self.engine, false) {
                    log::warn!("timeline: {e:#}");
                }
            }
            SessionMode::Performance => {
                if project.timeline.auto_advance {
                    if let Some(clip) = project.timeline.looks.get(self.timeline.cue) {
                        if self.cue_started.elapsed().as_secs_f64() >= clip.duration {
                            self.timeline.next_cue(&project.timeline);
                            self.cue_started = Instant::now();
                            if let Err(e) = self.timeline.apply_cue(&project.timeline, &mut self.engine, false) {
                                log::warn!("cue: {e:#}");
                            }
                        }
                    }
                }
                let _ = dt;
            }
        }
    }

    fn run_ui(&mut self, features: &crate::audio::AudioFeatures) -> Option<egui::FullOutput> {
        if !self.control.visible {
            return None;
        }
        let raw = self.control.state.take_egui_input(&self.control.surf.window);
        let mut wizard_actions = Vec::new();
        let mut panel_actions = Vec::new();
        let ctx = self.control.ctx.clone();
        let phase = self.phase;
        let full = ctx.run_ui(raw, |ui| {
            if phase == AppPhase::Setup {
                wizard_actions.extend(self.wizard.show(ui));
            } else {
                if ui.button(egui::RichText::new("◂ SETUP").size(11.0)).clicked() {
                    wizard_actions.push(WizardAction::BackToSetup);
                }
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
                    None => RecordInfo {
                        active: false,
                        seconds: 0.0,
                        frames: 0,
                        duplicated: 0,
                        skipped: 0,
                        events: 0,
                        dir: None,
                        status: self.record_status.get(),
                    },
                };
                let stats = Stats {
                    fps: 1000.0 / self.frame_ms.max(0.1),
                    frame_ms: self.frame_ms,
                    render_size: self.engine.size(),
                    adapter: self.adapter_name.clone(),
                };
                panel_actions.extend(self.panel.show(
                    ui,
                    PanelCtx {
                        engine: &mut self.engine,
                        analysis: &mut self.analyzer.settings,
                        features,
                        input,
                        record,
                        stats,
                        fullscreen: self.fullscreen,
                        video_preview: self.video_preview.as_ref(),
                    },
                ));
            }
        });
        for a in wizard_actions {
            self.handle_wizard(a);
        }
        for a in panel_actions {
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
            Action::LoadTheme(path) => self.load_theme(&path),
            Action::RefreshThemes => self.panel.themes = list_themes(),
            Action::SaveTheme => {
                if let Err(e) = self.save_theme() {
                    log::error!("saving theme: {e:#}");
                    self.record_status.set(format!("Theme save failed: {e:#}"));
                }
            }
        }
    }


    fn handle_wizard(&mut self, action: WizardAction) {
        match action {
            WizardAction::StartPerformance => {
                if let Err(e) = self.start_performance() {
                    log::error!("start performance: {e:#}");
                    self.wizard.status = format!("{e:#}");
                }
            }
            WizardAction::StartStudio => {
                if let Err(e) = self.start_studio() {
                    log::error!("start studio: {e:#}");
                    self.wizard.status = format!("{e:#}");
                }
            }
            WizardAction::Export => {
                self.wizard.project.name = self.wizard.project_name.trim().to_string();
                match export_project(&self.wizard.project) {
                    Ok(()) => {
                        self.wizard.status = format!("Exported {}", self.wizard.project.export.out.display());
                        self.record_status.set(self.wizard.status.clone());
                    }
                    Err(e) => {
                        log::error!("export: {e:#}");
                        self.wizard.status = format!("Export failed: {e:#}");
                    }
                }
            }
            WizardAction::SaveProject => {
                if let Err(e) = self.save_project() {
                    log::error!("save project: {e:#}");
                    self.wizard.status = format!("{e:#}");
                } else {
                    self.wizard.status = "Project saved".into();
                    self.wizard.projects = crate::project::list_projects();
                }
            }
            WizardAction::LoadProject(path) => match Project::load(&path) {
                Ok(proj) => {
                    self.wizard = Wizard::new(list_input_devices(), list_cameras(), proj);
                    self.wizard.step = WizardStep::Review;
                    self.wizard.status = format!("Loaded {}", path.display());
                }
                Err(e) => self.wizard.status = format!("{e:#}"),
            },
            WizardAction::RefreshDevices => {
                self.wizard.devices = list_input_devices();
                self.panel.devices = self.wizard.devices.clone();
            }
            WizardAction::RefreshCameras => self.wizard.cameras = list_cameras(),
            WizardAction::BackToSetup => self.back_to_setup(),
        }
    }

    fn save_project(&mut self) -> Result<()> {
        self.wizard.project.name = self.wizard.project_name.trim().to_string();
        if self.wizard.project.name.is_empty() {
            self.wizard.project.name = "untitled".into();
        }
        // Pull live matte edits back into the project.
        if self.phase == AppPhase::Running {
            let mut sc = self.engine.source_comp_settings.clone();
            let stem = sanitize_name(&self.wizard.project.name);
            let mask_path = projects_dir().join(format!("{stem}-mask.png"));
            if sc.mask_enabled || self.engine.exclude_mask.data.iter().any(|&b| b < 255) {
                self.engine.exclude_mask.save_png(&mask_path)?;
                sc.mask_path = Some(mask_path);
                sc.mask_enabled = true;
            }
            self.wizard.project.source_comp = sc;
        }
        let dir = projects_dir();
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.ron", sanitize_name(&self.wizard.project.name)));
        self.wizard.project.save(&path)?;
        log::info!("saved project {}", path.display());
        Ok(())
    }

    fn release_media(&mut self) {
        self.stop_recording();
        self.input = None;
        if let Some(c) = self.camera.take() {
            c.stop();
        }
        self.video_file = None;
        self.studio = None;
        self.engine.set_source_comp_enabled(false);
        self.engine.bind_black_video();
    }

    fn back_to_setup(&mut self) {
        self.release_media();
        self.phase = AppPhase::Setup;
        self.wizard.step = WizardStep::Review;
        self.set_control_visible(true);
    }

    fn configure_video_from_project(&mut self) -> Result<()> {
        self.camera = None;
        self.video_file = None;
        self.video_frame_i = 0;
        self.video_preview = None;
        self.engine.source_comp_settings = self.wizard.project.source_comp.clone();
        self.engine.exclude_mask.clear();
        if let Some(path) = self.wizard.project.source_comp.mask_path.clone() {
            if path.exists() {
                if let Err(e) = self.engine.exclude_mask.load_png(&self.gpu.queue, &path) {
                    log::warn!("exclude mask {}: {e:#}", path.display());
                } else {
                    self.engine.source_comp_settings.mask_enabled = true;
                }
            }
        }
        self.engine.sync_exclude_mask();
        match &self.wizard.project.video {
            VideoSource::None => {
                self.engine.set_source_comp_enabled(false);
                self.engine.bind_black_video();
            }
            VideoSource::Camera { index, .. } => {
                let cam = CameraCapture::open(*index)?;
                self.camera = Some(cam);
                self.engine.set_source_comp_enabled(true);
                self.engine.bind_video_view(self.video_tex.view());
            }
            VideoSource::File { path } => {
                let (w, h) = self.engine.size();
                let dec = VideoFileDecoder::open(path, w, h)?;
                self.video_file = Some(dec);
                self.engine.set_source_comp_enabled(true);
                self.engine.bind_video_view(self.video_tex.view());
            }
        }
        Ok(())
    }

    fn start_performance(&mut self) -> Result<()> {
        self.release_media();
        self.wizard.project.mode = SessionMode::Performance;
        match &self.wizard.project.audio {
            AudioSource::Device { name, mode } => self.open_audio(name.clone(), *mode),
            AudioSource::File { .. } => {
                // Performance can still open default device if file was set by mistake.
                self.open_audio(None, ChannelMode::MixAll);
            }
        }
        self.configure_video_from_project()?;
        self.analyzer.settings = self.wizard.project.analysis;
        self.timeline.reset();
        self.timeline.apply_cue(&self.wizard.project.timeline, &mut self.engine, true)?;
        self.cue_started = Instant::now();
        self.phase = AppPhase::Running;
        self.wizard.status.clear();
        log::info!("performance started");
        Ok(())
    }

    fn start_studio(&mut self) -> Result<()> {
        self.release_media();
        self.wizard.project.mode = SessionMode::Studio;
        let path = match &self.wizard.project.audio {
            AudioSource::File { path } => path.clone(),
            _ => anyhow::bail!("Studio mode needs an audio file path"),
        };
        let transport = StudioTransport::open(&path)?;
        self.analyzer = Analyzer::new(transport.audio.sample_rate, self.wizard.project.analysis);
        self.studio = Some(transport);
        self.configure_video_from_project()?;
        self.timeline.reset();
        self.timeline.apply_at(&self.wizard.project.timeline, 0.0, &mut self.engine, true)?;
        self.phase = AppPhase::Running;
        self.wizard.status.clear();
        log::info!("studio started");
        Ok(())
    }

    fn shortcut(&mut self, event: &KeyEvent) {
        if event.state != ElementState::Pressed || event.repeat {
            return;
        }
        if self.phase == AppPhase::Setup {
            match &event.logical_key {
                Key::Named(NamedKey::Tab) => self.set_control_visible(!self.control.visible),
                _ => {}
            }
            return;
        }
        match &event.logical_key {
            Key::Named(NamedKey::Space) => {
                if self.wizard.project.mode == SessionMode::Performance {
                    self.timeline.next_cue(&self.wizard.project.timeline);
                    self.cue_started = Instant::now();
                    let _ = self.timeline.apply_cue(&self.wizard.project.timeline, &mut self.engine, false);
                } else {
                    self.engine.next_scene();
                }
            }
            Key::Named(NamedKey::Tab) => self.set_control_visible(!self.control.visible),
            Key::Named(NamedKey::Escape) => {
                if self.fullscreen {
                    self.set_fullscreen(None);
                } else {
                    self.back_to_setup();
                }
            }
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
                "t" => self.cycle_theme(),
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

    fn load_theme(&mut self, path: &std::path::Path) {
        match Theme::load(path) {
            Ok(t) => {
                log::info!("loaded theme '{}'", t.name);
                self.engine.set_theme(t);
            }
            Err(e) => log::error!("loading theme: {e:#}"),
        }
    }

    fn save_theme(&mut self) -> Result<()> {
        let dir = themes_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let name = sanitize_name(&self.engine.theme.name);
        self.engine.theme.name = name.clone();
        let path = dir.join(format!("{name}.ron"));
        self.engine.theme.save(&path)?;
        log::info!("saved theme {}", path.display());
        self.panel.themes = list_themes();
        Ok(())
    }

    fn cycle_theme(&mut self) {
        self.panel.themes = list_themes();
        if self.panel.themes.is_empty() {
            return;
        }
        self.theme_cursor %= self.panel.themes.len();
        let path = self.panel.themes[self.theme_cursor].clone();
        self.theme_cursor += 1;
        self.load_theme(&path);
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

/// Nearest-neighbour downsample for the matte preview panel.
fn downsample_rgba(width: u32, height: u32, rgba: &[u8], max_w: u32) -> (u32, u32, Vec<u8>) {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return (1, 1, vec![0, 0, 0, 255]);
    }
    let scale = (width as f32 / max_w as f32).max(1.0);
    let dw = ((width as f32 / scale) as u32).max(1);
    let dh = ((height as f32 / scale) as u32).max(1);
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) * scale) as u32;
            let sy = ((y as f32 + 0.5) * scale) as u32;
            let sx = sx.min(width - 1);
            let sy = sy.min(height - 1);
            let si = ((sy * width + sx) * 4) as usize;
            let di = ((y * dw + x) * 4) as usize;
            out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    (dw, dh, out)
}
