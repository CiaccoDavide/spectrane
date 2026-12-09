use std::path::PathBuf;
use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke, TextStyle};

pub const BG_0: Color32 = Color32::from_rgb(0x07, 0x09, 0x0c);
pub const BG_1: Color32 = Color32::from_rgb(0x0c, 0x10, 0x16);
pub const BG_2: Color32 = Color32::from_rgb(0x12, 0x18, 0x21);
pub const ACCENT: Color32 = Color32::from_rgb(0x7e, 0xb6, 0xff);
pub const ICE: Color32 = Color32::from_rgb(0xc9, 0xd4, 0xe0);
pub const TEXT: Color32 = Color32::from_rgb(0xd7, 0xde, 0xe8);
pub const MUTED: Color32 = Color32::from_rgb(0x7a, 0x87, 0x99);
pub const DANGER: Color32 = Color32::from_rgb(0xe0, 0x70, 0x70);
pub const WARN: Color32 = Color32::from_rgb(0xc9, 0xa8, 0x6a);

pub fn ice(alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(0xc9, 0xd4, 0xe0, (alpha * 255.0) as u8)
}

pub fn accent(alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(0x7e, 0xb6, 0xff, (alpha * 255.0) as u8)
}

pub fn line() -> Stroke {
    Stroke::new(1.0, ice(0.22))
}

/// Micro uppercase label used for section and field captions.
pub fn label(text: &str) -> RichText {
    RichText::new(text.to_uppercase()).size(10.0).color(MUTED).extra_letter_spacing(1.6)
}

pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).family(FontFamily::Monospace).size(11.5).color(ICE)
}

/// Ice HUD look: near-black panels, hairline borders, square corners, ice-blue accent.
pub fn apply(ctx: &egui::Context) {
    load_fonts(ctx);
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = BG_0;
        v.window_fill = BG_1;
        v.window_stroke = line();
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
        v.extreme_bg_color = BG_0;
        v.faint_bg_color = BG_1;
        v.code_bg_color = BG_2;
        v.override_text_color = Some(TEXT);
        v.warn_fg_color = WARN;
        v.error_fg_color = DANGER;
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = accent(0.28);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.slider_trailing_fill = true;

        let w = &mut v.widgets;
        for (state, fill, stroke, fg) in [
            (&mut w.noninteractive, BG_0, ice(0.14), TEXT),
            (&mut w.inactive, BG_1, ice(0.22), ICE),
            (&mut w.hovered, BG_2, accent(0.6), ACCENT),
            (&mut w.active, accent(0.16), ACCENT, ACCENT),
            (&mut w.open, BG_2, ice(0.45), ICE),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, stroke);
            state.fg_stroke = Stroke::new(1.0, fg);
            state.corner_radius = CornerRadius::ZERO;
            state.expansion = 0.0;
        }

        let s = &mut style.spacing;
        s.item_spacing = egui::vec2(6.0, 5.0);
        s.button_padding = egui::vec2(8.0, 3.0);
        s.interact_size = egui::vec2(36.0, 22.0);
        s.slider_width = 170.0;

        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(15.0)),
            (TextStyle::Body, FontId::proportional(12.5)),
            (TextStyle::Button, FontId::proportional(12.0)),
            (TextStyle::Small, FontId::proportional(10.0)),
            (TextStyle::Monospace, FontId::monospace(11.5)),
        ]
        .into();
    });
}

fn load_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, file, family) in [("exo2", "Exo2.ttf", FontFamily::Proportional), ("jetbrains", "JetBrainsMono-Regular.ttf", FontFamily::Monospace)] {
        let Some(bytes) = font_dirs().into_iter().find_map(|d| std::fs::read(d.join(file)).ok()) else {
            log::debug!("font {file} not found, using egui default");
            continue;
        };
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
        fonts.families.entry(family).or_default().insert(0, name.into());
    }
    ctx.set_fonts(fonts);
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fonts")];
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
        dirs.push(exe_dir.join("assets/fonts"));
    }
    dirs
}
