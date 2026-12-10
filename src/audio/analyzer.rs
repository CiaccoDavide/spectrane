use std::collections::VecDeque;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use serde::{Deserialize, Serialize};

use super::features::{AudioFeatures, CHROMA_BINS, NUM_BANDS, SPECTRUM_BINS, WAVE_LEN};

pub const FFT_SIZE: usize = 2048;
/// Analysis hop in samples. The analyzer advances on audio time, never on frame time,
/// which is what makes live and offline renders produce identical features.
pub const HOP_SIZE: usize = 512;

const MIN_FREQ: f32 = 30.0;
const MAX_FREQ: f32 = 16_000.0;
const TEMPO_HISTORY_SECS: f32 = 6.0;
const MIN_BPM: f32 = 70.0;
const MAX_BPM: f32 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalysisSettings {
    /// Input gain applied before analysis.
    pub gain_db: f32,
    /// Envelope attack time for bands and scalar features.
    pub attack_ms: f32,
    /// Envelope release time for bands and scalar features.
    pub release_ms: f32,
    /// Dynamic range mapped to 0..1 below the tracked peak.
    pub range_db: f32,
    /// Adaptive normalization: track recent peaks so quiet and loud material both use the full range.
    pub agc: bool,
    /// Spectral tilt compensation in dB per octave around 1 kHz, so highs are visible.
    pub tilt_db_per_octave: f32,
    /// 0..1, higher fires more onsets.
    pub onset_sensitivity: f32,
    /// Absolute RMS dB at/below which presence is 0 (scene goes dark/empty).
    pub silence_db: f32,
    /// Soft knee width in dB above `silence_db` where presence rises 0→1.
    pub presence_knee_db: f32,
    /// Presence envelope attack (ms). Fast so sound snaps the scene awake.
    pub presence_attack_ms: f32,
    /// Presence envelope release (ms). Slower so dropouts fade intentionally.
    pub presence_release_ms: f32,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            attack_ms: 8.0,
            release_ms: 160.0,
            range_db: 42.0,
            agc: true,
            tilt_db_per_octave: 3.0,
            onset_sensitivity: 0.5,
            silence_db: -45.0,
            presence_knee_db: 12.0,
            presence_attack_ms: 25.0,
            presence_release_ms: 450.0,
        }
    }
}

