use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use notify::{EventKind, RecursiveMode, Watcher};

/// Built-in copies, used when the `shaders/` directory is missing or a file on disk fails to compile.
const EMBEDDED: &[(&str, &str)] = &[
    ("common.wgsl", include_str!("../../shaders/common.wgsl")),
    ("post.wgsl", include_str!("../../shaders/post.wgsl")),
    ("mix.wgsl", include_str!("../../shaders/mix.wgsl")),
    ("blit.wgsl", include_str!("../../shaders/blit.wgsl")),
    ("geometry.wgsl", include_str!("../../shaders/geometry.wgsl")),
    ("particles.wgsl", include_str!("../../shaders/particles.wgsl")),
    ("raymarch.wgsl", include_str!("../../shaders/raymarch.wgsl")),
    ("feedback.wgsl", include_str!("../../shaders/feedback.wgsl")),
    ("glow.wgsl", include_str!("../../shaders/glow.wgsl")),
    ("upscale.wgsl", include_str!("../../shaders/upscale.wgsl")),
];

pub struct ShaderLibrary {
    dir: Option<PathBuf>,
    generation: u64,
    rx: Option<Receiver<()>>,
    _watcher: Option<notify::RecommendedWatcher>,
    last_event: Option<Instant>,
}

impl ShaderLibrary {
    pub fn new(hot_reload: bool) -> Self {
        let dir = shader_dir();
        let mut lib = Self { dir: dir.clone(), generation: 0, rx: None, _watcher: None, last_event: None };
        if let (true, Some(dir)) = (hot_reload, dir) {
            let (tx, rx) = channel();
            let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(ev) = res
                    && matches!(ev.kind, EventKind::Modify(_) | EventKind::Create(_))
                {
                    let _ = tx.send(());
                }
            });
            match watcher {
                Ok(mut w) => match w.watch(&dir, RecursiveMode::NonRecursive) {
                    Ok(()) => {
                        log::info!("hot-reloading shaders from {}", dir.display());
                        lib.rx = Some(rx);
                        lib._watcher = Some(w);
                    }
                    Err(e) => log::warn!("shader watch failed: {e}"),
                },
                Err(e) => log::warn!("shader watcher unavailable: {e}"),
            }
        }
        lib
    }

    /// Incremented whenever shader files change; pipelines rebuild when it moves.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Drains file events, debouncing editor save bursts. Returns true when a reload is due.
    pub fn poll(&mut self) -> bool {
        if let Some(rx) = &self.rx {
            while rx.try_recv().is_ok() {
                self.last_event = Some(Instant::now());
            }
        }
        if let Some(t) = self.last_event
            && t.elapsed() > Duration::from_millis(80)
        {
            self.last_event = None;
            self.generation += 1;
            log::info!("shader change detected, rebuilding pipelines");
            return true;
        }
        false
    }

    fn read(&self, name: &str, from_disk: bool) -> Result<String> {
        if from_disk && let Some(dir) = &self.dir {
            let path = dir.join(name);
            if path.exists() {
                return std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()));
            }
        }
        EMBEDDED
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, s)| s.to_string())
            .with_context(|| format!("unknown shader {name}"))
    }

    /// Source with `#include "file.wgsl"` lines expanded (one level deep is all we need).
    pub fn source(&self, name: &str, from_disk: bool) -> Result<String> {
        let src = self.read(name, from_disk)?;
        let mut out = String::with_capacity(src.len() + 8192);
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("#include") {
                let inc = rest.trim().trim_matches('"');
                out.push_str(&self.read(inc, from_disk)?);
                out.push('\n');
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        Ok(out)
    }

    /// Compiles a shader, preferring the on-disk copy and falling back to the embedded one.
    pub fn module(&self, device: &wgpu::Device, name: &str) -> Result<wgpu::ShaderModule> {
        match self.compile(device, name, true) {
            Ok(m) => Ok(m),
            Err(e) if self.dir.is_some() => {
                log::error!("{e:#}");
                self.compile(device, name, false).context("embedded shader also failed")
            }
            Err(e) => Err(e),
        }
    }

    /// Compiles only the on-disk copy; used for hot-reload, where failure keeps the old pipeline.
    pub fn module_strict(&self, device: &wgpu::Device, name: &str) -> Result<wgpu::ShaderModule> {
        self.compile(device, name, true)
    }

    fn compile(&self, device: &wgpu::Device, name: &str, from_disk: bool) -> Result<wgpu::ShaderModule> {
        let src = self.source(name, from_disk)?;
        validated(device, || {
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(src.into()) })
        })
        .with_context(|| format!("shader {name}"))
    }
}

/// Runs GPU object creation inside a validation error scope and surfaces errors as `Result`.
pub fn validated<T>(device: &wgpu::Device, f: impl FnOnce() -> T) -> Result<T> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let out = f();
    if let Some(err) = pollster::block_on(scope.pop()) {
        bail!("{err}");
    }
    Ok(out)
}

fn shader_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("AVR_SHADER_DIR") {
        return Some(PathBuf::from(dir));
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    if manifest.is_dir() {
        return Some(manifest);
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.join("shaders");
    exe_dir.is_dir().then_some(exe_dir)
}
