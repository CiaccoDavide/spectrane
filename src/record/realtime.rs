use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::ffmpeg::{self, Codec, EncodeSpec, FfmpegWriter};
use super::readback::Readback;
use super::session::SessionRecorder;
use crate::preset::Preset;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordSettings {
    pub size: (u32, u32),
    pub fps: u32,
    pub codec: Codec,
}

impl Default for RecordSettings {
    fn default() -> Self {
        Self { size: (1920, 1080), fps: 60, codec: Codec::H264Hw }
    }
}

/// Shared, human-readable status of the most recent recording (finalization runs in the background).
#[derive(Clone, Default)]
pub struct RecordStatus(pub Arc<Mutex<String>>);

impl RecordStatus {
    pub fn set(&self, s: impl Into<String>) {
        *self.0.lock().unwrap() = s.into();
    }

    pub fn get(&self) -> String {
        self.0.lock().unwrap().clone()
    }
}

/// Real-time capture: video frames are paced by the recorded audio clock, so the
/// video stays in sync with the WAV even when rendering hiccups (frames are duplicated
/// when rendering falls behind, skipped when it runs ahead).
pub struct Recorder {
    pub dir: PathBuf,
    pub settings: RecordSettings,
    writer: FfmpegWriter,
    wav_tx: Option<Sender<Vec<f32>>>,
    wav_thread: Option<JoinHandle<Result<()>>>,
    readback: Readback,
    sample_rate: u32,
    audio_frames: u64,
    frames_assigned: u64,
    pub duplicated: u64,
    pub skipped: u64,
    session: SessionRecorder,
}

impl Recorder {
    pub fn start(device: &wgpu::Device, settings: RecordSettings, sample_rate: u32, initial: Preset, initial_scene: usize) -> Result<Self> {
        let stamp = timestamp();
        let dir = PathBuf::from("recordings").join(&stamp);
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let codec = if ffmpeg::has_encoder(settings.codec) { settings.codec } else { Codec::H264 };
        let video = dir.join(format!("video.{}", codec.extension()));
        let writer = FfmpegWriter::spawn(&EncodeSpec {
            width: settings.size.0,
            height: settings.size.1,
            fps: settings.fps,
            codec,
            crf: 18,
            output: &video,
            audio: None,
        })?;

        let wav_path = dir.join("audio.wav");
        let spec = hound::WavSpec { channels: 2, sample_rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        let mut wav = hound::WavWriter::create(&wav_path, spec).context("creating audio.wav")?;
        let (wav_tx, wav_rx) = channel::<Vec<f32>>();
        let wav_thread = std::thread::Builder::new().name("wav-writer".into()).spawn(move || -> Result<()> {
            for chunk in wav_rx {
                for s in chunk {
                    wav.write_sample(s)?;
                }
            }
            wav.finalize()?;
            Ok(())
        })?;

        log::info!("recording to {}", dir.display());
        Ok(Self {
            dir,
            settings: RecordSettings { codec, ..settings },
            writer,
            wav_tx: Some(wav_tx),
            wav_thread: Some(wav_thread),
            readback: Readback::new(device, settings.size.0, settings.size.1, 3),
            sample_rate,
            audio_frames: 0,
            frames_assigned: 0,
            duplicated: 0,
            skipped: 0,
            session: SessionRecorder::new(initial, initial_scene, settings.fps, settings.size),
        })
    }

    pub fn push_audio(&mut self, stereo: &[f32]) {
        if stereo.is_empty() {
            return;
        }
        self.audio_frames += stereo.len() as u64 / 2;
        if let Some(tx) = &self.wav_tx {
            let _ = tx.send(stereo.to_vec());
        }
    }

    /// Seconds of audio recorded so far; the master clock for video and session events.
    pub fn audio_time(&self) -> f64 {
        self.audio_frames as f64 / self.sample_rate as f64
    }

    pub fn frames(&self) -> u64 {
        self.frames_assigned
    }

    pub fn session_events(&self) -> usize {
        self.session.event_count()
    }

    pub fn observe(&mut self, state: &Preset, target_scene: usize) {
        let t = self.audio_time();
        self.session.observe(t, state, target_scene);
    }

    /// Records this frame's copy if the audio clock says a video frame is due.
    pub fn capture(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, texture: &wgpu::Texture) -> Result<()> {
        let due = (self.audio_time() * self.settings.fps as f64).floor() as u64 + 1;
        let repeats = due.saturating_sub(self.frames_assigned);
        if repeats == 0 {
            self.skipped += 1;
            return Ok(());
        }
        self.duplicated += repeats - 1;
        self.frames_assigned += repeats;
        let writer = &self.writer;
        self.readback.capture(device, enc, texture, repeats as u32, &mut |d, n| writer.write(d, n))
    }

    pub fn after_submit(&mut self, device: &wgpu::Device) -> Result<()> {
        self.readback.after_submit();
        let writer = &self.writer;
        self.readback.collect(device, &mut |d, n| writer.write(d, n))
    }

    /// Flushes GPU frames, then finishes encoding and muxing on a background thread.
    pub fn stop(mut self, device: &wgpu::Device, status: RecordStatus) -> Result<JoinHandle<()>> {
        let writer = &self.writer;
        self.readback.flush(device, &mut |d, n| writer.write(d, n))?;
        let duration = self.audio_time();
        let session = self.session.finish(duration);
        session.save(&self.dir.join("session.ron"))?;
        drop(self.wav_tx.take());
        let wav_thread = self.wav_thread.take();
        let writer = self.writer;
        let dir = self.dir;
        let codec = self.settings.codec;
        status.set(format!("Finalizing {}…", dir.display()));
        Ok(std::thread::spawn(move || {
            let result = (|| -> Result<PathBuf> {
                let _ = writer.finish()?;
                if let Some(t) = wav_thread {
                    t.join().map_err(|_| anyhow::anyhow!("wav writer panicked"))??;
                }
                let video = dir.join(format!("video.{}", codec.extension()));
                let out = dir.join(format!("performance.{}", codec.extension()));
                ffmpeg::mux(&video, &dir.join("audio.wav"), &out, codec)?;
                let _ = std::fs::remove_file(&video);
                Ok(out)
            })();
            match result {
                Ok(out) => {
                    log::info!("recording saved: {}", out.display());
                    status.set(format!("Saved {} ({duration:.1}s)", out.display()));
                }
                Err(e) => {
                    log::error!("recording failed: {e:#}");
                    status.set(format!("Recording failed: {e:#}"));
                }
            }
        }))
    }
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Days since 1970-01-01 to a (year, month, day) civil date (UTC).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AnalysisSettings, Analyzer, AudioFeatures};
    use crate::engine::Engine;
    use crate::record::session::{Session, SessionPlayer};
    use crate::render::gpu::Gpu;

