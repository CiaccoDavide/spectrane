use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::audio::AnalysisSettings;
use crate::modulation::ParamState;
use crate::render::post::PostSettings;
use crate::scenes::TransitionSettings;

/// A complete look: every scene's parameters and modulations, post, transitions and analysis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub active_scene: String,
    pub scenes: BTreeMap<String, Vec<ParamState>>,
    pub post: PostSettings,
    pub transition: TransitionSettings,
    pub analysis: AnalysisSettings,
}

impl Preset {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        ron::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?;
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }
}

pub fn presets_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
    if manifest.is_dir() { manifest } else { PathBuf::from("presets") }
}

pub fn list_presets() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(presets_dir())
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ron")).collect())
        .unwrap_or_default();
    out.sort();
    out
}

pub fn sanitize_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if s.is_empty() { "untitled".into() } else { s }
}
