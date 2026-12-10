use std::path::PathBuf;

use egui::{Color32, ComboBox, RichText, ScrollArea, Slider, Ui, vec2};

use super::theme::{self, ACCENT, ICE, MUTED, WARN};
use crate::audio::input::{ChannelMode, DeviceInfo};
use crate::preset::list_presets;
use crate::project::{
    AudioSource, CompOrder, LookClip, Project, SessionMode, SourceCompStyle, VideoSource, list_projects, projects_dir,
};
use crate::scenes::TransitionStyle;
use crate::video::CameraInfo;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WizardStep {
    Mode,
    Audio,
    Video,
    Merge,
    Timeline,
    Review,
}

impl WizardStep {
    pub const ALL: [WizardStep; 6] = [
        WizardStep::Mode,
        WizardStep::Audio,
        WizardStep::Video,
        WizardStep::Merge,
        WizardStep::Timeline,
        WizardStep::Review,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WizardStep::Mode => "Mode",
            WizardStep::Audio => "Audio",
            WizardStep::Video => "Video",
            WizardStep::Merge => "Merge",
            WizardStep::Timeline => "Timeline",
            WizardStep::Review => "Review",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1).min(Self::ALL.len() - 1)]
    }

    pub fn prev(self) -> Self {
        Self::ALL[self.index().saturating_sub(1)]
    }
}

pub enum WizardAction {
    StartPerformance,
    StartStudio,
    Export,
    SaveProject,
    LoadProject(PathBuf),
    RefreshDevices,
    RefreshCameras,
    BackToSetup, // unused inside wizard; reserved for running panel
}

pub struct Wizard {
    pub step: WizardStep,
    pub project: Project,
    pub project_name: String,
    pub devices: Vec<DeviceInfo>,
    pub cameras: Vec<CameraInfo>,
    pub presets: Vec<PathBuf>,
    pub projects: Vec<PathBuf>,
    pub audio_file: String,
    pub video_file: String,
    pub status: String,
}

impl Wizard {
    pub fn new(devices: Vec<DeviceInfo>, cameras: Vec<CameraInfo>, project: Project) -> Self {
        let audio_file = match &project.audio {
            AudioSource::File { path } => path.display().to_string(),
            _ => String::new(),
        };
        let video_file = match &project.video {
            VideoSource::File { path } => path.display().to_string(),
            _ => String::new(),
        };
        Self {
            step: WizardStep::Mode,
            project_name: project.name.clone(),
            project,
            devices,
            cameras,
            presets: list_presets(),
            projects: list_projects(),
            audio_file,
            video_file,
            status: String::new(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui) -> Vec<WizardAction> {
        let mut actions = Vec::new();
        egui::Panel::top("wizard-header").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("A V R").size(18.0).color(ACCENT).extra_letter_spacing(5.0).strong());
                ui.label(RichText::new("SETUP").size(12.0).color(ICE).extra_letter_spacing(3.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(theme::mono(format!("STEP {} / {}", self.step.index() + 1, WizardStep::ALL.len())).size(11.0).color(MUTED));
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for s in WizardStep::ALL {
                    let selected = s == self.step;
                    let text = RichText::new(s.label().to_uppercase()).size(11.0).extra_letter_spacing(1.2).color(if selected { ACCENT } else { MUTED });
                    if ui.add(egui::Button::new(text).selected(selected)).clicked() {
                        self.step = s;
                    }
                }
            });
            ui.add_space(2.0);
        });

