//! Written sequence data is prepared off the audio thread. Each instrument
//! switches against its outgoing grid before the sequencer dispatches that pulse.
use crate::{
    Performance, VOICES,
    pattern::{Pattern, StepExpression},
    sequencing::TrackRate,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePatterns([WrittenTrack; VOICES]);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct WrittenTrack {
    notes: Option<Pattern>,
    #[serde(default)]
    expression: StepExpression,
    length: u8,
    rate: TrackRate,
    phase_offset: u8,
    use_generator: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generator: Option<crate::scene::Generator>,
}

impl ScenePatterns {
    pub fn capture(state: &Performance) -> Self {
        Self(std::array::from_fn(|i| WrittenTrack {
            notes: state.patterns[i],
            expression: state.expression[i],
            length: state.lengths[i],
            rate: state.channels[i].rate,
            phase_offset: state.offsets[i],
            generator: None,
            use_generator: state.generator_mask & (1 << i) != 0,
        }))
    }
    pub(crate) fn set_generators(&mut self, generators: [crate::scene::Generator; VOICES]) {
        for (track, generator) in self.0.iter_mut().zip(generators) {
            track.generator = Some(generator);
        }
    }

    pub fn valid(&self) -> bool {
        self.0.iter().all(|track| {
            (1..=crate::pattern::MAX_STEPS as u8).contains(&track.length)
                && track.phase_offset < 128
                && track.expression.valid()
                && track
                    .generator
                    .as_ref()
                    .is_none_or(crate::scene::Generator::valid)
                && track
                    .notes
                    .iter()
                    .flat_map(|p| p.0.iter())
                    .all(|&n| n == 0 || (24..=127).contains(&n))
        })
    }

    pub fn apply_track(&self, state: &mut Performance, voice: usize) {
        let t = &self.0[voice];
        if let Some(generator) = t.generator {
            generator.apply(&mut state.channels[voice]);
        }
        state.patterns[voice] = t.notes;
        state.expression[voice] = t.expression;
        state.lengths[voice] = t.length;
        state.channels[voice].rate = t.rate;
        state.offsets[voice] = t.phase_offset;
        state.generator_mask =
            (state.generator_mask & !(1 << voice)) | (u8::from(t.use_generator) << voice);
    }
}

/// Separate storage keeps the 128-step expression lanes out of mixer snapshots.
pub type PatternSlots = [Option<std::sync::Arc<ScenePatterns>>; 4];

#[derive(Clone, Copy, Default)]
pub struct PatternSwitch {
    remaining: u8,
}
impl PatternSwitch {
    pub fn begin() -> Self {
        Self { remaining: u8::MAX }
    }
    pub fn pending(&self) -> bool {
        self.remaining != 0
    }

    /// Idle tracks can adopt their phrase immediately. Running tracks switch on
    /// the first step of a cycle, including their first onset after transport start.
    pub fn advance(&mut self, scene: &ScenePatterns, pulse: u64, state: &mut Performance) -> u8 {
        let changed = scene.switch_due(self.remaining, pulse, state);
        self.remaining &= !changed;
        changed
    }
}

/// Tracks already at the selected side keep playing their edited phrase.
/// Turning back before a boundary cancels just the outstanding switches.
#[derive(Default)]
pub struct PhraseBlend {
    at_target: u8,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutedPhrases {
    pub start: std::sync::Arc<ScenePatterns>,
    pub target: std::sync::Arc<ScenePatterns>,
    pub target_mask: u8,
}

impl PhraseBlend {
    pub fn resume(target_mask: u8) -> Self {
        Self {
            at_target: target_mask,
        }
    }

    pub fn advance(
        &mut self,
        target: bool,
        scene: &ScenePatterns,
        pulse: u64,
        state: &mut Performance,
    ) -> u8 {
        let pending = if target {
            !self.at_target
        } else {
            self.at_target
        };
        let changed = scene.switch_due(pending, pulse, state);
        self.at_target ^= changed;
        changed
    }
}

impl ScenePatterns {
    fn switch_due(&self, pending: u8, pulse: u64, state: &mut Performance) -> u8 {
        if pending == 0 {
            return 0;
        }
        let mut changed = 0;
        for voice in 0..VOICES {
            let bit = 1 << voice;
            if pending & bit != 0
                && (!state.running
                    || voice >= state.active_channels()
                    || crate::arrangement::track_step(state, voice, pulse)
                        .is_some_and(|(step, len)| step.is_multiple_of(u64::from(len))))
            {
                self.apply_track(state, voice);
                changed |= bit;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_recall_restores_every_lane_and_leaves_generator_and_sound_edits_live() {
        let mut original = Performance {
            running: false,
            channel_count: 1,
            ..Default::default()
        };
        original.lengths[7] = 128;
        original.patterns[7] = Some(Pattern::default());
        original.patterns[7].as_mut().unwrap().0[127] = 79;
        original.channels[7].rate = TrackRate::EighthTriplet;
        original.offsets[7] = 19;
        original.generator_mask |= 1 << 7;
        let lanes = &mut original.expression[7];
        lanes.accents.0[127] = 93;
        lanes.chance.0[127] = 40;
        lanes.ratchets.0[127] = 3;
        lanes.gates.0[127] = 63;
        lanes.duration.0[127] = 4;
        lanes.timing.0[127] = 9;
        lanes.velocity.0[127] = 31;
        lanes.glide_ms.0[127] = 82;
        lanes.locks.harmonics.0[127] = 78;
        let saved = ScenePatterns::capture(&original);
        assert!(saved.valid());
        let restored: ScenePatterns =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        let mut live = Performance {
            running: false,
            channel_count: 1,
            ..Default::default()
        };
        live.tempo = 143;
        live.channels[7].engine = 17;
        live.channels[7].mutations = 39;
        let mut change = PatternSwitch::begin();
        assert_eq!(change.advance(&restored, 1, &mut live), 255);
        assert!(!change.pending());
        original.tempo = 143;
        original.channels[7].engine = 17;
        original.channels[7].mutations = 39;
        assert_eq!(live, original);
        live.expression[7].chance.0[127] = 98;
        assert_eq!(change.advance(&restored, 2, &mut live), 0);
        assert_eq!(live.expression[7].chance.0[127], 98);
        let mut bad = restored;
        bad.0[7].expression.chance.0[127] = 101;
        assert!(!bad.valid());
    }
}
