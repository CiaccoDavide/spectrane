use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::audio::AnalysisSettings;
use crate::audio::input::ChannelMode;
use crate::preset::{presets_dir, sanitize_name};
use crate::record::ffmpeg::Codec;
use crate::scenes::TransitionSettings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionMode {
    #[default]
    Performance,
    Studio,
}

impl SessionMode {
    pub const ALL: [SessionMode; 2] = [SessionMode::Performance, SessionMode::Studio];

    pub fn label(self) -> &'static str {
        match self {
            SessionMode::Performance => "Performance",
            SessionMode::Studio => "Studio",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            SessionMode::Performance => "Live mic (± camera). Cue look clips manually or on a timer.",
            SessionMode::Studio => "Play an audio file (± video file) against a timed look track. Export the same project offline.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AudioSource {
    Device { name: Option<String>, mode: ChannelMode },
    File { path: PathBuf },
}

impl Default for AudioSource {
    fn default() -> Self {
        Self::Device { name: None, mode: ChannelMode::MixAll }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VideoSource {
    None,
    Camera { index: usize, name: String },
    File { path: PathBuf },
}

impl Default for VideoSource {
    fn default() -> Self {
        Self::None
    }
}

impl VideoSource {
    pub fn label(&self) -> String {
        match self {
            VideoSource::None => "None".into(),
            VideoSource::Camera { name, .. } => format!("Camera · {name}"),
            VideoSource::File { path } => path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string()),
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, VideoSource::None)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceCompStyle {
    #[default]
    Opacity,
    Screen,
    Multiply,
    LumaPunchGen,
    LumaPunchCam,
    SpectrumMatte,
    FluxDisplace,
    BeatWipe,
    EdgeReveal,
    ChromaReactive,
    MirrorKaleido,
    PosterGrain,
}

impl SourceCompStyle {
    pub const ALL: [SourceCompStyle; 12] = [
        SourceCompStyle::Opacity,
        SourceCompStyle::Screen,
        SourceCompStyle::Multiply,
        SourceCompStyle::LumaPunchGen,
        SourceCompStyle::LumaPunchCam,
        SourceCompStyle::SpectrumMatte,
        SourceCompStyle::FluxDisplace,
        SourceCompStyle::BeatWipe,
        SourceCompStyle::EdgeReveal,
        SourceCompStyle::ChromaReactive,
        SourceCompStyle::MirrorKaleido,
        SourceCompStyle::PosterGrain,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SourceCompStyle::Opacity => "Opacity",
            SourceCompStyle::Screen => "Screen light",
            SourceCompStyle::Multiply => "Multiply",
            SourceCompStyle::LumaPunchGen => "Luma punch · gen",
            SourceCompStyle::LumaPunchCam => "Luma punch · cam",
            SourceCompStyle::SpectrumMatte => "Spectrum matte",
            SourceCompStyle::FluxDisplace => "Flux displace",
            SourceCompStyle::BeatWipe => "Beat wipe",
            SourceCompStyle::EdgeReveal => "Edge reveal",
            SourceCompStyle::ChromaReactive => "Chroma reactive",
            SourceCompStyle::MirrorKaleido => "Mirror kaleido",
            SourceCompStyle::PosterGrain => "Poster grain",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            SourceCompStyle::Opacity => "Classic crossfade between generated and video.",
            SourceCompStyle::Screen => "Video as an additive light plate over the scene.",
            SourceCompStyle::Multiply => "Video darkens the generated image.",
            SourceCompStyle::LumaPunchGen => "Generated shows through dark regions of the video.",
            SourceCompStyle::LumaPunchCam => "Video shows through dark voids in the generated image.",
            SourceCompStyle::SpectrumMatte => "Soft matte shaped by the live spectrum.",
            SourceCompStyle::FluxDisplace => "Generated luma warps video UVs with bass/flux.",
            SourceCompStyle::BeatWipe => "Angular wipe locked to beat phase.",
            SourceCompStyle::EdgeReveal => "Video edges carve channels for the generated look.",
            SourceCompStyle::ChromaReactive => "Desaturated video; theme accents keyed by mids/highs.",
            SourceCompStyle::MirrorKaleido => "Kaleidoscope fold of the video mixed by presence.",
            SourceCompStyle::PosterGrain => "Quantized dual exposure with grain at the boundary.",
        }
    }

    pub fn as_f32(self) -> f32 {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0) as f32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompOrder {
    #[default]
    VideoOverGen,
    GenOverVideo,
}

impl CompOrder {
    pub const ALL: [CompOrder; 2] = [CompOrder::VideoOverGen, CompOrder::GenOverVideo];

    pub fn label(self) -> &'static str {
        match self {
            CompOrder::VideoOverGen => "Video over generated",
            CompOrder::GenOverVideo => "Generated over video",
        }
    }

    pub fn as_f32(self) -> f32 {
        match self {
            CompOrder::VideoOverGen => 0.0,
            CompOrder::GenOverVideo => 1.0,
        }
    }
}

fn default_key_color() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceCompSettings {
    pub style: SourceCompStyle,
    pub amount: f32,
    pub order: CompOrder,
    /// Style knob A: edge width / warp scale / wipe softness.
    pub param_a: f32,
    /// Style knob B: wipe angle / segments / poster levels.
    pub param_b: f32,
    /// Key out pixels near `key_color` (any colour, not green-only).
    pub key_enabled: bool,
    #[serde(default = "default_key_color")]
    pub key_color: [f32; 3],
    /// RGB distance where keying begins (hard edge).
    pub key_range: f32,
    /// Soft falloff beyond `key_range`.
    pub key_soft: f32,
    /// Apply freehand exclude mask (black = transparent).
    pub mask_enabled: bool,
    /// Optional PNG beside the project (R8 / gray: white keep, black exclude).
    pub mask_path: Option<PathBuf>,
}

impl Default for SourceCompSettings {
    fn default() -> Self {
        Self {
            style: SourceCompStyle::Opacity,
            amount: 0.45,
            order: CompOrder::VideoOverGen,
            param_a: 0.35,
            param_b: 0.5,
            key_enabled: false,
            key_color: default_key_color(),
            key_range: 0.22,
            key_soft: 0.12,
            mask_enabled: false,
            mask_path: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookClip {
    /// Preset stem under `presets/` or path to a `.ron` file.
    pub preset: String,
    pub start: f64,
    pub duration: f64,
    /// Transition used when leaving this clip for the next.
    pub transition: TransitionSettings,
}

impl Default for LookClip {
    fn default() -> Self {
        Self {
            preset: "01-nebula-silk".into(),
            start: 0.0,
            duration: 16.0,
            transition: TransitionSettings::default(),
        }
    }
}

impl LookClip {
    pub fn end(&self) -> f64 {
        self.start + self.duration.max(0.01)
    }

    pub fn resolve_preset_path(&self) -> PathBuf {
        let p = PathBuf::from(&self.preset);
        if p.extension().is_some_and(|e| e == "ron") && p.is_file() {
            return p;
        }
        let stem = sanitize_name(self.preset.trim_end_matches(".ron"));
        let candidate = presets_dir().join(format!("{stem}.ron"));
        if candidate.is_file() {
            return candidate;
        }
        // Allow "01-nebula-silk" or "nebula-silk" — prefer exact stem, else substring match.
        for path in crate::preset::list_presets() {
            if path.file_stem().is_some_and(|s| s == stem.as_str()) {
                return path;
            }
        }
        for path in crate::preset::list_presets() {
            if path.file_stem().is_some_and(|s| s.to_string_lossy().contains(&stem)) {
                return path;
            }
        }
        candidate
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timeline {
    pub looks: Vec<LookClip>,
    /// When true in Performance mode, advance cues by clip duration automatically.
    pub auto_advance: bool,
}

impl Timeline {
    pub fn duration(&self) -> f64 {
        self.looks.iter().map(|c| c.end()).fold(0.0_f64, f64::max)
    }

    pub fn sort_looks(&mut self) {
        self.looks.sort_by(|a, b| a.start.total_cmp(&b.start));
    }

    pub fn clip_at(&self, t: f64) -> Option<(usize, &LookClip)> {
        self.looks
            .iter()
            .enumerate()
            .filter(|(_, c)| t >= c.start && t < c.end())
            .max_by(|a, b| a.1.start.total_cmp(&b.1.start))
    }

    pub fn ensure_nonempty(&mut self) {
        if self.looks.is_empty() {
            self.looks.push(LookClip::default());
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    pub out: PathBuf,
    pub size: (u32, u32),
    pub fps: u32,
    pub codec: Codec,
    pub crf: u32,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            out: PathBuf::from("export.mp4"),
            size: (1920, 1080),
            fps: 30,
            codec: Codec::H264,
            crf: 18,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub name: String,
    pub mode: SessionMode,
    pub audio: AudioSource,
    pub video: VideoSource,
    pub source_comp: SourceCompSettings,
    pub timeline: Timeline,
    pub theme: String,
    pub analysis: AnalysisSettings,
    pub export: ExportSettings,
}

impl Default for Project {
    fn default() -> Self {
        let mut timeline = Timeline { looks: vec![LookClip::default()], auto_advance: false };
        timeline.ensure_nonempty();
        Self {
            name: "untitled".into(),
            mode: SessionMode::Performance,
            audio: AudioSource::default(),
            video: VideoSource::None,
            source_comp: SourceCompSettings::default(),
            timeline,
            theme: "default".into(),
            analysis: AnalysisSettings::default(),
            export: ExportSettings::default(),
        }
    }
}

impl Project {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let mut p: Self = ron::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        p.timeline.ensure_nonempty();
        p.timeline.sort_looks();
        Ok(p)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?;
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    pub fn audio_summary(&self) -> String {
        match &self.audio {
            AudioSource::Device { name, mode } => {
                format!("{} · {}", name.as_deref().unwrap_or("Default input"), mode.label())
            }
            AudioSource::File { path } => path.display().to_string(),
        }
    }
}

pub fn projects_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects");
    if manifest.is_dir() {
        manifest
    } else {
        PathBuf::from("projects")
    }
}

pub fn list_projects() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(projects_dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "ron"))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_ron_roundtrip() {
        let mut p = Project::default();
        p.name = "demo".into();
        p.mode = SessionMode::Studio;
        p.audio = AudioSource::File { path: PathBuf::from("track.wav") };
        p.video = VideoSource::File { path: PathBuf::from("clip.mp4") };
        p.source_comp.style = SourceCompStyle::FluxDisplace;
        p.source_comp.key_enabled = true;
        p.source_comp.key_color = [0.1, 0.8, 0.2];
        p.source_comp.key_range = 0.3;
        p.source_comp.mask_enabled = true;
        p.source_comp.mask_path = Some(PathBuf::from("demo-mask.png"));
        p.timeline.looks = vec![
            LookClip { preset: "01-nebula-silk".into(), start: 0.0, duration: 8.0, transition: TransitionSettings::default() },
            LookClip { preset: "02-mandelbox-pulse".into(), start: 8.0, duration: 8.0, transition: TransitionSettings::default() },
        ];
        let text = ron::ser::to_string(&p).unwrap();
        let back: Project = ron::from_str(&text).unwrap();
        assert_eq!(back.name, "demo");
        assert_eq!(back.timeline.looks.len(), 2);
        assert_eq!(back.source_comp.style, SourceCompStyle::FluxDisplace);
        assert!(back.source_comp.key_enabled);
        assert_eq!(back.source_comp.key_color, [0.1, 0.8, 0.2]);
        assert_eq!(back.source_comp.mask_path.as_deref(), Some(Path::new("demo-mask.png")));
    }

    #[test]
    fn source_comp_matte_defaults_on_old_ron() {
        let text = r#"(name: "old", source_comp: (style: Opacity, amount: 0.5, order: VideoOverGen, param_a: 0.2, param_b: 0.4))"#;
        let p: Project = ron::from_str(text).unwrap();
        assert!(!p.source_comp.key_enabled);
        assert_eq!(p.source_comp.key_color, [0.0, 1.0, 0.0]);
        assert!(!p.source_comp.mask_enabled);
        assert!(p.source_comp.mask_path.is_none());
    }

    #[test]
    fn clip_at_picks_active() {
        let tl = Timeline {
            looks: vec![
                LookClip { preset: "a".into(), start: 0.0, duration: 4.0, ..Default::default() },
                LookClip { preset: "b".into(), start: 4.0, duration: 4.0, ..Default::default() },
            ],
            auto_advance: false,
        };
        assert_eq!(tl.clip_at(1.0).unwrap().1.preset, "a");
        assert_eq!(tl.clip_at(4.0).unwrap().1.preset, "b");
        assert!(tl.clip_at(9.0).is_none());
    }
}

#[cfg(test)]
mod load_examples {
    use super::*;
    #[test]
    fn loads_bundled_projects() {
        for path in list_projects() {
            Project::load(&path).unwrap_or_else(|e| panic!("{}: {e:#}", path.display()));
        }
        assert!(!list_projects().is_empty());
    }
}
