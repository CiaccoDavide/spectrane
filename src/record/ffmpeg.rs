use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::JoinHandle;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
pub enum Codec {
    /// libx264, CRF quality. Best for YouTube uploads.
    H264,
    /// libx265, CRF quality, smaller files.
    Hevc,
    /// ProRes 422 HQ in .mov, for editing.
    Prores,
    /// Apple VideoToolbox hardware H.264, fast enough for real-time capture.
    H264Hw,
    /// Apple VideoToolbox hardware HEVC.
    HevcHw,
}

impl Codec {
    pub const ALL: [Codec; 5] = [Codec::H264Hw, Codec::HevcHw, Codec::H264, Codec::Hevc, Codec::Prores];

    pub fn label(&self) -> &'static str {
        match self {
            Codec::H264 => "H.264 (x264)",
            Codec::Hevc => "HEVC (x265)",
            Codec::Prores => "ProRes 422 HQ",
            Codec::H264Hw => "H.264 (hardware)",
            Codec::HevcHw => "HEVC (hardware)",
        }
    }

    pub fn extension(&self) -> &'static str {
        if *self == Codec::Prores { "mov" } else { "mp4" }
    }

    fn encoder(&self) -> &'static str {
        match self {
            Codec::H264 => "libx264",
            Codec::Hevc => "libx265",
            Codec::Prores => "prores_ks",
            Codec::H264Hw => "h264_videotoolbox",
            Codec::HevcHw => "hevc_videotoolbox",
        }
    }

    fn video_args(&self, width: u32, height: u32, fps: u32, crf: u32) -> Vec<String> {
        let bitrate = format!("{}k", (width as u64 * height as u64 * fps as u64 * 18 / 100 / 1000).max(4000));
        let mut a: Vec<String> = vec!["-c:v".into(), self.encoder().into()];
        let extra: Vec<String> = match self {
            Codec::H264 => vec!["-preset", "slow", "-crf", &crf.to_string(), "-pix_fmt", "yuv420p"].into_iter().map(String::from).collect(),
            Codec::Hevc => vec!["-preset", "medium", "-crf", &crf.to_string(), "-pix_fmt", "yuv420p", "-tag:v", "hvc1"].into_iter().map(String::from).collect(),
            Codec::Prores => vec!["-profile:v", "3", "-pix_fmt", "yuv422p10le"].into_iter().map(String::from).collect(),
            Codec::H264Hw => vec!["-b:v", &bitrate, "-pix_fmt", "yuv420p"].into_iter().map(String::from).collect(),
            Codec::HevcHw => vec!["-b:v", &bitrate, "-pix_fmt", "yuv420p", "-tag:v", "hvc1"].into_iter().map(String::from).collect(),
        };
        a.extend(extra);
        // RGB to YUV with the BT.709 matrix, tagged so players and YouTube decode colors correctly.
        let vf = if *self == Codec::Prores { "scale=out_color_matrix=bt709" } else { "scale=out_color_matrix=bt709:out_range=tv" };
        a.extend(["-vf", vf, "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"].map(String::from));
        a
    }

    fn audio_args(&self) -> Vec<String> {
        match self {
            Codec::Prores => vec!["-c:a".into(), "pcm_s24le".into()],
            _ => vec!["-c:a".into(), "aac".into(), "-b:a".into(), "320k".into()],
        }
    }
}

pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

pub fn has_encoder(codec: Codec) -> bool {
    Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(codec.encoder()))
        .unwrap_or(false)
}

/// Audio to mux into the video while encoding.
pub struct AudioInput<'a> {
    pub path: &'a Path,
    pub start: f64,
    pub duration: Option<f64>,
}

pub struct EncodeSpec<'a> {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: Codec,
    pub crf: u32,
    pub output: &'a Path,
    pub audio: Option<AudioInput<'a>>,
}

