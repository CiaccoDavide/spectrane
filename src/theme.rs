use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// Colour-theory harmony used to derive secondary / accent hues from the primary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Harmony {
    #[default]
    Analogous,
    Complementary,
    Triadic,
    SplitComplementary,
    Monochrome,
}

impl Harmony {
    pub const ALL: [Harmony; 5] = [
        Harmony::Analogous,
        Harmony::Complementary,
        Harmony::Triadic,
        Harmony::SplitComplementary,
        Harmony::Monochrome,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Harmony::Analogous => "Analogous",
            Harmony::Complementary => "Complementary",
            Harmony::Triadic => "Triadic",
            Harmony::SplitComplementary => "Split complementary",
            Harmony::Monochrome => "Monochrome",
        }
    }

    /// Three hues in 0..1: primary, secondary, accent — constrained to one harmony step.
    pub fn hues(self, primary: f32) -> [f32; 3] {
        let h = primary.rem_euclid(1.0);
        match self {
            Harmony::Analogous => [h, (h + 1.0 / 12.0).rem_euclid(1.0), (h - 1.0 / 12.0).rem_euclid(1.0)],
            Harmony::Complementary => [h, (h + 0.5).rem_euclid(1.0), (h + 0.5).rem_euclid(1.0)],
            Harmony::Triadic => [h, (h + 1.0 / 3.0).rem_euclid(1.0), (h + 2.0 / 3.0).rem_euclid(1.0)],
            Harmony::SplitComplementary => [h, (h + 5.0 / 12.0).rem_euclid(1.0), (h - 5.0 / 12.0).rem_euclid(1.0)],
            Harmony::Monochrome => [h, h, h],
        }
    }
}

/// Reusable colour layer. Presets reference a theme by name; motion stays in the preset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub harmony: Harmony,
    /// Primary hue 0..1.
    pub hue: f32,
    /// Optional override for the accent hue; otherwise derived from `harmony`.
    pub accent_hue: Option<f32>,
    /// Palette chroma scale 0..1+.
    pub saturation: f32,
    /// Mid brightness of the Quilez offset `a`.
    pub value: f32,
    /// -1 cool .. +1 warm bias on secondary stops.
    pub temperature: f32,
    /// Spread of dark/light cosine amplitude.
    pub contrast: f32,
    /// Multiplier applied in the post composite (theme layer, does not rewrite preset post).
    pub post_saturation: f32,
    pub post_contrast: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: "default".into(),
            harmony: Harmony::Analogous,
            hue: 0.58,
            accent_hue: None,
            saturation: 0.72,
            value: 0.48,
            temperature: -0.25,
            contrast: 0.55,
            post_saturation: 1.05,
            post_contrast: 1.0,
        }
    }
}

/// GPU mirror of the `ThemePalette` struct in shaders/common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ThemeUniform {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    pub post_saturation: f32,
    pub post_contrast: f32,
    pub _pad: [f32; 2],
}

impl Theme {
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

    /// Resolve the three harmony hues, applying an optional accent override.
    pub fn resolved_hues(&self) -> [f32; 3] {
        let mut hues = self.harmony.hues(self.hue);
        if let Some(accent) = self.accent_hue {
            hues[2] = accent.rem_euclid(1.0);
        }
        // Temperature nudges secondary toward warm (orange ~0.08) or cool (cyan ~0.55).
        let warm = 0.08;
        let cool = 0.55;
        let target = if self.temperature >= 0.0 { warm } else { cool };
        let t = self.temperature.abs().clamp(0.0, 1.0) * 0.35;
        hues[1] = mix_hue(hues[1], target, t);
        hues
    }

    /// Build Quilez cosine palette coeffs constrained to the theme gamut (no full rainbow).
    pub fn palette_coeffs(&self) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
        let hues = self.resolved_hues();
        let sat = self.saturation.clamp(0.0, 1.5);
        let val = self.value.clamp(0.05, 1.0);
        let contrast = self.contrast.clamp(0.05, 1.2);

        // a = mid grey/colour floor; b = chroma amplitude (not equal RGB rainbow).
        let a = [val * 0.92, val * 0.95, val];
        let b = [sat * 0.42 * contrast, sat * 0.38 * contrast, sat * 0.45 * contrast];
        // Channel frequencies stay unequal and < 1 so we don't sweep the whole spectrum.
        let c = [0.45 + contrast * 0.15, 0.55, 0.7 - contrast * 0.1];
        let d = [hues[0], hues[1], hues[2]];
        (a, b, c, d)
    }

    pub fn to_uniform(&self) -> ThemeUniform {
        let (a, b, c, d) = self.palette_coeffs();
        ThemeUniform {
            a: [a[0], a[1], a[2], 0.0],
            b: [b[0], b[1], b[2], 0.0],
            c: [c[0], c[1], c[2], 0.0],
            d: [d[0], d[1], d[2], 0.0],
            post_saturation: self.post_saturation,
            post_contrast: self.post_contrast,
            _pad: [0.0; 2],
        }
    }
}

fn mix_hue(a: f32, b: f32, t: f32) -> f32 {
    let mut d = b - a;
    if d > 0.5 {
        d -= 1.0;
    } else if d < -0.5 {
        d += 1.0;
    }
    (a + d * t).rem_euclid(1.0)
}

pub fn themes_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("themes");
    if manifest.is_dir() {
        manifest
    } else {
        PathBuf::from("themes")
    }
}

pub fn list_themes() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(themes_dir())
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

pub fn load_theme_by_name(name: &str) -> Result<Theme> {
    let path = themes_dir().join(format!("{name}.ron"));
    if path.is_file() {
        return Theme::load(&path);
    }
    // Fall back to matching stem against listed files (spaces / case).
    for p in list_themes() {
        if p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case(name)) {
            return Theme::load(&p);
        }
    }
    Ok(Theme { name: name.into(), ..Theme::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complementary_is_half_turn() {
        let h = Harmony::Complementary.hues(0.1);
        assert!((h[1] - 0.6).abs() < 1e-5);
    }

    #[test]
    fn analogous_stays_within_one_step() {
        let h = Harmony::Analogous.hues(0.5);
        for x in h {
            let dist = (x - 0.5).abs().min(1.0 - (x - 0.5).abs());
            assert!(dist <= 1.0 / 12.0 + 1e-5, "hue {x} drifted too far");
        }
    }

    #[test]
    fn palette_avoids_full_rainbow_coeffs() {
        let t = Theme::default();
        let (_, _, c, _) = t.palette_coeffs();
        // Full rainbow uses c = (1,1,1); ours must keep unequal / lower rates.
        assert!(c[0] < 0.95 && c[2] < 0.95);
        assert!((c[0] - c[1]).abs() > 0.01 || (c[1] - c[2]).abs() > 0.01);
    }

    #[test]
    fn theme_ron_roundtrip() {
        let t = Theme {
            name: "ember".into(),
            harmony: Harmony::Complementary,
            hue: 0.08,
            accent_hue: Some(0.55),
            saturation: 0.8,
            value: 0.45,
            temperature: 0.4,
            contrast: 0.7,
            post_saturation: 1.1,
            post_contrast: 1.05,
        };
        let text = ron::ser::to_string(&t).unwrap();
        let back: Theme = ron::from_str(&text).unwrap();
        assert_eq!(t, back);
    }
}
