use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::audio::analyzer::FFT_SIZE;
use crate::audio::file::{DecodedAudio, decode_file};
use crate::audio::Analyzer;
use crate::engine::Engine;
use crate::project::{AudioSource, Project, VideoSource};
use crate::record::ffmpeg::{AudioInput, EncodeSpec, FfmpegWriter};
use crate::record::readback::Readback;
use crate::render::gpu::Gpu;
use crate::timeline::TimelinePlayer;
use crate::video::{VideoFileDecoder, VideoTexture};

/// Realtime Studio transport: decoded audio fed into the analyzer on a wall/audio clock.
pub struct StudioTransport {
    pub audio: DecodedAudio,
    pub t: f64,
    fed: usize,
    pub playing: bool,
    pub loop_playback: bool,
}

impl StudioTransport {
    pub fn open(path: &Path) -> Result<Self> {
        let audio = decode_file(path)?;
        Ok(Self { audio, t: 0.0, fed: 0, playing: true, loop_playback: true })
    }

    pub fn duration(&self) -> f64 {
        self.audio.duration_secs()
    }

    pub fn seek(&mut self, t: f64, analyzer: &mut Analyzer) {
        self.t = t.clamp(0.0, self.duration());
        self.fed = 0;
        *analyzer = Analyzer::new(self.audio.sample_rate, analyzer.settings);
        self.feed_to(self.t, analyzer);
    }

    fn feed_to(&mut self, t: f64, analyzer: &mut Analyzer) {
        let sr = self.audio.sample_rate as f64;
        let lookahead = FFT_SIZE / 2;
        let target = ((t * sr) as usize + lookahead).min(self.audio.frames());
        if target > self.fed {
            analyzer.push_stereo(&self.audio.stereo[self.fed * 2..target * 2]);
            self.fed = target;
        }
    }

    /// Advance by `dt` seconds and push new samples into the analyzer.
    pub fn tick(&mut self, dt: f32, analyzer: &mut Analyzer) {
        if !self.playing {
            return;
        }
        self.t += dt as f64;
        if self.t >= self.duration() {
            if self.loop_playback {
                self.seek(0.0, analyzer);
            } else {
                self.t = self.duration();
                self.playing = false;
            }
            return;
        }
        self.feed_to(self.t, analyzer);
    }
}

/// Offline export driven by a Project (audio file + timeline + optional video file).
pub fn export_project(project: &Project) -> Result<()> {
    let audio_path = match &project.audio {
        AudioSource::File { path } => path.clone(),
        _ => bail!("Export requires an audio file in the project (use Studio mode with a file)"),
    };
    let audio = decode_file(&audio_path)?;
    let sr = audio.sample_rate as f64;
    let duration = project.timeline.duration().max(audio.duration_secs()).max(0.1);
    let fps = project.export.fps.max(1);
    let frame_count = (duration * fps as f64).ceil() as u64;
    let dt = 1.0 / fps as f32;
    let (w, h) = project.export.size;

    let gpu = Gpu::new(None)?;
    let mut engine = Engine::new(&gpu, (w, h), false)?;
    engine.full_res = true;
    engine.source_comp_settings = project.source_comp.clone();
    if let Some(path) = &project.source_comp.mask_path {
        if path.exists() {
            if let Err(e) = engine.exclude_mask.load_png(&engine.queue, path) {
                log::warn!("exclude mask {}: {e:#}", path.display());
            } else {
                engine.source_comp_settings.mask_enabled = true;
            }
        }
    }
    engine.sync_exclude_mask();
    let mut player = TimelinePlayer::new();
    player.apply_at(&project.timeline, 0.0, &mut engine, true)?;

    let mut video_dec = match &project.video {
        VideoSource::File { path } => Some(VideoFileDecoder::open(path, w, h)?),
        _ => None,
    };
    let mut video_tex = VideoTexture::new(&engine.device, w.max(4), h.max(4));
    let use_video = video_dec.is_some();
    engine.set_source_comp_enabled(use_video);
    if use_video {
        engine.bind_video_view(video_tex.view());
    }

    let mut analyzer = Analyzer::new(audio.sample_rate, project.analysis);
    let lookahead = FFT_SIZE / 2;
    let mut fed = 0usize;
    let feed_to = |analyzer: &mut Analyzer, t: f64, fed: &mut usize| {
        let target = ((t * sr) as usize + lookahead).min(audio.frames());
        if target > *fed {
            analyzer.push_stereo(&audio.stereo[*fed * 2..target * 2]);
            *fed = target;
        }
    };

    if let Some(dir) = project.export.out.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    let writer = FfmpegWriter::spawn(&EncodeSpec {
        width: w,
        height: h,
        fps,
        codec: project.export.codec,
        crf: project.export.crf,
        output: &project.export.out,
        audio: Some(AudioInput {
            path: &audio_path,
            start: 0.0,
            duration: Some(duration.min(audio.duration_secs())),
        }),
    })?;
    let mut readback = Readback::new(&engine.device, w, h, 3);
    let mut sink = |data: &[u8], repeats: u32| writer.write(data, repeats);

    log::info!("exporting project '{}' — {frame_count} frames to {}", project.name, project.export.out.display());
    let mut video_frame_i = 0u64;
    for k in 0..frame_count {
        let t = k as f64 / fps as f64;
        feed_to(&mut analyzer, t, &mut fed);
        player.apply_at(&project.timeline, t, &mut engine, false)?;
        if let Some(dec) = video_dec.as_mut() {
            if let Some(rgba) = dec.frame_at_index(k, &mut video_frame_i)? {
                let (vw, vh) = dec.size();
                video_tex.ensure_size(&engine.device, vw, vh);
                video_tex.upload_rgba(&engine.queue, vw, vh, &rgba);
                engine.bind_video_view(video_tex.view());
            }
        }
        let features = *analyzer.features();
        let mut enc = engine.device.create_command_encoder(&Default::default());
        engine.render(&features, dt, &mut enc);
        readback.capture(&engine.device, &mut enc, &engine.output.texture, 1, &mut sink)?;
        engine.queue.submit([enc.finish()]);
        readback.after_submit();
        readback.collect(&engine.device, &mut sink)?;
    }
    readback.flush(&engine.device, &mut sink)?;
    let written = writer.finish().context("finalizing export")?;
    log::info!("export wrote {written} frames");
    Ok(())
}