fn encode_args(spec: &EncodeSpec) -> Vec<String> {
    let mut a: Vec<String> = ["-hide_banner", "-loglevel", "warning", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"].map(String::from).to_vec();
    a.extend(["-s".into(), format!("{}x{}", spec.width, spec.height), "-framerate".into(), spec.fps.to_string(), "-i".into(), "-".into()]);
    if let Some(audio) = &spec.audio {
        if audio.start > 0.0 {
            a.extend(["-ss".into(), format!("{:.6}", audio.start)]);
        }
        if let Some(d) = audio.duration {
            a.extend(["-t".into(), format!("{d:.6}")]);
        }
        a.extend(["-i".into(), audio.path.display().to_string()]);
        a.extend(["-map", "0:v", "-map", "1:a"].map(String::from));
    }
    a.extend(spec.codec.video_args(spec.width, spec.height, spec.fps, spec.crf));
    if spec.audio.is_some() {
        a.extend(spec.codec.audio_args());
        a.push("-shortest".into());
    }
    if spec.codec.extension() == "mp4" {
        a.extend(["-movflags", "+faststart"].map(String::from));
    }
    a.push(spec.output.display().to_string());
    a
}

/// Streams raw RGBA frames into an ffmpeg subprocess from a dedicated writer thread.
/// The bounded channel gives backpressure when the encoder falls behind.
pub struct FfmpegWriter {
    tx: Option<SyncSender<(Arc<Vec<u8>>, u32)>>,
    thread: Option<JoinHandle<Result<()>>>,
    child: Option<Child>,
    frames: Arc<AtomicU64>,
    log_path: PathBuf,
}

impl FfmpegWriter {
    pub fn spawn(spec: &EncodeSpec) -> Result<Self> {
        if !ffmpeg_available() {
            bail!("ffmpeg not found on PATH (install with `brew install ffmpeg`)");
        }
        let args = encode_args(spec);
        log::info!("ffmpeg {}", args.join(" "));
        let log_path = spec.output.with_extension("ffmpeg.log");
        let log_file = std::fs::File::create(&log_path).context("creating ffmpeg log")?;
        let mut child = Command::new("ffmpeg")
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::from(log_file))
            .spawn()
            .context("starting ffmpeg")?;
        let mut stdin = child.stdin.take().context("ffmpeg stdin")?;
        let (tx, rx) = sync_channel::<(Arc<Vec<u8>>, u32)>(6);
        let frames = Arc::new(AtomicU64::new(0));
        let counter = frames.clone();
        let thread = std::thread::Builder::new().name("ffmpeg-writer".into()).spawn(move || -> Result<()> {
            for (frame, repeats) in rx {
                for _ in 0..repeats {
                    stdin.write_all(&frame).context("writing frame to ffmpeg")?;
                    counter.fetch_add(1, Ordering::Relaxed);
                }
            }
            stdin.flush()?;
            Ok(())
        })?;
        Ok(Self { tx: Some(tx), thread: Some(thread), child: Some(child), frames, log_path })
    }

    pub fn write(&self, frame: &[u8], repeats: u32) -> Result<()> {
        if repeats == 0 {
            return Ok(());
        }
        let tx = self.tx.as_ref().context("writer closed")?;
        tx.send((Arc::new(frame.to_vec()), repeats)).map_err(|_| anyhow::anyhow!("ffmpeg writer stopped; see {}", self.log_path.display()))
    }

    /// Closes stdin and waits for ffmpeg to finish encoding. Returns the number of frames written.
    pub fn finish(mut self) -> Result<u64> {
        drop(self.tx.take());
        if let Some(t) = self.thread.take() {
            t.join().map_err(|_| anyhow::anyhow!("ffmpeg writer panicked"))??;
        }
        if let Some(mut child) = self.child.take() {
            let status = child.wait()?;
            if !status.success() {
                let log = std::fs::read_to_string(&self.log_path).unwrap_or_default();
                bail!("ffmpeg exited with {status}: {}", log.trim());
            }
        }
        // Drop the log on success even when ffmpeg wrote informational stderr (e.g. channel layout guesses).
        let _ = std::fs::remove_file(&self.log_path);
        Ok(self.frames.load(Ordering::Relaxed))
    }
}

impl Drop for FfmpegWriter {
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        if let Some(mut c) = self.child.take() {
            let _ = c.wait();
        }
    }
}

/// Muxes a silent video with a WAV into the final file, re-encoding audio only.
pub fn mux(video: &Path, audio: &Path, output: &Path, codec: Codec) -> Result<()> {
    let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y", "-i"].map(String::from).to_vec();
    args.push(video.display().to_string());
    args.push("-i".into());
    args.push(audio.display().to_string());
    args.extend(["-map", "0:v", "-map", "1:a", "-c:v", "copy"].map(String::from));
    args.extend(codec.audio_args());
    args.push("-shortest".into());
    if codec.extension() == "mp4" {
        args.extend(["-movflags", "+faststart"].map(String::from));
    }
    args.push(output.display().to_string());
    let out = Command::new("ffmpeg").args(&args).output().context("running ffmpeg mux")?;
    if !out.status.success() {
        bail!("ffmpeg mux failed: {}", String::from_utf8_lossy(&out.stderr));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_args_map_audio_and_set_size() {
        let out = PathBuf::from("/tmp/x.mp4");
        let wav = PathBuf::from("/tmp/a.wav");
        let spec = EncodeSpec {
            width: 1920,
            height: 1080,
            fps: 60,
            codec: Codec::H264,
            crf: 16,
            output: &out,
            audio: Some(AudioInput { path: &wav, start: 1.5, duration: Some(10.0) }),
        };
        let a = encode_args(&spec).join(" ");
        assert!(a.contains("-s 1920x1080 -framerate 60 -i -"));
        assert!(a.contains("-ss 1.500000 -t 10.000000 -i /tmp/a.wav -map 0:v -map 1:a"));
        assert!(a.contains("-c:v libx264") && a.contains("-crf 16") && a.ends_with("/tmp/x.mp4"));
    }
}
