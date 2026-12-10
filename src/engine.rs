use anyhow::Result;

use crate::audio::{AnalysisSettings, AudioFeatures};
use crate::modulation::ParamState;
use crate::preset::Preset;
use crate::project::SourceCompSettings;
use crate::render::globals::Globals;
use crate::render::gpu::Gpu;
use crate::render::post::{Post, PostSettings};
use crate::render::shaders::ShaderLibrary;
use crate::render::source_comp::{SourceCompositor, black_video_texture};
use crate::render::targets::{OUTPUT_FORMAT, RenderTarget};
use crate::scenes::{FrameCtx, Mixer, Scene, TransitionSettings, create_scenes};
use crate::theme::{Theme, load_theme_by_name};
use crate::video::ExcludeMask;

pub struct ActiveTransition {
    pub to: usize,
    pub progress: f32,
    seed: f32,
}

/// The frame pipeline shared by live and offline modes:
/// audio uniform, scene(s) into HDR, optional transition mix, post into the sRGB output texture.
pub struct Engine {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub globals: Globals,
    pub shaders: ShaderLibrary,
    pub scenes: Vec<Box<dyn Scene>>,
    /// Each scene's parameters as built, so presets that list only some params are reproducible.
    defaults: Vec<Vec<ParamState>>,
    pub active: usize,
    pub transition: Option<ActiveTransition>,
    pub pending: Option<usize>,
    pub transition_settings: TransitionSettings,
    pub post_settings: PostSettings,
    pub theme: Theme,
    pub source_comp_settings: SourceCompSettings,
    /// Set for offline/export renders so scenes never drop to reduced resolution.
    pub full_res: bool,
    post: Post,
    mixer: Mixer,
    source_comp: SourceCompositor,
    hdr_a: RenderTarget,
    hdr_b: RenderTarget,
    /// Scene (or transition mix) target when source compositing is enabled.
    hdr_scene: RenderTarget,
    hdr_final: RenderTarget,
    video_black: RenderTarget,
    /// Freehand exclude mask (white keep / black transparent).
    pub exclude_mask: ExcludeMask,
    pub output: RenderTarget,
    size: (u32, u32),
    time: f64,
    frame: u64,
    last_beat_count: u64,
    beats_since_switch: u32,
}

impl Engine {
    pub fn new(gpu: &Gpu, size: (u32, u32), hot_reload: bool) -> Result<Self> {
        let device = gpu.device.clone();
        let queue = gpu.queue.clone();
        let size = (size.0.max(16), size.1.max(16));
        let globals = Globals::new(&device);
        let shaders = ShaderLibrary::new(hot_reload);
        let hdr_a = RenderTarget::hdr(&device, "hdr-a", size.0, size.1);
        let hdr_b = RenderTarget::hdr(&device, "hdr-b", size.0, size.1);
        let hdr_scene = RenderTarget::hdr(&device, "hdr-scene", size.0, size.1);
        let hdr_final = RenderTarget::hdr(&device, "hdr-final", size.0, size.1);
        let video_black = black_video_texture(&device);
        let mut exclude_mask = ExcludeMask::new(&device);
        exclude_mask.upload(&queue);
        let output = Self::make_output(&device, size);
        let post = Post::new(&device, &globals, &shaders, &hdr_final.view, size)?;
        let mut mixer = Mixer::new(&device, &globals, &shaders)?;
        mixer.bind(&device, &hdr_a, &hdr_b);
        let mut source_comp = SourceCompositor::new(&device, &globals, &shaders)?;
        source_comp.bind(&device, &hdr_scene.view, &video_black.view, exclude_mask.view());
        let mut scenes = {
            let ctx = FrameCtx { device: &device, queue: &queue, globals: &globals, shaders: &shaders, time: 0.0, dt: 0.0, frame: 0, size, full_res: false };
            create_scenes(&ctx)?
        };
        let defaults = scenes.iter_mut().map(|s| s.params().state()).collect();
        let theme = load_theme_by_name("default").unwrap_or_default();
        globals.upload_theme(&queue, &theme);
        Ok(Self {
            device,
            queue,
            globals,
            shaders,
            scenes,
            defaults,
            active: 0,
            transition: None,
            pending: None,
            transition_settings: TransitionSettings::default(),
            post_settings: PostSettings::default(),
            theme,
            source_comp_settings: SourceCompSettings::default(),
            full_res: false,
            post,
            mixer,
            source_comp,
            hdr_a,
            hdr_b,
            hdr_scene,
            hdr_final,
            video_black,
            exclude_mask,
            output,
            size,
            time: 0.0,
            frame: 0,
            last_beat_count: 0,
            beats_since_switch: 0,
        })
    }

