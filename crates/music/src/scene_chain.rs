//! Ordered mixer scenes, driven by the same transport pulses as the instruments.
use crate::{
    Performance,
    generative::Random,
    scene::{FadeCurve, MixerScene, RecallTime, SceneFade},
};
use serde::{Deserialize, Serialize};

pub const MAX_STEPS: usize = 16;

#[derive(Clone, Copy, Default, PartialEq, Debug, Deserialize, Serialize)]
pub enum Follow {
    #[default]
    Next,
    Restart,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct ChainStep {
    /// One-based scene slot, as shown on the panel.
    pub slot: u8,
    pub hold_bars: u8,
    pub fade_bars: u8,
    pub curve: FadeCurve,
    pub repeats: u8,
    pub advance_chance: u8,
    pub follow: Follow,
}

impl Default for ChainStep {
    fn default() -> Self {
        Self {
            slot: 1,
            hold_bars: 1,
            fade_bars: 0,
            curve: FadeCurve::Linear,
            repeats: 1,
            advance_chance: 100,
            follow: Follow::Next,
        }
    }
}
impl ChainStep {
    pub fn valid(&self) -> bool {
        (1..=4).contains(&self.slot)
            && (1..=64).contains(&self.hold_bars)
            && self.fade_bars <= 64
            && (1..=64).contains(&self.repeats)
            && self.advance_chance <= 100
    }
}

/// A validated copy keeps the audio callback independent of project storage.
#[derive(Clone, Copy)]
pub struct ChainPlan {
    steps: [ChainStep; MAX_STEPS],
    length: usize,
    scenes: [Option<MixerScene>; 4],
}

impl ChainPlan {
    pub fn sample_slots(&self) -> impl Iterator<Item = u8> + '_ {
        self.steps[..self.length]
            .iter()
            .filter_map(|s| self.scenes[usize::from(s.slot - 1)].as_ref())
            .flat_map(MixerScene::sample_slots)
    }

    pub fn prepare_with_patterns(
        steps: &[ChainStep],
        mut scenes: [Option<MixerScene>; 4],
        patterns: &mut crate::scene_patterns::PatternSlots,
    ) -> Result<Self, &'static str> {
        for (scene, attachment) in scenes.iter_mut().zip(patterns) {
            if let (Some(scene), Some(phrases)) = (scene, attachment) {
                scene.schedule_with_phrases(phrases);
            }
        }
        Self::prepare(steps, scenes)
    }

    pub fn prepare(
        steps: &[ChainStep],
        scenes: [Option<MixerScene>; 4],
    ) -> Result<Self, &'static str> {
        if steps.is_empty() {
            return Err("Scene chain empty");
        }
        if steps.len() > MAX_STEPS || !steps.iter().all(ChainStep::valid) {
            return Err("Invalid scene chain");
        }
        if steps
            .iter()
            .any(|s| scenes[usize::from(s.slot - 1)].is_none())
        {
            return Err("Chain uses empty mix");
        }
        let mut plan = Self {
            steps: [ChainStep::default(); MAX_STEPS],
            length: steps.len(),
            scenes,
        };
        plan.steps[..steps.len()].copy_from_slice(steps);
        Ok(plan)
    }
}

pub struct ChainPlayer {
    plan: ChainPlan,
    seed: u64,
    random: Random,
    step: usize,
    holding: u16,
    fade: Option<SceneFade>,
    started: bool,
    entered: bool,
    pattern_switch: crate::scene_patterns::PatternSwitch,
    pattern_slot: usize,
    finished: bool,
    restart: u32,
}