        egui::Panel::bottom("wizard-nav").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(self.step != WizardStep::Mode, egui::Button::new("◂ BACK")).clicked() {
                    self.step = self.step.prev();
                }
                if self.step != WizardStep::Review {
                    if ui.button("NEXT ▸").clicked() {
                        self.sync_paths();
                        self.step = self.step.next();
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.status.is_empty() {
                        ui.label(RichText::new(&self.status).size(11.0).color(WARN));
                    }
                });
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().id_salt("wizard-scroll").show(ui, |ui| {
                ui.set_max_width(720.0);
                match self.step {
                    WizardStep::Mode => self.step_mode(ui, &mut actions),
                    WizardStep::Audio => self.step_audio(ui, &mut actions),
                    WizardStep::Video => self.step_video(ui, &mut actions),
                    WizardStep::Merge => self.step_merge(ui),
                    WizardStep::Timeline => self.step_timeline(ui),
                    WizardStep::Review => self.step_review(ui, &mut actions),
                }
            });
        });
        actions
    }

    fn sync_paths(&mut self) {
        if !self.audio_file.trim().is_empty() {
            if matches!(self.project.mode, SessionMode::Studio) || matches!(self.project.audio, AudioSource::File { .. }) {
                self.project.audio = AudioSource::File { path: PathBuf::from(self.audio_file.trim()) };
            }
        }
        if !self.video_file.trim().is_empty() && matches!(self.project.video, VideoSource::File { .. } | VideoSource::None) {
            // only overwrite when user typed a path and selected File in video step
        }
        self.project.name = self.project_name.trim().to_string();
        if self.project.name.is_empty() {
            self.project.name = "untitled".into();
        }
        self.project.timeline.ensure_nonempty();
        self.project.timeline.sort_looks();
    }

    fn step_mode(&mut self, ui: &mut Ui, actions: &mut Vec<WizardAction>) {
        section(ui, "Session mode", |ui| {
            for m in SessionMode::ALL {
                let selected = self.project.mode == m;
                ui.horizontal(|ui| {
                    if ui.selectable_label(selected, RichText::new(m.label().to_uppercase()).extra_letter_spacing(1.5)).clicked() {
                        self.project.mode = m;
                        if m == SessionMode::Studio {
                            if matches!(self.project.audio, AudioSource::Device { .. }) {
                                self.project.audio = AudioSource::File { path: PathBuf::from(self.audio_file.clone()) };
                            }
                        }
                    }
                });
                ui.label(theme::label(m.blurb()));
                ui.add_space(8.0);
            }
        });
        section(ui, "Projects", |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.project_name).desired_width(200.0));
                if ui.button("SAVE").clicked() {
                    self.sync_paths();
                    actions.push(WizardAction::SaveProject);
                }
            });
            for p in &self.projects {
                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if ui.selectable_label(false, theme::mono(name)).clicked() {
                    actions.push(WizardAction::LoadProject(p.clone()));
                }
            }
            if self.projects.is_empty() {
                ui.label(theme::label(&format!("none yet — will write to {}", projects_dir().display())));
            }
        });
    }

    fn step_audio(&mut self, ui: &mut Ui, actions: &mut Vec<WizardAction>) {
        section(ui, "Audio source", |ui| {
            match self.project.mode {
                SessionMode::Performance => {
                    ui.label(theme::label("Live input device"));
                    let current = match &self.project.audio {
                        AudioSource::Device { name, .. } => name.clone().unwrap_or_else(|| "Default".into()),
                        _ => "Default".into(),
                    };
                    ComboBox::from_id_salt("wiz-device").selected_text(current).width(280.0).show_ui(ui, |ui| {
                        if ui.selectable_label(matches!(self.project.audio, AudioSource::Device { name: None, .. }), "Default input").clicked() {
                            self.project.audio = AudioSource::Device { name: None, mode: ChannelMode::MixAll };
                        }
                        for d in &self.devices {
                            let selected = matches!(&self.project.audio, AudioSource::Device { name: Some(n), .. } if n == &d.name);
                            if ui.selectable_label(selected, &d.name).clicked() {
                                self.project.audio = AudioSource::Device { name: Some(d.name.clone()), mode: ChannelMode::MixAll };
                            }
                        }
                    });
                    if ui.small_button("↻").clicked() {
                        actions.push(WizardAction::RefreshDevices);
                    }
                    let device_name = match &self.project.audio {
                        AudioSource::Device { name, .. } => name.clone(),
                        _ => None,
                    };
                    let ch = self
                        .devices
                        .iter()
                        .find(|d| match &device_name {
                            Some(n) => n == &d.name,
                            None => d.is_default,
                        })
                        .map(|d| d.channels)
                        .unwrap_or(2);
                    if let AudioSource::Device { mode, .. } = &mut self.project.audio {
                        ComboBox::from_id_salt("wiz-mode").selected_text(mode.label()).show_ui(ui, |ui| {
                            for m in ChannelMode::all_for(ch) {
                                ui.selectable_value(mode, m, m.label());
                            }
                        });
                    }
                }
                SessionMode::Studio => {
                    ui.label(theme::label("Audio file path (wav / mp3 / flac / m4a…)"));
                    ui.add(egui::TextEdit::singleline(&mut self.audio_file).desired_width(420.0));
                    self.project.audio = AudioSource::File { path: PathBuf::from(self.audio_file.trim()) };
                }
            }
        });
    }

    fn step_video(&mut self, ui: &mut Ui, actions: &mut Vec<WizardAction>) {
        section(ui, "Video source", |ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(matches!(self.project.video, VideoSource::None), "NONE").clicked() {
                    self.project.video = VideoSource::None;
                }
                if ui.selectable_label(matches!(self.project.video, VideoSource::Camera { .. }), "CAMERA").clicked() {
                    let cam = self.cameras.first().cloned();
                    self.project.video = match cam {
                        Some(c) => VideoSource::Camera { index: c.index, name: c.name },
                        None => VideoSource::Camera { index: 0, name: "Camera 0".into() },
                    };
                }
                if ui.selectable_label(matches!(self.project.video, VideoSource::File { .. }), "FILE").clicked() {
                    self.project.video = VideoSource::File { path: PathBuf::from(self.video_file.trim()) };
                }
            });
            match &mut self.project.video {
                VideoSource::None => {
                    ui.label(theme::label("Generated visuals only."));
                }
                VideoSource::Camera { index, name } => {
                    if ui.small_button("↻ cameras").clicked() {
                        actions.push(WizardAction::RefreshCameras);
                    }
                    ComboBox::from_id_salt("wiz-cam").selected_text(name.clone()).width(280.0).show_ui(ui, |ui| {
                        for c in &self.cameras {
                            if ui.selectable_label(*index == c.index, &c.name).clicked() {
                                *index = c.index;
                                *name = c.name.clone();
                            }
                        }
                    });
                    if self.cameras.is_empty() {
                        ui.label(RichText::new("No cameras found").color(WARN).size(11.0));
                    }
                }
                VideoSource::File { path } => {
                    ui.add(egui::TextEdit::singleline(&mut self.video_file).desired_width(420.0));
                    *path = PathBuf::from(self.video_file.trim());
                    ui.label(theme::label("Decoded via ffmpeg (must be on PATH)."));
                }
            }
        });
    }

    fn step_merge(&mut self, ui: &mut Ui) {
        section(ui, "Source merge", |ui| {
            if self.project.video.is_none() {
                ui.label(theme::label("No video source — merge is skipped at runtime."));
            }
            ComboBox::from_id_salt("wiz-comp")
                .selected_text(self.project.source_comp.style.label())
                .width(260.0)
                .show_ui(ui, |ui| {
                    for s in SourceCompStyle::ALL {
                        ui.selectable_value(&mut self.project.source_comp.style, s, s.label());
                    }
                });
            ui.label(theme::label(self.project.source_comp.style.blurb()));
            ui.add(Slider::new(&mut self.project.source_comp.amount, 0.0..=1.0).text("amount"));
            ComboBox::from_id_salt("wiz-order")
                .selected_text(self.project.source_comp.order.label())
                .show_ui(ui, |ui| {
                    for o in CompOrder::ALL {
                        ui.selectable_value(&mut self.project.source_comp.order, o, o.label());
                    }
                });
            ui.add(Slider::new(&mut self.project.source_comp.param_a, 0.0..=1.0).text("param A"));
            ui.add(Slider::new(&mut self.project.source_comp.param_b, 0.0..=1.0).text("param B"));
        });
        section(ui, "Chroma key / matte", |ui| {
            let sc = &mut self.project.source_comp;
            ui.checkbox(&mut sc.key_enabled, "Chroma key (any colour)");
            ui.add_enabled_ui(sc.key_enabled, |ui| {
                let mut rgb = Color32::from_rgb(
                    (sc.key_color[0] * 255.0) as u8,
                    (sc.key_color[1] * 255.0) as u8,
                    (sc.key_color[2] * 255.0) as u8,
                );
                if ui.color_edit_button_srgba(&mut rgb).changed() {
                    sc.key_color = [rgb.r() as f32 / 255.0, rgb.g() as f32 / 255.0, rgb.b() as f32 / 255.0];
                }
                ui.add(Slider::new(&mut sc.key_range, 0.0..=1.0).text("key range"));
                ui.add(Slider::new(&mut sc.key_soft, 0.0..=0.5).text("key soft"));
            });
            ui.checkbox(&mut sc.mask_enabled, "Freehand exclude mask");
            ui.label(theme::label("Paint exclude regions in Control while running (brush / eyedropper)."));
        });
    }

    fn step_timeline(&mut self, ui: &mut Ui) {
        section(ui, "Look timeline", |ui| {
            ui.checkbox(&mut self.project.timeline.auto_advance, "Auto-advance cues (Performance) / follow clock (Studio)");
            ui.horizontal(|ui| {
                if ui.button("ADD CLIP").clicked() {
                    let start = self.project.timeline.duration();
                    self.project.timeline.looks.push(LookClip {
                        preset: self.presets.first().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "01-nebula-silk".into()),
                        start,
                        duration: 16.0,
                        transition: Default::default(),
                    });
                }
                if ui.small_button("↻ presets").clicked() {
                    self.presets = list_presets();
                }
            });
            let mut remove = None;
            for (i, clip) in self.project.timeline.looks.iter_mut().enumerate() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(theme::mono(format!("#{i}")).color(ACCENT));
                    ComboBox::from_id_salt(format!("clip-preset-{i}"))
                        .selected_text(clip.preset.clone())
                        .width(200.0)
                        .show_ui(ui, |ui| {
                            for p in &self.presets {
                                let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                ui.selectable_value(&mut clip.preset, name.clone(), name);
                            }
                        });
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(Slider::new(&mut clip.start, 0.0..=600.0).text("start s"));
                    ui.add(Slider::new(&mut clip.duration, 0.5..=120.0).text("dur s"));
                });
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt(format!("clip-tr-{i}"))
                        .selected_text(clip.transition.style.label())
                        .show_ui(ui, |ui| {
                            for s in TransitionStyle::ALL {
                                ui.selectable_value(&mut clip.transition.style, s, s.label());
                            }
                        });
                    ui.add(Slider::new(&mut clip.transition.duration, 0.0..=8.0).text("fade s"));
                    ui.checkbox(&mut clip.transition.on_beat, "on beat");
                });
            }
            if let Some(i) = remove {
                self.project.timeline.looks.remove(i);
                self.project.timeline.ensure_nonempty();
            }
            ui.label(theme::mono(format!("TOTAL {:.1}s · {} clips", self.project.timeline.duration(), self.project.timeline.looks.len())).size(11.0).color(MUTED));
        });
    }

    fn step_review(&mut self, ui: &mut Ui, actions: &mut Vec<WizardAction>) {
        self.sync_paths();
        section(ui, "Review", |ui| {
            ui.label(RichText::new(self.project.name.to_uppercase()).color(ACCENT).extra_letter_spacing(2.0));
            kv(ui, "Mode", self.project.mode.label());
            kv(ui, "Audio", &self.project.audio_summary());
            kv(ui, "Video", &self.project.video.label());
            kv(ui, "Merge", self.project.source_comp.style.label());
            kv(ui, "Clips", &format!("{}", self.project.timeline.looks.len()));
            kv(ui, "Theme", &self.project.theme);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if self.project.mode == SessionMode::Performance {
                    if ui.add(egui::Button::new(RichText::new("START PERFORMANCE").color(ACCENT)).min_size(vec2(200.0, 36.0))).clicked() {
                        actions.push(WizardAction::StartPerformance);
                    }
                } else if ui.add(egui::Button::new(RichText::new("START STUDIO").color(ACCENT)).min_size(vec2(180.0, 36.0))).clicked() {
                    actions.push(WizardAction::StartStudio);
                }
                if ui.add(egui::Button::new("EXPORT").min_size(vec2(100.0, 36.0))).clicked() {
                    actions.push(WizardAction::Export);
                }
                if ui.button("SAVE PROJECT").clicked() {
                    actions.push(WizardAction::SaveProject);
                }
            });
            ui.add_space(8.0);
            ui.label(theme::label("Export uses the project's audio file + timeline + optional video file (Studio)."));
            ui.horizontal(|ui| {
                let mut out = self.project.export.out.display().to_string();
                if ui.add(egui::TextEdit::singleline(&mut out).desired_width(280.0)).changed() {
                    self.project.export.out = PathBuf::from(out);
                }
                ui.add(Slider::new(&mut self.project.export.fps, 24..=60).text("fps"));
            });
        });
    }
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(8.0);
    ui.label(RichText::new(title.to_uppercase()).size(12.0).extra_letter_spacing(2.0).color(ICE));
    ui.add_space(4.0);
    add(ui);
    ui.add_space(10.0);
}

fn kv(ui: &mut Ui, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(theme::label(k));
        ui.label(theme::mono(v.to_string()).color(ICE));
    });
}