    pub fn set_source_comp_enabled(&mut self, enabled: bool) {
        self.source_comp.enabled = enabled;
    }

    pub fn bind_video_view(&mut self, video: &wgpu::TextureView) {
        self.exclude_mask.upload(&self.queue);
        self.source_comp.bind(&self.device, &self.hdr_scene.view, video, self.exclude_mask.view());
    }

    pub fn bind_black_video(&mut self) {
        self.exclude_mask.upload(&self.queue);
        self.source_comp.bind(&self.device, &self.hdr_scene.view, &self.video_black.view, self.exclude_mask.view());
    }

    /// Flush painted mask pixels to the GPU (call after brush strokes).
    pub fn sync_exclude_mask(&mut self) {
        self.exclude_mask.upload(&self.queue);
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.globals.upload_theme(&self.queue, &theme);
        self.theme = theme;
    }

    pub fn set_theme_by_name(&mut self, name: &str) {
        match load_theme_by_name(name) {
            Ok(t) => self.set_theme(t),
            Err(e) => log::warn!("theme '{name}': {e:#}"),
        }
    }

    fn make_output(device: &wgpu::Device, size: (u32, u32)) -> RenderTarget {
        RenderTarget::new(device, "output", size.0, size.1, OUTPUT_FORMAT, wgpu::TextureUsages::COPY_SRC)
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn resize(&mut self, size: (u32, u32)) {
        let size = (size.0.max(16), size.1.max(16));
        if size == self.size {
            return;
        }
        self.size = size;
        let d = &self.device;
        self.hdr_a = RenderTarget::hdr(d, "hdr-a", size.0, size.1);
        self.hdr_b = RenderTarget::hdr(d, "hdr-b", size.0, size.1);
        self.hdr_scene = RenderTarget::hdr(d, "hdr-scene", size.0, size.1);
        self.hdr_final = RenderTarget::hdr(d, "hdr-final", size.0, size.1);
        self.output = Self::make_output(d, size);
        self.post.resize(d, &self.hdr_final.view, size);
        self.mixer.bind(d, &self.hdr_a, &self.hdr_b);
        // Rebind compositor against the new scene target; caller should re-bind video if needed.
        self.exclude_mask.upload(&self.queue);
        self.source_comp.bind(d, &self.hdr_scene.view, &self.video_black.view, self.exclude_mask.view());
        let ctx = FrameCtx { device: d, queue: &self.queue, globals: &self.globals, shaders: &self.shaders, time: self.time as f32, dt: 0.0, frame: self.frame, size, full_res: self.full_res };
        for s in &mut self.scenes {
            s.resize(&ctx);
        }
    }

    pub fn scene_names(&self) -> Vec<&'static str> {
        self.scenes.iter().map(|s| s.name()).collect()
    }

    /// The scene currently visible, or the one being transitioned to.
    pub fn target_scene(&self) -> usize {
        self.pending.or(self.transition.as_ref().map(|t| t.to)).unwrap_or(self.active)
    }