impl ChainPlayer {
    pub fn sample_slots(&self) -> impl Iterator<Item = u8> + '_ {
        self.plan.sample_slots()
    }

    pub fn new(plan: ChainPlan, seed: u64) -> Self {
        Self {
            plan,
            seed,
            random: Random(seed),
            step: 0,
            holding: 0,
            fade: None,
            started: false,
            entered: false,
            pattern_switch: Default::default(),
            pattern_slot: 0,
            finished: false,
            restart: 0,
        }
    }

    pub fn finished(&self) -> bool {
        self.finished && !self.pattern_switch.pending()
    }

    pub fn pattern_slot(&self) -> usize {
        self.pattern_slot
    }
    pub fn step(&self) -> usize {
        self.step
    }
    pub fn fade_percent(&self) -> Option<u8> {
        self.fade.as_ref().map(|fade| fade.percent)
    }
    pub fn slot(&self) -> u8 {
        self.plan.steps[self.step].slot
    }

    fn enter(&mut self, pulse: u64, state: &mut Performance) -> MixerScene {
        let step = self.plan.steps[self.step];
        let target = self.plan.scenes[usize::from(step.slot - 1)].unwrap();
        self.holding = u16::from(step.hold_bars) * u16::from(step.repeats);
        self.started = true;
        self.entered = true;
        if step.fade_bars == 0 {
            target.recall(state);
            target
        } else {
            let mut fade = SceneFade::start_for_scene(0, pulse, step.fade_bars, &target, state);
            fade.curve = step.curve;
            let current = fade.current();
            self.fade = Some(fade);
            current
        }
    }

    /// A later scene with written phrases replaces any tracks still waiting for
    /// the previous ones. Mixer-only entries let those pending switches finish.
    pub fn advance_with_patterns(
        &mut self,
        pulse: u64,
        state: &mut Performance,
        slots: &crate::scene_patterns::PatternSlots,
    ) -> (Option<MixerScene>, u8) {
        let mix = self.advance(pulse, state);
        if self.entered {
            let slot = usize::from(self.slot() - 1);
            if slots[slot].is_some() {
                self.pattern_slot = slot;
                self.pattern_switch = crate::scene_patterns::PatternSwitch::begin();
            }
        }
        if self.pattern_switch.pending()
            && let Some(scene) = &slots[self.pattern_slot]
        {
            return (mix, self.pattern_switch.advance(scene, pulse, state));
        }
        (mix, 0)
    }

    /// Call once for each pulse emitted by the audio clock. Dropping the player
    /// leaves the current mix in place for a manual recall or another chain.
    pub fn advance(&mut self, pulse: u64, state: &mut Performance) -> Option<MixerScene> {
        self.entered = false;
        if self.finished || !state.running {
            return None;
        }
        if self.restart != state.restart {
            self.random = Random(self.seed);
            self.step = 0;
            self.started = false;
            self.fade = None;
            self.restart = state.restart;
            self.pattern_switch = Default::default();
        }
        let step = self.plan.steps[self.step];
        if let Some(fade) = &mut self.fade {
            let target = self.plan.scenes[usize::from(step.slot - 1)].unwrap();
            if !fade.advance(pulse, &target, state) {
                return None;
            }
            let mix = fade.current();
            if fade.percent == 100 {
                self.fade = None;
            }
            return Some(mix);
        }
        if !RecallTime::Bar.due_pulse(state, 0, pulse) {
            return None;
        }
        if !self.started {
            return Some(self.enter(pulse, state));
        }
        self.holding -= 1;
        if self.holding > 0 {
            return None;
        }
        if !self.random.chance(step.advance_chance) {
            self.holding = u16::from(step.hold_bars);
            return None;
        }
        match step.follow {
            Follow::Next if self.step + 1 < self.plan.length => self.step += 1,
            Follow::Restart => self.step = 0,
            _ => {
                self.finished = true;
                return None;
            }
        }
        Some(self.enter(pulse, state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::MixScope;
    const BAR: u64 = 16 * crate::sequencing::PULSES_PER_STEP;

    #[test]
    fn repeats_fades_and_holds_run_on_distinct_boundaries() {
        let mut state = Performance {
            reverb: 0,
            ..Default::default()
        };
        let a = MixerScene::capture(&state);
        state.reverb = 100;
        let mut b = MixerScene::capture(&state);
        b.scope = MixScope::Effects;
        let steps = [
            ChainStep {
                repeats: 2,
                ..Default::default()
            },
            ChainStep {
                slot: 2,
                fade_bars: 1,
                hold_bars: 2,
                ..Default::default()
            },
        ];
        let plan = ChainPlan::prepare(&steps, [Some(a), Some(b), None, None]).unwrap();
        let mut chain = ChainPlayer::new(plan, 0);
        for pulse in 1..=6 * BAR {
            if pulse == BAR + 1 {
                state.channels[0].pan = -72;
            }
            chain.advance(pulse, &mut state);
            let value = if pulse < BAR {
                100
            } else {
                (pulse.saturating_sub(3 * BAR).min(BAR) * 100 / BAR) as u8
            };
            assert_eq!(state.reverb, value, "pulse {pulse}");
            if pulse > BAR {
                assert_eq!(state.channels[0].pan, -72);
            }
            assert_eq!(chain.step(), usize::from(pulse >= 3 * BAR));
            assert_eq!(chain.finished(), pulse == 6 * BAR);
        }
    }

    #[test]
    fn each_chain_curve_preserves_the_duration_and_discrete_endpoint() {
        let legacy: ChainStep = serde_json::from_str(r#"{"fade_bars":1}"#).unwrap();
        assert_eq!(legacy.curve, FadeCurve::Linear);
        for (curve, midpoint) in [
            (FadeCurve::Linear, 50),
            (FadeCurve::EaseIn, 25),
            (FadeCurve::EaseOut, 75),
        ] {
            let mut state = Performance {
                master: 100,
                ..Default::default()
            };
            state.channels[0].mute = true;
            let scene = MixerScene::capture(&state);
            state.master = 0;
            state.channels[0].mute = false;
            let step = ChainStep { curve, ..legacy };
            let plan = ChainPlan::prepare(&[step], [Some(scene), None, None, None]).unwrap();
            let mut chain = ChainPlayer::new(plan, 0);
            for pulse in 0..=2 * BAR {
                chain.advance(pulse, &mut state);
                if pulse == BAR / 2 {
                    assert_eq!(state.master, midpoint);
                }
                assert_eq!(state.channels[0].mute, pulse >= BAR);
                assert_eq!(chain.finished(), pulse == 2 * BAR);
            }
            assert_eq!(state.master, 100);
        }
    }

    #[test]
    fn seeded_follow_retries_and_missing_slots_are_checked() {
        let scene = MixerScene::capture(&Performance::default());
        let scenes = [Some(scene), Some(scene), None, None];
        assert!(ChainPlan::prepare(&[], scenes).is_err());
        assert!(
            ChainPlan::prepare(
                &[ChainStep {
                    slot: 4,
                    ..Default::default()
                }],
                scenes
            )
            .is_err()
        );
        let steps = [
            ChainStep {
                advance_chance: 37,
                ..Default::default()
            },
            ChainStep {
                slot: 2,
                follow: Follow::Restart,
                ..Default::default()
            },
        ];
        let plan = ChainPlan::prepare(&steps, scenes).unwrap();
        let mut player = ChainPlayer::new(plan, 3576);
        let mut state = Performance::default();
        let mut draws = Random(3576);
        let mut slot = 1;
        for bar in 0..128 {
            if bar != 0 {
                let chance = if slot == 1 { 37 } else { 100 };
                if draws.chance(chance) {
                    slot = 3 - slot;
                }
            }
            player.advance(bar * BAR, &mut state);
            assert_eq!(player.slot(), slot);
        }
    }
}