    #[test]
    fn civil_date_conversion() {
        assert_eq!(super::civil_from_days(0), (1970, 1, 1));
        assert_eq!(super::civil_from_days(20_431), (2025, 12, 9));
    }

    /// Headless real-time recorder path: push audio, capture frames, stop, mux, then replay the session.
    #[test]
    fn records_and_replays_a_short_take() {
        if !ffmpeg::ffmpeg_available() {
            eprintln!("skipping: ffmpeg not on PATH");
            return;
        }
        let Ok(gpu) = Gpu::new(None) else {
            eprintln!("skipping: no GPU available");
            return;
        };
        let size = (320, 180);
        let fps = 30u32;
        let sr = 48_000u32;
        let mut engine = Engine::new(&gpu, size, false).expect("engine");
        engine.transition_settings.on_beat = false;
        engine.transition_settings.duration = 0.0;
        let initial = engine.capture_preset("session", AnalysisSettings::default());
        let settings = RecordSettings { size, fps, codec: Codec::H264 };
        let mut recorder = Recorder::start(&gpu.device, settings, sr, initial, 0).expect("start");
        let mut analyzer = Analyzer::new(sr, AnalysisSettings::default());

        // ~1.0s of silence + a few scene switches, enough for ~30 video frames.
        let chunk = vec![0.0f32; (sr / 10) as usize * 2];
        for i in 0..10 {
            analyzer.push_stereo(&chunk);
            recorder.push_audio(&chunk);
            if i == 3 {
                engine.select_immediate(1);
            }
            if i == 6 {
                engine.select_immediate(2);
            }
            let state = engine.capture_preset("session", analyzer.settings);
            recorder.observe(&state, engine.target_scene());
            let f = *analyzer.features();
            let mut enc = engine.device.create_command_encoder(&Default::default());
            engine.render(&f, 1.0 / fps as f32, &mut enc);
            recorder.capture(&engine.device, &mut enc, &engine.output.texture).expect("capture");
            engine.queue.submit([enc.finish()]);
            recorder.after_submit(&engine.device).expect("after_submit");
        }

        let dir = recorder.dir.clone();
        let status = RecordStatus::default();
        let handle = recorder.stop(&engine.device, status.clone()).expect("stop");
        handle.join().expect("finalize thread panicked");
        let status_text = status.get();
        assert!(status_text.starts_with("Saved "), "status was {status_text}");
        assert!(dir.join("audio.wav").is_file(), "missing audio.wav");
        assert!(dir.join("session.ron").is_file(), "missing session.ron");
        let performance = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("performance.")))
            .expect("missing performance.*");
        assert!(performance.metadata().unwrap().len() > 1_000, "video too small");

        let session = Session::load(&dir.join("session.ron")).expect("load session");
        assert!(session.events.iter().any(|e| matches!(e.event, crate::record::session::SessionEvent::Scene { .. })));
        let mut replay = Engine::new(&gpu, size, false).expect("replay engine");
        replay.apply_preset(&session.initial, true);
        replay.select_immediate(session.initial_scene);
        let mut analysis = session.initial.analysis;
        let mut player = SessionPlayer::new(&session);
        player.apply_until(session.duration, &mut replay, &mut analysis);
        assert_eq!(replay.target_scene(), 2);
        let mut enc = replay.device.create_command_encoder(&Default::default());
        replay.render(&AudioFeatures::default(), 1.0 / fps as f32, &mut enc);
        replay.queue.submit([enc.finish()]);
        replay.device.poll(wgpu::PollType::wait_indefinitely()).ok();

        let _ = std::fs::remove_dir_all(&dir);
    }
}
