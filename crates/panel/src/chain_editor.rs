//! Button-only scene-chain editing and transport.
use super::Controls;
use music::scene::FadeCurve;
use music::scene_chain::{ChainPlan, ChainStep, Follow, MAX_STEPS};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub(super) struct ChainEditor {
    pub open: bool,
    step: usize,
    field: usize,
    pub run_id: u64,
    playing: Option<usize>,
    request: Option<crate::audio::ChainRequest>,
    patterns: Option<std::sync::Arc<music::scene_patterns::PatternSlots>>,
    ack: u64,
}
impl Controls {
    pub(crate) fn take_chain_request(&mut self) -> Option<crate::audio::ChainRequest> {
        self.chain_editor.request.take()
    }

    pub(crate) fn scene_cursor(&self) -> crate::audio::SceneCursor {
        crate::audio::SceneCursor {
            cv_ack: self.cv_ack,
            link_tempo_command: self.link_tempo_command,
            chain_id: self.chain_editor.run_id,
            chain_ack: self.chain_editor.ack,
            blend_id: self.blend_bank.as_ref().map_or(0, |b| b.id),
            blend_ack: self.blend_ack,
            at_target: self.scene_blend.is_some_and(|b| b.amount == 100),
        }
    }

    pub(crate) fn chain_id(&self) -> u64 {
        self.chain_editor.run_id
    }

    pub(crate) fn replace_chain(&mut self, steps: Vec<ChainStep>) {
        self.chain_editor.step = self.chain_editor.step.min(steps.len().saturating_sub(1));
        self.chain_editor.playing = None;
        self.scene_chain = steps;
    }

    pub(crate) fn playing_chain_step(&self) -> Option<usize> {
        self.chain_editor.playing.map(|n| n + 1)
    }

