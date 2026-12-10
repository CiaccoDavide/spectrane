use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use anyhow::{Context, Result, bail};

#[derive(Clone, Debug)]
pub struct CameraInfo {
    pub index: usize,
    pub name: String,
}

/// Latest camera frame as tightly packed RGBA8.
#[derive(Clone, Default)]
pub struct CameraFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Background AVFoundation/DirectShow capture via nokhwa.
pub struct CameraCapture {
    latest: Arc<Mutex<CameraFrame>>,
    stop: Arc<Mutex<bool>>,
    join: Option<JoinHandle<()>>,
    #[allow(dead_code)]
    pub name: String,
}

pub fn list_cameras() -> Vec<CameraInfo> {
    match nokhwa::query(nokhwa::utils::ApiBackend::Auto) {
        Ok(devices) => devices
            .into_iter()
            .enumerate()
            .map(|(i, d)| CameraInfo {
                index: i,
                name: d.human_name().to_string(),
            })
            .collect(),
        Err(e) => {
            log::warn!("camera query failed: {e}");
            vec![]
        }
    }
}

impl CameraCapture {
    pub fn open(index: usize) -> Result<Self> {
        use nokhwa::pixel_format::RgbFormat;
        use nokhwa::utils::{RequestedFormat, RequestedFormatType};
        use nokhwa::Camera;

        let devices = nokhwa::query(nokhwa::utils::ApiBackend::Auto).context("listing cameras")?;
        let device = devices.get(index).with_context(|| format!("camera index {index} out of range"))?;
        let name = device.human_name().to_string();
        let cam_index = device.index().clone();

        let latest = Arc::new(Mutex::new(CameraFrame::default()));
        let stop = Arc::new(Mutex::new(false));
        let latest_t = latest.clone();
        let stop_t = stop.clone();

        let join = thread::Builder::new()
            .name("spectrane-camera".into())
            .spawn(move || {
                let fmt = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
                let mut cam = match Camera::new(cam_index, fmt) {
                    Ok(c) => c,
                    Err(e) => {
                        log::error!("camera open: {e}");
                        return;
                    }
                };
                if let Err(e) = cam.open_stream() {
                    log::error!("camera stream: {e}");
                    return;
                }
                loop {
                    if stop_t.lock().map(|s| *s).unwrap_or(true) {
                        break;
                    }
                    match cam.frame() {
                        Ok(frame) => {
                            let decoded = match frame.decode_image::<RgbFormat>() {
                                Ok(img) => img,
                                Err(e) => {
                                    log::warn!("camera decode: {e}");
                                    continue;
                                }
                            };
                            let (w, h) = decoded.dimensions();
                            let rgb = decoded.into_raw();
                            let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
                            for chunk in rgb.chunks_exact(3) {
                                rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
                            }
                            if let Ok(mut slot) = latest_t.lock() {
                                *slot = CameraFrame { width: w, height: h, rgba };
                            }
                        }
                        Err(e) => {
                            log::warn!("camera grab: {e}");
                            thread::sleep(std::time::Duration::from_millis(30));
                        }
                    }
                }
                let _ = cam.stop_stream();
            })
            .context("spawning camera thread")?;

        log::info!("camera opened: {name}");
        Ok(Self { latest, stop, join: Some(join), name })
    }

    pub fn latest(&self) -> CameraFrame {
        self.latest.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn stop(mut self) {
        if let Ok(mut s) = self.stop.lock() {
            *s = true;
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for CameraCapture {
    fn drop(&mut self) {
        if let Ok(mut s) = self.stop.lock() {
            *s = true;
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Fallback when nokhwa cannot open — used by wizard to surface errors.
#[allow(dead_code)]
pub fn open_or_explain(index: usize) -> Result<CameraCapture> {
    CameraCapture::open(index).or_else(|e| bail!("camera {index}: {e:#}"))
}
