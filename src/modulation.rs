use serde::{Deserialize, Serialize};

use crate::audio::AudioFeatures;
use crate::audio::features::{CHROMA_BINS, NUM_BANDS};

/// Maximum parameters per scene; they are uploaded as 4 x vec4 to the shader.
pub const MAX_PARAMS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModSource {
    Rms,
    Bass,
    Mid,
    High,
    Centroid,
    Flux,
    Onset,
    Beat,
    /// Sawtooth 0..1 across each beat.
    BeatPhase,
    /// Smooth 0..1 sine locked to the beat.
    BeatSine,
    /// Sawtooth 0..1 across a 4-beat bar.
    BarPhase,
    /// New random value 0..1 on every beat (deterministic).
    BeatRandom,
    /// Tempo tracker confidence 0..1.
    BeatConfidence,
    /// Sawtooth 0..1 across a half beat.
    HalfPhase,
    /// Sawtooth 0..1 across an eighth note.
    EighthPhase,
    /// Impulse on every half beat.
    HalfBeat,
    /// Impulse on every eighth.
    EighthBeat,
    /// Hit / attack energy.
    Transient,
    /// Pad / drone energy when flux is low.
    Sustain,
    /// 0 = tonal, 1 = noise-like.
    Flatness,
    /// Log-mapped F0 (gate with Voiced).
    Pitch,
    /// Pitch periodicity confidence.
    Voiced,
    /// Dominant pitch class 0..1.
    Key,
    /// Slow sine LFO, 0.05 Hz.
    LfoSlow,
    /// Faster sine LFO, 0.5 Hz.
    LfoFast,
    /// Absolute-level presence gate (pre-AGC silence → dark/empty).
    Presence,
    /// A single analysis band (0..63).
    Band(u8),
    /// A single chroma bin (0..11 = C..B).
    Chroma(u8),
}

impl ModSource {
    pub const ALL: [ModSource; 28] = [
        ModSource::Rms,
        ModSource::Bass,
        ModSource::Mid,
        ModSource::High,
        ModSource::Centroid,
        ModSource::Flux,
        ModSource::Onset,
        ModSource::Beat,
        ModSource::BeatPhase,
        ModSource::BeatSine,
        ModSource::BarPhase,
        ModSource::BeatRandom,
        ModSource::BeatConfidence,
        ModSource::HalfPhase,
        ModSource::EighthPhase,
        ModSource::HalfBeat,
        ModSource::EighthBeat,
        ModSource::Transient,
        ModSource::Sustain,
        ModSource::Flatness,
        ModSource::Pitch,
        ModSource::Voiced,
        ModSource::Key,
        ModSource::LfoSlow,
        ModSource::LfoFast,
        ModSource::Presence,
        ModSource::Band(4),
        ModSource::Chroma(0),
    ];

    pub fn label(&self) -> String {
        match self {
            ModSource::Rms => "RMS".into(),
            ModSource::Bass => "Bass".into(),
            ModSource::Mid => "Mid".into(),
            ModSource::High => "High".into(),
            ModSource::Centroid => "Brightness".into(),
            ModSource::Flux => "Flux".into(),
            ModSource::Onset => "Onset".into(),
            ModSource::Beat => "Beat".into(),
            ModSource::BeatPhase => "Beat phase".into(),
            ModSource::BeatSine => "Beat sine".into(),
            ModSource::BarPhase => "Bar phase".into(),
            ModSource::BeatRandom => "Beat random".into(),
            ModSource::BeatConfidence => "Beat conf".into(),
            ModSource::HalfPhase => "Half phase".into(),
            ModSource::EighthPhase => "Eighth phase".into(),
            ModSource::HalfBeat => "Half beat".into(),
            ModSource::EighthBeat => "Eighth beat".into(),
            ModSource::Transient => "Transient".into(),
            ModSource::Sustain => "Sustain".into(),
            ModSource::Flatness => "Flatness".into(),
            ModSource::Pitch => "Pitch".into(),
            ModSource::Voiced => "Voiced".into(),
            ModSource::Key => "Key".into(),
            ModSource::LfoSlow => "LFO slow".into(),
            ModSource::LfoFast => "LFO fast".into(),
            ModSource::Presence => "Presence".into(),
            ModSource::Band(b) => format!("Band {b}"),
            ModSource::Chroma(c) => {
                const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
                format!("Chroma {}", NAMES[(*c as usize).min(11)])
            }
        }
    }

