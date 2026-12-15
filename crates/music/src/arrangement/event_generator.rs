//! Compiled pattern sources, invoked once per instrument onset by the sequencer.
use super::{DEFAULT_HITS, Event, GeneratorState, OFFSETS, ROOTS};
use crate::generative::{Random, euclidean, shift};
use crate::harmony::{Chord, Key, PitchMode};
use crate::{Performance, pattern::PatternSource};

/// Timing, harmony and project data resolved for this instrument onset.
#[derive(Clone, Copy)]
pub struct EventStep<'a> {
    pub state: &'a Performance,
    pub index: usize,
    pub step: u64,
    pub length: u8,
    pub source: Option<usize>,
    pub seed: u64,
    pub cycle: u64,
    pub global: Key,
    pub chord: Option<Chord>,
}

/// The sounding event and the pitch to store when the performer captures this cycle.
pub struct GeneratedEvent {
    pub event: Event,
    pub capture_pitch: i16,
}

/// Return None for a rest. Called on the audio thread with per-instrument checkpointed state.
pub type EventGenerator = fn(EventStep<'_>, &mut GeneratorState) -> Option<GeneratedEvent>;

pub struct GeneratorDescriptor {
    pub name: &'static str,
    pub generate: EventGenerator,
}

impl PatternSource {
    pub const fn generator(self) -> GeneratorDescriptor {
        let (name, generate): (_, EventGenerator) = match self {
            Self::Written => ("Written", standard),
            Self::GeneratedPitch => ("Generated pitch", standard),
            Self::GeneratedRhythm => ("Euclidean rhythm", standard),
            Self::Brownian => ("Brownian pitch", standard),
            Self::Weighted => ("Weighted pitch", standard),
            Self::ArpUp => ("Arp up", standard),
            Self::ArpDown => ("Arp down", standard),
            Self::ArpPendulum => ("Arp pendulum", standard),
            Self::EvolvingOctaves => ("Evolving octaves", standard),
            Self::DrumFills => ("Drum fills", drum_fills),
            Self::SettlingPitch => ("Settling pitch", standard),
            Self::AnalogRegister => ("Analog register", standard),
        };
        GeneratorDescriptor { name, generate }
    }
}

fn drum_fills(context: EventStep<'_>, track: &mut GeneratorState) -> Option<GeneratedEvent> {
    let position = context.step % u64::from(context.length);
    let accent = if context.cycle % 4 == 3
        && position >= u64::from(context.length - context.length.div_ceil(4))
    {
        let seed = context.seed
            ^ ((track.role as u64 + 1) << 40)
            ^ context.cycle.wrapping_mul(0xd1342543de82ef95)
            ^ position;
        crate::generative::pickup_accent(seed, 55, position + 1 == u64::from(context.length))
    } else {
        None
    };
    generate(context, track, accent)
}

fn standard(context: EventStep<'_>, track: &mut GeneratorState) -> Option<GeneratedEvent> {
    generate(context, track, None)
}

fn generate(
    context: EventStep<'_>,
    track: &mut GeneratorState,
    fill_accent: Option<u8>,
) -> Option<GeneratedEvent> {
    let EventStep {
        state,
        index,
        step,
        length,
        source,
        seed,
        cycle,
        global,
        chord,
    } = context;
    let channel = state.channels[index];
    let role = track.role;
    let last_note = track.last_note;
    let written_input = state.active_pattern(index).is_some();
    let mode = channel.pattern_source;
    let generates_pitch = !written_input
        || !matches!(
            mode,
            PatternSource::Written | PatternSource::GeneratedRhythm | PatternSource::DrumFills
        );
    let mut pitch = |note, authored| {
        track.pitch_output = generates_pitch.then_some((mode, written_input, note));
        let pitched = match channel.pitch_mode {
            PitchMode::Auto if role < 2 || authored => note,
            PitchMode::Global | PitchMode::Auto => chord.map_or_else(
                || global.pitch(note),
                |c| c.pitch(global, note, channel.chord_voice),
            ),
            PitchMode::Local => channel.key.pitch(note),
            PitchMode::Bypass => note,
        };
        // Written Auto bypasses quantization, so capture its already-quantized pitch.
        let capture_pitch = if channel.pitch_mode == PitchMode::Auto {
            pitched
        } else {
            note
        };
        let note = channel.octaves.place(
            pitched + i16::from(channel.transpose),
            if channel.voice_leading {
                last_note
            } else {
                None
            },
        );
        (note, capture_pitch)
    };
    let analog_note = if channel.pattern_source == PatternSource::AnalogRegister {
        let input = if let Some(pattern) = state.active_pattern(index) {
            pattern.0[source?]
        } else {
            let mut draw = Random(
                seed ^ ((role as u64 + 1) << 40)
                    ^ u64::from(channel.mutations).wrapping_mul(0xd1342543de82ef95)
                    ^ step.wrapping_mul(0x9e3779b97f4a7c15),
            );
            ROOTS[role] as u8 + [0, 2, 4, 5, 7, 9, 11, 12][(draw.next_word() % 8) as usize]
        };
        Some(
            track
                .analog_register
                .get_or_insert_with(Default::default)
                .clock(input, channel.register_tap, channel.freeze)?,
        )
    } else {
        track.analog_register = None;
        None
    };
    let settling = if channel.pattern_source == PatternSource::SettlingPitch {
        let (start, mutation) = track
            .settling_start
            .get_or_insert((cycle, channel.mutations));
        if !channel.freeze && *mutation != channel.mutations {
            *start = cycle;
            *mutation = channel.mutations;
        }
        let position = (step + u64::from(channel.rotation)) % u64::from(length);
        // One quarter of the positions keeps its draw after each pass.
        let pass = cycle.saturating_sub(*start).min(1 + position % 4);
        Some(
            seed ^ ((role as u64 + 1) << 48)
                ^ u64::from(*mutation).wrapping_mul(0xd1342543de82ef95)
                ^ pass.wrapping_mul(0x9e3779b97f4a7c15)
                ^ position,
        )
    } else {
        track.settling_start = None;
        None
    };
    // Index octave choices independently of probability, rests and other voices.
    let octave_pitch = |note: i16| {
        if channel.pattern_source != PatternSource::EvolvingOctaves {
            return note;
        }
        let position = cycle
            .wrapping_mul(crate::pattern::MAX_STEPS as u64)
            .wrapping_add(step % u64::from(length));
        let mut draw =
            Random(seed ^ ((role as u64 + 1) << 32) ^ position.wrapping_mul(0xd1342543de82ef95));
        let shifted = note + 12 * ((draw.next_word() % 3) as i16 - 1);
        if (24..=127).contains(&shifted) {
            shifted
        } else {
            note
        }
    };
    if let Some(pattern) = state.active_pattern(index) {
        let grid_step =
            (step % u64::from(length) + u64::from(channel.rotation)) % u64::from(length);
        let source_step = source?;
        let chance = state.expression[index].chance.0[source_step];
        if chance < 100 {
            // Address draws by cycle and logical step so other edits cannot shift them.
            let position = cycle
                .wrapping_mul(crate::pattern::MAX_STEPS as u64)
                .wrapping_add(grid_step);
            let stream = (role as u64 ^ 2).wrapping_mul(0xd1342543de82ef95);
            let draw = Random(seed ^ stream ^ position.wrapping_mul(0x9e3779b97f4a7c15));
            if !settling
                .map(|seed| Random(seed ^ 0x1db73c91))
                .unwrap_or(draw)
                .chance(chance)
            {
                return None;
            }
        }
        let mut note = pattern.0[source_step];
        let mut accent = state.expression[index].accents.0[source_step];
        if note == 0 {
            accent = fill_accent?;
            // Continue the last authored drum sound, including across the loop boundary.
            note = pattern.0[..source_step]
                .iter()
                .rev()
                .chain(pattern.0[source_step..usize::from(length)].iter().rev())
                .copied()
                .find(|&n| n != 0)?;
        }
        let (note, capture_pitch) = if channel.pattern_source == PatternSource::GeneratedPitch {
            if !channel.freeze {
                if track.mutation != channel.mutations {
                    track.mutation = channel.mutations;
                    track.register ^= 1 << (track.random.next_word() % 8);
                }
                track.register = shift(track.register, track.random.chance(12));
            }
            pitch(ROOTS[role] + i16::from(track.register & 15), false)
        } else {
            let n = if let Some(note) = analog_note {
                note
            } else if let Some(seed) = settling {
                let mut pool = pattern.0[..usize::from(length)]
                    .iter()
                    .copied()
                    .filter(|&n| n != 0);
                let count = pool.clone().count(); // The current written step is sounding.
                let pick = (Random(seed).next_word() % count as u64) as usize;
                i16::from(pool.nth(pick)?)
            } else if channel.pattern_source.selects_pitch() {
                let len = usize::from(length);
                track.picker.next(
                    channel.pattern_source,
                    &pattern.0[..len],
                    &state.expression[index].accents.0[..len],
                    channel.freeze,
                    channel.mutations,
                )?
            } else {
                octave_pitch(i16::from(note))
            };
            pitch(n, true)
        };
        if channel.mute {
            return None;
        }
        track.last_note = Some(note);
        return Some(GeneratedEvent {
            capture_pitch,
            event: Event {
                note,
                patch_locks: state.expression[index].locks.at(source_step),
                glide_ms: state.expression[index].glide_ms.0[source_step],
                velocity: state.expression[index].velocity.0[source_step],
                duration: state.expression[index].duration.0[source_step],
                gate: state.expression[index].gates.0[source_step],
                ratchets: state.expression[index].ratchets.0[source_step],
                accent,
            },
        });
    }
    if !channel.freeze && channel.mutations != track.mutation {
        let count = channel.mutations.wrapping_sub(track.mutation);
        track.mutation = channel.mutations;
        track.rotation = track
            .rotation
            .wrapping_add((count % u32::from(length)) as u8);
        track.register ^= 1 << (track.random.next_word() % 8);
    }
    let rotation =
        ((u16::from(channel.rotation) + u16::from(OFFSETS[role]) + u16::from(track.rotation))
            % u16::from(length)) as u8;
    if !euclidean(
        step,
        length,
        channel.euclidean_hits.unwrap_or(DEFAULT_HITS[role]),
        rotation,
    ) {
        let accent = fill_accent?;
        if channel.mute || channel.euclidean_hits == Some(0) {
            return None;
        }
        let (note, capture_pitch) = pitch(ROOTS[role], false);
        track.last_note = Some(note);
        return Some(GeneratedEvent {
            capture_pitch,
            event: Event {
                note,
                accent,
                glide_ms: 0,
                velocity: crate::pattern::AUTO_VELOCITY,
                duration: 0,
                gate: 0,
                ratchets: 1,
                patch_locks: Default::default(),
            },
        });
    }

    // Frozen tracks repeat their current register and pulse pattern.
    if !channel.freeze && settling.is_none() {
        if role != 0 && channel.euclidean_hits.is_none() && !track.random.chance(91) {
            return None;
        }
        track.register = shift(track.register, track.random.chance(12));
    }
    let offset = if role < 2 {
        0
    } else {
        i16::from(track.register & 15)
    };
    let generated = if let Some(note) = analog_note {
        note
    } else if let Some(seed) = settling {
        ROOTS[role] + [0, 2, 4, 5, 7, 9, 11, 12][(Random(seed).next_word() % 8) as usize]
    } else if channel.pattern_source.selects_pitch() {
        // The normal harmony stage maps this one-octave major palette into the selected key.
        let notes = [0, 2, 4, 5, 7, 9, 11, 12].map(|n| ROOTS[role] as u8 + n);
        track.picker.next(
            channel.pattern_source,
            &notes,
            &[8, 2, 3, 2, 6, 2, 1, 4],
            channel.freeze,
            channel.mutations,
        )?
    } else {
        octave_pitch(ROOTS[role] + offset)
    };
    let (note, capture_pitch) = pitch(generated, false);
    let accent = if role == 0 {
        100
    } else {
        70 + (track.register & 15)
    };
    if channel.mute {
        return None;
    }
    track.last_note = Some(note);
    Some(GeneratedEvent {
        capture_pitch,
        event: Event {
            note,
            accent,
            glide_ms: 0,
            velocity: crate::pattern::AUTO_VELOCITY,
            duration: 0,
            gate: 0,
            ratchets: 1,
            patch_locks: Default::default(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Ensemble;

    #[test]
    fn every_registered_source_resumes_on_the_same_pulse_with_independent_tracks() {
        for source in PatternSource::ALL {
            let mut state = Performance::default();
            state.channels[0].pattern_source = source;
            state.patterns[0] =
                Some([0, 42, 0, 53, 48, 55, 0, 0, 36, 60, 0, 0, 48, 55, 0, 0].into());
            state.channels[1].pattern_source = source;
            let mut live = Ensemble::new(3576);
            for pulse in 0..1013 {
                live.pulse(pulse, &state);
            }
            let checkpoint = live.checkpoint();
            let mut restored = Ensemble::from_checkpoint(&checkpoint).unwrap();
            let mut edited = Ensemble::from_checkpoint(&checkpoint).unwrap();
            let mut edited_state = state;
            edited_state.channels[0].pattern_source = PatternSource::DrumFills;
            edited_state.channels[0].mutations += 1;
            for pulse in checkpoint.next_pulse()..2048 {
                let expected = live.pulse(pulse, &state);
                assert_eq!(
                    restored.pulse(pulse, &state),
                    expected,
                    "{source:?} at {pulse}"
                );
                assert_eq!(
                    edited.pulse(pulse, &edited_state)[1..],
                    expected[1..],
                    "{source:?} at {pulse}"
                );
            }
            assert_eq!(live.checkpoint(), restored.checkpoint(), "{source:?}");
        }
    }
}
