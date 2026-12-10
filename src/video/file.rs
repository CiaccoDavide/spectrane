use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::record::ffmpeg::ffmpeg_available;

/// Streams RGBA frames from a video file via ffmpeg, paced by caller timestamps.
pub struct VideoFileDecoder {
    #[allow(dead_code)]
    path: PathBuf,
    width: u32,
    height: u32,
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    frame_bytes: usize,
    pub eof: bool,
}

impl VideoFileDecoder {
    pub fn open(path: &Path, width: u32, height: u32) -> Result<Self> {
        if !ffmpeg_available() {
            bail!("ffmpeg not found on PATH");
        }
        let (width, height) = (width.max(16), height.max(16));
        let mut child = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                &path.to_string_lossy(),
                "-an",
                "-vf",
                &format!("scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("spawning ffmpeg video decoder")?;
        let stdout = child.stdout.take().context("ffmpeg stdout")?;
        Ok(Self {
            path: path.to_path_buf(),
            width,
            height,
            child: Some(child),
            stdout: Some(stdout),
            frame_bytes: (width * height * 4) as usize,
            eof: false,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Reads the next decoded frame. Returns `None` on EOF.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>> {
        if self.eof {
            return Ok(None);
        }
        let Some(stdout) = self.stdout.as_mut() else {
            self.eof = true;
            return Ok(None);
        };
        let mut buf = vec![0u8; self.frame_bytes];
        let mut read = 0;
        while read < self.frame_bytes {
            match stdout.read(&mut buf[read..]) {
                Ok(0) => {
                    self.eof = true;
                    return Ok(if read == 0 { None } else { Some(buf) });
                }
                Ok(n) => read += n,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Some(buf))
    }

    /// Drop frames until roughly `frame_index` (0-based), then return that frame.
    /// For live Studio we usually call `next_frame` once per output frame instead.
    pub fn frame_at_index(&mut self, index: u64, current: &mut u64) -> Result<Option<Vec<u8>>> {
        while *current < index {
            match self.next_frame()? {
                Some(_) => *current += 1,
                None => return Ok(None),
            }
        }
        if *current == index {
            let f = self.next_frame()?;
            if f.is_some() {
                *current += 1;
            }
            return Ok(f);
        }
        Ok(None)
    }

    #[allow(dead_code)]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for VideoFileDecoder {
    fn drop(&mut self) {
        self.stdout.take();
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
