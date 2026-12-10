use std::path::PathBuf;

use egui::{Color32, ComboBox, Rect, RichText, ScrollArea, Sense, Slider, Stroke, Ui, pos2, vec2};

use super::theme::{self, ACCENT, BG_1, DANGER, ICE, MUTED, WARN};
use crate::audio::input::{ChannelMode, DeviceInfo};
use crate::audio::{AnalysisSettings, AudioFeatures};
use crate::engine::Engine;
use crate::modulation::{Curve, ModSlot, ModSource, Param};
use crate::record::ffmpeg::{self, Codec};
use crate::record::realtime::RecordSettings;
use crate::scenes::TransitionStyle;
use crate::theme::Harmony;

/// Requests the control panel hands back to the app; everything else is edited in place.
pub enum Action {
    SelectScene(usize),
    NextScene,
    OpenAudio { device: Option<String>, mode: ChannelMode },
    RefreshDevices,
    /// Enter fullscreen on a monitor index, or leave fullscreen with `None`.
    Fullscreen(Option<usize>),
    StartRecording,
    StopRecording,
    SavePreset(String),
    LoadPreset(PathBuf),
    RefreshPresets,
    LoadTheme(PathBuf),
    RefreshThemes,
    SaveTheme,
}

#[derive(Clone, Copy)]
pub struct InputInfo<'a> {
    pub device: Option<&'a str>,
    pub channels: u16,
    pub sample_rate: u32,
    pub mode: ChannelMode,
    pub error: Option<&'a str>,
    pub peak: f32,
    pub overruns: u64,
    pub samples: u64,
}

#[derive(Clone)]
pub struct RecordInfo {
    pub active: bool,
    pub seconds: f64,
    pub frames: u64,
    pub duplicated: u64,
    pub skipped: u64,
    pub events: usize,
    pub dir: Option<String>,
    pub status: String,
}

#[derive(Clone)]
pub struct Stats {
    pub fps: f32,
    pub frame_ms: f32,
    pub render_size: (u32, u32),
    pub adapter: String,
}

pub struct PanelCtx<'a> {
    pub engine: &'a mut Engine,
    pub analysis: &'a mut AnalysisSettings,
    pub features: &'a AudioFeatures,
    pub input: InputInfo<'a>,
    pub record: RecordInfo,
    pub stats: Stats,
    pub fullscreen: bool,
    /// Latest video frame for matte preview / eyedropper (RGBA8).
    pub video_preview: Option<&'a (u32, u32, Vec<u8>)>,
}

pub struct Panel {
    pub devices: Vec<DeviceInfo>,
    pub device_choice: Option<String>,
    pub mode_choice: ChannelMode,
    pub preset_name: String,
    pub presets: Vec<PathBuf>,
    pub themes: Vec<PathBuf>,
    pub monitors: Vec<String>,
    pub monitor_choice: usize,
    pub record: RecordSettings,
    encoders: Vec<(Codec, bool)>,
    ffmpeg_ok: bool,
    peak_hold: f32,
    beat_glow: f32,
    /// Brush radius in UV (0..1 of width).
    pub brush_radius: f32,
    pub brush_erase: bool,
    pub eyedropper: bool,
    preview_tex: Option<egui::TextureHandle>,
}

const RESOLUTIONS: [(&str, (u32, u32)); 4] = [("720p", (1280, 720)), ("1080p", (1920, 1080)), ("1440p", (2560, 1440)), ("4K UHD", (3840, 2160))];

