use crate::generative::{Random, euclidean, shift};
use crate::modulation::Performance;
use crate::pattern::PatternSource;

pub const VOICES: usize = 8;
pub const DEFAULT_CHANNELS: u8 = 4;
pub const DEFAULT_HITS: [u8; VOICES] = [4, 7, 7, 5, 5, 3, 6, 4];
use crate::sequencing::PULSES_PER_STEP;
pub const ROOTS: [i16; VOICES] = [36, 67, 36, 60, 60, 48, 55, 67];
const OFFSETS: [u8; VOICES] = [0, 2, 0, 3, 1, 3, 2, 0];

/// Track step since its phase offset, sampled only on that track's clock.
pub fn track_step(state: &Performance, index: usize, pulse: u64) -> Option<(u64, u8)> {
    if index >= state.active_channels() {
        return None;
    }
    let elapsed = pulse.checked_sub(u64::from(state.offsets[index]) * PULSES_PER_STEP)?;
    let division = state.channels[index]
        .rate
        .pulses(index, state.active_pattern(index).is_some());
    elapsed.is_multiple_of(division).then(|| {
        (
            elapsed / division,
            state.lengths[index].clamp(1, crate::pattern::MAX_STEPS as u8),
        )
    })
}

/// Keep adjacent onsets ordered and leave at least one pulse per possible repeat.
pub fn effective_offset(requested: i8, division: u64) -> i8 {
    let limit = ((division - 4) / 2) as i8;
    requested.clamp(-limit, limit)
}

/// Resolve the written note supplying expression for a logical step.
fn source_step(state: &Performance, voice: usize, step: u64, length: u8) -> Option<usize> {
    let pattern = state.active_pattern(voice)?;
    let channel = &state.channels[voice];
    if channel.pattern_source == crate::pattern::PatternSource::GeneratedRhythm {
        pattern.euclidean_note(
            step,
            length,
            channel.rotation,
            channel
                .euclidean_hits
                .unwrap_or(DEFAULT_HITS[channel.role(voice)]),
        )
    } else {
        Some(((step + u64::from(channel.rotation)) % u64::from(length)) as usize)
    }
}

#[derive(Clone, Copy)]
struct StepOnset {
    step: u64,
    nominal: u64,
    division: u64,
    length: u8,
    source: Option<usize>,
    offset: i8,
}