    /// Requests a switch to `index`, honoring the transition settings.
    pub fn select(&mut self, index: usize) {
        if index >= self.scenes.len() || index == self.target_scene() {
            return;
        }
        if self.transition_settings.on_beat && self.transition_settings.duration > 0.0 {
            self.pending = Some(index);
        } else {
            self.start_transition(index);
        }
    }

    /// Switches without waiting for a beat or fading.
    pub fn select_immediate(&mut self, index: usize) {
        if index < self.scenes.len() {
            self.active = index;
            self.transition = None;
            self.pending = None;
        }
    }

    pub fn next_scene(&mut self) {
        let next = (self.target_scene() + 1) % self.scenes.len();
        self.select(next);
    }

    fn start_transition(&mut self, index: usize) {
        self.pending = None;
        self.beats_since_switch = 0;
        if let Some(t) = self.transition.take() {
            self.active = t.to;
        }
        if index == self.active {
            return;
        }
        if self.transition_settings.duration <= 0.0 {
            self.active = index;
        } else {
            let seed = (self.frame % 997) as f32 * 0.37;
            self.transition = Some(ActiveTransition { to: index, progress: 0.0, seed });
        }
    }

    /// Renders one frame into `self.output`. `dt` should be fixed (1/fps) for offline renders.
    pub fn render(&mut self, f: &AudioFeatures, dt: f32, enc: &mut wgpu::CommandEncoder) {
        if self.shaders.poll() {
            log::info!("shaders changed (gen {}), reloading pipelines", self.shaders.generation());
            self.reload_all();
        }
        self.time += dt as f64;
        self.frame += 1;
        self.globals.update(&self.queue, f, self.time as f32, dt, self.frame, self.size);

        if f.beat_count != self.last_beat_count {
            self.last_beat_count = f.beat_count;
            self.beats_since_switch += 1;
            if let Some(p) = self.pending {
                self.start_transition(p);
            } else if self.transition_settings.auto_switch && self.beats_since_switch >= self.transition_settings.auto_beats.max(1) {
                let next = (self.active + 1) % self.scenes.len();
                self.start_transition(next);
            }
        }

        if let Some(t) = &mut self.transition {
            t.progress += dt / self.transition_settings.duration.max(0.01);
            if t.progress >= 1.0 {
                self.active = t.to;
                self.transition = None;
            }
        }

        let ctx = FrameCtx {
            device: &self.device,
            queue: &self.queue,
            globals: &self.globals,
            shaders: &self.shaders,
            time: self.time as f32,
            dt,
            frame: self.frame,
            size: self.size,
            full_res: self.full_res,
        };
        let scene_target = if self.source_comp.enabled { &self.hdr_scene.view } else { &self.hdr_final.view };
        match &self.transition {
            Some(t) => {
                let (a, b) = (self.active, t.to);
                self.scenes[a].update(&ctx, f);
                self.scenes[a].render(&ctx, enc, &self.hdr_a.view);
                self.scenes[b].update(&ctx, f);
                self.scenes[b].render(&ctx, enc, &self.hdr_b.view);
                self.mixer.render(&self.queue, enc, &self.globals, t.progress, self.transition_settings.style, t.seed, scene_target);
            }
            None => {
                let a = self.active;
                self.scenes[a].update(&ctx, f);
                self.scenes[a].render(&ctx, enc, scene_target);
            }
        }
        if self.source_comp.enabled {
            self.source_comp.render(&self.queue, enc, &self.globals, &self.source_comp_settings, &self.hdr_final.view);
        }
        self.post.render(&self.queue, enc, &self.globals, &self.post_settings, &self.output.view);
    }

    fn reload_all(&mut self) {
        let ctx = FrameCtx {
            device: &self.device,
            queue: &self.queue,
            globals: &self.globals,
            shaders: &self.shaders,
            time: self.time as f32,
            dt: 0.0,
            frame: self.frame,
            size: self.size,
            full_res: self.full_res,
        };
        for s in &mut self.scenes {
            if let Err(e) = s.reload(&ctx) {
                log::error!("{} reload failed, keeping previous pipelines: {e:#}", s.name());
            }
        }
        self.post.reload(&self.device, &self.globals, &self.shaders);
        self.mixer.reload(&self.device, &self.globals, &self.shaders);
        self.source_comp.reload(&self.device, &self.globals, &self.shaders);
    }

