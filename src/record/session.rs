use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::audio::AnalysisSettings;
use crate::engine::Engine;
use crate::modulation::ParamState;
use crate::preset::Preset;
use crate::render::post::PostSettings;
use crate::scenes::TransitionSettings;

/// A control change captured during a live recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SessionEvent {
    /// The performer requested a scene (the transition then follows the replayed settings and beats).
    Scene { index: usize, name: String },
    Params { scene: String, params: Vec<ParamState> },
    Post(PostSettings),
    Transition(TransitionSettings),
    Analysis(AnalysisSettings),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimedEvent {
    /// Seconds on the recorded audio clock.
    pub t: f64,
    pub event: SessionEvent,
}

/// Everything needed to re-render a live performance offline: initial state plus timed edits.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub fps: u32,
    pub size: (u32, u32),
    pub duration: f64,
    pub initial: Preset,
    pub initial_scene: usize,
    pub events: Vec<TimedEvent>,
}

impl Session {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        ron::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?;
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }
}

/// Captures control changes by diffing the engine state once per frame,
/// so every edit path (UI, keyboard, presets) is recorded without special hooks.
pub struct SessionRecorder {
    session: Session,
    last: Preset,
    last_scene: usize,
}

impl SessionRecorder {
    pub fn new(initial: Preset, initial_scene: usize, fps: u32, size: (u32, u32)) -> Self {
        Self {
            session: Session { fps, size, duration: 0.0, initial: initial.clone(), initial_scene, events: vec![] },
            last: initial,
            last_scene: initial_scene,
        }
    }

    pub fn observe(&mut self, t: f64, current: &Preset, target_scene: usize) {
        let mut events = Vec::new();
        if current.analysis != self.last.analysis {
            events.push(SessionEvent::Analysis(current.analysis));
        }
        if current.transition != self.last.transition {
            events.push(SessionEvent::Transition(current.transition));
        }
        if current.post != self.last.post {
            events.push(SessionEvent::Post(current.post));
        }
        for (scene, params) in &current.scenes {
            if self.last.scenes.get(scene) != Some(params) {
                events.push(SessionEvent::Params { scene: scene.clone(), params: params.clone() });
            }
        }
        if target_scene != self.last_scene {
            events.push(SessionEvent::Scene { index: target_scene, name: current.active_scene.clone() });
            self.last_scene = target_scene;
        }
        self.session.events.extend(events.into_iter().map(|event| TimedEvent { t, event }));
        if current != &self.last {
            self.last = current.clone();
        }
    }

    pub fn event_count(&self) -> usize {
        self.session.events.len()
    }

    pub fn finish(mut self, duration: f64) -> Session {
        self.session.duration = duration;
        self.session
    }
}

/// Replays a session's events against an engine as time advances.
pub struct SessionPlayer {
    events: Vec<TimedEvent>,
    next: usize,
}

impl SessionPlayer {
    pub fn new(session: &Session) -> Self {
        Self { events: session.events.clone(), next: 0 }
    }

    pub fn apply_until(&mut self, t: f64, engine: &mut Engine, analysis: &mut AnalysisSettings) {
        while let Some(ev) = self.events.get(self.next) {
            if ev.t > t {
                break;
            }
            match &ev.event {
                SessionEvent::Scene { index, name } => {
                    let i = engine.scenes.iter().position(|s| s.name() == name).unwrap_or(*index);
                    engine.select(i);
                }
                SessionEvent::Params { scene, params } => {
                    if let Some(s) = engine.scenes.iter_mut().find(|s| s.name() == scene) {
                        s.params().apply_state(params);
                    }
                }
                SessionEvent::Post(p) => engine.post_settings = *p,
                SessionEvent::Transition(tr) => engine.transition_settings = *tr,
                SessionEvent::Analysis(a) => *analysis = *a,
            }
            self.next += 1;
        }
    }
}