impl StepOnset {
    fn new(state: &Performance, voice: usize, step: u64, origin: u64, division: u64) -> Self {
        let length = state.lengths[voice].clamp(1, crate::pattern::MAX_STEPS as u8);
        let source = source_step(state, voice, step, length);
        let offset = source.map_or(0, |i| state.expression[voice].timing.pulses(i));
        Self {
            step,
            nominal: origin + step * division,
            division,
            length,
            source,
            offset,
        }
    }
    fn pulse(self) -> u64 {
        self.nominal
            .saturating_add_signed(i64::from(effective_offset(self.offset, self.division)))
    }
    fn at(state: &Performance, voice: usize, pulse: u64) -> Option<Self> {
        if voice >= state.active_channels() {
            return None;
        }
        let origin = u64::from(state.offsets[voice]) * PULSES_PER_STEP;
        let division = state.channels[voice]
            .rate
            .pulses(voice, state.active_pattern(voice).is_some());
        let step = (pulse.saturating_sub(origin) + division / 2) / division;
        let nominal = origin + step * division;
        if pulse.abs_diff(nominal) > u64::from(crate::pattern::TIMING_CENTER) {
            return None;
        }
        let onset = Self::new(state, voice, step, origin, division);
        (onset.pulse() == pulse).then_some(onset)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Event {
    pub note: i16,
    pub accent: u8,
    pub ratchets: u8,
    pub gate: u8,
    pub duration: u8,
    pub velocity: u8,
    pub glide_ms: u8,
    pub patch_locks: crate::pattern::TriggerLocks,
}

impl Event {
    pub(crate) fn valid(&self) -> bool {
        (0..=131).contains(&self.note)
            && self.accent <= 100
            && (1..=4).contains(&self.ratchets)
            && self.gate <= 100
            && self.duration <= 128
            && self.velocity <= crate::pattern::AUTO_VELOCITY
            && self
                .patch_locks
                .iter()
                .zip([100, 100, 100, 100, 100, 100, 200, 23])
                .all(|(v, max)| v.is_none_or(|v| v <= max))
    }

    pub fn timed(&self) -> bool {
        self.gate != 0 || self.duration != 0
    }

    /// Sounding length of each ratchet in transport pulses.
    pub fn sounding_pulses(&self, step_pulses: u64) -> Option<f64> {
        self.timed().then(|| {
            let percent = if self.gate == 0 { 100 } else { self.gate };
            step_pulses as f64 * f64::from(self.duration.max(1)) * f64::from(percent)
                / (100.0 * f64::from(self.ratchets))
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Track {
    role: usize,
    picker: crate::generative::PitchPicker,
    analog_register: Option<crate::generative::AnalogRegister>,
    settling_start: Option<(u64, u32)>,
    last_note: Option<i16>,
    last_nominal: Option<u64>,
    random: Random,
    register: u8,
    pitch_output: Option<(PatternSource, bool, i16)>,
    mutation: u32,
    rotation: u8,
}

impl Track {
    fn new(seed: u64, role: usize) -> Self {
        let mut random = Random(seed);
        let register = random.next_word() as u8 | 1;
        Self {
            role,
            picker: crate::generative::PitchPicker::new(seed),
            analog_register: None,
            settling_start: None,
            last_note: None,
            last_nominal: None,
            random,
            register,
            pitch_output: None,
            mutation: 0,
            rotation: 0,
        }
    }
}

/// Between-pulse musical state. Each instrument retains its independent random
/// stream, register, pitch selection and onset history across a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GeneratorCheckpoint {
    next_pulse: u64,
    seed: u64,
    display_steps: [Option<u8>; VOICES],
    frozen_cycles: [Option<u64>; VOICES],
    active_key: Option<(crate::harmony::Key, crate::harmony::Progression)>,
    tracks: [Track; VOICES],
}

impl GeneratorCheckpoint {
    pub fn next_pulse(&self) -> u64 {
        self.next_pulse
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn validate(&self) -> std::io::Result<()> {
        // Leave room for the scheduler to look ahead to the next nominal step.
        if self.next_pulse > i64::MAX as u64
            || self
                .display_steps
                .iter()
                .flatten()
                .any(|&p| usize::from(p) >= crate::pattern::MAX_STEPS)
            || self
                .frozen_cycles
                .iter()
                .flatten()
                .any(|&cycle| cycle > self.next_pulse)
            || self
                .active_key
                .is_some_and(|(key, progression)| key.root >= 12 || !progression.valid())
            || self.tracks.iter().any(|t| {
                t.role >= VOICES
                    || !t.picker.valid()
                    || t.analog_register.is_some_and(|r| !r.valid())
                    || t.last_note.is_some_and(|n| !(0..=131).contains(&n))
                    || t.last_nominal.is_some_and(|n| {
                        n > self.next_pulse + u64::from(crate::pattern::TIMING_CENTER)
                    })
            })
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid generator checkpoint",
            ));
        }
        Ok(())
    }
}

pub struct Ensemble {
    next_pulse: u64,
    display_steps: [Option<u8>; VOICES],
    onsets: [Option<StepOnset>; VOICES],
    recorders: [crate::cycle_capture::Recorder; VOICES],
    seed: u64,
    frozen_cycles: [Option<u64>; VOICES],
    active_key: Option<(crate::harmony::Key, crate::harmony::Progression)>,
    tracks: [Track; VOICES],
}

impl Ensemble {
    pub fn new(seed: u64) -> Self {
        let mut seeds = Random(seed);
        Self {
            next_pulse: 0,
            recorders: Default::default(),
            onsets: [None; VOICES],
            display_steps: [None; VOICES],
            active_key: None,
            seed,
            frozen_cycles: [None; VOICES],
            tracks: std::array::from_fn(|role| Track::new(seeds.next_word(), role)),
        }
    }

    pub fn checkpoint(&self) -> GeneratorCheckpoint {
        GeneratorCheckpoint {
            next_pulse: self.next_pulse,
            seed: self.seed,
            display_steps: self.display_steps,
            frozen_cycles: self.frozen_cycles,
            active_key: self.active_key,
            tracks: self.tracks,
        }
    }

    pub fn from_checkpoint(saved: &GeneratorCheckpoint) -> std::io::Result<Self> {
        saved.validate()?;
        Ok(Self {
            next_pulse: saved.next_pulse,
            seed: saved.seed,
            display_steps: saved.display_steps,
            frozen_cycles: saved.frozen_cycles,
            active_key: saved.active_key,
            tracks: saved.tracks,
            onsets: [None; VOICES],
            recorders: Default::default(),
        })
    }

    /// Grid and available repeat window for the step dispatched on the latest pulse.
    pub fn onset_window(
        &self,
        state: &Performance,
        voice: usize,
        repeats: bool,
    ) -> Option<(u64, u64)> {
        let onset = self.onsets[voice]?;
        let mut window = onset.division;
        if repeats {
            let origin = u64::from(state.offsets[voice]) * PULSES_PER_STEP;
            let next = StepOnset::new(state, voice, onset.step + 1, origin, onset.division);
            window = window.min(next.pulse() - onset.pulse());
        }
        Some((onset.division, window))
    }

    pub fn cycle_number(&self, voice: usize) -> u64 {
        self.recorders[voice].current_number
    }

    pub fn take_cycle(&mut self, voice: usize) -> Option<crate::cycle_capture::InstrumentCycle> {
        self.recorders[voice].complete.take()
    }

    pub fn tick(&mut self, tick: u64, state: &Performance) -> [Option<Event>; VOICES] {
        self.pulse(tick * PULSES_PER_STEP, state)
    }

    pub fn pulse(&mut self, pulse: u64, state: &Performance) -> [Option<Event>; VOICES] {
        self.prepare_pulse(pulse, state);
        self.dispatch_pulse(pulse, state)
    }

    /// Resolve track onsets before pitch modulation and note generation.
    pub fn prepare_pulse(&mut self, pulse: u64, state: &Performance) {
        self.onsets = std::array::from_fn(|i| {
            let role = state.channels[i].role(i);
            if self.tracks[i].role != role {
                let mut seeds = Random(self.seed);
                for _ in 0..role {
                    seeds.next_word();
                }
                self.tracks[i] = Track::new(seeds.next_word(), role);
                self.frozen_cycles[i] = None;
            }
            let onset = StepOnset::at(state, i, pulse)?;
            let last = &mut self.tracks[i].last_nominal;
            if last.is_some_and(|p| p >= onset.nominal) {
                return None;
            }
            *last = Some(onset.nominal);
            self.display_steps[i] = if state.active_pattern(i).is_some() {
                onset.source.map(|s| s as u8)
            } else {
                Some((onset.step % u64::from(onset.length)) as u8)
            };
            Some(onset)
        });
    }

    /// Read the generator output before harmony and mixer processing, without advancing it.
    pub fn generator_signal(
        &self,
        state: &Performance,
        voice: usize,
        source: crate::modulation::Wave,
    ) -> Option<f64> {
        use crate::modulation::Wave;
        if voice >= state.active_channels() {
            return None;
        }
        let channel = state.channels[voice];
        let track = &self.tracks[voice];
        if channel.role(voice) != track.role {
            return None;
        }
        let value = match source {
            Wave::GeneratorPitch => {
                let (mode, written_input, raw) = track.pitch_output?;
                if mode != channel.pattern_source
                    || written_input != state.active_pattern(voice).is_some()
                {
                    return None;
                }
                f64::from(raw.clamp(0, 127)) / 127.0
            }
            Wave::EnigmaRegister
                if state.active_pattern(voice).is_none()
                    || channel.pattern_source == PatternSource::GeneratedPitch =>
            {
                f64::from(track.register) / 255.0
            }
            Wave::AnalogTap if channel.pattern_source == PatternSource::AnalogRegister => {
                f64::from(track.analog_register.as_ref()?.tap(channel.register_tap)?) / 127.0
            }
            _ => return None,
        };
        Some(value * 2.0 - 1.0)
    }

    /// Written source index, or chronological grid index on a generated track.
    pub fn display_step(&self, voice: usize) -> Option<u8> {
        self.display_steps[voice]
    }

    pub fn onset_step(&self, voice: usize) -> Option<u64> {
        self.onsets[voice].map(|onset| onset.step)
    }

    /// Generate notes for the onsets resolved by prepare_pulse.
    pub fn dispatch_pulse(&mut self, pulse: u64, state: &Performance) -> [Option<Event>; VOICES] {
        let tick = pulse / PULSES_PER_STEP;
        use crate::harmony::PitchMode;
        if self.active_key.is_none()
            || state.key_boundary == crate::harmony::Boundary::Immediate
            || (pulse.is_multiple_of(PULSES_PER_STEP) && state.key_boundary.due(tick, state.meter))
        {
            self.active_key = Some((state.key, state.progression));
        }
        let (global, progression) = self.active_key.unwrap_or_default();
        let chord = progression.chord(tick / state.meter.steps_per_bar());
        let mut inputs = [0; VOICES];
        let mut events = std::array::from_fn(|index| {
            let track = &mut self.tracks[index];
            let channel = state.channels[index];
            let role = track.role;
            let last_note = track.last_note;
            let written_input = state.active_pattern(index).is_some();
            let mode = channel.pattern_source;
            let generates_pitch = !written_input
                || !matches!(
                    mode,
                    PatternSource::Written
                        | PatternSource::GeneratedRhythm
                        | PatternSource::DrumFills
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
                inputs[index] = if channel.pitch_mode == PitchMode::Auto {
                    pitched
                } else {
                    note
                };
                channel.octaves.place(
                    pitched + i16::from(channel.transpose),
                    if channel.voice_leading {
                        last_note
                    } else {
                        None
                    },
                )
            };
            let onset = self.onsets[index]?;
            let (step, length) = (onset.step, onset.length);
            let cycle = step / u64::from(length);
            let cycle = if channel.freeze {
                *self.frozen_cycles[index].get_or_insert(cycle)
            } else {
                self.frozen_cycles[index] = None;
                cycle
            };
            let analog_note = if channel.pattern_source == PatternSource::AnalogRegister {
                let input = if let Some(pattern) = state.active_pattern(index) {
                    pattern.0[onset.source?]
                } else {
                    let mut draw = Random(
                        self.seed
                            ^ ((role as u64 + 1) << 40)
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
                    self.seed
                        ^ ((role as u64 + 1) << 48)
                        ^ u64::from(*mutation).wrapping_mul(0xd1342543de82ef95)
                        ^ pass.wrapping_mul(0x9e3779b97f4a7c15)
                        ^ position,
                )
            } else {
                track.settling_start = None;
                None
            };
            let fill_accent = || {
                let position = step % u64::from(length);
                if channel.pattern_source != PatternSource::DrumFills
                    || cycle % 4 != 3
                    || position < u64::from(length - length.div_ceil(4))
                {
                    return None;
                }
                let seed = self.seed
                    ^ ((role as u64 + 1) << 40)
                    ^ cycle.wrapping_mul(0xd1342543de82ef95)
                    ^ position;
                crate::generative::pickup_accent(seed, 55, position + 1 == u64::from(length))
            };
            // Index octave choices independently of probability, rests and other voices.
            let octave_pitch = |note: i16| {
                if channel.pattern_source != PatternSource::EvolvingOctaves {
                    return note;
                }
                let position = cycle
                    .wrapping_mul(crate::pattern::MAX_STEPS as u64)
                    .wrapping_add(step % u64::from(length));
                let mut draw = Random(
                    self.seed
                        ^ ((role as u64 + 1) << 32)
                        ^ position.wrapping_mul(0xd1342543de82ef95),
                );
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
                let source_step = onset.source?;
                let chance = state.expression[index].chance.0[source_step];
                if chance < 100 {
                    // Address draws by cycle and logical step so other edits cannot shift them.
                    let position = cycle
                        .wrapping_mul(crate::pattern::MAX_STEPS as u64)
                        .wrapping_add(grid_step);
                    let stream = (role as u64 ^ 2).wrapping_mul(0xd1342543de82ef95);
                    let draw =
                        Random(self.seed ^ stream ^ position.wrapping_mul(0x9e3779b97f4a7c15));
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
                    accent = fill_accent()?;
                    // Continue the last authored drum sound, including across the loop boundary.
                    note = pattern.0[..source_step]
                        .iter()
                        .rev()
                        .chain(pattern.0[source_step..usize::from(length)].iter().rev())
                        .copied()
                        .find(|&n| n != 0)?;
                }
                let note = if channel.pattern_source == PatternSource::GeneratedPitch {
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
                return Some(Event {
                    note,
                    patch_locks: state.expression[index].locks.at(source_step),
                    glide_ms: state.expression[index].glide_ms.0[source_step],
                    velocity: state.expression[index].velocity.0[source_step],
                    duration: state.expression[index].duration.0[source_step],
                    gate: state.expression[index].gates.0[source_step],
                    ratchets: state.expression[index].ratchets.0[source_step],
                    accent,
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
            let rotation = ((u16::from(channel.rotation)
                + u16::from(OFFSETS[role])
                + u16::from(track.rotation))
                % u16::from(length)) as u8;
            if !euclidean(
                step,
                length,
                channel.euclidean_hits.unwrap_or(DEFAULT_HITS[role]),
                rotation,
            ) {
                let accent = fill_accent()?;
                if channel.mute || channel.euclidean_hits == Some(0) {
                    return None;
                }
                let note = pitch(ROOTS[role], false);
                track.last_note = Some(note);
                return Some(Event {
                    note,
                    accent,
                    glide_ms: 0,
                    velocity: crate::pattern::AUTO_VELOCITY,
                    duration: 0,
                    gate: 0,
                    ratchets: 1,
                    patch_locks: Default::default(),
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
            let note = pitch(generated, false);
            let accent = if role == 0 {
                100
            } else {
                70 + (track.register & 15)
            };
            if channel.mute {
                return None;
            }
            track.last_note = Some(note);
            Some(Event {
                note,
                accent,
                glide_ms: 0,
                velocity: crate::pattern::AUTO_VELOCITY,
                duration: 0,
                gate: 0,
                ratchets: 1,
                patch_locks: Default::default(),
            })
        });
        for (voice, position) in self.onsets.into_iter().enumerate() {
            if let Some(onset) = position {
                let depth = state.channels[voice].accent_depth;
                let chance = state.channels[voice].trigger_chance;
                if (depth > 0 || chance < 100) && events[voice].is_some() {
                    let len = u64::from(onset.length);
                    let cycle = self.frozen_cycles[voice].unwrap_or(onset.step / len);
                    let position = cycle
                        .wrapping_mul(crate::pattern::MAX_STEPS as u64)
                        .wrapping_add(onset.step % len);
                    let mut draw = Random(
                        self.seed
                            ^ ((self.tracks[voice].role as u64 + 1) << 40)
                            ^ position.wrapping_mul(0xd1342543de82ef95),
                    );
                    // Keep trigger decisions independent of accent and generator draws.
                    if chance < 100 && !Random(draw.0 ^ 0x62e2ac0d1cb714f3).chance(chance) {
                        events[voice] = None;
                    } else if depth > 0
                        && let Some(event) = &mut events[voice]
                    {
                        let width = 2 * u64::from(depth) + 1;
                        let delta = (draw.next_word() % width) as i16 - i16::from(depth);
                        event.accent = (i16::from(event.accent) + delta).clamp(0, 100) as u8;
                    }
                }
                if let Some(event) = &mut events[voice] {
                    event.ratchets = (event.ratchets as i8 + state.channels[voice].ratchet_shift)
                        .clamp(1, 4) as u8;
                }
                let event = events[voice].map(|e| Event {
                    note: inputs[voice],
                    ..e
                });
                self.recorders[voice].observe(
                    state,
                    voice,
                    onset.step,
                    onset.length,
                    onset.offset,
                    event,
                );
            }
        }
        self.next_pulse = pulse.saturating_add(1);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_chance_thins_existing_strikes_and_freezes_the_cycle_decisions() {
        let voice = 2;
        for written in [false, true] {
            let mut state = Performance::default();
            state.lengths[voice] = 8;
            state.channels[voice].rate = crate::sequencing::TrackRate::Sixteenth;
            state.channels[voice].euclidean_hits = Some(8);
            if written {
                state.patterns[voice] = Some([60; 16].into());
                state.expression[voice].chance.0[..8]
                    .copy_from_slice(&[0, 50, 100, 75, 0, 50, 100, 75]);
                state.expression[voice].ratchets.0[..8].fill(3);
            }
            let mut filtered = state;
            filtered.channels[voice].trigger_chance = 45;
            let mut silent = state;
            silent.channels[voice].trigger_chance = 0;
            let mut engines = [0; 3].map(|_| Ensemble::new(state.seed));
            let mut played = 0;
            let mut skipped = 0;
            for step in 0..256 {
                let reference = engines[0].tick(step, &state);
                let events = engines[1].tick(step, &filtered);
                assert_eq!(engines[2].tick(step, &silent)[voice], None);
                for (i, hit) in events.iter().enumerate() {
                    if i != voice || hit.is_some() {
                        assert_eq!(hit, &reference[i]);
                    }
                }
                played += usize::from(events[voice].is_some());
                skipped += usize::from(events[voice].is_none() && reference[voice].is_some());
            }
            assert!(played > 10 && skipped > 10);
        }
        let mut state = Performance::default();
        state.patterns[voice] = Some([60; 16].into());
        state.channels[voice].freeze = true;
        state.channels[voice].trigger_chance = 50;
        let mut engine = Ensemble::new(state.seed);
        let decisions: Vec<_> = (0..48)
            .map(|step| engine.tick(step, &state)[voice].is_some())
            .collect();
        assert!(decisions.contains(&false) && decisions.contains(&true));
        assert_eq!(decisions[..32], decisions[16..]);
    }

    #[test]
    fn displayed_step_follows_shifted_onsets_rests_and_the_captured_generator_cycle() {
        let mut state = Performance::default();
        state.patterns[2] = Some([60, 0, 67, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        state.channels[2].rotation = 1;
        state.channels[2].rate = crate::sequencing::TrackRate::Sixteenth;
        state.lengths[2] = 3;
        state.offsets[2] = 1;
        state.expression[2].timing.0[2] = crate::pattern::TIMING_CENTER - 3;
        state.generator_mask &= !(1 << 2);
        let mut ensemble = Ensemble::new(state.seed);
        for pulse in 0..=72 {
            ensemble.pulse(pulse, &state);
            let expected = match pulse {
                0..24 => None,
                24..45 => Some(1),
                45..72 => Some(2),
                _ => Some(0),
            };
            assert_eq!(ensemble.display_step(2), expected, "pulse {pulse}");
        }
        state.patterns[0] = None;
        state.lengths[0] = 4;
        state.channels[0].rate = crate::sequencing::TrackRate::Sixteenth;
        let mut ensemble = Ensemble::new(state.seed);
        let mut hits = Vec::new();
        for pulse in 0..=72 {
            let events = ensemble.pulse(pulse, &state);
            if pulse % 24 == 0 {
                hits.push(events[0].is_some());
            }
            assert_eq!(ensemble.display_step(0), Some((pulse / 24) as u8));
        }
        let cycle = ensemble.take_cycle(0).unwrap();
        assert_eq!(
            cycle
                .notes_for_grid(&state)
                .unwrap()
                .iter()
                .map(Option::is_some)
                .collect::<Vec<_>>(),
            hits
        );
        state.lengths[0] = 5;
        assert!(cycle.notes_for_grid(&state).is_none());
    }

    #[test]
    fn immediate_key_change_reaches_triplets_before_the_next_sixteenth() {
        for (boundary, middle) in [
            (crate::harmony::Boundary::Immediate, 65),
            (crate::harmony::Boundary::Step, 60),
        ] {
            let mut state = Performance {
                key_boundary: boundary,
                ..Default::default()
            };
            state.channels[2].pitch_mode = crate::harmony::PitchMode::Global;
            state.channels[2].rate = crate::sequencing::TrackRate::SixteenthTriplet;
            state.patterns[2] = Some([60; 16].into());
            let mut seq = Ensemble::new(10);
            let mut notes = Vec::new();
            for pulse in 0..=32 {
                if pulse == 1 {
                    state.key.root = 5;
                }
                if let Some(event) = seq.pulse(pulse, &state)[2] {
                    notes.push(event.note);
                }
            }
            assert_eq!(notes, [60, middle, 65]);
        }
    }

    #[test]
    fn progression_uses_project_bars_and_the_shared_harmony_boundary() {
        use crate::harmony::{Boundary, Chord, ChordQuality, PitchMode, Scale};
        let mut state = Performance::default();
        state.key.scale = Scale::Major;
        state.key_boundary = Boundary::Bar;
        state.meter.beats = 3;
        state.meter.unit = crate::sequencing::BeatUnit::Eighth;
        state.progression.length = 2;
        state.progression.bars = 2;
        state.progression.chords[1] = Chord {
            root: 5,
            quality: ChordQuality::Minor,
        };
        for i in 0..4 {
            state.channels[i].rate = crate::sequencing::TrackRate::Sixteenth;
            state.channels[i].pitch_mode = [
                PitchMode::Auto,
                PitchMode::Bypass,
                PitchMode::Global,
                PitchMode::Local,
            ][i];
            state.channels[i].key.scale = Scale::Chromatic;
            state.patterns[i] = Some([64; 16].into());
        }
        let mut live = Ensemble::new(99);
        for tick in 0..36 {
            if tick == 25 {
                state.progression.chords[0].quality = ChordQuality::Minor;
            }
            let played = live.tick(tick, &state).map(|e| e.map(|event| event.note));
            let global = match tick {
                12..24 => 65,
                30.. => 63,
                _ => 64,
            };
            assert_eq!(played[..4], [Some(64), Some(64), Some(global), Some(64)]);
        }
        let hidden = state.progression.chords;
        state.progression.length = 0;
        assert!(state.progression.chord(8).is_none());
        assert_eq!(state.progression.chords, hidden);
    }

    #[test]
    fn generator_outputs_follow_source_clock_before_quantization_and_mute() {
        use crate::modulation::Wave;
        let mut state = Performance::default();
        let i = 2;
        let ch = &mut state.channels[i];
        ch.mute = true;
        ch.transpose = 17;
        ch.pattern_source = PatternSource::AnalogRegister;
        ch.register_tap = 1;
        ch.rate = crate::sequencing::TrackRate::Sixteenth;
        state.patterns[i] =
            Some([36, 0, 72, 48, 84, 60, 0, 60, 60, 60, 60, 60, 60, 60, 60, 60].into());
        let mut ensemble = Ensemble::new(731);
        for (step, (tap, pitch)) in [
            (None, None),
            (Some(36), None),
            (Some(36), Some(36)),
            (Some(72), Some(72)),
            (Some(48), Some(48)),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(ensemble.tick(step as u64, &state)[i].is_none());
            for (wave, want) in [(Wave::AnalogTap, tap), (Wave::GeneratorPitch, pitch)] {
                let got = ensemble
                    .generator_signal(&state, i, wave)
                    .map(|v| ((v + 1.) * 63.5).round() as i32);
                assert_eq!(got, want);
            }
        }
        state.channels[i].freeze = true;
        ensemble.tick(5, &state);
        let expected = Some(48.0 / 127.0 * 2. - 1.);
        assert_eq!(
            ensemble.generator_signal(&state, i, Wave::AnalogTap),
            expected
        );
        state.channels[i].pattern_source = PatternSource::Written;
        assert!(
            ensemble
                .generator_signal(&state, i, Wave::AnalogTap)
                .is_none()
        );
        assert!(
            ensemble
                .generator_signal(&state, i, Wave::GeneratorPitch)
                .is_none()
        );
        state.channel_count = 2;
        assert!(
            ensemble
                .generator_signal(&state, i, Wave::EnigmaRegister)
                .is_none()
        );
    }

    #[test]
    fn analog_register_clocks_rests_and_reads_history_while_frozen() {
        let mut state = Performance::default();
        let v = 2;
        let mut notes = crate::pattern::Pattern::default();
        notes.0[..8].copy_from_slice(&[60, 0, 64, 67, 72, 74, 76, 79]);
        state.patterns[v] = Some(notes);
        state.lengths[v] = 8;
        state.channels[v].rate = crate::sequencing::TrackRate::Sixteenth;
        state.channels[v].pattern_source = PatternSource::AnalogRegister;
        state.channels[v].register_tap = 2;
        let mut live = Ensemble::new(23);
        for (step, expected) in [None, None, Some(60), Some(60), Some(64), Some(67)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(live.tick(step as u64, &state)[v].map(|e| e.note), expected);
        }
        state.channels[v].freeze = true;
        assert_eq!(live.tick(6, &state)[v].unwrap().note, 67);
        state.channels[v].register_tap = 0;
        assert_eq!(live.tick(7, &state)[v].unwrap().note, 74);
        state.channels[v].freeze = false;
        state.channels[v].register_tap = 1;
        assert_eq!(live.tick(8, &state)[v].unwrap().note, 74);

        let mut register = crate::generative::AnalogRegister::default();
        for step in 0..100 {
            let input = 24 + step;
            assert_eq!(
                register.clock(input, 32, false),
                (step >= 32).then(|| i16::from(input) - 32)
            );
        }
    }

    #[test]
    fn generated_register_taps_delay_the_same_seeded_input() {
        let mut state = Performance::default();
        let voice = 2;
        state.lengths[voice] = 16;
        let ch = &mut state.channels[voice];
        ch.pattern_source = PatternSource::AnalogRegister;
        ch.euclidean_hits = Some(16);
        ch.rate = crate::sequencing::TrackRate::Sixteenth;
        ch.register_tap = 0;
        let mut delayed = state;
        delayed.channels[voice].register_tap = 7;
        let mut raw = Ensemble::new(79);
        let mut shifted = Ensemble::new(79);
        let mut pitches = Vec::new();
        for tick in 0..96 {
            let original = raw.tick(tick, &state);
            pitches.push(original[voice].unwrap().note);
            let actual = shifted.tick(tick, &delayed);
            assert_eq!(
                actual[voice].map(|e| e.note),
                tick.checked_sub(7).map(|i| pitches[i as usize])
            );
            for i in (0..VOICES).filter(|&i| i != voice) {
                assert_eq!(actual[i], original[i]);
            }
        }
        assert!(pitches.windows(2).any(|p| p[0] != p[1]));
    }

    #[test]
    fn settling_pitch_repeats_more_positions_each_cycle_and_mutation_reopens_them() {
        for written in [true, false] {
            let mut state = Performance {
                channel_count: 8,
                ..Default::default()
            };
            let v = 2;
            state.lengths[v] = 16;
            state.channels[v].rate = crate::sequencing::TrackRate::Sixteenth;
            state.channels[v].euclidean_hits = Some(16);
            if written {
                state.patterns[v] = Some(
                    [
                        48, 50, 52, 53, 55, 57, 59, 60, 62, 64, 65, 67, 69, 71, 72, 0,
                    ]
                    .into(),
                );
                state.expression[v].chance.0[7] = 50;
                state.expression[v].ratchets.0[1] = 3;
            }
            let mut live = Ensemble::new(72);
            let mut reference = Ensemble::new(72);
            let mut passes = Vec::new();
            for cycle in 0..16 {
                if cycle == 2 {
                    state.channels[v].pattern_source = PatternSource::SettlingPitch;
                }
                if cycle == 10 {
                    state.channels[v].mutations += 1;
                }
                let mut pass = Vec::new();
                for step in 0..16 {
                    let tick = cycle * 16 + step;
                    let played = live.tick(tick, &state);
                    let mut comparison = state;
                    comparison.channels[v].pattern_source = PatternSource::Written;
                    let others = reference.tick(tick, &comparison);
                    for i in (0..8).filter(|&i| i != v) {
                        assert_eq!(played[i], others[i]);
                    }
                    pass.push(played[v]);
                }
                passes.push(pass);
            }
            for start in [2, 10] {
                for (pos, _) in passes[start].iter().enumerate() {
                    let locked = start + 1 + pos % 4;
                    for cycle in locked..start + 6 {
                        assert_eq!(passes[cycle][pos], passes[locked][pos]);
                    }
                }
                assert_ne!(passes[start], passes[start + 1]);
            }
            assert_ne!(passes[6], passes[14]);
            if written {
                assert!(passes.iter().all(|p| p[15].is_none()));
                assert!(passes.iter().all(|p| p[1].unwrap().ratchets == 3));
            }
        }
    }

    #[test]
    fn drum_fills_keep_the_groove_and_can_be_frozen_or_captured() {
        let mut written = Performance {
            channel_count: 8,
            ..Default::default()
        };
        let mut notes = crate::pattern::Pattern::default();
        notes.0[..8].copy_from_slice(&[36, 0, 0, 0, 38, 0, 0, 0]);
        written.patterns[0] = Some(notes);
        written.lengths[0] = 8;
        written.expression[0].ratchets.0[4] = 2;
        let mut state = written;
        state.channels[0].pattern_source = PatternSource::DrumFills;
        let mut live = Ensemble::new(123);
        let mut base = Ensemble::new(123);
        let mut copy = Ensemble::new(123);
        let mut fill = Vec::new();
        for tick in 0..48 {
            state.channels[0].freeze = (24..40).contains(&tick);
            let played = live.tick(tick, &state);
            assert_eq!(played, copy.tick(tick, &state));
            let expected = base.tick(tick, &written);
            assert_eq!(&played[1..], &expected[1..]);
            if !(24..40).contains(&tick) || tick % 8 < 6 {
                assert_eq!(played[0], expected[0]);
            } else if let Some(event) = played[0] {
                assert_eq!(event.note, 38);
                assert!((55..80).contains(&event.accent));
            }
            if (24..32).contains(&tick) {
                fill.push(played[0]);
            }
            if (32..40).contains(&tick) {
                assert_eq!(played[0], fill[(tick % 8) as usize]);
            }
            if tick == 31 {
                assert!(played[0].is_some());
                let mut captured = state;
                let cycle = live.take_cycle(0).unwrap();
                assert!(crate::cycle_capture::InstrumentCycle::apply_series(
                    &[cycle],
                    &mut captured
                ));
                let mut replay = Ensemble::new(123);
                for (i, event) in fill.iter().enumerate() {
                    assert_eq!(&replay.tick(i as u64, &captured)[0], event);
                }
            }
        }
        assert_eq!(state.patterns[0], Some(notes));
    }

    #[test]
    fn accent_variation_preserves_events_and_freezes_the_current_cycle() {
        for source in [PatternSource::Written, PatternSource::ArpUp] {
            let voice = 2;
            let mut state = Performance {
                channel_count: 8,
                ..Default::default()
            };
            state.channels[voice].pattern_source = source;
            state.channels[voice].rate = crate::sequencing::TrackRate::Sixteenth;
            state.lengths[voice] = 4;
            state.patterns[voice] =
                Some([48, 0, 55, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
            state.expression[voice].accents.0[..4].copy_from_slice(&[30, 88, 75, 50]);
            state.expression[voice].ratchets.0[2] = 2;
            let mut varied = Ensemble::new(739);
            let mut baseline = Ensemble::new(739);
            let mut repeated = Ensemble::new(739);
            let mut cycles = Vec::new();
            for cycle in 0..6 {
                state.channels[voice].freeze = (2..5).contains(&cycle);
                let mut accents = Vec::new();
                for step in 0..4 {
                    let tick = cycle * 4 + step;
                    state.channels[voice].accent_depth = 0;
                    let mut expected = baseline.tick(tick, &state);
                    state.channels[voice].accent_depth = 20;
                    let actual = varied.tick(tick, &state);
                    assert_eq!(actual, repeated.tick(tick, &state));
                    if let (Some(e), Some(a)) = (&mut expected[voice], actual[voice]) {
                        assert!(e.accent.abs_diff(a.accent) <= 20);
                        e.accent = a.accent;
                        accents.push(a.accent);
                    }
                    assert_eq!(actual, expected);
                }
                assert_eq!(accents.len(), 3);
                cycles.push(accents);
            }
            assert_ne!(cycles[0], cycles[1]);
            assert_eq!(cycles[2], cycles[3]);
            assert_eq!(cycles[3], cycles[4]);
            assert_ne!(cycles[4], cycles[5]);
        }
    }

    #[test]
    fn evolving_octaves_preserve_the_phrase_and_freeze_the_selected_cycle() {
        let mut state = Performance::default();
        let voice = 2;
        let mut phrase = crate::pattern::Pattern::default();
        phrase.0[..8].copy_from_slice(&[60, 0, 67, 24, 127, 0, 55, 62]);
        state.patterns[voice] = Some(phrase);
        state.lengths[voice] = 8;
        state.channels[voice].rate = crate::sequencing::TrackRate::Sixteenth;
        state.expression[voice].ratchets.0[3] = 3;
        state.expression[voice].velocity.0[2] = 42;
        let written = state;
        state.channels[voice].pattern_source = PatternSource::EvolvingOctaves;
        let mut base = Ensemble::new(97);
        let mut live = Ensemble::new(97);
        let mut same = Ensemble::new(97);
        let mut cycles = Vec::new();
        for cycle in 0..9 {
            state.channels[voice].freeze = (3..7).contains(&cycle);
            let mut notes = Vec::new();
            for step in 0..8 {
                let tick = cycle * 8 + step;
                let mut expected = base.tick(tick, &written);
                let played = live.tick(tick, &state);
                assert_eq!(played, same.tick(tick, &state));
                if let (Some(original), Some(actual)) = (&mut expected[voice], played[voice]) {
                    assert!([-12, 0, 12].contains(&(actual.note - original.note)));
                    original.note = actual.note;
                }
                assert_eq!(played, expected);
                notes.push(played[voice].map(|event| event.note));
            }
            cycles.push(notes);
        }
        assert_ne!(cycles[0], cycles[1]);
        assert!(cycles[3..7].iter().all(|cycle| cycle == &cycles[3]));
        assert_ne!(cycles[6], cycles[7]);
        assert_eq!(state.patterns[voice], Some(phrase));
    }

    #[test]
    fn early_and_late_hits_keep_their_logical_steps_during_live_edits() {
        let mut state = Performance {
            channel_count: 8,
            ..Default::default()
        };
        state.channels[7].rate = crate::sequencing::TrackRate::Sixteenth;
        state.patterns[7] = Some([60, 62, 64, 65, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        state.lengths[7] = 4;
        state.expression[7].timing.0[..4].copy_from_slice(&[6, 17, 3, 12]);
        let original = state;
        let mut live = Ensemble::new(3576);
        let mut reference = Ensemble::new(3576);
        let mut heard = Vec::new();
        for pulse in 0..120 {
            if pulse == 40 {
                // Step 3 already sounded early at 39. Moving it late must not play it twice.
                state.expression[7].timing.0[2] = 20;
            }
            let events = live.pulse(pulse, &state);
            assert_eq!(events[..7], reference.pulse(pulse, &original)[..7]);
            if let Some(e) = events[7] {
                heard.push((pulse, e.note));
            }
        }
        assert_eq!(heard, [(0, 60), (29, 62), (39, 64), (72, 65), (90, 60)]);
    }
    #[test]
    fn written_parts_share_the_clock_and_keep_other_channels_independent() {
        use crate::sequencing::TrackRate;
        let mut state = Performance {
            channel_count: 8,
            ..Default::default()
        };
        for (i, channel) in state.channels.iter_mut().enumerate() {
            channel.rate = TrackRate::Sixteenth;
            channel.rotation = 1;
            state.lengths[i] = 3;
            state.offsets[i] = i as u8;
            let mut notes = crate::pattern::Pattern::default();
            notes.0[0] = 48 + i as u8;
            notes.0[2] = 60 + i as u8;
            state.patterns[i] = Some(notes);
        }
        let mut reference = Ensemble::new(3576);
        let mut live = Ensemble::new(3576);
        for tick in 0..96 {
            let expected = reference.tick(tick, &state);
            let mut edited = state;
            if tick >= 24 {
                edited.patterns[7].as_mut().unwrap().0[0] = 38;
            }
            if (48..72).contains(&tick) {
                edited.generator_mask = 1 << 7;
            }
            let actual = live.tick(tick, &edited);
            assert_eq!(actual[..7], expected[..7]);
            for (i, event) in actual.into_iter().enumerate() {
                if i == 7 && (48..72).contains(&tick) {
                    continue;
                }
                let note = tick.checked_sub(i as u64).and_then(|step| {
                    let value = edited.patterns[i].unwrap().0[((step + 1) % 3) as usize];
                    (value != 0).then_some(i16::from(value))
                });
                assert_eq!(event.map(|e| e.note), note);
            }
        }
    }

    #[test]
    fn hybrid_sources_preserve_expression_and_keep_written_material_recoverable() {
        use crate::pattern::PatternSource;
        for voice in 0..VOICES {
            let mut base = Performance {
                channel_count: VOICES as u8,
                patterns: std::array::from_fn(|i| {
                    (i == voice).then(|| [60, 0, 64, 0, 0, 67, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into())
                }),
                ..Performance::default()
            };
            base.channels[voice].rate = crate::sequencing::TrackRate::Sixteenth;
            base.lengths[voice] = 16;
            base.channels[voice].euclidean_hits = Some(5);
            for (i, source) in [0, 2, 5].into_iter().enumerate() {
                base.expression[voice].accents.0[source] = 70 + i as u8;
                base.expression[voice].ratchets.0[source] = 1 + i as u8;
                base.expression[voice].locks.morph.0[source] = 22 + i as u8;
            }
            let mut melodic = Ensemble::new(base.seed);
            let mut rhythmic = Ensemble::new(base.seed);
            let mut written = Ensemble::new(base.seed);
            let mut ordinal = 0;
            let mut pitches = std::collections::BTreeSet::new();
            for tick in 0..80 {
                let baseline = written.tick(tick, &base);
                let mut state = base;
                if tick < 64 {
                    state.channels[voice].pattern_source = PatternSource::GeneratedPitch;
                }
                let melody = melodic.tick(tick, &state);
                if tick < 64 {
                    state.channels[voice].pattern_source = PatternSource::GeneratedRhythm;
                }
                let rhythm = rhythmic.tick(tick, &state);
                for channel in (0..VOICES).filter(|&channel| channel != voice) {
                    assert_eq!(melody[channel], baseline[channel]);
                    assert_eq!(rhythm[channel], baseline[channel]);
                }
                if tick >= 64 {
                    assert_eq!(melody, baseline);
                    assert_eq!(rhythm, baseline);
                    continue;
                }
                assert_eq!(
                    melody[voice].map(|e| (e.accent, e.ratchets, e.patch_locks)),
                    baseline[voice].map(|e| (e.accent, e.ratchets, e.patch_locks))
                );
                if let Some(e) = melody[voice] {
                    if voice == 2 {
                        assert!(e.note < 60);
                    }
                    pitches.insert(e.note);
                }
                assert_eq!(
                    rhythm[voice].is_some(),
                    [0, 4, 7, 10, 13].contains(&(tick % 16))
                );
                if let Some(e) = rhythm[voice] {
                    let i = ordinal % 3;
                    assert_eq!(e.note, [60, 64, 67][i]);
                    assert_eq!(e.accent, 70 + i as u8);
                    assert_eq!(e.ratchets, 1 + i as u8);
                    assert_eq!(e.patch_locks, base.expression[voice].locks.at([0, 2, 5][i]));
                    ordinal += 1;
                }
            }
            assert!(pitches.len() > 1);
        }
    }

    #[test]
    fn changing_hit_count_redistributes_the_current_cycle_without_restarting_other_tracks() {
        let base = Performance::default();
        let mut state = base;
        let mut ensemble = Ensemble::new(state.seed);
        let mut reference = Ensemble::new(base.seed);
        for (cycle, hits) in [0, 2, 3, 4, 5, 16].into_iter().enumerate() {
            state.channels[1].euclidean_hits = Some(hits);
            let mut positions = Vec::new();
            for step in 0..16 {
                let tick = cycle as u64 * 16 + step;
                let events = ensemble.tick(tick, &state);
                let unedited = reference.tick(tick, &base);
                for i in [0, 2, 3] {
                    assert_eq!(events[i], unedited[i]);
                }
                if events[1].is_some() {
                    positions.push(step);
                }
            }
            assert_eq!(positions.len(), usize::from(hits));
            if hits > 0 {
                let gaps = positions
                    .iter()
                    .zip(positions.iter().cycle().skip(1))
                    .map(|(a, b)| (b + 16 - a) % 16)
                    .collect::<Vec<_>>();
                assert!(gaps.iter().max().unwrap() - gaps.iter().min().unwrap() <= 1);
            }
        }
        for step in 0..16 {
            let hits = if step < 7 { 4 } else { 5 };
            state.channels[1].euclidean_hits = Some(hits);
            let events = ensemble.tick(96 + step, &state);
            assert_eq!(
                events[1].is_some(),
                ((step + 2) % 16) * u64::from(hits) % 16 < u64::from(hits)
            );
            assert_eq!(events[0], reference.tick(96 + step, &base)[0]);
        }
    }

    #[test]
    fn octave_placement_follows_emitted_notes_across_rests_and_cycles() {
        let notes = [36, 0, 59, 48, 0, 69, 24, 72, 42, 57, 0, 64, 0, 0, 0, 0];
        let base = Performance {
            patterns: std::array::from_fn(|i| (i == 2).then(|| notes.into())),
            ..Performance::default()
        };
        let mut state = base;
        state.channels[2].octaves = crate::harmony::OctaveRange { low: 2, high: 3 };
        state.channels[2].voice_leading = true;
        let mut edited = Ensemble::new(state.seed);
        let mut original = Ensemble::new(state.seed);
        let mut previous = None;
        for tick in 0..64 {
            let events = edited.tick(tick, &state);
            let reference = original.tick(tick, &base);
            for channel in [0, 1, 3] {
                assert_eq!(events[channel], reference[channel]);
            }
            let expected = reference[2].map(|event| {
                let target = previous.unwrap_or(event.note);
                let pitch = (36i16..=59)
                    .filter(|n| n % 12 == event.note % 12)
                    .min_by_key(|n| ((n - target).abs(), *n))
                    .unwrap();
                previous = Some(pitch);
                pitch
            });
            assert_eq!(events[2].map(|e| e.note), expected);
        }
    }

    #[test]
    fn custom_note_edits_take_effect_at_the_shared_bar_boundary() {
        use crate::harmony::{Boundary, Key, PitchClasses, PitchMode, Scale};
        let mut state = Performance {
            key: Key {
                root: 0,
                scale: Scale::Custom,
                custom: PitchClasses::ROOT,
            },
            key_boundary: Boundary::Bar,
            patterns: std::array::from_fn(|i| (i == 2).then(|| [38; 16].into())),
            ..Performance::default()
        };
        state.channels[2].pitch_mode = PitchMode::Global;
        let mut ensemble = Ensemble::new(state.seed);
        for tick in 0..32 {
            if tick == 3 {
                state.key.custom.toggle(2);
            }
            assert_eq!(
                ensemble.tick(tick, &state)[2].unwrap().note,
                if tick < 16 { 36 } else { 38 }
            );
        }
    }

    #[test]
    fn chance_omits_only_authored_triggers_and_freeze_repeats_the_current_cycle() {
        let mut state = Performance {
            patterns: std::array::from_fn(|i| (i == 2).then(|| [36; 16].into())),
            ..Performance::default()
        };
        let base = state;
        state.expression[2].chance.0[..16].fill(50);
        state.expression[2].chance.0[0] = 0;
        state.expression[2].chance.0[1] = 100;
        let mut edited = Ensemble::new(state.seed);
        let mut reference = Ensemble::new(state.seed);
        let mut replay = Ensemble::new(state.seed);
        let mut hits = 0;
        let mut held = [None; 16];
        for tick in 0..1024 {
            let step = tick as usize % 16;
            state.channels[2].freeze = (64..160).contains(&tick);
            let events = edited.tick(tick, &state);
            assert_eq!(events, replay.tick(tick, &state));
            let baseline = reference.tick(tick, &base);
            for i in [0, 1, 3] {
                assert_eq!(events[i], baseline[i]);
            }
            if step == 0 {
                assert!(events[2].is_none());
            }
            if step == 1 {
                assert_eq!(events[2], baseline[2]);
            }
            hits += usize::from(events[2].is_some());
            if (64..80).contains(&tick) {
                held[step] = events[2];
            }
            if (80..160).contains(&tick) {
                assert_eq!(events[2], held[step]);
            }
        }
        assert!((420..600).contains(&hits));
    }

    #[test]
    fn authored_accent_uses_the_rotated_step_without_changing_other_parts() {
        let mut state = Performance {
            patterns: std::array::from_fn(|i| {
                (i == 2).then_some(crate::pattern::Pattern([36; crate::pattern::MAX_STEPS]))
            }),
            ..Performance::default()
        };
        state.lengths[2] = 128;
        state.offsets[2] = 3;
        state.channels[2].rotation = 1;
        let original = state;
        state.expression[2].accents.0[127] = 27;
        let mut edited = Ensemble::new(state.seed);
        let mut baseline = Ensemble::new(state.seed);
        for tick in 0..260 {
            let actual = edited.tick(tick, &state);
            let mut expected = baseline.tick(tick, &original);
            if tick == 129 || tick == 257 {
                expected[2].as_mut().unwrap().accent = 27;
            }
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn key_change_waits_for_six_eight_bar_and_preserves_both_drum_tracks() {
        use crate::{
            harmony::{Boundary, Key, PitchMode, Scale},
            sequencing::{BeatUnit, Meter},
        };
        let mut state = Performance {
            patterns: std::array::from_fn(|i| (i == 2).then(|| [39; 16].into())),
            meter: Meter {
                beats: 6,
                unit: BeatUnit::Eighth,
            },
            key_boundary: Boundary::Bar,
            ..Performance::default()
        };
        state.channels[2].pitch_mode = PitchMode::Global;
        let reference = state;
        let mut live = Ensemble::new(3576);
        let mut drums = Ensemble::new(3576);
        for tick in 0..32 {
            if tick == 3 {
                state.key = Key {
                    root: 2,
                    scale: Scale::Major,
                    ..Key::default()
                };
            }
            if tick == 16 {
                state.channels[2].pitch_mode = PitchMode::Local;
                state.channels[2].key = Key {
                    root: 7,
                    scale: Scale::Minor,
                    ..Key::default()
                };
            }
            if tick == 19 {
                state.channels[2].pitch_mode = PitchMode::Bypass;
            }
            let events = live.tick(tick, &state);
            let unchanged = drums.tick(tick, &reference);
            assert_eq!(events[..2], unchanged[..2]);
            assert_eq!(
                events[2].unwrap().note,
                match tick {
                    0..12 => 39,
                    12..16 => 40,
                    16..19 => 46,
                    _ => 39,
                }
            );
        }
        assert_eq!(state.patterns[2], reference.patterns[2]);
    }

    #[test]
    fn track_length_and_offset_preserve_hidden_notes_and_other_tracks() {
        let mut notes = crate::pattern::Pattern::default();
        notes.0[0] = 36;
        notes.0[4] = 42;
        notes.0[127] = 63;
        let mut state = Performance {
            patterns: std::array::from_fn(|i| (i == 2).then_some(notes)),
            ..Performance::default()
        };
        let original = state;
        state.lengths[2] = 5;
        state.offsets[2] = 3;
        let mut live = Ensemble::new(3576);
        let mut reference = Ensemble::new(3576);
        for tick in 0..261 {
            if tick == 128 {
                state.lengths[2] = 128;
            }
            let events = live.tick(tick, &state);
            let unchanged = reference.tick(tick, &original);
            for i in [0, 1, 3] {
                assert_eq!(events[i], unchanged[i]);
            }
            let length = u64::from(state.lengths[2]);
            let note = tick.checked_sub(3).and_then(|pos| match pos % length {
                0 => Some(36),
                4 => Some(42),
                127 => Some(63),
                _ => None,
            });
            assert_eq!(events[2].map(|e| e.note), note);
        }
    }

    #[test]
    fn live_bass_edits_preserve_kick_phase_and_other_tracks() {
        let original = Performance::default();
        let mut edited = original;
        let mut live = Ensemble::new(3576);
        let mut reference = Ensemble::new(3576);
        for tick in 0..48 {
            if tick == 6 {
                let mut notes = [0; 16];
                notes[7] = 38;
                edited.patterns[2] = Some(notes.into());
            }
            if tick == 18 {
                edited.patterns[2].as_mut().unwrap().0[7] = 43;
            }
            let events = live.tick(tick, &edited);
            let other = reference.tick(tick, &original);
            for index in [0, 1, 3] {
                assert_eq!(events[index], other[index]);
            }
            assert_eq!(events[0].is_some(), tick % 4 == 0);
            if tick >= 6 {
                let expected = (tick % 16 == 7).then_some(if tick < 18 { 38 } else { 43 });
                assert_eq!(events[2].map(|event| event.note), expected);
            }
        }
    }

    #[test]
    fn changing_channel_count_leaves_running_tracks_on_their_original_grid() {
        let mut base = Performance::default();
        let mut expanded = Ensemble::new(3576);
        let mut reference = Ensemble::new(3576);
        let mut heard = [false; VOICES];
        for step in 0..192 {
            let expected = reference.tick(step, &base);
            let count = match step {
                0..32 => 4,
                32..96 => 8,
                96..128 => 1,
                _ => 8,
            };
            let mut live = base;
            live.channel_count = count;
            let events = expanded.tick(step, &live);
            assert_eq!(events[0], expected[0]);
            if step < 96 {
                assert_eq!(events[..4], expected[..4]);
            }
            assert!(events[usize::from(count)..].iter().all(Option::is_none));
            for (on, event) in heard.iter_mut().zip(events) {
                *on |= event.is_some();
            }
            if step == 48 {
                base.channels[0].mutations += 1;
            }
        }
        assert!(heard.into_iter().all(|on| on));
    }

    #[test]
    fn live_mutation_is_repeatable_and_changes_only_its_selected_generator() {
        let original = Performance {
            channel_count: VOICES as u8,
            ..Performance::default()
        };
        for selected in 0..VOICES {
            let mut edited = original;
            let mut control = Ensemble::new(3576);
            let mut live = Ensemble::new(3576);
            let mut replay = Ensemble::new(3576);
            let mut changed = false;
            for pulse in 0..256 * PULSES_PER_STEP {
                if pulse == 13 * PULSES_PER_STEP + 1 || pulse == 79 * PULSES_PER_STEP {
                    edited.channels[selected].mutations += 1;
                }
                let unchanged = control.pulse(pulse, &original);
                let events = live.pulse(pulse, &edited);
                assert_eq!(events, replay.pulse(pulse, &edited));
                for voice in 0..VOICES {
                    if voice == selected {
                        changed |= events[voice] != unchanged[voice];
                    } else {
                        assert_eq!(events[voice], unchanged[voice]);
                    }
                }
            }
            assert!(changed, "mutation had no effect on instrument {selected}");
        }
    }

    #[test]
    fn seed_reproduces_all_tracks_through_performance_changes() {
        let mut state = Performance {
            channel_count: VOICES as u8,
            ..Performance::default()
        };
        let mut a = Ensemble::new(99);
        let mut b = Ensemble::new(99);
        let mut c = Ensemble::new(100);
        let mut different = false;
        let mut counts = [0; VOICES];
        for tick in 0..512 {
            if tick == 64 {
                state.channels[2].mutations += 1;
            }
            if tick == 128 {
                state.channels[3].freeze = true;
            }
            let first = a.tick(tick, &state);
            assert_eq!(first, b.tick(tick, &state));
            different |= first != c.tick(tick, &state);
            for (count, event) in counts.iter_mut().zip(first) {
                *count += usize::from(event.is_some());
            }
        }
        assert!(counts.into_iter().all(|count| count > 0));
        assert!(different);
    }
}
