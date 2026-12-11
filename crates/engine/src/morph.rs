//! Timed phrase previews, advanced by rendered samples.
use crate::{BLOCK, SAMPLE_RATE};
use music::{
    Performance,
    morph::{Context, Sweep, SweepTime},
    pattern::InstrumentPhrase,
};

pub(super) struct SweepPlayer {
    spec: Sweep,
    elapsed: u64,
    external_phase: Option<u64>,
    span: u64,
    position: u8,
    routed_position: Option<u8>,
    phrase: InstrumentPhrase,
}

impl SweepPlayer {
    pub fn new(spec: Sweep, state: &Performance) -> Option<Self> {
        let beat = u64::from(SAMPLE_RATE) * 60 * state.meter.steps_per_beat() / 4;
        let span = match spec.time {
            SweepTime::Beats(n) | SweepTime::LfoBeats(n) => beat * u64::from(n),
            SweepTime::Bars(n) => beat * u64::from(state.meter.beats) * u64::from(n),
            SweepTime::Seconds(n) => u64::from(SAMPLE_RATE) * u64::from(n),
            SweepTime::Manual => return None,
            SweepTime::Routed | SweepTime::Scenes => 1,
        };
        if spec.voice >= music::VOICES || span == 0 || spec.from > 100 || spec.to > 100 {
            return None;
        }
        if spec.resume.is_some_and(|p| !p.valid()) {
            return None;
        }
        let position = spec.resume.map_or(spec.from, |p| p.position);
        let phrase = music::morph::preview(
            &spec.a,
            &spec.b,
            position,
            spec.seed,
            spec.strategy,
            Context::for_track(state, spec.voice),
        )?;
        let elapsed = if matches!(spec.time, SweepTime::LfoBeats(_)) {
            let rising_phase = u64::from(spec.from) * span / 200;
            if spec.to == 0 {
                (span - rising_phase) % span
            } else {
                rising_phase
            }
        } else {
            0
        };
        Some(Self {
            spec,
            elapsed: spec.resume.map_or(elapsed, |p| p.elapsed),
            external_phase: None,
            span: spec.resume.map_or(span, |p| p.span),
            position,
            routed_position: spec.resume.and_then(|p| p.routed_position),
            phrase,
        })
    }
    // A note-triggered envelope can depend on the phrase it is morphing.
    // Read the resolved route after scheduling, then use it in the next DSP block.
    pub fn observe_routes(&mut self, state: &Performance) {
        if self.spec.time == SweepTime::Routed {
            self.routed_position = Some(state.channels[self.spec.voice].morph_position);
        }
    }
    pub fn observe_scene(&mut self, grid: &Performance) {
        if self.spec.time == SweepTime::Scenes {
            self.routed_position = grid
                .routed_blend
                .map(|_| grid.channels[self.spec.voice].morph_position);
        }
    }
    pub fn checkpoint(&self) -> (u32, music::morph::SweepPhase) {
        (
            self.spec.id,
            music::morph::SweepPhase {
                elapsed: self.elapsed,
                span: self.span,
                position: self.position,
                routed_position: self.routed_position,
            },
        )
    }
    pub fn progress(&self) -> (u32, u8) {
        (self.spec.id, self.position)
    }
    fn advance(&mut self, units: u64) {
        if matches!(self.spec.time, SweepTime::LfoBeats(_)) {
            self.elapsed = (self.elapsed + units % self.span) % self.span;
        } else {
            self.elapsed = self.elapsed.saturating_add(units).min(self.span);
        }
    }