impl Panel {
    pub fn new(devices: Vec<DeviceInfo>, presets: Vec<PathBuf>, themes: Vec<PathBuf>, monitors: Vec<String>) -> Self {
        let ffmpeg_ok = ffmpeg::ffmpeg_available();
        let encoders = Codec::ALL.iter().map(|&c| (c, ffmpeg_ok && ffmpeg::has_encoder(c))).collect::<Vec<_>>();
        let mut record = RecordSettings::default();
        if !encoders.iter().any(|&(c, ok)| ok && c == record.codec) {
            record.codec = Codec::H264;
        }
        Self {
            devices,
            device_choice: None,
            mode_choice: ChannelMode::MixAll,
            preset_name: "my-preset".into(),
            presets,
            themes,
            monitors,
            monitor_choice: 0,
            record,
            encoders,
            ffmpeg_ok,
            peak_hold: 0.0,
            beat_glow: 0.0,
            brush_radius: 0.04,
            brush_erase: false,
            eyedropper: false,
            preview_tex: None,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cx: PanelCtx) -> Vec<Action> {
        let mut actions = Vec::new();
        let PanelCtx { engine, analysis, features, input, record, stats, fullscreen, video_preview } = cx;
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        self.peak_hold = (self.peak_hold - dt * 0.4).max(input.peak);
        self.beat_glow = if features.beat > 0.9 { 1.0 } else { (self.beat_glow - dt * 4.0).max(0.0) };

        egui::Panel::top("header").show(ui, |ui| self.header(ui, engine, features, &record, &stats));
        egui::Panel::left("left").resizable(true).default_size(340.0).show(ui, |ui| {
            ScrollArea::vertical().id_salt("left-scroll").show(ui, |ui| {
                self.audio_section(ui, analysis, features, &input, &mut actions);
                self.output_section(ui, engine, &stats, fullscreen, &mut actions);
                self.record_section(ui, &record, &mut actions);
                self.preset_section(ui, &mut actions);
                self.theme_section(ui, engine, &mut actions);
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().id_salt("main-scroll").show(ui, |ui| {
                scene_section(ui, engine, &mut actions);
                param_section(ui, engine);
                post_section(ui, engine);
                self.video_matte_section(ui, engine, video_preview);
            });
        });
        actions
    }

    fn header(&self, ui: &mut Ui, engine: &Engine, f: &AudioFeatures, record: &RecordInfo, stats: &Stats) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("A V R").size(17.0).color(ACCENT).extra_letter_spacing(5.0).strong());
            ui.label(theme::label("realtime audio-visual engine"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::mono(format!("{:>5.1} FPS {:>5.2} MS", stats.fps, stats.frame_ms)));
                ui.separator();
                if record.active {
                    ui.label(RichText::new(format!("● REC {}", format_time(record.seconds))).color(DANGER).family(egui::FontFamily::Monospace));
                    ui.separator();
                }
                let scene = engine.scene_names()[engine.target_scene()].to_uppercase();
                let state = if engine.pending.is_some() {
                    "ARMED".to_string()
                } else if let Some(t) = &engine.transition {
                    format!("MIX {:>3.0}%", t.progress * 100.0)
                } else {
                    "LIVE".to_string()
                };
                ui.label(theme::mono(format!("{scene} · {state}")));
                ui.separator();
                ui.label(theme::mono(format!("T {:>7.1}s · F {}", engine.time(), engine.frame())).size(10.5).color(MUTED));
                ui.separator();
                beat_dot(ui, self.beat_glow);
                let conf_color = if f.beat_confidence > 0.5 { ICE } else { MUTED };
                ui.label(RichText::new(format!("{:>5.1} BPM", f.bpm)).family(egui::FontFamily::Monospace).size(13.0).color(conf_color));
            });
        });
        ui.add_space(2.0);
    }

    fn audio_section(&mut self, ui: &mut Ui, analysis: &mut AnalysisSettings, f: &AudioFeatures, input: &InputInfo, actions: &mut Vec<Action>) {
        section(ui, "Input", |ui| {
            let current = self.device_choice.clone().unwrap_or_else(|| "System default".into());
            let mut open = false;
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("device").width(220.0).selected_text(current).show_ui(ui, |ui| {
                    if ui.selectable_label(self.device_choice.is_none(), "System default").clicked() {
                        self.device_choice = None;
                        open = true;
                    }
                    for d in &self.devices {
                        let text = format!("{}{}  ·  {} ch", if d.is_default { "* " } else { "" }, d.name, d.channels);
                        if ui.selectable_label(self.device_choice.as_deref() == Some(&d.name), text).clicked() {
                            self.device_choice = Some(d.name.clone());
                            self.mode_choice = ChannelMode::MixAll;
                            open = true;
                        }
                    }
                });
                if ui.small_button("RESCAN").clicked() {
                    actions.push(Action::RefreshDevices);
                }
            });
            ComboBox::from_id_salt("channels").width(220.0).selected_text(input.mode.label()).show_ui(ui, |ui| {
                for m in ChannelMode::all_for(input.channels.max(1)) {
                    if ui.selectable_label(m == input.mode, m.label()).clicked() {
                        self.mode_choice = m;
                        open = true;
                    }
                }
            });
            if open {
                actions.push(Action::OpenAudio { device: self.device_choice.clone(), mode: self.mode_choice });
            }
            match (input.error, input.device) {
                (Some(e), _) => {
                    ui.label(RichText::new(format!("NO INPUT · {e}")).color(DANGER).size(11.0));
                }
                (None, Some(name)) => {
                    let mut status = format!("{name} · {} CH · {} HZ · {}k samp", input.channels, input.sample_rate, input.samples / 1000);
                    if input.overruns > 0 {
                        status += &format!(" · {} OVERRUNS", input.overruns);
                    }
                    ui.label(theme::mono(status).size(10.5).color(MUTED));
                }
                _ => {}
            }

            ui.add_space(4.0);
            let clip = self.peak_hold > 0.98;
            meter(ui, "Peak", input.peak.sqrt(), self.peak_hold.sqrt(), if clip { DANGER } else { ICE }, if clip { "CLIP".into() } else { db_text(input.peak) });
            meter(ui, "Level", f.rms, f.rms, ACCENT, format!("{:.2}", f.rms));
            meter(ui, "Presence", f.presence, f.presence, ICE, format!("{:.2}  {:+.0} dB", f.presence, f.level_db));
            meter(ui, "Bass", f.bass, f.bass, ACCENT, format!("{:.2}", f.bass));
            meter(ui, "Mid", f.mid, f.mid, ACCENT, format!("{:.2}", f.mid));
            meter(ui, "High", f.high, f.high, ACCENT, format!("{:.2}", f.high));
            meter(ui, "Flux", f.flux, f.flux, WARN, format!("{:.2}", f.flux));
            meter(ui, "Bright", f.centroid, f.centroid, ICE, format!("{:.2}", f.centroid));
            meter(ui, "Hit", f.transient, f.transient, WARN, format!("{:.2}", f.transient));
            meter(ui, "Pad", f.sustain, f.sustain, ICE, format!("{:.2}", f.sustain));
            meter(ui, "Flat", f.flatness, f.flatness, MUTED, format!("{:.2}", f.flatness));
            meter(ui, "Pitch", f.f0_norm, f.f0_norm, ACCENT, format!("{:.0} Hz · v{:.2}", f.f0_hz, f.voiced));
            spectrum(ui, f);
            chroma_meter(ui, f);
            ui.label(theme::mono(format!(
                "TEMPO {:.1} BPM · CONF {:.2} · BEAT {} · 1/8 {:.2} · KEY {:.2}",
                f.bpm,
                f.beat_confidence,
                f.beat_count,
                f.eighth_beat,
                f.key
            ))
            .size(10.5));
        });

        section(ui, "Analysis", |ui| {
            ui.add(Slider::new(&mut analysis.gain_db, -24.0..=24.0).text("gain dB"));
            ui.checkbox(&mut analysis.agc, "Auto gain (AGC)");
            ui.add(Slider::new(&mut analysis.range_db, 18.0..=72.0).text("range dB"));
            ui.add(Slider::new(&mut analysis.attack_ms, 1.0..=60.0).text("attack ms"));
            ui.add(Slider::new(&mut analysis.release_ms, 20.0..=1000.0).logarithmic(true).text("release ms"));
            ui.add(Slider::new(&mut analysis.tilt_db_per_octave, 0.0..=6.0).text("tilt dB/oct"));
            ui.add(Slider::new(&mut analysis.onset_sensitivity, 0.0..=1.0).text("onset sens"));
            ui.add_space(4.0);
            ui.label(theme::label("silence gate (absolute level, ignores AGC)"));
            ui.add(Slider::new(&mut analysis.silence_db, -70.0..=-20.0).text("silence dB"));
            ui.add(Slider::new(&mut analysis.presence_knee_db, 2.0..=24.0).text("presence knee dB"));
            ui.add(Slider::new(&mut analysis.presence_attack_ms, 5.0..=200.0).text("presence attack ms"));
            ui.add(Slider::new(&mut analysis.presence_release_ms, 50.0..=2000.0).logarithmic(true).text("presence release ms"));
        });
    }

    fn output_section(&mut self, ui: &mut Ui, _engine: &Engine, stats: &Stats, fullscreen: bool, actions: &mut Vec<Action>) {
        section(ui, "Output", |ui| {
            ui.horizontal(|ui| {
                let name = self.monitors.get(self.monitor_choice).cloned().unwrap_or_else(|| "?".into());
                ComboBox::from_id_salt("monitor").width(200.0).selected_text(name).show_ui(ui, |ui| {
                    for (i, m) in self.monitors.iter().enumerate() {
                        ui.selectable_value(&mut self.monitor_choice, i, format!("{}: {m}", i + 1));
                    }
                });
                let label = if fullscreen { "WINDOWED" } else { "FULLSCREEN" };
                if ui.button(label).clicked() {
                    actions.push(Action::Fullscreen(if fullscreen { None } else { Some(self.monitor_choice) }));
                }
            });
            let (w, h) = stats.render_size;
            ui.label(theme::mono(format!("RENDER {w}x{h} · {}", stats.adapter)).size(10.5).color(MUTED));
            ui.label(theme::label("1-9 scene · space next · f fullscreen · tab panel · r rec · p preset · t theme"));
        });
    }

    fn record_section(&mut self, ui: &mut Ui, record: &RecordInfo, actions: &mut Vec<Action>) {
        section(ui, "Record", |ui| {
            if !self.ffmpeg_ok {
                ui.label(RichText::new("UNAVAILABLE · ffmpeg not found on PATH (brew install ffmpeg)").color(WARN).size(11.0));
                return;
            }
            ui.add_enabled_ui(!record.active, |ui| {
                ui.horizontal(|ui| {
                    let res = RESOLUTIONS.iter().find(|r| r.1 == self.record.size).map(|r| r.0).unwrap_or("custom");
                    ComboBox::from_id_salt("rec-res").width(80.0).selected_text(res).show_ui(ui, |ui| {
                        for (name, size) in RESOLUTIONS {
                            ui.selectable_value(&mut self.record.size, size, name);
                        }
                    });
                    ComboBox::from_id_salt("rec-fps").width(60.0).selected_text(format!("{} fps", self.record.fps)).show_ui(ui, |ui| {
                        for fps in [24, 30, 50, 60] {
                            ui.selectable_value(&mut self.record.fps, fps, format!("{fps} fps"));
                        }
                    });
                });
                ComboBox::from_id_salt("rec-codec").width(220.0).selected_text(self.record.codec.label()).show_ui(ui, |ui| {
                    for &(codec, ok) in &self.encoders {
                        let text = if ok { codec.label().to_string() } else { format!("{} · not in this ffmpeg", codec.label()) };
                        ui.add_enabled_ui(ok, |ui| ui.selectable_value(&mut self.record.codec, codec, text));
                    }
                });
            });
            ui.horizontal(|ui| {
                if record.active {
                    let stop = egui::Button::new(RichText::new("■ STOP").color(DANGER)).stroke(Stroke::new(1.0, DANGER));
                    if ui.add(stop).clicked() {
                        actions.push(Action::StopRecording);
                    }
                    ui.label(theme::mono(format!("{} · {} FR", format_time(record.seconds), record.frames)));
                } else if ui.add(egui::Button::new(RichText::new("● RECORD").color(ACCENT)).stroke(Stroke::new(1.0, ACCENT)).fill(theme::accent(0.08))).clicked() {
                    actions.push(Action::StartRecording);
                }
            });
            if record.active {
                ui.label(theme::mono(format!("DUP {} · SKIP {} · EVENTS {}", record.duplicated, record.skipped, record.events)).size(10.5).color(MUTED));
                if let Some(d) = &record.dir {
                    ui.label(theme::mono(d.clone()).size(10.5).color(MUTED));
                }
            }
            if !record.status.is_empty() {
                ui.label(RichText::new(&record.status).size(11.0).color(if record.status.contains("failed") { DANGER } else { ICE }));
            }
            ui.label(theme::label("frame-perfect 4K re-render of a take:"));
            ui.label(theme::mono("spectrane render --audio <take>/audio.wav --session <take>/session.ron --out take-4k.mp4").size(10.0).color(MUTED));
        });
    }

    fn preset_section(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        section(ui, "Presets", |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.preset_name).desired_width(170.0));
                if ui.button("SAVE").clicked() && !self.preset_name.trim().is_empty() {
                    actions.push(Action::SavePreset(self.preset_name.trim().to_string()));
                }
                if ui.small_button("↻").on_hover_text("Rescan presets folder").clicked() {
                    actions.push(Action::RefreshPresets);
                }
            });
            if self.presets.is_empty() {
                ui.label(theme::label("no presets yet"));
            }
            for p in &self.presets {
                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if ui.selectable_label(false, theme::mono(name.clone())).clicked() {
                    self.preset_name = name;
                    actions.push(Action::LoadPreset(p.clone()));
                }
            }
        });
    }

    fn theme_section(&mut self, ui: &mut Ui, engine: &mut Engine, actions: &mut Vec<Action>) {
        section(ui, "Theme", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(engine.theme.name.to_uppercase()).color(ACCENT).extra_letter_spacing(1.5));
                if ui.button("SAVE").clicked() {
                    actions.push(Action::SaveTheme);
                }
                if ui.small_button("↻").on_hover_text("Rescan themes folder").clicked() {
                    actions.push(Action::RefreshThemes);
                }
            });
            ui.label(theme::mono(format!("{} · hue {:.2}", engine.theme.harmony.label(), engine.theme.hue)).size(10.5).color(MUTED));
            if self.themes.is_empty() {
                ui.label(theme::label("no themes yet"));
            }
            for p in &self.themes {
                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let selected = name == engine.theme.name;
                if ui.selectable_label(selected, theme::mono(name)).clicked() {
                    actions.push(Action::LoadTheme(p.clone()));
                }
            }
            ui.add_space(4.0);
            ui.label(theme::label("live tweaks — SAVE writes themes/<name>.ron"));
            let mut dirty = false;
            let before = engine.theme.clone();
            ComboBox::from_id_salt("harmony")
                .selected_text(engine.theme.harmony.label())
                .show_ui(ui, |ui| {
                    for h in Harmony::ALL {
                        if ui.selectable_value(&mut engine.theme.harmony, h, h.label()).changed() {
                            dirty = true;
                        }
                    }
                });
            dirty |= ui.add(Slider::new(&mut engine.theme.hue, 0.0..=1.0).text("hue")).changed();
            dirty |= ui.add(Slider::new(&mut engine.theme.saturation, 0.0..=1.5).text("saturation")).changed();
            dirty |= ui.add(Slider::new(&mut engine.theme.value, 0.1..=1.0).text("value")).changed();
            dirty |= ui.add(Slider::new(&mut engine.theme.temperature, -1.0..=1.0).text("temperature")).changed();
            dirty |= ui.add(Slider::new(&mut engine.theme.contrast, 0.1..=1.2).text("contrast")).changed();
            if dirty || engine.theme != before {
                engine.globals.upload_theme(&engine.queue, &engine.theme);
            }
        });
    }
}