    pub fn capture_preset(&mut self, name: &str, analysis: AnalysisSettings) -> Preset {
        let active = self.target_scene();
        Preset {
            name: name.to_string(),
            theme: self.theme.name.clone(),
            active_scene: self.scenes[active].name().to_string(),
            scenes: self.scenes.iter_mut().map(|s| (s.name().to_string(), s.params().state())).collect(),
            post: self.post_settings,
            transition: self.transition_settings,
            analysis,
        }
    }

    /// Applies a preset on top of the scene defaults. With `immediate`, the scene switch skips the transition.
    pub fn apply_preset(&mut self, p: &Preset, immediate: bool) {
        for (s, defaults) in self.scenes.iter_mut().zip(&self.defaults) {
            s.params().apply_state(defaults);
            if let Some(states) = p.scenes.get(s.name()) {
                s.params().apply_state(states);
            }
        }
        self.post_settings = p.post;
        self.transition_settings = p.transition;
        let theme_name = if p.theme.is_empty() { "default" } else { p.theme.as_str() };
        self.set_theme_by_name(theme_name);
        if let Some(i) = self.scenes.iter().position(|s| s.name() == p.active_scene) {
            if immediate { self.select_immediate(i) } else { self.select(i) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::TransitionStyle;

    /// Compiles every shader and renders each scene and transition style headlessly.
    #[test]
    fn renders_every_scene_and_transition() {
        let gpu = match Gpu::new(None) {
            Ok(g) => g,
            Err(e) => {
                eprintln!("skipping: no GPU available ({e})");
                return;
            }
        };
        let errors = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let sink = errors.clone();
        gpu.device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| sink.lock().unwrap().push(e.to_string())));

        let mut engine = Engine::new(&gpu, (320, 180), false).expect("engine");
        let mut f = AudioFeatures::default();
        f.bass = 0.8;
        f.rms = 0.6;
        f.presence = 1.0;
        f.onset = 1.0;
        f.beat = 1.0;
        f.bands = [0.5; 64];
        f.spectrum = [0.5; 128];
        engine.transition_settings.on_beat = false;
        engine.transition_settings.duration = 0.1;
        for scene in 0..engine.scenes.len() {
            engine.select_immediate(scene);
            for i in 0..3 {
                f.onset_count = i;
                let mut enc = engine.device.create_command_encoder(&Default::default());
                engine.render(&f, 1.0 / 60.0, &mut enc);
                engine.queue.submit([enc.finish()]);
            }
        }
        // Silence path: presence gate must still compile and draw without errors.
        f.presence = 0.0;
        f.rms = 0.0;
        f.bass = 0.0;
        {
            let mut enc = engine.device.create_command_encoder(&Default::default());
            engine.render(&f, 1.0 / 60.0, &mut enc);
            engine.queue.submit([enc.finish()]);
        }
        for style in TransitionStyle::ALL {
            engine.transition_settings.style = style;
            engine.next_scene();
            let mut enc = engine.device.create_command_encoder(&Default::default());
            engine.render(&f, 1.0 / 60.0, &mut enc);
            engine.queue.submit([enc.finish()]);
        }
        engine.resize((256, 144));
        let mut enc = engine.device.create_command_encoder(&Default::default());
        engine.render(&f, 1.0 / 60.0, &mut enc);
        engine.queue.submit([enc.finish()]);
        engine.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let errors = errors.lock().unwrap();
        assert!(errors.is_empty(), "GPU errors: {errors:#?}");
    }

    /// GPU cost per scene and per transition (scene + post), GPU-bound at 2560x1440.
    /// Run with: cargo test --release bench_scenes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_scenes() {
        let Ok(gpu) = Gpu::new(None) else {
            eprintln!("skipping: no GPU available");
            return;
        };
        let (w, h) = std::env::var("SPECTRANE_BENCH_SIZE")
            .ok()
            .and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
            .unwrap_or((2560u32, 1440u32));
        let frames: usize = std::env::var("SPECTRANE_BENCH_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(90);
        let mut engine = Engine::new(&gpu, (w, h), false).expect("engine");
        let mut f = AudioFeatures::default();
        f.presence = 1.0;
        f.bands = [0.4; 64];
        f.spectrum = [0.4; 128];

        let mut run = |engine: &mut Engine, n: usize| -> f64 {
            let t0 = std::time::Instant::now();
            for i in 0..n {
                let ph = i as f32 / 30.0;
                f.rms = 0.5 + 0.3 * (ph * 3.0).sin();
                f.bass = 0.5 + 0.4 * (ph * 5.0).sin();
                f.onset = if i % 15 == 0 { 1.0 } else { 0.0 };
                f.beat = f.onset;
                f.beat_count = (i / 15) as u64;
                f.onset_count = (i / 15) as u64;
                let mut enc = engine.device.create_command_encoder(&Default::default());
                engine.render(&f, 1.0 / 60.0, &mut enc);
                engine.queue.submit([enc.finish()]);
                if i % 8 == 7 {
                    engine.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                }
            }
            engine.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            t0.elapsed().as_secs_f64() * 1000.0 / n as f64
        };

        engine.transition_settings.on_beat = false;
        engine.transition_settings.auto_switch = false;
        println!("bench {w}x{h}, {frames} frames each (ms/frame, scene + post)");
        let names: Vec<_> = engine.scene_names().iter().map(|s| s.to_string()).collect();
        let mut total = 0.0;
        for (i, name) in names.iter().enumerate() {
            engine.select_immediate(i);
            run(&mut engine, 10);
            let ms = run(&mut engine, frames);
            total += ms;
            println!("  scene {i:2} {name:16} {ms:7.3}");
        }
        println!("  scenes mean          {:7.3}", total / names.len() as f64);

        engine.select_immediate(0);
        engine.transition_settings.duration = 1000.0;
        for style in TransitionStyle::ALL {
            engine.transition_settings.style = style;
            engine.select_immediate(20);
            engine.select(21);
            run(&mut engine, 5);
            let ms = run(&mut engine, frames / 2);
            println!("  transition {:16} {ms:7.3}", format!("{style:?}"));
        }
    }

    #[test]
    fn example_presets_reference_real_params() {
        let Ok(gpu) = Gpu::new(None) else {
            eprintln!("skipping: no GPU available");
            return;
        };
        let mut engine = Engine::new(&gpu, (64, 64), false).expect("engine");
        let presets = crate::preset::list_presets();
        assert!(!presets.is_empty(), "no presets found");
        for path in presets {
            let p = Preset::load(&path).unwrap_or_else(|e| panic!("{e:#}"));
            assert!(engine.scene_names().contains(&p.active_scene.as_str()), "{}: unknown scene {}", path.display(), p.active_scene);
            for (scene, states) in &p.scenes {
                let s = engine.scenes.iter_mut().find(|s| s.name() == scene).unwrap_or_else(|| panic!("{}: unknown scene {scene}", path.display()));
                let names: Vec<String> = s.params().params.iter().map(|p| p.name.clone()).collect();
                for st in states {
                    assert!(names.contains(&st.name), "{}: {scene} has no param '{}'", path.display(), st.name);
                }
            }
            engine.apply_preset(&p, true);
            let theme_name = if p.theme.is_empty() { "default" } else { p.theme.as_str() };
            assert_eq!(engine.theme.name, theme_name, "{}: theme mismatch", path.display());
        }
    }
}
