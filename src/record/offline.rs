use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};

use super::ffmpeg::{AudioInput, Codec, EncodeSpec, FfmpegWriter};
use super::readback::Readback;
use super::session::{Session, SessionPlayer};
use crate::audio::analyzer::FFT_SIZE;
use crate::audio::file::decode_file;
use crate::audio::{AnalysisSettings, Analyzer};
use crate::engine::Engine;
use crate::preset::Preset;
use crate::render::gpu::Gpu;

pub struct RenderArgs {
    pub audio: PathBuf,
    pub out: PathBuf,
    pub fps: u32,
    pub size: (u32, u32),
    pub preset: Option<PathBuf>,
    pub session: Option<PathBuf>,
    pub scene: Option<usize>,
    pub codec: Codec,
    pub crf: u32,
    pub start: f64,
    pub duration: Option<f64>,
}

/// Frame-perfect render of an audio file: fixed dt, no dropped frames, any resolution.
pub fn run(args: RenderArgs) -> Result<()> {
    let audio = decode_file(&args.audio)?;
    let sr = audio.sample_rate as f64;
    let total = audio.duration_secs();
    if args.start >= total {
        bail!("--start {:.2}s is past the end of the audio ({total:.2}s)", args.start);
    }
    let duration = args.duration.unwrap_or(total - args.start).min(total - args.start);
    let frame_count = (duration * args.fps as f64).ceil() as u64;
    let dt = 1.0 / args.fps as f32;
    let (w, h) = args.size;

    let gpu = Gpu::new(None)?;
    let mut engine = Engine::new(&gpu, (w, h), false)?;
    engine.full_res = true;
    let mut analysis = AnalysisSettings::default();
    let mut player = None;
    if let Some(path) = &args.session {
        let session = Session::load(path)?;
        engine.apply_preset(&session.initial, true);
        engine.select_immediate(session.initial_scene);
        analysis = session.initial.analysis;
        player = Some(SessionPlayer::new(&session));
        log::info!("replaying session with {} events", session.events.len());
    } else if let Some(path) = &args.preset {
        let preset = Preset::load(path)?;
        engine.apply_preset(&preset, true);
        analysis = preset.analysis;
    }
    if let Some(i) = args.scene {
        engine.select_immediate(i.min(engine.scenes.len() - 1));
    }

    let mut analyzer = Analyzer::new(audio.sample_rate, analysis);
    // Center the analysis window on each frame so visuals line up with what is heard.
    let lookahead = FFT_SIZE / 2;
    let mut fed = 0usize;
    let feed_to = |analyzer: &mut Analyzer, t: f64, fed: &mut usize| {
        let target = ((t * sr) as usize + lookahead).min(audio.frames());
        if target > *fed {
            analyzer.push_stereo(&audio.stereo[*fed * 2..target * 2]);
            *fed = target;
        }
    };
    // Pre-roll analysis up to the start so gain tracking and tempo are already settled.
    feed_to(&mut analyzer, args.start, &mut fed);
    if let Some(p) = &mut player {
        p.apply_until(args.start, &mut engine, &mut analyzer.settings);
    }

    if let Some(dir) = args.out.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    let writer = FfmpegWriter::spawn(&EncodeSpec {
        width: engine.size().0,
        height: engine.size().1,
        fps: args.fps,
        codec: args.codec,
        crf: args.crf,
        output: &args.out,
        audio: Some(AudioInput { path: &args.audio, start: args.start, duration: Some(duration) }),
    })?;
    let mut readback = Readback::new(&engine.device, engine.size().0, engine.size().1, 3);
    let mut sink = |data: &[u8], repeats: u32| writer.write(data, repeats);

    log::info!("rendering {frame_count} frames at {w}x{h} {} fps ({duration:.1}s) to {}", args.fps, args.out.display());
    let started = Instant::now();
    let mut last_log = Instant::now();
    for k in 0..frame_count {
        let t = args.start + k as f64 / args.fps as f64;
        feed_to(&mut analyzer, t, &mut fed);
        if let Some(p) = &mut player {
            p.apply_until(t, &mut engine, &mut analyzer.settings);
        }
        let features = *analyzer.features();
        let mut enc = engine.device.create_command_encoder(&Default::default());
        engine.render(&features, dt, &mut enc);
        readback.capture(&engine.device, &mut enc, &engine.output.texture, 1, &mut sink)?;
        engine.queue.submit([enc.finish()]);
        readback.after_submit();
        readback.collect(&engine.device, &mut sink)?;

        if last_log.elapsed().as_secs_f32() > 2.0 || k + 1 == frame_count {
            last_log = Instant::now();
            let rate = (k + 1) as f64 / started.elapsed().as_secs_f64();
            let eta = (frame_count - k - 1) as f64 / rate.max(1e-6);
            log::info!("frame {}/{} ({:.1}%), {:.1} fps, eta {:.0}s", k + 1, frame_count, (k + 1) as f64 * 100.0 / frame_count as f64, rate, eta);
        }
    }
    readback.flush(&engine.device, &mut sink)?;
    let written = writer.finish().context("finalizing video")?;
    log::info!("done: {frame_count} frames (wrote {written}) in {:.1}s -> {}", started.elapsed().as_secs_f64(), args.out.display());
    Ok(())
}
