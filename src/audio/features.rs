pub const NUM_BANDS: usize = 64;
pub const SPECTRUM_BINS: usize = 128;
pub const WAVE_LEN: usize = 128;

/// Everything the visuals know about the audio, updated once per analysis hop.
/// All scalar features are normalized to roughly 0..1.
#[derive(Clone, Copy, Debug)]
pub struct AudioFeatures {
    /// Audio clock in seconds (samples analyzed / sample rate).
    pub time: f64,
    /// 64 log-spaced bands, smoothed and normalized.
    pub bands: [f32; NUM_BANDS],
    /// Finer 128-bin log spectrum with light smoothing, used for the spectrogram texture.
    pub spectrum: [f32; SPECTRUM_BINS],
    /// Latest waveform, normalized to about -1..1.
    pub wave: [f32; WAVE_LEN],
    pub rms: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    /// Spectral brightness: 0 = dark/low, 1 = bright/high.
    pub centroid: f32,
    pub flux: f32,
    /// Impulse set to 1 on each detected onset, decaying quickly.
    pub onset: f32,
    /// Impulse set to 1 on each tracked beat, decaying quickly.
    pub beat: f32,
    /// Position inside the current beat, 0..1.
    pub beat_phase: f32,
    pub bpm: f32,
    pub beat_confidence: f32,
    pub beat_count: u64,
    pub onset_count: u64,
    /// Raw input peak (linear, after gain), for meters.
    pub peak: f32,
}

impl Default for AudioFeatures {
    fn default() -> Self {
        Self {
            time: 0.0,
            bands: [0.0; NUM_BANDS],
            spectrum: [0.0; SPECTRUM_BINS],
            wave: [0.0; WAVE_LEN],
            rms: 0.0,
            bass: 0.0,
            mid: 0.0,
            high: 0.0,
            centroid: 0.5,
            flux: 0.0,
            onset: 0.0,
            beat: 0.0,
            beat_phase: 0.0,
            bpm: 120.0,
            beat_confidence: 0.0,
            beat_count: 0,
            onset_count: 0,
            peak: 0.0,
        }
    }
}

impl AudioFeatures {
    /// Smooth band value at a normalized position (0 = lowest band, 1 = highest).
    pub fn band_at(&self, x: f32) -> f32 {
        let p = x.clamp(0.0, 1.0) * (NUM_BANDS - 1) as f32;
        let i = p.floor() as usize;
        let j = (i + 1).min(NUM_BANDS - 1);
        let f = p - i as f32;
        self.bands[i] * (1.0 - f) + self.bands[j] * f
    }
}
