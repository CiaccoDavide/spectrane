use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::audio::AnalysisSettings;
use crate::modulation::ParamState;
use crate::render::post::PostSettings;
use crate::scenes::TransitionSettings;

fn default_theme_name() -> String {
    "default".into()
}

/// A complete look: every scene's parameters and modulations, post, transitions and analysis.
/// Colour comes from a separate theme layer referenced by name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    /// Colour theme name (file stem under `themes/`). Defaults to `"default"`.
    #[serde(default = "default_theme_name")]
    pub theme: String,
    pub active_scene: String,
    pub scenes: BTreeMap<String, Vec<ParamState>>,
    pub post: PostSettings,
    pub transition: TransitionSettings,
    pub analysis: AnalysisSettings,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            name: String::new(),
            theme: default_theme_name(),
            active_scene: String::new(),
            scenes: BTreeMap::new(),
            post: PostSettings::default(),
            transition: TransitionSettings::default(),
            analysis: AnalysisSettings::default(),
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_ron_roundtrip_keeps_theme() {
        let p = Preset {
            name: "probe".into(),
            theme: "ember".into(),
            active_scene: "Particles".into(),
            ..Preset::default()
        };
        let text = ron::ser::to_string(&p).unwrap();
        let back: Preset = ron::from_str(&text).unwrap();
        assert_eq!(back.theme, "ember");
        assert_eq!(back.name, "probe");
    }

    #[test]
    fn missing_theme_field_defaults() {
        let text = r#"(name: "old", active_scene: "Particles")"#;
        let p: Preset = ron::from_str(text).unwrap();
        assert_eq!(p.theme, "default");
    }
}
