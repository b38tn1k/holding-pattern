//! Authored notes in a fixed-capacity pattern. Zero represents a rest.
use serde::{Deserialize, Serialize, Serializer};

pub const MAX_STEPS: usize = 128;

pub const MAX_REGISTER_TAP: u8 = 32;
pub(crate) const fn default_register_tap() -> u8 {
    1
}
pub(crate) fn is_default_register_tap(tap: &u8) -> bool {
    *tap == default_register_tap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<u8>")]
pub struct Pattern(pub [u8; MAX_STEPS]);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternSource {
    #[default]
    Written,
    GeneratedPitch,
    GeneratedRhythm,
    Brownian,
    Weighted,
    ArpUp,
    ArpDown,
    ArpPendulum,
    EvolvingOctaves,
    DrumFills,
    SettlingPitch,
    AnalogRegister,
}

impl PatternSource {
    pub const ALL: [Self; 12] = [
        Self::Written,
        Self::GeneratedPitch,
        Self::GeneratedRhythm,
        Self::Brownian,
        Self::Weighted,
        Self::ArpUp,
        Self::ArpDown,
        Self::ArpPendulum,
        Self::EvolvingOctaves,
        Self::DrumFills,
        Self::SettlingPitch,
        Self::AnalogRegister,
    ];
    pub fn name(self) -> &'static str {
        [
            "Written",
            "Generated pitch",
            "Euclidean rhythm",
            "Brownian pitch",
            "Weighted pitch",
            "Arp up",
            "Arp down",
            "Arp pendulum",
            "Evolving octaves",
            "Drum fills",
            "Settling pitch",
            "Analog register",
        ][self as usize]
    }
    pub fn is_arpeggio(self) -> bool {
        matches!(self, Self::ArpUp | Self::ArpDown | Self::ArpPendulum)
    }

    pub fn selects_pitch(self) -> bool {
        self.is_arpeggio() || matches!(self, Self::Brownian | Self::Weighted)
    }

    pub fn is_written(&self) -> bool {
        *self == Self::Written
    }
}

impl Pattern {
    /// Select a written note at each Euclidean onset. Index by transport position
    /// so a missed hit, mute or ratchet cannot advance the melody cursor.
    pub(crate) fn euclidean_note(
        &self,
        elapsed: u64,
        length: u8,
        rotation: u8,
        hits: u8,
    ) -> Option<usize> {
        let hits = hits.min(length);
        if !crate::generative::euclidean(elapsed, length, hits, rotation) {
            return None;
        }
        let notes = &self.0[..usize::from(length)];
        let count = notes.iter().filter(|&&n| n != 0).count() as u64;
        if count == 0 {
            return None;
        }
        let position = u128::from(elapsed) + u128::from(rotation % length);
        let ordinal = position * u128::from(hits) / u128::from(length);
        notes
            .iter()
            .enumerate()
            .filter(|(_, n)| **n != 0)
            .nth((ordinal % u128::from(count)) as usize)
            .map(|(i, _)| i)
    }
}

impl Default for Pattern {
    fn default() -> Self {
        Self([0; MAX_STEPS])
    }
}
impl From<[u8; 16]> for Pattern {
    fn from(bar: [u8; 16]) -> Self {
        let mut pattern = Self::default();
        pattern.0[..16].copy_from_slice(&bar);
        pattern
    }
}
impl TryFrom<Vec<u8>> for Pattern {
    type Error = &'static str;
    fn try_from(notes: Vec<u8>) -> Result<Self, Self::Error> {
        if !(notes.len() == 16 || notes.len() == MAX_STEPS) {
            return Err("expected 16 or 128 steps");
        }
        if !notes.iter().all(|&n| n == 0 || (24..=127).contains(&n)) {
            return Err("invalid pattern note");
        }
        let mut pattern = Self::default();
        pattern.0[..notes.len()].copy_from_slice(&notes);
        Ok(pattern)
    }
}
impl Serialize for Pattern {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let end = if self.0[16..].iter().any(|&n| n != 0) {
            MAX_STEPS
        } else {
            16
        };
        self.0[..end].serialize(serializer)
    }
}

/// Bounded per-step values with a compact project representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<u8>")]
pub struct StepValues<const DEFAULT: u8, const MIN: u8, const MAX: u8>(pub [u8; MAX_STEPS]);

impl<const DEFAULT: u8, const MIN: u8, const MAX: u8> Default for StepValues<DEFAULT, MIN, MAX> {
    fn default() -> Self {
        Self([DEFAULT; MAX_STEPS])
    }
}

impl<const DEFAULT: u8, const MIN: u8, const MAX: u8> StepValues<DEFAULT, MIN, MAX> {
    pub fn is_default(&self) -> bool {
        self.0.iter().all(|&level| level == DEFAULT)
    }
}

