use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use serde::{Deserialize, Serialize};

/// Which interface channels feed the stereo pair that is analyzed and recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelMode {
    /// Average of every channel, duplicated to both sides.
    MixAll,
    /// One channel (0-based), duplicated to both sides.
    Mono(u16),
    /// Two adjacent channels starting at the given 0-based index.
    Stereo(u16),
}

impl ChannelMode {
    pub fn label(&self) -> String {
        match self {
            ChannelMode::MixAll => "Mix all channels".into(),
            ChannelMode::Mono(c) => format!("Mono: ch {}", c + 1),
            ChannelMode::Stereo(c) => format!("Stereo: ch {}+{}", c + 1, c + 2),
        }
    }

    pub fn all_for(channels: u16) -> Vec<ChannelMode> {
        let mut modes = vec![ChannelMode::MixAll];
        modes.extend((0..channels).map(ChannelMode::Mono));
        modes.extend((0..channels.saturating_sub(1)).step_by(2).map(ChannelMode::Stereo));
        modes
    }
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub channels: u16,
    pub sample_rate: u32,
    pub is_default: bool,
}

pub fn list_input_devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| device_name(&d).ok());
    let Ok(devices) = host.input_devices() else { return vec![] };
    devices
        .filter_map(|d| {
            let name = device_name(&d).ok()?;
            let config = best_config(&d).ok()?;
            Some(DeviceInfo {
                is_default: default_name.as_deref() == Some(name.as_str()),
                name,
                channels: config.channels(),
                sample_rate: config.sample_rate(),
            })
        })
        .collect()
}

fn device_name(device: &cpal::Device) -> Result<String> {
    Ok(device.description()?.name().to_string())
}

/// The default config, widened to the maximum channel count the device offers at the
/// default sample rate so every input of a multichannel interface can be selected.
fn best_config(device: &cpal::Device) -> Result<cpal::SupportedStreamConfig> {
    let default = device.default_input_config()?;
    let rate = default.sample_rate();
    let widest = device
        .supported_input_configs()?
        .filter(|r| r.min_sample_rate() <= rate && rate <= r.max_sample_rate())
        .filter(|r| is_supported_format(r.sample_format()))
        .max_by_key(|r| (r.channels(), r.sample_format() == SampleFormat::F32))
        .and_then(|r| r.try_with_sample_rate(rate));
    Ok(match widest {
        Some(c) if c.channels() >= default.channels() => c,
        _ => default,
    })
}

fn is_supported_format(f: SampleFormat) -> bool {
    matches!(f, SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32 | SampleFormat::U16)
}

/// Lock-free level meter shared with the audio callback.
#[derive(Default)]
pub struct InputStats {
    peak_bits: AtomicU32,
    pub overruns: AtomicU64,
}

impl InputStats {
    /// Returns and resets the peak absolute sample since the last call.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak_bits.swap(0, Ordering::Relaxed))
    }
}

/// A running capture stream. Interleaved stereo `f32` frames arrive through `consumer`.
pub struct AudioInput {
    _stream: cpal::Stream,
    pub consumer: rtrb::Consumer<f32>,
    pub sample_rate: u32,
    pub device_channels: u16,
    pub device_name: String,
    pub channel_mode: ChannelMode,
    pub stats: Arc<InputStats>,
}

impl AudioInput {
    /// Opens `device_query` (case-insensitive substring of the device name) or the default input.
    pub fn open(device_query: Option<&str>, channel_mode: ChannelMode) -> Result<Self> {
        let host = cpal::default_host();
        let device = match device_query {
            Some(q) => {
                let q = q.to_lowercase();
                host.input_devices()?
                    .find(|d| device_name(d).map(|n| n.to_lowercase().contains(&q)).unwrap_or(false))
                    .with_context(|| format!("no input device matching '{q}'"))?
            }
            None => host.default_input_device().context("no default input device")?,
        };
        let device_name = device_name(&device)?;
        let supported = best_config(&device)?;
        let config = supported.config();
        let device_channels = config.channels;
        let channel_mode = clamp_mode(channel_mode, device_channels);

        // ~1 second of stereo headroom; the render loop drains it every frame.
        let (producer, consumer) = rtrb::RingBuffer::<f32>::new(config.sample_rate as usize * 2);
        let stats = Arc::new(InputStats::default());

        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, &config, channel_mode, producer, stats.clone()),
            SampleFormat::I16 => build::<i16>(&device, &config, channel_mode, producer, stats.clone()),
            SampleFormat::I32 => build::<i32>(&device, &config, channel_mode, producer, stats.clone()),
            SampleFormat::U16 => build::<u16>(&device, &config, channel_mode, producer, stats.clone()),
            other => Err(anyhow!("unsupported sample format {other:?}")),
        }?;
        stream.play()?;

        log::info!(
            "audio input: '{device_name}' {} ch @ {} Hz, {:?}, using {}",
            device_channels,
            config.sample_rate,
            supported.sample_format(),
            channel_mode.label()
        );

        Ok(Self {
            _stream: stream,
            consumer,
            sample_rate: config.sample_rate,
            device_channels,
            device_name,
            channel_mode,
            stats,
        })
    }

    /// Moves every pending stereo frame into `out` (interleaved L, R).
    pub fn drain_into(&mut self, out: &mut Vec<f32>) {
        let n = self.consumer.slots() & !1;
        if n == 0 {
            return;
        }
        if let Ok(chunk) = self.consumer.read_chunk(n) {
            let (a, b) = chunk.as_slices();
            out.extend_from_slice(a);
            out.extend_from_slice(b);
            chunk.commit_all();
        }
    }
}

fn clamp_mode(mode: ChannelMode, channels: u16) -> ChannelMode {
    match mode {
        ChannelMode::Mono(c) if c >= channels => ChannelMode::MixAll,
        ChannelMode::Stereo(c) if c + 1 >= channels => {
            if channels >= 2 { ChannelMode::Stereo(0) } else { ChannelMode::MixAll }
        }
        m => m,
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mode: ChannelMode,
    mut producer: rtrb::Producer<f32>,
    stats: Arc<InputStats>,
) -> Result<cpal::Stream>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let inv = 1.0 / channels as f32;
    let stream = device.build_input_stream::<T, _, _>(
        config.clone(),
        move |data: &[T], _| {
            let mut peak = 0.0f32;
            for frame in data.chunks_exact(channels) {
                let (l, r) = match mode {
                    ChannelMode::MixAll => {
                        let m = frame.iter().map(|&s| s.to_sample::<f32>()).sum::<f32>() * inv;
                        (m, m)
                    }
                    ChannelMode::Mono(c) => {
                        let m = frame[c as usize].to_sample::<f32>();
                        (m, m)
                    }
                    ChannelMode::Stereo(c) => (frame[c as usize].to_sample::<f32>(), frame[c as usize + 1].to_sample::<f32>()),
                };
                peak = peak.max(l.abs()).max(r.abs());
                if producer.slots() >= 2 {
                    let _ = producer.push(l);
                    let _ = producer.push(r);
                } else {
                    stats.overruns.fetch_add(1, Ordering::Relaxed);
                }
            }
            let prev = f32::from_bits(stats.peak_bits.load(Ordering::Relaxed));
            if peak > prev {
                stats.peak_bits.store(peak.to_bits(), Ordering::Relaxed);
            }
        },
        |err| log::error!("audio stream error: {err}"),
        None,
    )?;
    Ok(stream)
}