    pub fn value(&self, f: &AudioFeatures, time: f32) -> f32 {
        use std::f32::consts::TAU;
        match *self {
            ModSource::Rms => f.rms,
            ModSource::Bass => f.bass,
            ModSource::Mid => f.mid,
            ModSource::High => f.high,
            ModSource::Centroid => f.centroid,
            ModSource::Flux => f.flux,
            ModSource::Onset => f.onset,
            ModSource::Beat => f.beat,
            ModSource::BeatPhase => f.beat_phase,
            ModSource::BeatSine => 0.5 - 0.5 * (f.beat_phase * TAU).cos(),
            ModSource::BarPhase => ((f.beat_count % 4) as f32 + f.beat_phase) / 4.0,
            ModSource::BeatRandom => {
                let mut x = (f.beat_count as u32).wrapping_mul(747796405).wrapping_add(2891336453);
                x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
                ((x >> 22) ^ x) as f32 / u32::MAX as f32
            }
            ModSource::BeatConfidence => f.beat_confidence,
            ModSource::HalfPhase => f.half_phase,
            ModSource::EighthPhase => f.eighth_phase,
            ModSource::HalfBeat => f.half_beat,
            ModSource::EighthBeat => f.eighth_beat,
            ModSource::Transient => f.transient,
            ModSource::Sustain => f.sustain,
            ModSource::Flatness => f.flatness,
            ModSource::Pitch => f.f0_norm,
            ModSource::Voiced => f.voiced,
            ModSource::Key => f.key,
            ModSource::LfoSlow => 0.5 + 0.5 * (time * 0.05 * TAU).sin(),
            ModSource::LfoFast => 0.5 + 0.5 * (time * 0.5 * TAU).sin(),
            ModSource::Presence => f.presence,
            ModSource::Band(b) => f.bands[(b as usize).min(NUM_BANDS - 1)],
            ModSource::Chroma(c) => f.chroma[(c as usize).min(CHROMA_BINS - 1)],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Curve {
    Linear,
    Squared,
    Sqrt,
    Smooth,
    Invert,
    Gate,
}

impl Curve {
    pub const ALL: [Curve; 6] = [Curve::Linear, Curve::Squared, Curve::Sqrt, Curve::Smooth, Curve::Invert, Curve::Gate];

    pub fn apply(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Curve::Linear => x,
            Curve::Squared => x * x,
            Curve::Sqrt => x.sqrt(),
            Curve::Smooth => x * x * (3.0 - 2.0 * x),
            Curve::Invert => 1.0 - x,
            Curve::Gate => (x > 0.5) as u8 as f32,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Curve::Linear => "Linear",
            Curve::Squared => "Squared",
            Curve::Sqrt => "Sqrt",
            Curve::Smooth => "Smooth",
            Curve::Invert => "Invert",
            Curve::Gate => "Gate",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ModSlot {
    pub source: ModSource,
    /// Fraction of the parameter's range added at full source value (negative subtracts).
    pub amount: f32,
    pub curve: Curve,
    /// Extra lag applied to this slot, in milliseconds.
    #[serde(default)]
    pub smooth_ms: f32,
    #[serde(skip)]
    state: f32,
}

/// Compares configuration only; the smoothing state is runtime data.
impl PartialEq for ModSlot {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && self.amount == other.amount && self.curve == other.curve && self.smooth_ms == other.smooth_ms
    }
}

impl ModSlot {
    pub fn new(source: ModSource, amount: f32) -> Self {
        Self { source, amount, curve: Curve::Linear, smooth_ms: 0.0, state: 0.0 }
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    pub fn smooth(mut self, ms: f32) -> Self {
        self.smooth_ms = ms;
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub base: f32,
    pub min: f32,
    pub max: f32,
    #[serde(default)]
    pub integer: bool,
    #[serde(default)]
    pub mods: Vec<ModSlot>,
    #[serde(skip)]
    pub value: f32,
}

/// Serializable subset of a parameter, used by presets and sessions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamState {
    pub name: String,
    pub base: f32,
    pub mods: Vec<ModSlot>,
}

#[derive(Clone, Debug, Default)]
pub struct ParamSet {
    pub params: Vec<Param>,
}

impl ParamSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(mut self, name: &str, base: f32, min: f32, max: f32) -> Self {
        assert!(self.params.len() < MAX_PARAMS, "too many params");
        self.params.push(Param { name: name.into(), base, min, max, integer: false, mods: vec![], value: base });
        self
    }

    pub fn add_int(mut self, name: &str, base: f32, min: f32, max: f32) -> Self {
        self = self.add(name, base, min, max);
        self.params.last_mut().unwrap().integer = true;
        self
    }

    /// Adds a modulation slot to the most recently added parameter.
    pub fn modulate(mut self, slot: ModSlot) -> Self {
        self.params.last_mut().expect("modulate after add").mods.push(slot);
        self
    }

    /// Evaluates every parameter for this frame. Returns the packed shader array.
    pub fn resolve(&mut self, f: &AudioFeatures, time: f32, dt: f32) -> [f32; MAX_PARAMS] {
        let mut out = [0.0; MAX_PARAMS];
        for (i, p) in self.params.iter_mut().enumerate() {
            let range = p.max - p.min;
            let mut v = p.base;
            for m in &mut p.mods {
                let target = m.curve.apply(m.source.value(f, time));
                m.state = if m.smooth_ms > 0.0 {
                    let a = 1.0 - (-dt / (m.smooth_ms / 1000.0)).exp();
                    m.state + (target - m.state) * a
                } else {
                    target
                };
                v += m.state * m.amount * range;
            }
            v = v.clamp(p.min, p.max);
            if p.integer {
                v = v.round();
            }
            p.value = v;
            out[i] = v;
        }
        out
    }

    pub fn value(&self, i: usize) -> f32 {
        self.params[i].value
    }

    pub fn state(&self) -> Vec<ParamState> {
        self.params.iter().map(|p| ParamState { name: p.name.clone(), base: p.base, mods: p.mods.clone() }).collect()
    }

    /// Applies saved state by name, so presets survive parameters being added or reordered.
    pub fn apply_state(&mut self, states: &[ParamState]) {
        for s in states {
            if let Some(p) = self.params.iter_mut().find(|p| p.name == s.name) {
                p.base = s.base.clamp(p.min, p.max);
                p.mods = s.mods.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modulation_adds_scaled_range_and_clamps() {
        let mut set = ParamSet::new().add("x", 0.2, 0.0, 2.0).modulate(ModSlot::new(ModSource::Bass, 0.5));
        let mut f = AudioFeatures::default();
        f.bass = 0.5;
        let out = set.resolve(&f, 0.0, 1.0 / 60.0);
        assert!((out[0] - (0.2 + 0.5 * 0.5 * 2.0)).abs() < 1e-6);
        f.bass = 1.0;
        set.params[0].base = 1.8;
        assert_eq!(set.resolve(&f, 0.0, 1.0 / 60.0)[0], 2.0);
    }

    #[test]
    fn apply_state_matches_by_name() {
        let mut set = ParamSet::new().add("a", 0.0, 0.0, 1.0).add("b", 0.0, 0.0, 1.0);
        set.apply_state(&[ParamState { name: "b".into(), base: 0.7, mods: vec![] }, ParamState { name: "gone".into(), base: 1.0, mods: vec![] }]);
        assert_eq!(set.params[0].base, 0.0);
        assert_eq!(set.params[1].base, 0.7);
    }
}