impl<const DEFAULT: u8, const MIN: u8, const MAX: u8> TryFrom<Vec<u8>>
    for StepValues<DEFAULT, MIN, MAX>
{
    type Error = &'static str;
    fn try_from(values: Vec<u8>) -> Result<Self, Self::Error> {
        if values.len() > MAX_STEPS || values.iter().any(|v| !(MIN..=MAX).contains(v)) {
            return Err("invalid step count or value outside the supported range");
        }
        let mut steps = Self::default();
        steps.0[..values.len()].copy_from_slice(&values);
        Ok(steps)
    }
}
impl<const DEFAULT: u8, const MIN: u8, const MAX: u8> Serialize for StepValues<DEFAULT, MIN, MAX> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let end = self
            .0
            .iter()
            .rposition(|&level| level != DEFAULT)
            .map_or(0, |i| i + 1);
        self.0[..end].serialize(serializer)
    }
}

/// The panel and atomic snapshot share biased bytes. Project files store signed pulses.
pub const TIMING_CENTER: u8 = 12;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<i8>")]
pub struct TimingOffsets(pub [u8; MAX_STEPS]);

impl Default for TimingOffsets {
    fn default() -> Self {
        Self([TIMING_CENTER; MAX_STEPS])
    }
}
impl TimingOffsets {
    pub fn is_default(&self) -> bool {
        self.0.iter().all(|&v| v == TIMING_CENTER)
    }
    pub fn pulses(&self, step: usize) -> i8 {
        self.0[step] as i8 - TIMING_CENTER as i8
    }
}
impl TryFrom<Vec<i8>> for TimingOffsets {
    type Error = &'static str;
    fn try_from(values: Vec<i8>) -> Result<Self, Self::Error> {
        if values.len() > MAX_STEPS || values.iter().any(|v| !(-12..=12).contains(v)) {
            return Err("timing offsets require at most 128 values in -12..=12");
        }
        let mut offsets = Self::default();
        for (out, v) in offsets.0.iter_mut().zip(values) {
            *out = (v + TIMING_CENTER as i8) as u8;
        }
        Ok(offsets)
    }
}
impl Serialize for TimingOffsets {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let len = self
            .0
            .iter()
            .rposition(|&v| v != TIMING_CENTER)
            .map_or(0, |i| i + 1);
        serializer.collect_seq((0..len).map(|i| self.pulses(i)))
    }
}

pub type Accents = StepValues<88, 0, 100>;
pub type Probabilities = StepValues<100, 0, 100>;
/// The unpatched Plaits level input preserves the original attack.
pub const AUTO_VELOCITY: u8 = 128;
pub type Velocities = StepValues<AUTO_VELOCITY, 0, AUTO_VELOCITY>;
/// Pitch slide time on arrival at a note, in milliseconds.
pub type GlideMs = StepValues<0, 0, 250>;
/// Zero leaves the Plaits decay free. Other values are percentages of one repeat.
pub type Gates = StepValues<0, 0, 100>;
/// Zero uses the patch/gate setting. Explicit note lengths use local track steps.
pub type Durations = StepValues<0, 0, 128>;
pub type Ratchets = StepValues<1, 1, 4>;

/// Zero follows the live patch; 1 through 101 encode locks from 0% to 100%.
pub type LockLane = StepValues<0, 0, 101>;

pub type FmLockLane = StepValues<0, 0, 201>;
pub type ModelLockLane = StepValues<0, 0, 24>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockTarget {
    Harmonics,
    Timbre,
    Morph,
    Decay,
    Lpg,
    Aux,
    Fm,
    Model,
}
impl LockTarget {
    pub const ALL: [Self; 8] = [
        Self::Harmonics,
        Self::Timbre,
        Self::Morph,
        Self::Decay,
        Self::Lpg,
        Self::Aux,
        Self::Fm,
        Self::Model,
    ];
    pub fn parameter(self) -> crate::Parameter {
        match self {
            Self::Harmonics => crate::Parameter::Harmonics,
            Self::Timbre => crate::Parameter::Timbre,
            Self::Morph => crate::Parameter::Morph,
            Self::Decay => crate::Parameter::Decay,
            Self::Lpg => crate::Parameter::Lpg,
            Self::Aux => crate::Parameter::Aux,
            Self::Fm => crate::Parameter::Fm,
            Self::Model => crate::Parameter::Model,
        }
    }
}
pub type TriggerLocks = [Option<u8>; LockTarget::ALL.len()];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PatchLocks {
    pub harmonics: LockLane,
    pub timbre: LockLane,
    pub morph: LockLane,
    #[serde(skip_serializing_if = "LockLane::is_default")]
    pub decay: LockLane,
    #[serde(skip_serializing_if = "LockLane::is_default")]
    pub lpg: LockLane,
    #[serde(skip_serializing_if = "LockLane::is_default")]
    pub aux: LockLane,
    #[serde(skip_serializing_if = "FmLockLane::is_default")]
    pub fm: FmLockLane,
    #[serde(skip_serializing_if = "ModelLockLane::is_default")]
    pub model: ModelLockLane,
}