fn scene_section(ui: &mut Ui, engine: &mut Engine, actions: &mut Vec<Action>) {
    section(ui, "Scenes", |ui| {
        let target = engine.target_scene();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, name) in engine.scene_names().iter().enumerate() {
                let selected = i == target;
                let label = if i < 9 { format!("{}  {}", i + 1, name.to_uppercase()) } else { name.to_uppercase() };
                let text = RichText::new(label).extra_letter_spacing(1.0).color(if selected { ACCENT } else { ICE });
                let mut button = egui::Button::new(text).min_size(vec2(108.0, 28.0));
                if selected {
                    button = button.fill(theme::accent(0.12)).stroke(Stroke::new(1.0, ACCENT));
                }
                if ui.add(button).clicked() {
                    actions.push(Action::SelectScene(i));
                }
            }
            if ui.add(egui::Button::new("NEXT ▸").min_size(vec2(70.0, 28.0))).clicked() {
                actions.push(Action::NextScene);
            }
        });
        let ts = &mut engine.transition_settings;
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("transition-style").selected_text(ts.style.label()).show_ui(ui, |ui| {
                for s in TransitionStyle::ALL {
                    ui.selectable_value(&mut ts.style, s, s.label());
                }
            });
            ui.add(Slider::new(&mut ts.duration, 0.0..=8.0).text("fade s"));
            ui.checkbox(&mut ts.on_beat, "On beat");
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut ts.auto_switch, "Auto advance every");
            ui.add_enabled(ts.auto_switch, Slider::new(&mut ts.auto_beats, 4..=128).text("beats"));
        });
    });
}

