use anyhow::Result;

use crate::engine::Engine;
use crate::preset::Preset;
use crate::project::{LookClip, Timeline};

/// Drives look-clip application on a shared audio clock for Studio / Export / Performance cues.
pub struct TimelinePlayer {
    last_clip: Option<usize>,
    /// Performance cue index when not using wall-clock auto advance.
    pub cue: usize,
}

impl Default for TimelinePlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelinePlayer {
    pub fn new() -> Self {
        Self { last_clip: None, cue: 0 }
    }

    pub fn reset(&mut self) {
        self.last_clip = None;
        self.cue = 0;
    }

    #[allow(dead_code)]
    pub fn cue_clip<'a>(&self, timeline: &'a Timeline) -> Option<&'a LookClip> {
        timeline.looks.get(self.cue)
    }

    pub fn next_cue(&mut self, timeline: &Timeline) {
        if timeline.looks.is_empty() {
            self.cue = 0;
            return;
        }
        self.cue = (self.cue + 1) % timeline.looks.len();
    }

    #[allow(dead_code)]
    pub fn prev_cue(&mut self, timeline: &Timeline) {
        if timeline.looks.is_empty() {
            self.cue = 0;
            return;
        }
        self.cue = if self.cue == 0 { timeline.looks.len() - 1 } else { self.cue - 1 };
    }

    /// Apply the clip active at time `t` (Studio / Export / auto Performance).
    pub fn apply_at(&mut self, timeline: &Timeline, t: f64, engine: &mut Engine, immediate_first: bool) -> Result<()> {
        let Some((idx, clip)) = timeline.clip_at(t) else {
            return Ok(());
        };
        if self.last_clip == Some(idx) {
            return Ok(());
        }
        let immediate = self.last_clip.is_none() && immediate_first;
        apply_clip(engine, clip, immediate)?;
        // Arm transition settings for the exit into the next clip.
        engine.transition_settings = clip.transition;
        self.last_clip = Some(idx);
        self.cue = idx;
        Ok(())
    }

    /// Apply the current Performance cue (manual advance).
    pub fn apply_cue(&mut self, timeline: &Timeline, engine: &mut Engine, immediate: bool) -> Result<()> {
        let Some(clip) = timeline.looks.get(self.cue) else {
            return Ok(());
        };
        apply_clip(engine, clip, immediate)?;
        engine.transition_settings = clip.transition;
        self.last_clip = Some(self.cue);
        Ok(())
    }
}

fn apply_clip(engine: &mut Engine, clip: &LookClip, immediate: bool) -> Result<()> {
    let path = clip.resolve_preset_path();
    let preset = Preset::load(&path)?;
    engine.apply_preset(&preset, immediate);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::LookClip;
    use crate::scenes::TransitionSettings;

    #[test]
    fn advances_cue_circular() {
        let tl = Timeline {
            looks: vec![
                LookClip { preset: "a".into(), start: 0.0, duration: 1.0, transition: TransitionSettings::default() },
                LookClip { preset: "b".into(), start: 1.0, duration: 1.0, transition: TransitionSettings::default() },
            ],
            auto_advance: false,
        };
        let mut p = TimelinePlayer::new();
        assert_eq!(p.cue, 0);
        p.next_cue(&tl);
        assert_eq!(p.cue, 1);
        p.next_cue(&tl);
        assert_eq!(p.cue, 0);
    }
}