impl PatchLocks {
    pub fn lanes(&self) -> [&[u8; MAX_STEPS]; LockTarget::ALL.len()] {
        [
            &self.harmonics.0,
            &self.timbre.0,
            &self.morph.0,
            &self.decay.0,
            &self.lpg.0,
            &self.aux.0,
            &self.fm.0,
            &self.model.0,
        ]
    }
    pub fn lanes_mut(&mut self) -> [&mut [u8; MAX_STEPS]; LockTarget::ALL.len()] {
        [
            &mut self.harmonics.0,
            &mut self.timbre.0,
            &mut self.morph.0,
            &mut self.decay.0,
            &mut self.lpg.0,
            &mut self.aux.0,
            &mut self.fm.0,
            &mut self.model.0,
        ]
    }
    pub fn is_empty(&self) -> bool {
        self.lanes().iter().all(|lane| lane.iter().all(|&v| v == 0))
    }
    pub fn at(&self, step: usize) -> TriggerLocks {
        self.lanes().map(|lane| lane[step].checked_sub(1))
    }
    fn valid(&self) -> bool {
        self.lanes()
            .into_iter()
            .zip(LockTarget::ALL)
            .all(|(lane, target)| {
                let desc = target.parameter().descriptor();
                lane.iter()
                    .all(|&v| i16::from(v) <= desc.max - desc.min + 1)
            })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StepExpression {
    #[serde(skip_serializing_if = "Accents::is_default")]
    pub accents: Accents,
    #[serde(skip_serializing_if = "Probabilities::is_default")]
    pub chance: Probabilities,
    #[serde(skip_serializing_if = "Ratchets::is_default")]
    pub ratchets: Ratchets,
    #[serde(default, skip_serializing_if = "Gates::is_default")]
    pub gates: Gates,
    #[serde(default, skip_serializing_if = "Durations::is_default")]
    pub duration: Durations,
    #[serde(default, skip_serializing_if = "TimingOffsets::is_default")]
    pub timing: TimingOffsets,
    #[serde(default, skip_serializing_if = "Velocities::is_default")]
    pub velocity: Velocities,
    #[serde(default, skip_serializing_if = "GlideMs::is_default")]
    pub glide_ms: GlideMs,
    #[serde(skip_serializing_if = "PatchLocks::is_empty")]
    pub locks: PatchLocks,
}

impl StepExpression {
    pub fn valid(&self) -> bool {
        self.accents
            .0
            .iter()
            .chain(&self.chance.0)
            .chain(&self.gates.0)
            .all(|&v| v <= 100)
            && self.glide_ms.0.iter().all(|&v| v <= 250)
            && self.velocity.0.iter().all(|&v| v <= AUTO_VELOCITY)
            && self.timing.0.iter().all(|&v| v <= 24)
            && self.duration.0.iter().all(|&v| v <= 128)
            && self.ratchets.0.iter().all(|v| (1..=4).contains(v))
            && self.locks.valid()
    }
}

/// Portable instrument sequence and grid. The receiving ensemble supplies voices and harmony.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstrumentPhrase {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub use_generator: bool,
    pub notes: Option<Pattern>,
    pub source: PatternSource,
    pub length: u8,
    pub rate: crate::sequencing::TrackRate,
    pub phase_offset: u8,
    pub rotation: u8,
    pub euclidean_hits: Option<u8>,
    #[serde(
        default = "default_register_tap",
        skip_serializing_if = "is_default_register_tap"
    )]
    pub register_tap: u8,
    #[serde(default, skip_serializing_if = "crate::modulation::is_zero")]
    pub accent_depth: u8,
    #[serde(
        default = "crate::modulation::full_percent",
        skip_serializing_if = "crate::modulation::is_full_percent"
    )]
    pub trigger_chance: u8,
    #[serde(default, skip_serializing_if = "crate::modulation::is_centered")]
    pub ratchet_shift: i8,
    pub accents: Accents,
    pub chance: Probabilities,
    pub ratchets: Ratchets,
    #[serde(default, skip_serializing_if = "Gates::is_default")]
    pub gates: Gates,
    #[serde(default, skip_serializing_if = "Durations::is_default")]
    pub duration: Durations,
    #[serde(default, skip_serializing_if = "TimingOffsets::is_default")]
    pub timing: TimingOffsets,
    #[serde(default, skip_serializing_if = "Velocities::is_default")]
    pub velocity: Velocities,
    #[serde(default, skip_serializing_if = "GlideMs::is_default")]
    pub glide_ms: GlideMs,
    pub locks: PatchLocks,
}