fn param_section(ui: &mut Ui, engine: &mut Engine) {
    let target = engine.target_scene();
    let scene = &mut engine.scenes[target];
    let title = format!("{} parameters", scene.name());
    let params = scene.params();
    section(ui, &title, |ui| {
        for i in 0..params.params.len() {
            let live = (params.value(i) - params.params[i].min) / (params.params[i].max - params.params[i].min).max(1e-6);
            param_row(ui, i, &mut params.params[i], live);
        }
    });
}

fn param_row(ui: &mut Ui, index: usize, p: &mut Param, live: f32) {
    ui.push_id(index, |ui| {
        ui.horizontal(|ui| {
            ui.add_sized([128.0, 18.0], egui::Label::new(RichText::new(&p.name).color(ICE)).truncate());
            let mut slider = Slider::new(&mut p.base, p.min..=p.max);
            if p.integer {
                slider = slider.step_by(1.0).fixed_decimals(0);
            }
            ui.add(slider);
            live_bar(ui, live);
            let mods_label = if p.mods.is_empty() { "+ MOD".to_string() } else { format!("MOD ×{}", p.mods.len()) };
            let open_id = ui.scope_id().with("mods-open");
            let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
            let color = if p.mods.is_empty() { MUTED } else { ACCENT };
            if ui.add(egui::Button::new(RichText::new(mods_label).size(10.5).color(color)).small()).clicked() {
                open = !open;
                if open && p.mods.is_empty() {
                    p.mods.push(ModSlot::new(ModSource::Bass, 0.25));
                }
            }
            ui.data_mut(|d| d.insert_temp(open_id, open));
        });
        let open = ui.data(|d| d.get_temp::<bool>(ui.scope_id().with("mods-open"))).unwrap_or(false);
        if open {
            let mut remove = None;
            egui::Frame::new().fill(BG_1).stroke(theme::line()).inner_margin(6.0).show(ui, |ui| {
                for (j, slot) in p.mods.iter_mut().enumerate() {
                    ui.push_id(j, |ui| {
                        if mod_slot_row(ui, slot) {
                            remove = Some(j);
                        }
                    });
                }
                if ui.small_button("+ ADD SOURCE").clicked() {
                    p.mods.push(ModSlot::new(ModSource::Onset, 0.2));
                }
            });
            if let Some(j) = remove {
                p.mods.remove(j);
            }
        }
    });
}

