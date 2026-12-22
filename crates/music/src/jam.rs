//! Project-local loop versions and their performance expression.
use crate::{
    Performance, VOICES, harmony::PitchMode, modulation::Channel, pattern::InstrumentPhrase,
};
use serde::{Deserialize, Serialize};

pub const SLOTS: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    #[default]
    Timbre,
    Harmonics,
    Morph,
    Cutoff,
    DelaySend,
    ReverbSend,
    Decay,
}
impl Axis {
    pub const ALL: [Self; 7] = [
        Self::Timbre,
        Self::Harmonics,
        Self::Morph,
        Self::Cutoff,
        Self::DelaySend,
        Self::ReverbSend,
        Self::Decay,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Timbre => "Timbre",
            Self::Harmonics => "Harmonics",
            Self::Morph => "Morph",
            Self::Cutoff => "Low pass",
            Self::DelaySend => "Echo send",
            Self::ReverbSend => "Reverb send",
            Self::Decay => "Decay",
        }
    }
    fn field(self, ch: &mut Channel) -> &mut u8 {
        match self {
            Self::Timbre => &mut ch.timbre,
            Self::Harmonics => &mut ch.harmonics,
            Self::Morph => &mut ch.morph,
            Self::Cutoff => &mut ch.filters[0],
            Self::DelaySend => &mut ch.delay_send,
            Self::ReverbSend => &mut ch.reverb_send,
            Self::Decay => &mut ch.shaping.decay,
        }
    }
    pub fn set(self, ch: &mut Channel, value: u8) {
        let value = value.min(100);
        *self.field(ch) = if self == Self::Cutoff {
            121 - (u16::from(value) * 120 / 100) as u8
        } else {
            value
        };
    }
    pub fn get(self, mut ch: Channel) -> u8 {
        let v = *self.field(&mut ch);
        if self == Self::Cutoff {
            ((121 - u16::from(v.clamp(1, 121))) * 100).div_ceil(120) as u8
        } else {
            v.min(100)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Motion {
    pub axis: Axis,
    #[serde(default)]
    pub secondary: Option<Axis>,
    pub points: [[u8; 24]; 4],
    pub length: u8,
    pub strokes: Strokes,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            axis: Axis::default(),
            secondary: None,
            points: [[0; 24]; 4],
            length: 16,
            strokes: Default::default(),
        }
    }
}
impl Motion {
    pub fn span(&self) -> u64 {
        u64::from(self.length.max(1)) * 24
    }
    fn index(&self, pulse: u64) -> usize {
        ((pulse % self.span()) * 96 / self.span()) as usize
    }
    pub fn sample(&mut self, pulse: u64, value: u8) {
        let i = self.index(pulse);
        self.points.as_flattened_mut()[i] = value + 1;
    }
    pub fn finish(&mut self) {
        let mut last = self
            .points
            .as_flattened()
            .iter()
            .copied()
            .rfind(|v| *v > 0)
            .unwrap_or(1);
        for v in self.points.as_flattened_mut() {
            if *v == 0 {
                *v = last;
            } else {
                last = *v;
            }
        }
    }
    pub fn value(&self, pulse: u64) -> u8 {
        self.points.as_flattened()[self.index(pulse)].saturating_sub(1)
    }
    pub fn valid(&self) -> bool {
        (1..=128).contains(&self.length)
            && self.strokes.valid(self.length)
            && self
                .points
                .as_flattened()
                .iter()
                .all(|v| (1..=101).contains(v))
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchGrid {
    #[default]
    Sixteenth,
    Immediate,
    Beat,
    Bar,
    LoopEnd,
}
impl LaunchGrid {
    pub const ALL: [Self; 5] = [
        Self::Sixteenth,
        Self::Immediate,
        Self::Beat,
        Self::Bar,
        Self::LoopEnd,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Sixteenth => "1/16",
            Self::Immediate => "Immediate",
            Self::Beat => "Beat",
            Self::Bar => "Bar",
            Self::LoopEnd => "Loop end",
        }
    }
    pub fn due(self, pulse: Option<u64>, s: &Performance, v: usize, origin: u64) -> bool {
        let bar = s.meter.steps_per_bar() * 24;
        match self {
            Self::Immediate => true,
            Self::Sixteenth => pulse.is_some_and(|p| p.is_multiple_of(24)),
            Self::Bar => pulse.is_some_and(|p| p.is_multiple_of(bar)),
            Self::Beat => pulse.is_some_and(|p| p.is_multiple_of(s.meter.steps_per_beat() * 24)),
            Self::LoopEnd => pulse.is_some_and(|p| {
                p.saturating_sub(origin).is_multiple_of(
                    u64::from(s.lengths[v].max(1))
                        * s.channels[v].rate.pulses(v, s.active_pattern(v).is_some()),
                )
            }),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playback {
    pub stopped: u8,
    #[serde(default)]
    pub grids: [LaunchGrid; VOICES],
    #[serde(default)]
    pub restarts: [u8; VOICES],
    pub slots: [u8; VOICES],
    pub motion: [Option<Motion>; VOICES],
}
impl Playback {
    pub fn empty(&self) -> bool {
        *self == Self::default()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub phrase: InstrumentPhrase,
    pub transpose: i8,
    pub pitch_mode: PitchMode,
    pub motion: Option<Motion>,
}
impl Version {
    pub fn valid(&self) -> bool {
        let mut state = Performance::default();
        self.apply(&mut state, 0);
        (1..=128).contains(&self.phrase.length)
            && self.phrase.phase_offset < 128
            && self.phrase.rotation <= 31
            && self.motion.is_none_or(|m| m.valid())
            && crate::project::validate_channel(&state, 0).is_ok()
    }
    pub fn capture(s: &Performance, v: usize) -> Self {
        Self {
            phrase: InstrumentPhrase::capture(s, v),
            transpose: s.channels[v].transpose,
            pitch_mode: s.channels[v].pitch_mode,
            motion: s.jam.motion[v],
        }
    }
    pub fn apply(&self, s: &mut Performance, v: usize) {
        self.phrase.apply(s, v);
        s.channels[v].transpose = self.transpose;
        s.channels[v].pitch_mode = self.pitch_mode;
        s.jam.motion[v] = self.motion;
    }
}
pub type Banks = [Vec<Version>; VOICES];
pub fn empty_banks(b: &Banks) -> bool {
    b.iter().all(Vec::is_empty)
}

/// Sub-pulse note edges in one cycle. Each word holds musical time in 1/256
/// pulse units and a MIDI pitch (zero releases the preceding attack).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strokes {
    pub count: u8,
    pub words: [[u32; 32]; 4],
}
impl Strokes {
    pub const CAPACITY: usize = 128;
    pub fn edges(&self) -> &[u32] {
        &self.words.as_flattened()[..usize::from(self.count).min(Self::CAPACITY)]
    }
    pub fn record(&mut self, at: u32, pitch: u8) -> bool {
        let word = (at << 8) | u32::from(pitch);
        let n = usize::from(self.count);
        let lane = self.words.as_flattened_mut();
        if n > 0 && lane[n - 1] >> 8 == at {
            lane[n - 1] = word;
            return true;
        }
        if n == lane.len() {
            return false;
        }
        lane[n] = word;
        self.count += 1;
        true
    }
    pub fn finish(&mut self) {
        self.words.as_flattened_mut()[..usize::from(self.count)].sort_unstable();
    }
    /// Return the last new edge in this DSP block, including across a loop wrap.
    /// Live input is limited to one note change per DSP block as well.
    pub fn edge(&self, from: u32, to: u32, include_start: bool) -> Option<u8> {
        let a = self.edges();
        let hi = a.partition_point(|v| v >> 8 <= to);
        if let Some(&w) = hi.checked_sub(1).and_then(|i| a.get(i))
            && (from > to || w >> 8 > from || (include_start && w >> 8 == from))
        {
            return Some(w as u8);
        }
        if from > to {
            return a.last().filter(|w| *w >> 8 > from).map(|w| *w as u8);
        }
        None
    }
    pub fn valid(&self, length: u8) -> bool {
        self.count as usize <= Self::CAPACITY
            && self.edges().windows(2).all(|w| w[0] >> 8 <= w[1] >> 8)
            && self.edges().iter().all(|w| {
                w >> 8 < u32::from(length) * 24 * 256
                    && (*w as u8 == 0 || (24..=127).contains(&(*w as u8)))
            })
    }
}
