mod app;
mod audio;
mod engine;
mod modulation;
mod preset;
mod project;
mod record;
mod render;
mod scenes;
mod studio;
mod theme;
mod timeline;
mod ui;
mod video;

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};

use record::ffmpeg::Codec;

#[derive(Parser)]
#[command(name = "spectrane", about = "Spectrane — audio-reactive visual engine: live performance, studio and video rendering")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the live visualizer (default).
    Live(LiveArgs),
    /// Render an audio file to video offline, frame-perfect at any resolution.
    Render {
        /// Input audio (wav, flac, mp3, m4a/aac, ogg...).
        #[arg(long)]
        audio: PathBuf,
        /// Output video (.mp4, or .mov for ProRes).
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 60)]
        fps: u32,
        /// Resolution as WIDTHxHEIGHT.
        #[arg(long, default_value = "3840x2160", value_parser = parse_size)]
        size: (u32, u32),
        /// Preset to apply.
        #[arg(long)]
        preset: Option<PathBuf>,
        /// Session recorded live (session.ron) to replay scene changes and edits.
        #[arg(long)]
        session: Option<PathBuf>,
        /// Scene index to start on (0..25; 0=Particles … 19=MirrorAbyss … 25=TissueVeil).
        #[arg(long)]
        scene: Option<usize>,
        #[arg(long, value_enum, default_value_t = Codec::H264)]
        codec: Codec,
        /// Quality for x264/x265 (lower is better, 16-20 is visually lossless territory).
        #[arg(long, default_value_t = 16)]
        crf: u32,
        /// Start offset into the audio, in seconds.
        #[arg(long, default_value_t = 0.0)]
        start: f64,
        /// Length to render, in seconds (default: to the end).
        #[arg(long)]
        duration: Option<f64>,
    },
    /// List audio input devices and their channel counts.
    Devices,
    /// Export a project offline (audio file + timeline ± video file).
    Export {
        #[arg(long)]
        project: PathBuf,
    },
}

#[derive(clap::Args, Default)]
struct LiveArgs {
    /// Audio input device name (case-insensitive substring). Defaults to the system input.
    #[arg(long)]
    device: Option<String>,
    /// Preset file to seed a one-clip project timeline.
    #[arg(long)]
    preset: Option<PathBuf>,
    /// Project file to load into the setup wizard.
    #[arg(long)]
    project: Option<PathBuf>,
    /// Start with the output window fullscreen on this monitor index.
    #[arg(long)]
    fullscreen: Option<usize>,
    /// Disable shader hot-reload.
    #[arg(long)]
    no_hot_reload: bool,
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s.split_once(['x', 'X']).ok_or("expected WIDTHxHEIGHT")?;
    let w: u32 = w.trim().parse().map_err(|_| "bad width")?;
    let h: u32 = h.trim().parse().map_err(|_| "bad height")?;
    if w < 16 || h < 16 || w > 8192 || h > 8192 {
        return Err("size must be between 16 and 8192".into());
    }
    Ok((w, h))
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu_core=warn,wgpu_hal=warn,naga=warn")).init();
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Live(LiveArgs::default())) {
        Command::Live(a) => app::run(app::LiveOptions {
            device: a.device,
            preset: a.preset,
            project: a.project,
            fullscreen: a.fullscreen,
            hot_reload: !a.no_hot_reload,
        }),
        Command::Render { audio, out, fps, size, preset, session, scene, codec, crf, start, duration } => {
            if fps == 0 || fps > 240 {
                bail!("fps must be 1..240");
            }
            record::offline::run(record::offline::RenderArgs { audio, out, fps, size, preset, session, scene, codec, crf, start, duration })
        }
        Command::Export { project } => {
            let proj = project::Project::load(&project)?;
            studio::export_project(&proj)
        }
        Command::Devices => {
            let devices = audio::input::list_input_devices();
            if devices.is_empty() {
                println!("no input devices found");
            }
            for d in devices {
                println!("{}{}  ({} ch @ {} Hz)", if d.is_default { "* " } else { "  " }, d.name, d.channels, d.sample_rate);
            }
            Ok(())
        }
    }
}