/// Returns true when the slot should be removed.
fn mod_slot_row(ui: &mut Ui, slot: &mut ModSlot) -> bool {
    let mut remove = false;
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("source").width(110.0).selected_text(slot.source.label()).show_ui(ui, |ui| {
            for src in ModSource::ALL {
                let same = std::mem::discriminant(&src) == std::mem::discriminant(&slot.source);
                let text = match src {
                    ModSource::Band(_) => "Band".to_string(),
                    ModSource::Chroma(_) => "Chroma".to_string(),
                    _ => src.label(),
                };
                if ui.selectable_label(same, text).clicked() && !same {
                    slot.source = src;
                }
            }
        });
        if let ModSource::Band(b) = &mut slot.source {
            ui.add(Slider::new(b, 0..=63).text("band"));
        }
        if let ModSource::Chroma(c) = &mut slot.source {
            ui.add(Slider::new(c, 0..=11).text("pc"));
        }
        ui.add(Slider::new(&mut slot.amount, -1.0..=1.0).text("amt"));
        ComboBox::from_id_salt("curve").width(70.0).selected_text(slot.curve.label()).show_ui(ui, |ui| {
            for c in Curve::ALL {
                ui.selectable_value(&mut slot.curve, c, c.label());
            }
        });
        ui.add(egui::DragValue::new(&mut slot.smooth_ms).range(0.0..=2000.0).speed(2.0).suffix(" ms"));
        if ui.add(egui::Button::new(RichText::new("✕").color(DANGER)).small()).clicked() {
            remove = true;
        }
    });
    remove
}