    pub fn apply(&mut self, state: &mut Performance, timing: music::external_clock::Timing) {
        use music::external_clock::Timing;
        if let Timing::External(p) = timing {
            let phase = p.beat_phase();
            if let Some(prev) = self.external_phase.replace(phase)
                && state.running
                && !matches!(self.spec.time, SweepTime::Seconds(_))
            {
                self.advance(phase.saturating_sub(prev));
            }
        } else {
            self.external_phase = None;
        }

        let position = if matches!(self.spec.time, SweepTime::Routed | SweepTime::Scenes) {
            let value = self
                .routed_position
                .unwrap_or(state.channels[self.spec.voice].morph_position);
            if self.spec.to == 0 {
                100 - value
            } else {
                value
            }
        } else if matches!(self.spec.time, SweepTime::LfoBeats(_)) {
            let half_phase = self.elapsed.min(self.span - self.elapsed);
            ((200 * half_phase + self.span / 2) / self.span) as u8
        } else {
            let distance = u64::from(self.spec.from.abs_diff(self.spec.to));
            let travelled = (distance * self.elapsed / self.span) as u8;
            if self.spec.to >= self.spec.from {
                self.spec.from + travelled
            } else {
                self.spec.from - travelled
            }
        };
        if position != self.position {
            if let Some(phrase) = music::morph::preview(
                &self.spec.a,
                &self.spec.b,
                position,
                self.spec.seed,
                self.spec.strategy,
                Context::for_track(state, self.spec.voice),
            ) {
                self.phrase = phrase;
            }
            self.position = position;
        }
        self.phrase.apply(state, self.spec.voice);
        let increment = match self.spec.time {
            SweepTime::Seconds(_) => BLOCK as u64,
            _ if state.running && matches!(timing, Timing::Internal) => {
                BLOCK as u64 * u64::from(state.tempo)
            }
            _ => 0,
        };
        self.advance(increment);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::{
        morph::Strategy,
        pattern::{InstrumentPhrase, Pattern},
        sequencing::{BeatUnit, Meter},
    };
    #[test]
    fn triangle_cycles_from_current_amount_in_either_direction_and_holds_on_pause() {
        use music::external_clock::Timing;
        let mut state = Performance {
            tempo: 120,
            ..Default::default()
        };
        let mut a = InstrumentPhrase::capture(&state, 2);
        a.notes = Some(Pattern([48; 128]));
        let mut b = a;
        b.notes = Some(Pattern([72; 128]));
        for (to, phases) in [(100, [25, 75, 75, 25, 25]), (0, [25, 25, 75, 75, 25])] {
            let spec = Sweep {
                resume: None,
                id: 1,
                voice: 2,
                a,
                b,
                strategy: Strategy::Pitch,
                seed: 9,
                from: 25,
                to,
                time: SweepTime::LfoBeats(1),
            };
            let mut player = SweepPlayer::new(spec, &state).unwrap();
            for (i, expected) in phases.into_iter().enumerate() {
                for block in 0..250 {
                    state.running = true;
                    let mut applied = state;
                    player.apply(&mut applied, Timing::Internal);
                    if block == 0 {
                        assert_eq!(player.progress(), (1, expected));
                    }
                }
                if i == 1 {
                    state.running = false;
                    for _ in 0..500 {
                        player.apply(&mut state, Timing::Internal);
                        assert_eq!(player.progress().1, phases[2]);
                    }
                }
            }
        }
    }
    #[test]
    fn restored_sweep_matches_uninterrupted_blocks_on_both_triangle_slopes_and_routed_input() {
        use music::external_clock::Timing;
        let state = Performance::default();
        let mut a = InstrumentPhrase::capture(&state, 2);
        a.notes = Some(Pattern([42; 128]));
        let mut b = a;
        b.notes = Some(Pattern([72; 128]));
        for time in [
            SweepTime::LfoBeats(1),
            SweepTime::Seconds(1),
            SweepTime::Routed,
        ] {
            let spec = Sweep {
                id: 3,
                voice: 2,
                a,
                b,
                strategy: Strategy::Pitch,
                seed: 567,
                from: 33,
                to: 0,
                time,
                resume: None,
            };
            let mut live = SweepPlayer::new(spec, &state).unwrap();
            for count in [71, 529, 383] {
                for i in 0..count {
                    let mut next = state;
                    next.channels[2].morph_position = (i % 101) as u8;
                    live.apply(&mut next, Timing::Internal);
                    live.observe_routes(&next);
                }
                let mut restored = SweepPlayer::new(
                    Sweep {
                        resume: Some(live.checkpoint().1),
                        ..spec
                    },
                    &state,
                )
                .unwrap();
                for _ in 0..43 {
                    let mut expected = state;
                    let mut actual = state;
                    live.apply(&mut expected, Timing::Internal);
                    restored.apply(&mut actual, Timing::Internal);
                    assert_eq!(live.checkpoint(), restored.checkpoint());
                    assert_eq!(
                        InstrumentPhrase::capture(&expected, 2),
                        InstrumentPhrase::capture(&actual, 2)
                    );
                }
            }
        }
    }
    #[test]
    fn rendered_blocks_follow_meter_tempo_pause_and_elapsed_seconds() {
        let mut state = Performance {
            tempo: 120,
            meter: Meter {
                beats: 3,
                unit: BeatUnit::Eighth,
            },
            ..Default::default()
        };
        let mut a = InstrumentPhrase::capture(&state, 2);
        a.notes = Some(Pattern([48; 128]));
        a.length = 4;
        let mut b = a;
        b.notes = Some(Pattern([72; 128]));
        b.length = 16;
        let base = state;
        for (time, span) in [
            (SweepTime::Bars(2), 72000_u64),
            (SweepTime::Beats(2), 24000),
            (SweepTime::Seconds(1), 48000),
        ] {
            let spec = Sweep {
                resume: None,
                id: 5,
                voice: 2,
                a,
                b,
                strategy: Strategy::Substitution,
                seed: 99,
                from: 90,
                to: 10,
                time,
            };
            state = base;
            let mut player = SweepPlayer::new(spec, &state).unwrap();
            let mut units = 0_u64;
            for block in 0..9000 {
                state.tempo = if block >= 1000 { 60 } else { 120 };
                state.running = !(500..900).contains(&block);
                let mut applied = state;
                player.apply(&mut applied, music::external_clock::Timing::Internal);
                let pos = 90 - (80 * units.min(span * 2) / (span * 2)) as u8;
                assert_eq!(player.progress(), (5, pos));
                let expected = music::morph::preview(
                    &a,
                    &b,
                    pos,
                    99,
                    spec.strategy,
                    Context::for_track(&state, 2),
                )
                .unwrap();
                assert!(InstrumentPhrase::capture(&applied, 2) == expected);
                units += if time == SweepTime::Seconds(1) {
                    2 * BLOCK as u64
                } else if state.running {
                    BLOCK as u64 * u64::from(state.tempo) / 60
                } else {
                    0
                };
            }
            assert_eq!(player.progress(), (5, 10));
        }
    }
}