    pub(crate) fn start_chain(&mut self, audio_ready: bool) -> Result<(), &'static str> {
        let mut patterns = self.scene_patterns.clone();
        let plan =
            ChainPlan::prepare_with_patterns(&self.scene_chain, self.mixer_scenes, &mut patterns)?;
        if !audio_ready {
            return Err("Audio unavailable");
        }
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let ed = &mut self.chain_editor;
        ed.run_id = NEXT.fetch_add(1, Ordering::Relaxed);
        ed.playing = None;
        let patterns = std::sync::Arc::new(patterns);
        ed.patterns = Some(patterns.clone());
        ed.ack = 0;
        ed.request = Some(crate::audio::ChainRequest {
            id: ed.run_id,
            plan,
            seed: self.sound.seed,
            patterns,
        });
        self.queued_scene = None;
        self.queued_slot = None;
        self.sound.running = true;
        self.status = "Start on next bar".into();
        Ok(())
    }

    pub(crate) fn stop_chain(&mut self) {
        self.chain_editor.run_id = 0;
        self.chain_editor.request = None;
        self.status = "Chain stopped".into();
    }

    pub(crate) fn receive_chain(&mut self, update: crate::audio::ChainUpdate) -> bool {
        if self.chain_id() != update.id {
            return false;
        }
        self.apply_scene(&update.mix);
        if let Some(slots) = &self.chain_editor.patterns {
            update
                .patterns
                .apply_since(self.chain_editor.ack, slots, &mut self.sound);
            self.chain_editor.ack = update.patterns.sequence;
        }
        self.chain_editor.playing = Some(update.step);
        if update.finished {
            self.chain_editor.run_id = 0;
            self.last_recalled_slot = Some(usize::from(self.scene_chain[update.step].slot - 1));
            self.status = "Chain finished".into();
        } else {
            let slot = self.scene_chain[update.step].slot;
            self.status = update.fade_percent.map_or_else(
                || format!("Playing mix {slot}"),
                |at| format!("Mix {slot} · Fade {at}%"),
            );
        }
        true
    }

    pub(super) fn chain_button(&mut self, code: i32) {
        let ed = &mut self.chain_editor;
        self.status.clear();
        match code {
            4 | 5 => {
                *ed = ChainEditor::default();
            }
            9 | 11 if ed.run_id != 0 => self.stop_chain(),
            9 | 11 => {
                if let Err(message) = self.start_chain(self.morph_audio) {
                    self.status = message.into();
                }
            }
            key @ (2 | 3 | 8)
                if ed.run_id == 0 && ed.field == 8 && !self.scene_chain.is_empty() =>
            {
                let slot = usize::from(self.scene_chain[ed.step].slot - 1);
                if key == 2 {
                    self.scene_patterns[slot] = None;
                    self.status = format!("Cleared patterns · mix {}", slot + 1);
                } else if self.mixer_scenes[slot].is_some() {
                    self.scene_patterns[slot] = Some(std::sync::Arc::new(
                        music::scene_patterns::ScenePatterns::capture(&self.sound),
                    ));
                    self.status = format!("Stored patterns · mix {}", slot + 1);
                } else {
                    self.status = "Capture the mix slot first".into();
                }
            }
            8 if !self.scene_chain.is_empty() => {
                let slot = usize::from(self.scene_chain[ed.step].slot - 1);
                if self.mixer_scenes[slot].is_some() {
                    self.stop_chain();
                    self.recall_slot_at(slot, self.voice, music::scene::RecallTime::Immediate);
                } else {
                    self.status = "Empty mix slot".into();
                }
            }
            0 | 1 if ed.run_id == 0 => ed.field = (ed.field + if code == 0 { 8 } else { 1 }) % 9,
            6 if ed.run_id == 0 && self.scene_chain.len() < MAX_STEPS => {
                if !self.scene_chain.is_empty() {
                    ed.step += 1;
                }
                self.scene_chain.insert(
                    ed.step,
                    ChainStep {
                        slot: (self.scene_slot + 1) as u8,
                        ..Default::default()
                    },
                );
                ed.field = 1;
            }
            7 if ed.run_id == 0 && !self.scene_chain.is_empty() => {
                self.scene_chain.remove(ed.step);
                ed.step = ed.step.min(self.scene_chain.len().saturating_sub(1));
            }
            2 | 3 if !self.scene_chain.is_empty() => {
                let delta = if code == 2 { -1 } else { 1 };
                let adjust = |v: u8, min: u8, max: u8| {
                    (i16::from(v) + delta).clamp(min.into(), max.into()) as u8
                };
                if ed.field == 0 || ed.run_id != 0 {
                    ed.step =
                        (ed.step as i16 + delta).rem_euclid(self.scene_chain.len() as i16) as usize;
                } else {
                    let s = &mut self.scene_chain[ed.step];
                    match ed.field {
                        1 => s.slot = adjust(s.slot, 1, 4),
                        2 => s.hold_bars = adjust(s.hold_bars, 1, 64),
                        3 => s.fade_bars = adjust(s.fade_bars, 0, 64),
                        4 => s.repeats = adjust(s.repeats, 1, 64),
                        5 => s.advance_chance = adjust(s.advance_chance, 0, 100),
                        7 => s.curve = super::cycle(&FadeCurve::ALL, s.curve, delta),
                        _ => {
                            s.follow = super::cycle(
                                &[Follow::Next, Follow::Restart, Follow::Stop],
                                s.follow,
                                delta,
                            )
                        }
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn chain_field(&self, offset: usize) -> (&'static str, String) {
        let ed = &self.chain_editor;
        let Some(s) = self.scene_chain.get(ed.step) else {
            return match offset {
                0 => ("Chain steps", "Empty".into()),
                1 => ("Add", "View".into()),
                _ => ("Maximum", MAX_STEPS.to_string()),
            };
        };
        let position = format!("{}/{}", ed.step + 1, self.scene_chain.len());
        if ed.run_id != 0 {
            return match offset {
                0 => ("Select step", position),
                1 => ("Recall mix", s.slot.to_string()),
                _ => (
                    "Playing",
                    ed.playing
                        .map_or_else(|| "Next bar".into(), |n| (n + 1).to_string()),
                ),
            };
        }
        if offset == 1 {
            return ("Position", format!("{position} · Mix {}", s.slot));
        }
        if offset == 2 {
            return ("Follow", format!("{:?}", s.follow));
        }
        match ed.field {
            0 => ("Chain step", position),
            1 => ("Mix slot", s.slot.to_string()),
            2 => ("Hold bars", s.hold_bars.to_string()),
            3 => ("Fade bars", s.fade_bars.to_string()),
            4 => ("Repeats", s.repeats.to_string()),
            5 => ("Advance", format!("{}%", s.advance_chance)),
            7 => ("Fade curve", s.curve.label().into()),
            6 => ("Follow action", format!("{:?}", s.follow)),
            _ => (
                "Written patterns",
                if self.scene_patterns[usize::from(s.slot - 1)].is_some() {
                    "Stored"
                } else {
                    "Empty"
                }
                .into(),
            ),
        }
    }
}