impl Panel {
    fn video_matte_section(&mut self, ui: &mut Ui, engine: &mut Engine, preview: Option<&(u32, u32, Vec<u8>)>) {
        section(ui, "Video matte", |ui| {
            {
                let key_on = engine.source_comp_settings.key_enabled;
                ui.checkbox(&mut engine.source_comp_settings.key_enabled, "Chroma key");
                ui.add_enabled_ui(key_on, |ui| {
                    let sc = &mut engine.source_comp_settings;
                    let mut rgb = Color32::from_rgb(
                        (sc.key_color[0] * 255.0) as u8,
                        (sc.key_color[1] * 255.0) as u8,
                        (sc.key_color[2] * 255.0) as u8,
                    );
                    ui.horizontal(|ui| {
                        if ui.color_edit_button_srgba(&mut rgb).changed() {
                            sc.key_color = [rgb.r() as f32 / 255.0, rgb.g() as f32 / 255.0, rgb.b() as f32 / 255.0];
                        }
                        ui.label(theme::label("key colour"));
                    });
                    ui.add(Slider::new(&mut sc.key_range, 0.0..=1.0).text("range"));
                    ui.add(Slider::new(&mut sc.key_soft, 0.0..=0.5).text("soft"));
                });
                ui.checkbox(&mut engine.source_comp_settings.mask_enabled, "Exclude mask");
            }
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.brush_erase, false, "PAINT");
                ui.selectable_value(&mut self.brush_erase, true, "ERASE");
                ui.checkbox(&mut self.eyedropper, "Eyedropper");
            });
            ui.add(Slider::new(&mut self.brush_radius, 0.01..=0.15).text("brush"));
            ui.horizontal(|ui| {
                if ui.button("CLEAR MASK").clicked() {
                    engine.exclude_mask.clear();
                    engine.sync_exclude_mask();
                    engine.source_comp_settings.mask_enabled = true;
                }
                if ui.button("INVERT").clicked() {
                    engine.exclude_mask.invert();
                    engine.sync_exclude_mask();
                    engine.source_comp_settings.mask_enabled = true;
                }
            });