impl InstrumentPhrase {
    pub fn capture(s: &crate::Performance, voice: usize) -> Self {
        let channel = s.channels[voice];
        Self {
            use_generator: s.generator_mask & (1 << voice) != 0,
            notes: s.patterns[voice],
            source: s.channels[voice].pattern_source,
            length: s.lengths[voice],
            rate: channel.rate,
            phase_offset: s.offsets[voice],
            rotation: channel.rotation,
            euclidean_hits: channel.euclidean_hits,
            register_tap: channel.register_tap,
            accent_depth: channel.accent_depth,
            trigger_chance: channel.trigger_chance,
            ratchet_shift: channel.ratchet_shift,
            accents: s.expression[voice].accents,
            chance: s.expression[voice].chance,
            glide_ms: s.expression[voice].glide_ms,
            velocity: s.expression[voice].velocity,
            timing: s.expression[voice].timing,
            duration: s.expression[voice].duration,
            gates: s.expression[voice].gates,
            ratchets: s.expression[voice].ratchets,
            locks: s.expression[voice].locks,
        }
    }
    pub fn apply(self, s: &mut crate::Performance, voice: usize) {
        s.generator_mask =
            (s.generator_mask & !(1 << voice)) | (u8::from(self.use_generator) << voice);
        s.patterns[voice] = self.notes;
        s.channels[voice].pattern_source = self.source;
        s.lengths[voice] = self.length;
        s.channels[voice].rate = self.rate;
        s.offsets[voice] = self.phase_offset;
        s.channels[voice].rotation = self.rotation;
        s.channels[voice].euclidean_hits = self.euclidean_hits;
        s.channels[voice].register_tap = self.register_tap;
        s.channels[voice].accent_depth = self.accent_depth;
        s.channels[voice].trigger_chance = self.trigger_chance;
        s.channels[voice].ratchet_shift = self.ratchet_shift;
        s.expression[voice].accents = self.accents;
        s.expression[voice].chance = self.chance;
        s.expression[voice].glide_ms = self.glide_ms;
        s.expression[voice].velocity = self.velocity;
        s.expression[voice].timing = self.timing;
        s.expression[voice].duration = self.duration;
        s.expression[voice].gates = self.gates;
        s.expression[voice].ratchets = self.ratchets;
        s.expression[voice].locks = self.locks;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedPattern {
    #[serde(default = "bass_slot", skip_serializing_if = "is_bass_slot")]
    pub origin: usize,
    pub version: u8,
    pub name: String,
    pub phrase: InstrumentPhrase,
}

fn bass_slot() -> usize {
    2
}
fn is_bass_slot(voice: &usize) -> bool {
    *voice == bass_slot()
}

impl NamedPattern {
    pub fn phrase_for(&self, voice: usize) -> InstrumentPhrase {
        use crate::sequencing::TrackRate;
        let mut phrase = self.phrase;
        if self.origin != voice && phrase.rate == TrackRate::Auto {
            phrase.rate = phrase
                .rate
                .resolved(self.origin, phrase.notes.is_some() && !phrase.use_generator);
        }
        let uses_pulses = phrase.source == PatternSource::GeneratedRhythm
            || phrase.notes.is_none()
            || phrase.use_generator;
        let hits = crate::arrangement::DEFAULT_HITS;
        if self.origin != voice
            && uses_pulses
            && phrase.euclidean_hits.is_none()
            && hits[self.origin] != hits[voice]
        {
            phrase.euclidean_hits = Some(hits[self.origin].min(phrase.length));
        }
        phrase
    }

    pub fn validate(&self) -> std::io::Result<()> {
        let phrase = &self.phrase;
        if self.version == 1
            && self.origin < crate::VOICES
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 16
            && !self.name.chars().any(char::is_control)
            && (1..=MAX_STEPS as u8).contains(&phrase.length)
            && phrase.phase_offset < 128
            && phrase.register_tap <= MAX_REGISTER_TAP
            && phrase.accent_depth <= 100
            && phrase.trigger_chance <= 100
            && (-3..=3).contains(&phrase.ratchet_shift)
            && phrase.rotation <= 31
            && phrase.euclidean_hits.is_none_or(|n| n <= 128)
        {
            Ok(())
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid instrument pattern",
            ))
        }
    }
}
