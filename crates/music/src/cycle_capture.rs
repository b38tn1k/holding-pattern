//! Retain each instrument’s actual gated steps, including rests and expression.
use crate::{
    Event, Performance,
    pattern::{MAX_STEPS, PatternSource},
    sequencing::TrackRate,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grid {
    voice: usize,
    seed: u64,
    restart: u32,
    length: u8,
    offset: u8,
    rate: TrackRate,
}

impl Grid {
    fn from_state(s: &Performance, voice: usize) -> Self {
        let rate = s.channels[voice]
            .rate
            .resolved(voice, s.active_pattern(voice).is_some());
        Self {
            voice,
            seed: s.seed,
            restart: s.restart,
            length: s.lengths[voice],
            offset: s.offsets[voice],
            rate,
        }
    }
}

#[derive(Clone, Copy)]
pub struct InstrumentCycle {
    grid: Grid,
    cycle: u64,
    steps: [Option<Event>; MAX_STEPS],
    offsets: [i8; MAX_STEPS],
}

impl InstrumentCycle {
    pub fn apply_series(cycles: &[Self], state: &mut Performance) -> bool {
        let Some(first) = cycles.first() else {
            return false;
        };
        let voice = first.grid.voice;
        let grid = Grid::from_state(state, voice);
        let len = usize::from(grid.length);
        let total = len * cycles.len();
        if total > MAX_STEPS
            || cycles
                .iter()
                .enumerate()
                .any(|(n, c)| c.grid != grid || c.cycle != first.cycle + n as u64)
        {
            return false;
        }
        let rotation = usize::from(state.channels[voice].rotation);
        let mut notes = state.patterns[voice].unwrap_or_default();
        // Preserve absolute phase even when the first captured cycle was odd.
        let origin = first.cycle as usize % cycles.len() * len;
        for (step, event) in cycles.iter().flat_map(|c| &c.steps[..len]).enumerate() {
            let i = (origin + step + rotation) % total;
            let offset = cycles[step / len].offsets[step % len];
            state.expression[voice].timing.0[i] =
                (offset + crate::pattern::TIMING_CENTER as i8) as u8;
            notes.0[i] = event.map_or(0, |e| e.note as u8);
            state.expression[voice].accents.0[i] = event.map_or(88, |e| e.accent);
            state.expression[voice].chance.0[i] = 100;
            state.expression[voice].velocity.0[i] =
                event.map_or(crate::pattern::AUTO_VELOCITY, |e| e.velocity);
            state.expression[voice].glide_ms.0[i] = event.map_or(0, |e| e.glide_ms);
            state.expression[voice].duration.0[i] = event.map_or(0, |e| e.duration);
            state.expression[voice].gates.0[i] = event.map_or(0, |e| e.gate);
            state.expression[voice].ratchets.0[i] = event.map_or(1, |e| e.ratchets);
            let locks = event.map_or_else(Default::default, |e| e.patch_locks);
            for (lane, value) in state.expression[voice]
                .locks
                .lanes_mut()
                .into_iter()
                .zip(locks)
            {
                lane[i] = value.map_or(0, |v| v + 1);
            }
        }
        state.lengths[voice] = total as u8;
        if state.channels[voice].rate.resolved(voice, true) != grid.rate {
            state.channels[voice].rate = grid.rate;
        }
        state.generator_mask &= !(1 << voice);
        state.patterns[voice] = Some(notes);
        state.channels[voice].pattern_source = PatternSource::Written;
        state.channels[voice].ratchet_shift = 0;
        for route in &mut state.routes[voice] {
            if route.target == crate::Parameter::RatchetShift {
                route.enabled = false;
            }
        }
        state.channels[voice].accent_depth = 0;
        state.channels[voice].trigger_chance = 100;
        true
    }

    pub fn notes_for_grid(&self, state: &Performance) -> Option<&[Option<Event>]> {
        let grid = self.grid;
        (grid == Grid::from_state(state, grid.voice))
            .then(|| &self.steps[..usize::from(grid.length)])
    }

    pub fn voice(&self) -> usize {
        self.grid.voice
    }

    pub fn number(&self) -> u64 {
        self.cycle + 1
    }
}

#[derive(Default)]
pub(crate) struct Recorder {
    partial: Option<InstrumentCycle>,
    next_step: usize,
    pub complete: Option<InstrumentCycle>,
    pub current_number: u64,
}

impl Recorder {
    pub fn observe(
        &mut self,
        state: &Performance,
        voice: usize,
        step: u64,
        length: u8,
        offset: i8,
        event: Option<Event>,
    ) {
        let grid = Grid::from_state(state, voice);
        let cycle = step / u64::from(length);
        self.current_number = cycle + 1;
        let index = (step % u64::from(length)) as usize;
        if index == 0 {
            self.partial = Some(InstrumentCycle {
                grid,
                cycle,
                steps: [None; MAX_STEPS],
                offsets: [0; MAX_STEPS],
            });
            self.next_step = 0;
        }
        let Some(partial) = &mut self.partial else {
            return;
        };
        if partial.grid != grid || partial.cycle != cycle || index != self.next_step {
            self.partial = None;
            return;
        }
        partial.steps[index] = event;
        partial.offsets[index] = offset;
        self.next_step += 1;
        if self.next_step == usize::from(length) {
            self.complete = self.partial.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ensemble, harmony::PitchMode, sequencing::PULSES_PER_STEP};

    #[test]
    fn capture_bakes_final_repeats_and_revert_restores_the_ratchet_route() {
        use crate::{
            modulation::{Route, Wave},
            project::InstrumentState,
        };
        let mut authored = Performance::default();
        authored.patterns[2] = Some([48; 16].into());
        authored.channels[2].ratchet_shift = -1;
        authored.routes[2][0] = Route {
            target: crate::Parameter::RatchetShift,
            source: Wave::TouchX,
            ..Default::default()
        };
        let reference = InstrumentState::capture(&authored, 2);
        let mut effective = authored;
        effective.channels[2].ratchet_shift = 2;
        let mut engine = Ensemble::new(authored.seed);
        for step in 0..=16 {
            engine.tick(step, &effective);
        }
        let cycle = engine.take_cycle(2).unwrap();
        let mut captured = authored;
        assert!(InstrumentCycle::apply_series(&[cycle], &mut captured));
        assert_eq!(&captured.expression[2].ratchets.0[..16], &[3; 16]);
        assert_eq!(captured.channels[2].ratchet_shift, 0);
        assert!(!captured.routes[2][0].enabled);
        assert_eq!(authored.routes[2][1], captured.routes[2][1]);
        reference.restore(&mut captured, 2);
        assert_eq!(captured, authored);
    }

    #[test]
    fn joined_cycles_keep_absolute_phase_and_refuse_gaps_or_over_capacity() {
        let mut s = Performance::default();
        s.lengths[2] = 7;
        s.channels[2].rotation = 2;
        let mut e = Ensemble::new(s.seed);
        let mut completed = Vec::new();
        let mut heard = Vec::new();
        for step in 0..35 {
            let events = e.tick(step * 2, &s);
            if step >= 7 {
                heard.push(events[2]);
            }
            if let Some(c) = e.take_cycle(2) {
                completed.push(c);
            }
        }
        let mut copy = s;
        assert!(!InstrumentCycle::apply_series(
            &[completed[1], completed[3]],
            &mut copy
        ));
        assert_eq!(copy, s);
        assert!(InstrumentCycle::apply_series(&completed[1..5], &mut copy));
        assert_eq!(copy.lengths[2], 28);
        for step in 35..63 {
            assert_eq!(e.tick(step * 2, &copy)[2], heard[(step - 35) as usize]);
        }
        let mut large = completed[0];
        large.grid.length = 65;
        let mut second = large;
        second.cycle += 1;
        s.lengths[2] = 65;
        assert!(!InstrumentCycle::apply_series(&[large, second], &mut s));
    }

    #[test]
    fn actual_cycle_replays_generated_and_hybrid_events_at_their_original_pulses() {
        for voice in 0..crate::VOICES {
            for source in [
                None,
                Some(PatternSource::Written),
                Some(PatternSource::GeneratedPitch),
                Some(PatternSource::GeneratedRhythm),
                Some(PatternSource::Brownian),
                Some(PatternSource::Weighted),
                Some(PatternSource::ArpUp),
                Some(PatternSource::ArpDown),
                Some(PatternSource::ArpPendulum),
                Some(PatternSource::EvolvingOctaves),
                Some(PatternSource::DrumFills),
                Some(PatternSource::SettlingPitch),
                Some(PatternSource::AnalogRegister),
            ] {
                let written = source.is_some();
                for mode in [
                    PitchMode::Auto,
                    PitchMode::Global,
                    PitchMode::Local,
                    PitchMode::Bypass,
                ] {
                    let mut state = Performance {
                        channel_count: crate::VOICES as u8,
                        ..Default::default()
                    };
                    state.key.root = 7;
                    state.channels[voice].key.root = 5;
                    state.channels[voice].transpose = -12;
                    state.channels[voice].accent_depth = 37;
                    state.channels[voice].trigger_chance = 75;
                    state.channels[voice].ratchet_shift = 1;
                    state.channels[voice].rotation = 3;
                    state.channels[voice].pitch_mode = mode;
                    state.lengths[voice] = 11;
                    state.offsets[voice] = 1;
                    if let Some(source) = source {
                        state.patterns[voice] =
                            Some([40, 0, 36, 43, 51, 0, 44, 45, 46, 47, 48, 0, 0, 0, 0, 0].into());
                        state.channels[voice].pattern_source = source;
                        state.channels[voice].rate = TrackRate::EighthTriplet;
                        state.expression[voice].ratchets.0.fill(3);
                        state.expression[voice].gates.0.fill(27);
                        state.expression[voice].duration.0.fill(5);
                        state.expression[voice].velocity.0.fill(75);
                        state.expression[voice].timing.0[4..7].copy_from_slice(&[16, 8, 9]);
                        state.expression[voice].locks.morph.0.fill(23);
                        state.expression[voice].locks.fm.0.fill(1);
                        state.expression[voice].locks.model.0.fill(24);
                        state.expression[voice].chance.0.fill(75);
                    }
                    let mut live = Ensemble::new(state.seed);
                    let mut reference = Ensemble::new(state.seed);
                    let period = u64::from(state.lengths[voice])
                        * state.channels[voice].rate.pulses(voice, written);
                    let start = PULSES_PER_STEP + period;
                    let mut heard = Vec::new();
                    for pulse in 0..start + period {
                        let events = live.pulse(pulse, &state);
                        assert_eq!(events, reference.pulse(pulse, &state));
                        if pulse >= start {
                            heard.push(events[voice]);
                        }
                    }
                    assert!(heard.iter().any(Option::is_some));
                    let cycle = live.take_cycle(voice).unwrap();
                    assert_eq!(cycle.number(), 2);
                    let mut captured = state;
                    assert!(InstrumentCycle::apply_series(&[cycle], &mut captured));
                    let notes = captured.patterns[voice].unwrap();
                    assert_eq!(
                        crate::pattern::Pattern::try_from(notes.0.to_vec()),
                        Ok(notes)
                    );
                    for pulse in start + period..start + 2 * period {
                        let events = live.pulse(pulse, &captured);
                        let baseline = reference.pulse(pulse, &state);
                        assert_eq!(events[voice], heard[((pulse - start) % period) as usize]);
                        for i in (0..crate::VOICES).filter(|&i| i != voice) {
                            assert_eq!(events[i], baseline[i]);
                        }
                    }
                    let mut stale = state;
                    stale.restart += 1;
                    assert!(!InstrumentCycle::apply_series(&[cycle], &mut stale));
                }
            }
        }
    }
}