            if let Some((w, h, rgba)) = preview {
                let color = egui::ColorImage::from_rgba_unmultiplied([*w as usize, *h as usize], rgba);
                match &mut self.preview_tex {
                    Some(tex) => tex.set(color, Default::default()),
                    None => self.preview_tex = Some(ui.ctx().load_texture("video-matte-preview", color, Default::default())),
                }
                let brush = self.brush_radius;
                let erase = self.brush_erase;
                let eyedrop = self.eyedropper;
                if let Some(tex) = &self.preview_tex {
                    let max_w = ui.available_width().min(420.0);
                    let aspect = *w as f32 / (*h as f32).max(1.0);
                    let size = vec2(max_w, max_w / aspect);
                    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
                    ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    ui.painter().rect_stroke(rect, 0.0, theme::line(), egui::StrokeKind::Inside);

                    if let Some(pos) = response.interact_pointer_pos() {
                        let uv = [(pos.x - rect.left()) / rect.width(), (pos.y - rect.top()) / rect.height()];
                        if uv[0] >= 0.0 && uv[0] <= 1.0 && uv[1] >= 0.0 && uv[1] <= 1.0 {
                            if eyedrop && response.clicked() {
                                let px = ((uv[0] * *w as f32) as u32).min(w - 1);
                                let py = ((uv[1] * *h as f32) as u32).min(h - 1);
                                let i = ((py * *w + px) * 4) as usize;
                                if i + 2 < rgba.len() {
                                    engine.source_comp_settings.key_color =
                                        [rgba[i] as f32 / 255.0, rgba[i + 1] as f32 / 255.0, rgba[i + 2] as f32 / 255.0];
                                    engine.source_comp_settings.key_enabled = true;
                                    self.eyedropper = false;
                                }
                            } else if !eyedrop && (response.dragged() || response.clicked()) {
                                engine.exclude_mask.paint_disk([uv[0], uv[1]], brush, erase);
                                engine.sync_exclude_mask();
                                engine.source_comp_settings.mask_enabled = true;
                            }
                        }
                    }
                }
            } else {
                ui.label(theme::label("No video frame yet — start Performance/Studio with a camera or file."));
            }
        });
    }
}

fn post_section(ui: &mut Ui, engine: &mut Engine) {
    let p = &mut engine.post_settings;
    section(ui, "Post", |ui| {
        egui::Grid::new("post-grid").num_columns(2).spacing(vec2(18.0, 4.0)).show(ui, |ui| {
            ui.add(Slider::new(&mut p.exposure, 0.1..=4.0).logarithmic(true).text("exposure"));
            ui.add(Slider::new(&mut p.contrast, 0.0..=1.0).text("contrast"));
            ui.end_row();
            ui.add(Slider::new(&mut p.bloom, 0.0..=3.0).text("bloom"));
            ui.add(Slider::new(&mut p.saturation, 0.0..=2.0).text("saturation"));
            ui.end_row();
            ui.add(Slider::new(&mut p.threshold, 0.0..=4.0).text("bloom threshold"));
            ui.add(Slider::new(&mut p.chroma, 0.0..=3.0).text("chromatic"));
            ui.end_row();
            ui.add(Slider::new(&mut p.knee, 0.0..=1.0).text("bloom knee"));
            ui.add(Slider::new(&mut p.vignette, 0.0..=1.5).text("vignette"));
            ui.end_row();
            ui.add(Slider::new(&mut p.bloom_radius, 0.2..=2.0).text("bloom radius"));
            ui.add(Slider::new(&mut p.grain, 0.0..=1.5).text("grain"));
            ui.end_row();
            ui.add(Slider::new(&mut p.beat_flash, 0.0..=1.0).text("beat flash"));
            ui.add(Slider::new(&mut p.glitch, 0.0..=1.0).text("glitch"));
            ui.end_row();
            ui.add(Slider::new(&mut p.scanlines, 0.0..=1.0).text("scanlines"));
            ui.add(Slider::new(&mut p.posterize, 0.0..=1.0).text("posterize"));
            ui.end_row();
            ui.add(Slider::new(&mut p.rgb_split, 0.0..=1.0).text("rgb split"));
            ui.add(Slider::new(&mut p.kaleidoscope, 0.0..=1.0).text("kaleidoscope"));
            ui.end_row();
            ui.add(Slider::new(&mut p.edge_ink, 0.0..=1.0).text("edge ink"));
            ui.add(Slider::new(&mut p.swirl, 0.0..=1.0).text("swirl"));
            ui.end_row();
            ui.add(Slider::new(&mut p.frost, 0.0..=1.0).text("frost"));
            ui.end_row();
        });
    });
}