/// Hermite smoothstep used for the absolute-level presence gate.
pub fn presence_from_level(level_db: f32, silence_db: f32, knee_db: f32) -> f32 {
    let knee = knee_db.max(0.5);
    let t = ((level_db - silence_db) / knee).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Tracks the recent peak level in dB and maps a level into 0..1 below it.
#[derive(Clone, Copy)]
struct Agc {
    peak_db: f32,
}

impl Agc {
    const FLOOR_DB: f32 = -58.0;
    const DECAY_DB_PER_SEC: f32 = 3.5;

    fn new() -> Self {
        Self { peak_db: Self::FLOOR_DB }
    }

    fn map(&mut self, db: f32, dt: f32, s: &AnalysisSettings) -> f32 {
        let top = if s.agc {
            self.peak_db = (self.peak_db - Self::DECAY_DB_PER_SEC * dt).max(db).max(Self::FLOOR_DB);
            self.peak_db
        } else {
            -6.0
        };
        ((db - (top - s.range_db)) / s.range_db).clamp(0.0, 1.0)
    }
}

fn one_pole(current: f32, target: f32, dt: f32, attack_s: f32, release_s: f32) -> f32 {
    let tau = if target > current { attack_s } else { release_s };
    let a = 1.0 - (-dt / tau.max(1e-4)).exp();
    current + (target - current) * a
}

fn decay(value: f32, dt: f32, tau: f32) -> f32 {
    value * (-dt / tau).exp()
}

fn to_db(amplitude: f32) -> f32 {
    20.0 * (amplitude + 1e-9).log10()
}

/// A frequency range expressed in fractional FFT bins.
#[derive(Clone, Copy)]
struct BandDef {
    lo: f32,
    hi: f32,
    center_hz: f32,
}

fn log_bands(count: usize, bin_hz: f32, max_freq: f32) -> Vec<BandDef> {
    let ratio = (max_freq / MIN_FREQ).powf(1.0 / count as f32);
    (0..count)
        .map(|i| {
            let f_lo = MIN_FREQ * ratio.powi(i as i32);
            let f_hi = f_lo * ratio;
            BandDef { lo: f_lo / bin_hz, hi: f_hi / bin_hz, center_hz: (f_lo * f_hi).sqrt() }
        })
        .collect()
}

/// RMS magnitude across a fractional bin range; narrow ranges interpolate at the center.
fn band_amplitude(mags: &[f32], band: &BandDef) -> f32 {
    let last = mags.len() - 1;
    if band.hi - band.lo < 1.0 {
        let c = ((band.lo + band.hi) * 0.5).min(last as f32);
        let i = c.floor() as usize;
        let j = (i + 1).min(last);
        let f = c - i as f32;
        return mags[i] * (1.0 - f) + mags[j] * f;
    }
    let a = (band.lo.ceil() as usize).min(last);
    let b = (band.hi.floor() as usize).clamp(a, last);
    let sum: f32 = mags[a..=b].iter().map(|m| m * m).sum();
    (sum / (b - a + 1) as f32).sqrt()
}

pub struct Analyzer {
    pub settings: AnalysisSettings,
    sample_rate: f32,
    hop_dt: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    amplitude_norm: f32,
    ring: Vec<f32>,
    ring_pos: usize,
    pending: usize,
    fft_in: Vec<f32>,
    fft_out: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    mags: Vec<f32>,
    prev_log: Vec<f32>,
    band_defs: Vec<BandDef>,
    spec_defs: Vec<BandDef>,
    bass_range: BandDef,
    mid_range: BandDef,
    high_range: BandDef,
    spectrum_agc: Agc,
    rms_agc: Agc,
    bass_agc: Agc,
    mid_agc: Agc,
    high_agc: Agc,
    flux_peak: f32,
    flux_hist: VecDeque<f32>,
    last_onset: f64,
    odf: VecDeque<f32>,
    hops_since_tempo: usize,
    tempo_candidate: f32,
    tempo_candidate_hits: u32,
    samples_seen: u64,
    prev_half_phase: f32,
    prev_eighth_phase: f32,
    prev_rms_lin: f32,
    chroma_smooth: [f32; CHROMA_BINS],
    features: AudioFeatures,
}

impl Analyzer {
    pub fn new(sample_rate: u32, settings: AnalysisSettings) -> Self {
        let sr = sample_rate as f32;
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        let amplitude_norm = 2.0 / window.iter().sum::<f32>();
        let bin_hz = sr / FFT_SIZE as f32;
        let max_freq = MAX_FREQ.min(sr * 0.45);
        let range = |lo: f32, hi: f32| BandDef { lo: lo / bin_hz, hi: hi.min(max_freq) / bin_hz, center_hz: (lo * hi).sqrt() };
        let hop_rate = sr / HOP_SIZE as f32;
        Self {
            settings,
            sample_rate: sr,
            hop_dt: HOP_SIZE as f32 / sr,
            fft_in: fft.make_input_vec(),
            fft_out: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            window,
            amplitude_norm,
            ring: vec![0.0; FFT_SIZE],
            ring_pos: 0,
            pending: 0,
            mags: vec![0.0; FFT_SIZE / 2 + 1],
            prev_log: vec![0.0; FFT_SIZE / 2 + 1],
            band_defs: log_bands(NUM_BANDS, bin_hz, max_freq),
            spec_defs: log_bands(SPECTRUM_BINS, bin_hz, max_freq),
            bass_range: range(30.0, 160.0),
            mid_range: range(160.0, 2_000.0),
            high_range: range(2_000.0, 14_000.0),
            spectrum_agc: Agc::new(),
            rms_agc: Agc::new(),
            bass_agc: Agc::new(),
            mid_agc: Agc::new(),
            high_agc: Agc::new(),
            flux_peak: 1e-3,
            flux_hist: VecDeque::new(),
            last_onset: -1.0,
            odf: VecDeque::with_capacity((TEMPO_HISTORY_SECS * hop_rate) as usize + 1),
            hops_since_tempo: 0,
            tempo_candidate: 120.0,
            tempo_candidate_hits: 0,
            samples_seen: 0,
            prev_half_phase: 0.0,
            prev_eighth_phase: 0.0,
            prev_rms_lin: 0.0,
            chroma_smooth: [0.0; CHROMA_BINS],
            features: AudioFeatures::default(),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate as u32
    }

    pub fn features(&self) -> &AudioFeatures {
        &self.features
    }

    pub fn samples_seen(&self) -> u64 {
        self.samples_seen
    }

    /// Feeds interleaved stereo samples.
    pub fn push_stereo(&mut self, interleaved: &[f32]) {
        for pair in interleaved.chunks_exact(2) {
            self.push_sample((pair[0] + pair[1]) * 0.5);
        }
    }

    /// Feeds mono samples. Used by unit tests and available for mono-only sources.
    #[allow(dead_code)]
    pub fn push_mono(&mut self, samples: &[f32]) {
        for &s in samples {
            self.push_sample(s);
        }
    }

    fn push_sample(&mut self, s: f32) {
        self.ring[self.ring_pos] = s;
        self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
        self.pending += 1;
        self.samples_seen += 1;
        if self.pending >= HOP_SIZE {
            self.pending = 0;
            self.analyze_hop();
        }
    }

    fn analyze_hop(&mut self) {
        let dt = self.hop_dt;
        let s = self.settings;
        let gain = 10f32.powf(s.gain_db / 20.0);
        let attack = s.attack_ms / 1000.0;
        let release = s.release_ms / 1000.0;
        let f = &mut self.features;
        f.time = self.samples_seen as f64 / self.sample_rate as f64;

        // Windowed copy of the latest FFT_SIZE samples, oldest first.
        let mut sum_sq = 0.0;
        let mut peak = 0.0f32;
        for i in 0..FFT_SIZE {
            let x = self.ring[(self.ring_pos + i) % FFT_SIZE] * gain;
            self.fft_in[i] = x * self.window[i];
            if i >= FFT_SIZE - HOP_SIZE * 2 {
                sum_sq += x * x;
                peak = peak.max(x.abs());
            }
        }
        f.peak = peak;
        let rms_db = to_db((sum_sq / (HOP_SIZE * 2) as f32).sqrt());
        f.level_db = rms_db;
        let presence_target = presence_from_level(rms_db, s.silence_db, s.presence_knee_db);
        f.presence = one_pole(
            f.presence,
            presence_target,
            dt,
            s.presence_attack_ms / 1000.0,
            s.presence_release_ms / 1000.0,
        );

        // Waveform: the most recent 1024 samples, decimated.
        let wave_scale = 10f32.powf(-self.rms_agc.peak_db / 20.0) * 0.35;
        let start = FFT_SIZE - 1024;
        for (i, w) in f.wave.iter_mut().enumerate() {
            let x = self.ring[(self.ring_pos + start + i * (1024 / WAVE_LEN)) % FFT_SIZE] * gain;
            *w = (x * wave_scale).clamp(-1.0, 1.0);
        }

        if self.fft.process_with_scratch(&mut self.fft_in, &mut self.fft_out, &mut self.scratch).is_err() {
            return;
        }
        for (m, c) in self.mags.iter_mut().zip(&self.fft_out) {
            *m = c.norm() * self.amplitude_norm;
        }

        let tilt = |hz: f32| s.tilt_db_per_octave * (hz / 1000.0).log2();

        // Bands and spectrum share one AGC so the spectral shape is preserved.
        let mut band_db = [0.0f32; NUM_BANDS];
        let mut loudest = f32::MIN;
        for (db, def) in band_db.iter_mut().zip(&self.band_defs) {
            *db = to_db(band_amplitude(&self.mags, def)) + tilt(def.center_hz);
            loudest = loudest.max(*db);
        }
        let mut spec_db = [0.0f32; SPECTRUM_BINS];
        for (db, def) in spec_db.iter_mut().zip(&self.spec_defs) {
            *db = to_db(band_amplitude(&self.mags, def)) + tilt(def.center_hz);
        }
        let agc_top = {
            self.spectrum_agc.map(loudest, dt, &s);
            self.spectrum_agc
        };
        let map_shared = |db: f32| {
            let top = if s.agc { agc_top.peak_db } else { -6.0 };
            ((db - (top - s.range_db)) / s.range_db).clamp(0.0, 1.0)
        };
        for (v, db) in f.bands.iter_mut().zip(band_db) {
            *v = one_pole(*v, map_shared(db), dt, attack, release);
        }
        for (v, db) in f.spectrum.iter_mut().zip(spec_db) {
            *v = one_pole(*v, map_shared(db), dt, 0.004, 0.08);
        }

        // Scalar energies, each with its own AGC so they all swing through the full range.
        let rms = self.rms_agc.map(rms_db, dt, &s);
        let bass = self.bass_agc.map(to_db(band_amplitude(&self.mags, &self.bass_range)), dt, &s);
        let mid = self.mid_agc.map(to_db(band_amplitude(&self.mags, &self.mid_range)) + tilt(self.mid_range.center_hz), dt, &s);
        let high = self.high_agc.map(to_db(band_amplitude(&self.mags, &self.high_range)) + tilt(self.high_range.center_hz), dt, &s);
        f.rms = one_pole(f.rms, rms, dt, attack, release);
        f.bass = one_pole(f.bass, bass * bass, dt, attack, release);
        f.mid = one_pole(f.mid, mid * mid, dt, attack, release);
        f.high = one_pole(f.high, high * high, dt, attack, release);

        // Spectral centroid on a log-frequency scale.
        let bin_hz = self.sample_rate / FFT_SIZE as f32;
        let (mut num, mut den) = (0.0, 0.0);
        for (k, &m) in self.mags.iter().enumerate().skip(2) {
            let hz = k as f32 * bin_hz;
            if hz > 12_000.0 {
                break;
            }
            num += hz * m;
            den += m;
        }
        if den > 1e-6 {
            let c = num / den;
            let norm = ((c.max(1.0).log2() - 200f32.log2()) / (6000f32.log2() - 200f32.log2())).clamp(0.0, 1.0);
            f.centroid = one_pole(f.centroid, norm, dt, 0.08, 0.25);
        }

        // Spectral flux on log-compressed magnitudes.
        let mut flux = 0.0;
        for (prev, &m) in self.prev_log.iter_mut().zip(&self.mags) {
            let l = (1.0 + 1000.0 * m * gain.max(1e-3)).ln();
            flux += (l - *prev).max(0.0);
            *prev = l;
        }
        flux /= self.mags.len() as f32;
        self.flux_peak = (self.flux_peak * (-dt / 4.0).exp()).max(flux).max(1e-3);
        let flux_norm = (flux / self.flux_peak).clamp(0.0, 1.0);
        f.flux = one_pole(f.flux, flux_norm, dt, 0.005, 0.1);

        // Onsets: flux against an adaptive threshold over the last ~0.35 s.
        let hist_len = (0.35 / dt) as usize;
        let mean = if self.flux_hist.is_empty() { 0.0 } else { self.flux_hist.iter().sum::<f32>() / self.flux_hist.len() as f32 };
        let k = 1.0 + (1.0 - s.onset_sensitivity.clamp(0.0, 1.0)) * 1.2;
        let threshold = mean * k + 0.06;
        f.onset = decay(f.onset, dt, 0.12);
        if flux_norm > threshold && f.time - self.last_onset > 0.09 && rms > 0.05 {
            f.onset = 1.0;
            f.onset_count += 1;
            self.last_onset = f.time;
            self.nudge_phase(flux_norm);
        }
        self.flux_hist.push_back(flux_norm);
        while self.flux_hist.len() > hist_len {
            self.flux_hist.pop_front();
        }

        // Tempo: autocorrelation of the onset detection function.
        let odf_len = (TEMPO_HISTORY_SECS / dt) as usize;
        self.odf.push_back((flux_norm - mean).max(0.0));
        while self.odf.len() > odf_len {
            self.odf.pop_front();
        }
        self.hops_since_tempo += 1;
        if self.hops_since_tempo as f32 * dt >= 0.5 && self.odf.len() >= odf_len / 2 {
            self.hops_since_tempo = 0;
            self.estimate_tempo();
        }

        // Beat oscillator + subdivisions.
        {
            let prev_half = self.prev_half_phase;
            let prev_eighth = self.prev_eighth_phase;
            let f = &mut self.features;
            f.beat = decay(f.beat, dt, 0.15);
            f.half_beat = decay(f.half_beat, dt, 0.1);
            f.eighth_beat = decay(f.eighth_beat, dt, 0.07);
            f.beat_phase += dt * f.bpm / 60.0;
            if f.beat_phase >= 1.0 {
                f.beat_phase -= 1.0;
                if f.beat_confidence > 0.08 && f.rms > 0.08 {
                    f.beat = 1.0;
                    f.beat_count += 1;
                }
            }
            f.half_phase = (f.beat_phase * 2.0).fract();
            f.eighth_phase = (f.beat_phase * 4.0).fract();
            let gated = f.beat_confidence > 0.08 && f.rms > 0.08;
            if gated && f.half_phase < prev_half {
                f.half_beat = 1.0;
            }
            if gated && f.eighth_phase < prev_eighth {
                f.eighth_beat = 1.0;
            }
            let half = f.half_phase;
            let eighth = f.eighth_phase;
            drop(f);
            self.prev_half_phase = half;
            self.prev_eighth_phase = eighth;
        }

        // Transient vs sustain.
        {
            let rms_lin = (sum_sq / (HOP_SIZE * 2) as f32).sqrt();
            let rise = (rms_lin - self.prev_rms_lin).max(0.0);
            self.prev_rms_lin = rms_lin;
            let transient_raw = (flux_norm * 0.65 + (rise * 8.0).clamp(0.0, 1.0) * 0.55).clamp(0.0, 1.0);
            let f = &mut self.features;
            f.transient = one_pole(f.transient, transient_raw, dt, 0.008, 0.12);
            let sustain_raw = (f.rms * (1.0 - flux_norm).max(0.0)).clamp(0.0, 1.0);
            f.sustain = one_pole(f.sustain, sustain_raw, dt, 0.08, 0.35);
        }

        // Spectral flatness (geometric / arithmetic mean of positive magnitudes).
        {
            let mut log_sum = 0.0f32;
            let mut arith = 0.0f32;
            let mut n = 0u32;
            let bin_hz = self.sample_rate / FFT_SIZE as f32;
            for (k, &m) in self.mags.iter().enumerate().skip(2) {
                let hz = k as f32 * bin_hz;
                if hz < 80.0 || hz > 8_000.0 {
                    continue;
                }
                let mm = m.max(1e-9);
                log_sum += mm.ln();
                arith += mm;
                n += 1;
            }
            if n > 0 {
                let geo = (log_sum / n as f32).exp();
                let flat = (geo / (arith / n as f32 + 1e-9)).clamp(0.0, 1.0);
                let f = &mut self.features;
                f.flatness = one_pole(f.flatness, flat, dt, 0.05, 0.2);
            }
        }

        // Chroma / key from FFT magnitudes.
        {
            let bin_hz = self.sample_rate / FFT_SIZE as f32;
            let mut raw = [0.0f32; CHROMA_BINS];
            for (k, &m) in self.mags.iter().enumerate().skip(2) {
                let hz = k as f32 * bin_hz;
                if hz < 55.0 || hz > 5_000.0 {
                    continue;
                }
                let midi = 69.0 + 12.0 * (hz / 440.0).log2();
                let pc = midi.rem_euclid(12.0) as usize;
                raw[pc] += m * m;
            }
            let peak = raw.iter().copied().fold(1e-9f32, f32::max);
            for i in 0..CHROMA_BINS {
                let target = (raw[i] / peak).sqrt().clamp(0.0, 1.0);
                self.chroma_smooth[i] = one_pole(self.chroma_smooth[i], target, dt, 0.04, 0.18);
            }
            let chroma = self.chroma_smooth;
            let (best_i, _) = chroma.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap_or((0, &0.0));
            let key_target = best_i as f32 / 12.0;
            let f = &mut self.features;
            f.chroma = chroma;
            f.key = one_pole(f.key, key_target, dt, 0.12, 0.25);
        }

        // YIN pitch on the latest analysis window (unwindowed ring).
        {
            let (f0, voiced) = yin_pitch(&self.ring, self.ring_pos, self.sample_rate, gain);
            let f = &mut self.features;
            f.voiced = one_pole(f.voiced, voiced, dt, 0.04, 0.15);
            if voiced > 0.35 {
                f.f0_hz = one_pole(f.f0_hz.max(f0 * 0.5), f0, dt, 0.03, 0.12);
            } else {
                f.f0_hz = decay(f.f0_hz, dt, 0.25);
            }
            if f.f0_hz > 1.0 {
                let norm = ((f.f0_hz.max(1.0).log2() - 40f32.log2()) / (800f32.log2() - 40f32.log2())).clamp(0.0, 1.0);
                f.f0_norm = one_pole(f.f0_norm, norm, dt, 0.04, 0.15);
            } else {
                f.f0_norm = decay(f.f0_norm, dt, 0.2);
            }
        }
    }

    /// Phase-locks the beat oscillator to onsets that land near a predicted beat.
    fn nudge_phase(&mut self, strength: f32) {
        let f = &mut self.features;
        let err = if f.beat_phase > 0.5 { f.beat_phase - 1.0 } else { f.beat_phase };
        if err.abs() < 0.25 {
            let weight = 0.25 * strength * (0.4 + f.bass);
            f.beat_phase = (f.beat_phase - err * weight.min(0.6)).rem_euclid(1.0);
        }
    }

    fn estimate_tempo(&mut self) {
        let hop_rate = 1.0 / self.hop_dt;
        let odf: Vec<f32> = self.odf.iter().copied().collect();
        let n = odf.len();
        let energy: f32 = odf.iter().map(|x| x * x).sum::<f32>() / n as f32;
        if energy < 1e-6 {
            return;
        }
        let min_lag = (60.0 * hop_rate / MAX_BPM).floor() as usize;
        let max_lag = ((60.0 * hop_rate / MIN_BPM).ceil() as usize).min(n / 2);
        let ac = |lag: usize| -> f32 {
            if lag >= n {
                return 0.0;
            }
            let mut s = 0.0;
            for i in 0..n - lag {
                s += odf[i] * odf[i + lag];
            }
            s / (n - lag) as f32
        };
        let mut scores = Vec::with_capacity(max_lag + 2);
        for lag in 0..=max_lag + 1 {
            if lag < min_lag {
                scores.push(0.0);
                continue;
            }
            let bpm = 60.0 * hop_rate / lag as f32;
            let prior = (-0.5 * ((bpm / 120.0).log2() / 0.9).powi(2)).exp();
            scores.push((ac(lag) + 0.5 * ac(lag * 2)) * prior);
        }
        let (best, &best_score) = scores
            .iter()
            .enumerate()
            .skip(min_lag)
            .take(max_lag - min_lag + 1)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((min_lag, &0.0));
        if best_score <= 0.0 {
            return;
        }
        // Parabolic interpolation around the best lag.
        let (a, b, c) = (scores[best - 1], scores[best], scores[best + 1]);
        let denom = a - 2.0 * b + c;
        let offset = if denom.abs() > 1e-9 { (0.5 * (a - c) / denom).clamp(-0.5, 0.5) } else { 0.0 };
        let estimate = 60.0 * hop_rate / (best as f32 + offset);
        let confidence = (best_score / (energy * 1.5)).clamp(0.0, 1.0);

        let f = &mut self.features;
        f.beat_confidence = f.beat_confidence * 0.7 + confidence * 0.3;
        if (estimate - f.bpm).abs() / f.bpm < 0.05 {
            f.bpm += (estimate - f.bpm) * 0.3;
            self.tempo_candidate_hits = 0;
        } else if (estimate - self.tempo_candidate).abs() / self.tempo_candidate < 0.05 {
            self.tempo_candidate_hits += 1;
            if self.tempo_candidate_hits >= 3 {
                f.bpm = estimate;
                self.tempo_candidate_hits = 0;
            }
        } else {
            self.tempo_candidate = estimate;
            self.tempo_candidate_hits = 1;
        }
    }
}

/// YIN fundamental-frequency estimate on a ring buffer (oldest → newest via `ring_pos`).
/// Returns `(f0_hz, voiced_confidence)`.
fn yin_pitch(ring: &[f32], ring_pos: usize, sample_rate: f32, gain: f32) -> (f32, f32) {
    const W: usize = 1024;
    let n = ring.len();
    if n < W + 4 {
        return (0.0, 0.0);
    }
    // Copy last W samples (unwindowed) into a contiguous buffer.
    let mut x = [0.0f32; W];
    let start = (ring_pos + n - W) % n;
    for (i, s) in x.iter_mut().enumerate() {
        *s = ring[(start + i) % n] * gain;
    }
    let energy: f32 = x.iter().map(|v| v * v).sum::<f32>() / W as f32;
    if energy < 1e-8 {
        return (0.0, 0.0);
    }

    let tau_min = (sample_rate / 800.0).floor() as usize; // ~800 Hz
    let tau_max = ((sample_rate / 40.0).ceil() as usize).min(W / 2); // ~40 Hz
    if tau_min + 2 >= tau_max {
        return (0.0, 0.0);
    }

    let mut d = vec![0.0f32; tau_max + 1];
    for tau in 1..=tau_max {
        let mut s = 0.0f32;
        for i in 0..W - tau {
            let diff = x[i] - x[i + tau];
            s += diff * diff;
        }
        d[tau] = s;
    }

    // Cumulative mean normalized difference.
    let mut cmnd = vec![1.0f32; tau_max + 1];
    let mut running = 0.0f32;
    for tau in 1..=tau_max {
        running += d[tau];
        cmnd[tau] = if running > 1e-12 { d[tau] * tau as f32 / running } else { 1.0 };
    }

    const THRESH: f32 = 0.15;
    let mut best_tau = 0usize;
    for tau in tau_min..=tau_max {
        if cmnd[tau] < THRESH {
            // Local minimum: walk while decreasing.
            let mut t = tau;
            while t + 1 <= tau_max && cmnd[t + 1] < cmnd[t] {
                t += 1;
            }
            best_tau = t;
            break;
        }
    }
    if best_tau == 0 {
        // Fallback: absolute minimum in range.
        let (t, _) = cmnd[tau_min..=tau_max]
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((0, &1.0));
        best_tau = t + tau_min;
        if cmnd[best_tau] > 0.4 {
            return (0.0, 0.0);
        }
    }

    // Parabolic interpolation.
    let tau = best_tau;
    let (a, b, c) = (cmnd[tau.saturating_sub(1)], cmnd[tau], cmnd[(tau + 1).min(tau_max)]);
    let denom = a - 2.0 * b + c;
    let offset = if denom.abs() > 1e-9 { (0.5 * (a - c) / denom).clamp(-1.0, 1.0) } else { 0.0 };
    let period = tau as f32 + offset;
    if period < 1.0 {
        return (0.0, 0.0);
    }
    let f0 = sample_rate / period;
    let voiced = (1.0 - cmnd[tau] / THRESH.max(1e-3)).clamp(0.0, 1.0);
    (f0.clamp(40.0, 800.0), voiced)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click_track(sr: u32, bpm: f32, secs: f32) -> Vec<f32> {
        let n = (sr as f32 * secs) as usize;
        let period = (60.0 / bpm * sr as f32) as usize;
        (0..n)
            .map(|i| {
                let t = i % period;
                let env = (-(t as f32) / (sr as f32 * 0.03)).exp();
                let noise = ((i as f32 * 12.9898).sin() * 43758.545).fract() * 2.0 - 1.0;
                env * (0.8 * (t as f32 * 60.0 * std::f32::consts::TAU / sr as f32).sin() + 0.3 * noise)
            })
            .collect()
    }

    #[test]
    fn tracks_tempo_of_click_track() {
        let sr = 48_000;
        let mut a = Analyzer::new(sr, AnalysisSettings::default());
        a.push_mono(&click_track(sr, 128.0, 14.0));
        assert!(a.samples_seen() > sr as u64 * 10);
        let f = a.features();
        assert!((f.bpm - 128.0).abs() < 3.0, "bpm was {}", f.bpm);
        assert!(f.onset_count > 20, "onsets {}", f.onset_count);
        assert!(f.beat_count > 10, "beats {}", f.beat_count);
    }

    #[test]
    fn sine_lands_in_matching_band() {
        let sr = 48_000;
        let mut a = Analyzer::new(sr, AnalysisSettings::default());
        let tone: Vec<f32> = (0..sr).map(|i| 0.5 * (i as f32 * 1000.0 * std::f32::consts::TAU / sr as f32).sin()).collect();
        a.push_mono(&tone);
        let f = a.features();
        let (loudest, _) = f.bands.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)).unwrap();
        let ratio = (MAX_FREQ / MIN_FREQ).powf(1.0 / NUM_BANDS as f32);
        let lo = MIN_FREQ * ratio.powi(loudest as i32);
        assert!(lo <= 1000.0 * 1.05 && lo * ratio >= 1000.0 / 1.05, "band {loudest} {lo}");
        assert!(f.mid > f.bass);
        assert!(f.band_at(loudest as f32 / (NUM_BANDS - 1) as f32) > 0.2);
    }

    #[test]
    fn identical_input_gives_identical_features() {
        let sr = 44_100;
        let input = click_track(sr, 100.0, 4.0);
        let mut a = Analyzer::new(sr, AnalysisSettings::default());
        let mut b = Analyzer::new(sr, AnalysisSettings::default());
        a.push_mono(&input);
        for chunk in input.chunks(733) {
            b.push_mono(chunk);
        }
        assert_eq!(a.features().bands, b.features().bands);
        assert_eq!(a.features().beat_phase, b.features().beat_phase);
    }

    #[test]
    fn presence_maps_absolute_level_through_knee() {
        assert!((presence_from_level(-60.0, -45.0, 12.0) - 0.0).abs() < 1e-5);
        assert!((presence_from_level(-45.0, -45.0, 12.0) - 0.0).abs() < 1e-5);
        assert!((presence_from_level(-33.0, -45.0, 12.0) - 1.0).abs() < 1e-5);
        let mid = presence_from_level(-39.0, -45.0, 12.0);
        assert!(mid > 0.4 && mid < 0.6, "mid was {mid}");
    }

    #[test]
    fn silence_keeps_presence_near_zero_even_with_agc() {
        let sr = 48_000;
        let mut settings = AnalysisSettings::default();
        settings.agc = true;
        settings.silence_db = -45.0;
        settings.presence_knee_db = 12.0;
        let mut a = Analyzer::new(sr, settings);
        // Very quiet sine (~ -60 dBFS) — AGC would still lift rms, but presence must stay low.
        let quiet: Vec<f32> = (0..sr * 2)
            .map(|i| 0.001 * (i as f32 * 440.0 * std::f32::consts::TAU / sr as f32).sin())
            .collect();
        a.push_mono(&quiet);
        let f = a.features();
        assert!(f.level_db < -45.0, "level_db was {}", f.level_db);
        assert!(f.presence < 0.15, "presence was {}", f.presence);
    }

    #[test]
    fn yin_tracks_sine_pitch() {
        let sr = 48_000;
        let hz = 220.0f32;
        let mut a = Analyzer::new(sr, AnalysisSettings::default());
        let tone: Vec<f32> = (0..sr * 2)
            .map(|i| 0.4 * (i as f32 * hz * std::f32::consts::TAU / sr as f32).sin())
            .collect();
        a.push_mono(&tone);
        let f = a.features();
        assert!(f.voiced > 0.4, "voiced was {}", f.voiced);
        assert!((f.f0_hz - hz).abs() < 8.0, "f0 was {} want {hz}", f.f0_hz);
        assert!(f.f0_norm > 0.2 && f.f0_norm < 0.9, "f0_norm {}", f.f0_norm);
        assert!(f.flatness < 0.35, "flatness of sine was {}", f.flatness);
    }

    #[test]
    fn chroma_peaks_on_matching_pitch_class() {
        let sr = 48_000;
        // A4 = 440 Hz → pitch class 9 (A).
        let mut a = Analyzer::new(sr, AnalysisSettings::default());
        let tone: Vec<f32> = (0..sr * 2)
            .map(|i| 0.45 * (i as f32 * 440.0 * std::f32::consts::TAU / sr as f32).sin())
            .collect();
        a.push_mono(&tone);
        let f = a.features();
        let (peak_i, &peak_v) = f.chroma.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)).unwrap();
        assert_eq!(peak_i, 9, "chroma peak class {peak_i}");
        assert!(peak_v > 0.5, "chroma peak {peak_v}");
        assert!((f.key - 9.0 / 12.0).abs() < 0.08, "key was {}", f.key);
    }
}
