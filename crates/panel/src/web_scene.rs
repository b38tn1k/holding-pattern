//! Selective scene captures and recalls share the panel's slots and audio clock.
use super::Controls;
use axum::{Json, http::StatusCode};
use music::scene::{MAX_RECALL_BARS, MixScope, MixerScene, RecallTime};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) async fn options() -> Json<serde_json::Value> {
    let all_groups = MixScope::GROUPS
        .into_iter()
        .reduce(MixScope::union)
        .unwrap();
    let scopes = [
        (all_groups, "All groups".to_owned()),
        (MixScope::Phrases, "Written phrases".to_owned()),
        (MixScope::Transport, "Transport".to_owned()),
        (MixScope::Routing, "MIDI and CV routing".to_owned()),
    ]
    .into_iter()
    .chain(
        MixScope::OPTIONS
            .into_iter()
            .filter(|s| {
                *s != all_groups
                    && *s != MixScope::Phrases
                    && *s != MixScope::Transport
                    && *s != MixScope::Routing
            })
            .map(|s| (s, s.label())),
    )
    .collect::<Vec<_>>();
    Json(serde_json::json!({
        "scopes": scopes,
        "timings": RecallTime::ALL.map(|t| (t,t.name())),
        "max_bars": MAX_RECALL_BARS
    }))
}

#[derive(Default)]
pub(super) struct Cache {
    snapshots: [Option<MixerScene>; 4],
    patterns: music::scene_patterns::PatternSlots,
    versions: [String; 4],
}

#[derive(Serialize)]
pub(super) struct Slot {
    state: &'static str,
    scope: Option<MixScope>,
    version: String,
}

impl Cache {
    pub fn read(&mut self, c: &Controls) -> [Slot; 4] {
        std::array::from_fn(|i| {
            let scene = c.mixer_scenes[i];
            let patterns = &c.scene_patterns[i];
            let same_patterns = match (&self.patterns[i], patterns) {
                (None, None) => true,
                (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                _ => false,
            };
            if self.snapshots[i] != scene || !same_patterns {
                let mut hash = DefaultHasher::new();
                serde_json::to_vec(&scene)
                    .expect("scene is serializable")
                    .hash(&mut hash);
                if let Some(patterns) = patterns {
                    serde_json::to_vec(patterns)
                        .expect("serializable scene patterns")
                        .hash(&mut hash);
                }
                self.patterns[i] = patterns.clone();
                self.versions[i] =
                    scene.map_or_else(String::new, |_| format!("{:016x}", hash.finish()));
                self.snapshots[i] = scene;
            }
            Slot {
                state: c.scene_slot_state(i),
                scope: scene.map(|s| s.scope),
                version: self.versions[i].clone(),
            }
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Capture {
        scope: MixScope,
    },
    Copy {
        destination: usize,
        destination_version: String,
    },
    Recall {
        timing: RecallTime,
        bars: u8,
    },
}
#[derive(Deserialize)]
pub(super) struct Edit {
    project: String,
    slot: usize,
    version: String,
    #[serde(flatten)]
    action: Action,
}

fn index(slot: usize) -> Result<usize, StatusCode> {
    slot.checked_sub(1)
        .filter(|s| *s < 4)
        .ok_or(StatusCode::NOT_FOUND)
}
impl Edit {
    pub fn apply(
        self,
        c: &mut Controls,
        voice: usize,
        cache: &mut Cache,
    ) -> Result<(), StatusCode> {
        let i = index(self.slot)?;
        let slots = cache.read(c);
        if self.project != c.project_name || self.version != slots[i].version {
            return Err(StatusCode::CONFLICT);
        }
        match self.action {
            Action::Capture { scope } => {
                c.capture_scene(i, scope, voice);
            }
            Action::Copy {
                destination,
                destination_version,
            } => {
                let to = index(destination)?;
                if i == to {
                    return Err(StatusCode::UNPROCESSABLE_ENTITY);
                }
                if destination_version != slots[to].version {
                    return Err(StatusCode::CONFLICT);
                }
                c.mixer_scenes[to] = Some(c.mixer_scenes[i].ok_or(StatusCode::CONFLICT)?);
                c.scene_patterns[to] = c.scene_patterns[i].clone();
                c.status = format!("Copied mix {} to {}", self.slot, destination);
            }
            Action::Recall { timing, bars } => {
                if !(1..=MAX_RECALL_BARS).contains(&bars) {
                    return Err(StatusCode::UNPROCESSABLE_ENTITY);
                }
                if c.chain_id() != 0 || c.live_blend_active() || c.mixer_scenes[i].is_none() {
                    return Err(StatusCode::CONFLICT);
                }
                c.scene_bars = bars;
                c.scene_timing = timing;
                c.recall_slot(i, voice);
            }
        }
        Ok(())
    }
}

use music::scene_chain::{ChainStep, MAX_STEPS};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum ChainAction {
    Replace { steps: Vec<ChainStep> },
    Start,
    Stop,
}

#[derive(Deserialize)]
pub(super) struct ChainEdit {
    project: String,
    previous: Vec<ChainStep>,
    run: u64,
    #[serde(flatten)]
    action: ChainAction,
}
impl ChainEdit {
    pub fn apply(self, c: &mut Controls, audio_ready: bool) -> Result<(), StatusCode> {
        if self.project != c.project_name
            || self.previous != c.scene_chain
            || self.run != c.chain_id()
        {
            return Err(StatusCode::CONFLICT);
        }
        match self.action {
            ChainAction::Replace { steps } if self.run == 0 => {
                if steps.len() > MAX_STEPS || !steps.iter().all(ChainStep::valid) {
                    return Err(StatusCode::UNPROCESSABLE_ENTITY);
                }
                c.replace_chain(steps);
            }
            ChainAction::Start if self.run == 0 && !c.live_blend_active() => {
                if !audio_ready {
                    return Err(StatusCode::SERVICE_UNAVAILABLE);
                }
                c.start_chain(audio_ready)
                    .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
            }
            ChainAction::Stop if self.run != 0 => c.stop_chain(),
            _ => return Err(StatusCode::CONFLICT),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::scene_patterns::ScenePatterns;

    #[test]
    fn copied_written_phrases_recall_while_stopped_and_mixer_only_copy_clears_them() {
        let mut c = Controls::default();
        c.sound.running = false;
        c.sound.patterns[7] = Some([72; 16].into());
        c.mixer_scenes[0] = Some(MixerScene::capture(&c.sound));
        c.scene_patterns[0] = Some(ScenePatterns::capture(&c.sound).into());
        c.mixer_scenes[2] = c.mixer_scenes[0];
        let mut cache = Cache::default();
        let mut copy = |c: &mut Controls, source: usize| {
            let slots = cache.read(c);
            Edit {
                project: c.project_name.clone(),
                slot: source + 1,
                version: slots[source].version.clone(),
                action: Action::Copy {
                    destination: 2,
                    destination_version: slots[1].version.clone(),
                },
            }
            .apply(c, 0, &mut cache)
            .unwrap();
        };
        copy(&mut c, 0);
        c.scene_timing = RecallTime::Immediate;
        c.sound.patterns[7] = None;
        c.recall_slot(1, 0);
        assert_eq!(c.sound.patterns[7].unwrap().0[0], 72);
        assert!(!c.sound.running);
        copy(&mut c, 2);
        c.sound.patterns[7] = None;
        c.recall_slot(1, 0);
        assert!(c.sound.patterns[7].is_none());
    }
}