/// A hairline frame with a micro uppercase caption and corner ticks on opposite corners.
fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(4.0);
    let resp = egui::Frame::new().stroke(theme::line()).inner_margin(egui::Margin::symmetric(9, 7)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::label(title));
        ui.add_space(2.0);
        add(ui);
    });
    let r = resp.response.rect;
    let tick = Stroke::new(1.0, theme::accent(0.85));
    let p = ui.painter();
    let l = 7.0;
    p.line_segment([r.left_top(), r.left_top() + vec2(l, 0.0)], tick);
    p.line_segment([r.left_top(), r.left_top() + vec2(0.0, l)], tick);
    p.line_segment([r.right_bottom(), r.right_bottom() - vec2(l, 0.0)], tick);
    p.line_segment([r.right_bottom(), r.right_bottom() - vec2(0.0, l)], tick);
}

fn meter(ui: &mut Ui, name: &str, value: f32, hold: f32, color: Color32, readout: String) {
    ui.horizontal(|ui| {
        ui.add_sized([52.0, 14.0], egui::Label::new(theme::label(name)));
        let width = (ui.available_width() - 64.0).max(60.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 9.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 0.0, BG_1);
        p.rect_stroke(rect, 0.0, theme::line(), egui::StrokeKind::Inside);
        let fill = Rect::from_min_size(rect.min, vec2(rect.width() * value.clamp(0.0, 1.0), rect.height()));
        p.rect_filled(fill, 0.0, color.gamma_multiply(0.75));
        let hx = rect.left() + rect.width() * hold.clamp(0.0, 1.0);
        p.line_segment([pos2(hx, rect.top()), pos2(hx, rect.bottom())], Stroke::new(1.5, color));
        ui.label(theme::mono(readout).size(10.5));
    });
}

fn spectrum(ui: &mut Ui, f: &AudioFeatures) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 64.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, BG_1);
    p.rect_stroke(rect, 0.0, theme::line(), egui::StrokeKind::Inside);
    let n = f.bands.len();
    let bw = rect.width() / n as f32;
    for (i, &v) in f.bands.iter().enumerate() {
        let h = (rect.height() - 2.0) * v.clamp(0.0, 1.0);
        let x = rect.left() + i as f32 * bw;
        let bar = Rect::from_min_max(pos2(x + 0.5, rect.bottom() - 1.0 - h), pos2(x + bw - 0.5, rect.bottom() - 1.0));
        p.rect_filled(bar, 0.0, theme::accent(0.35 + 0.55 * v.clamp(0.0, 1.0)));
    }
    // Waveform overlay
    let pts: Vec<_> = f.wave.iter().enumerate().map(|(i, &s)| pos2(rect.left() + rect.width() * i as f32 / (f.wave.len() - 1) as f32, rect.center().y - s.clamp(-1.0, 1.0) * rect.height() * 0.45)).collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.0, theme::ice(0.5))));
}

fn chroma_meter(ui: &mut Ui, f: &AudioFeatures) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, BG_1);
    p.rect_stroke(rect, 0.0, theme::line(), egui::StrokeKind::Inside);
    let n = f.chroma.len();
    let bw = rect.width() / n as f32;
    let key_i = (f.key * 12.0).round() as usize % 12;
    for (i, &v) in f.chroma.iter().enumerate() {
        let h = (rect.height() - 2.0) * v.clamp(0.0, 1.0);
        let x = rect.left() + i as f32 * bw;
        let bar = Rect::from_min_max(pos2(x + 0.5, rect.bottom() - 1.0 - h), pos2(x + bw - 0.5, rect.bottom() - 1.0));
        let color = if i == key_i { ACCENT } else { theme::ice(0.45 + 0.4 * v.clamp(0.0, 1.0)) };
        p.rect_filled(bar, 0.0, color);
    }
}

fn live_bar(ui: &mut Ui, v: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(44.0, 6.0), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(rect, 0.0, theme::line(), egui::StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * v.clamp(0.0, 1.0), rect.height())), 0.0, theme::accent(0.8));
}

fn beat_dot(ui: &mut Ui, glow: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
    p.rect_filled(rect.shrink(3.0), 0.0, theme::accent(glow));
}

fn db_text(peak: f32) -> String {
    if peak <= 1e-5 { "-inf".into() } else { format!("{:.0} dB", 20.0 * peak.log10()) }
}

fn format_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}
