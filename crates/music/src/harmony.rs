//! Tonal context and scale quantization for sequence events.
use crate::sequencing::Meter;
use serde::{Deserialize, Serialize};

pub const ROOTS: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Scale {
    #[default]
    Minor,
    Major,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MinorPentatonic,
    Chromatic,
    Custom,
}
impl Scale {
    pub const ALL: [Self; 10] = [
        Self::Minor,
        Self::Major,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Locrian,
        Self::MinorPentatonic,
        Self::Chromatic,
        Self::Custom,
    ];
    pub fn name(self) -> &'static str {
        [
            "Minor",
            "Major",
            "Dorian",
            "Phrygian",
            "Lydian",
            "Mixolydian",
            "Locrian",
            "Minor pent.",
            "Chromatic",
            "Custom",
        ][self as usize]
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum PitchMode {
    #[default]
    Auto,
    Global,
    Local,
    Bypass,
}
impl PitchMode {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Global, Self::Local, Self::Bypass];
    pub fn name(self) -> &'static str {
        ["Auto", "Global", "Local", "Bypass"][self as usize]
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Boundary {
    #[default]
    Step,
    Beat,
    Bar,
    Immediate,
}
impl Boundary {
    pub const ALL: [Self; 4] = [Self::Step, Self::Beat, Self::Bar, Self::Immediate];
    pub fn name(self) -> &'static str {
        ["Step", "Beat", "Bar", "Immediate"][self as usize]
    }
}

/// Nonempty set of intervals above the root, encoded in the low twelve bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16")]
pub struct PitchClasses(u16);

impl PitchClasses {
    pub const MINOR: Self = Self(0b0101_1010_1101);
    pub const ROOT: Self = Self(1);
    pub const fn bits(self) -> u16 {
        self.0
    }
    pub fn contains(self, degree: u8) -> bool {
        self.0 & (1 << (degree % 12)) != 0
    }
    pub fn toggle(&mut self, degree: u8) -> bool {
        if let Ok(next) = Self::try_from(self.0 ^ (1 << (degree % 12))) {
            *self = next;
            true
        } else {
            false
        }
    }
    fn is_minor(&self) -> bool {
        *self == Self::MINOR
    }
}

impl Default for PitchClasses {
    fn default() -> Self {
        Self::MINOR
    }
}
impl TryFrom<u16> for PitchClasses {
    type Error = &'static str;
    fn try_from(bits: u16) -> Result<Self, Self::Error> {
        if (1..=0xfff).contains(&bits) {
            Ok(Self(bits))
        } else {
            Err("a custom scale must select one or more of twelve pitch classes")
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub root: u8,
    pub scale: Scale,
    #[serde(default, skip_serializing_if = "PitchClasses::is_minor")]
    pub custom: PitchClasses,
}

impl Key {
    pub fn pitch(self, note: i16) -> i16 {
        let scale: &[i16] = match self.scale {
            Scale::Minor => &crate::generative::MINOR,
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Scale::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Scale::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Scale::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Scale::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Scale::MinorPentatonic => &[0, 3, 5, 7, 10],
            Scale::Custom => {
                return crate::generative::quantize_where(note, 0, |class| {
                    self.custom.contains(class as u8)
                })
                .saturating_add(i16::from(self.root));
            }
            Scale::Chromatic => return note.saturating_add(i16::from(self.root)),
        };
        crate::generative::quantize_to(note, 0, scale).saturating_add(i16::from(self.root))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordQuality {
    #[default]
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Dominant7,
    Major7,
    Minor7,
}
impl ChordQuality {
    pub const ALL: [Self; 9] = [
        Self::Major,
        Self::Minor,
        Self::Diminished,
        Self::Augmented,
        Self::Sus2,
        Self::Sus4,
        Self::Dominant7,
        Self::Major7,
        Self::Minor7,
    ];
    pub fn name(self) -> &'static str {
        [
            "Major",
            "Minor",
            "Diminished",
            "Augmented",
            "Sus2",
            "Sus4",
            "Dominant 7",
            "Major 7",
            "Minor 7",
        ][self as usize]
    }
    fn intervals(self) -> &'static [i16] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    /// Semitones above the shared key's tonic.
    pub root: u8,
    pub quality: ChordQuality,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progression {
    pub length: u8,
    pub bars: u8,
    pub chords: [Chord; 4],
}
impl Default for Progression {
    fn default() -> Self {
        Self {
            length: 0,
            bars: 1,
            chords: [Chord::default(); 4],
        }
    }
}
impl Progression {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(self) -> bool {
        self.length <= 4 && (1..=16).contains(&self.bars) && self.chords.iter().all(|c| c.root < 12)
    }
    pub fn chord(self, bar: u64) -> Option<Chord> {
        if self.length == 0 {
            return None;
        }
        Some(self.chords[(bar / u64::from(self.bars) % u64::from(self.length)) as usize])
    }
    pub fn pack(self) -> u64 {
        let [a, b, c, d] = self.chords.map(|c| c.root | (c.quality as u8) << 4);
        u64::from_le_bytes([self.length, self.bars, a, b, c, d, 0, 0])
    }
    pub fn unpack(word: u64) -> Self {
        let [length, bars, a, b, c, d, _, _] = word.to_le_bytes();
        Self {
            length,
            bars,
            chords: [a, b, c, d].map(|v| Chord {
                root: v & 15,
                quality: ChordQuality::ALL[usize::from(v >> 4)],
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordVoice {
    #[default]
    Nearest,
    Root,
    Third,
    Fifth,
    Seventh,
}
impl ChordVoice {
    pub const ALL: [Self; 5] = [
        Self::Nearest,
        Self::Root,
        Self::Third,
        Self::Fifth,
        Self::Seventh,
    ];
    pub fn is_nearest(&self) -> bool {
        *self == Self::Nearest
    }
    pub fn name(self) -> &'static str {
        ["Nearest", "Root", "Third / sus", "Fifth", "Seventh"][self as usize]
    }
}

impl Chord {
    pub fn pitch(self, key: Key, note: i16, voice: ChordVoice) -> i16 {
        let tones = self.quality.intervals();
        let choices = match voice {
            ChordVoice::Nearest => tones,
            ChordVoice::Root => &tones[0..1],
            ChordVoice::Third => &tones[1..2],
            ChordVoice::Fifth => &tones[2..3],
            ChordVoice::Seventh => tones.get(3..4).unwrap_or(&tones[0..1]),
        };
        crate::generative::quantize_to(
            key.pitch(note),
            i16::from(key.root) + i16::from(self.root),
            choices,
        )
    }
}

impl Boundary {
    pub fn due(self, tick: u64, meter: Meter) -> bool {
        let interval = match self {
            Self::Step | Self::Immediate => 1,
            Self::Beat => meter.steps_per_beat(),
            Self::Bar => meter.steps_per_bar(),
        };
        tick.is_multiple_of(interval)
    }
}

/// Inclusive C-to-B octaves, using C4 = MIDI 60.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OctaveRange {
    pub low: i8,
    pub high: i8,
}
impl OctaveRange {
    pub const FULL: Self = Self { low: -1, high: 8 };
    pub fn is_full(&self) -> bool {
        *self == Self::FULL
    }
    pub fn place(self, note: i16, previous: Option<i16>) -> i16 {
        let class = note.rem_euclid(12);
        // At a tritone, choose the lower of the two equally close pitches.
        let register = previous.map_or(note.div_euclid(12), |last| {
            (last - class + 5).div_euclid(12)
        });
        class + 12 * register.clamp(i16::from(self.low) + 1, i16::from(self.high) + 1)
    }
}
impl Default for OctaveRange {
    fn default() -> Self {
        Self::FULL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_voices_follow_quality_suspensions_and_triad_doubling() {
        let key = Key {
            root: 2,
            scale: Scale::Chromatic,
            ..Default::default()
        };
        for (quality, expected) in [
            (ChordQuality::Major, [62, 66, 69, 74]),
            (ChordQuality::Minor, [62, 65, 69, 74]),
            (ChordQuality::Sus4, [62, 67, 69, 74]),
            (ChordQuality::Diminished, [62, 65, 68, 74]),
            (ChordQuality::Dominant7, [62, 66, 69, 72]),
            (ChordQuality::Major7, [62, 66, 69, 73]),
        ] {
            let chord = Chord { root: 0, quality };
            for ((voice, note), wanted) in ChordVoice::ALL[1..]
                .iter()
                .zip([60, 64, 67, 72])
                .zip(expected)
            {
                assert_eq!(chord.pitch(key, note, *voice), wanted);
            }
        }
    }

    #[test]
    fn every_custom_scale_uses_the_nearest_member_and_breaks_ties_downward() {
        assert!(PitchClasses::try_from(0).is_err());
        assert!(PitchClasses::try_from(4096).is_err());
        for mask in 1..=4095 {
            let key = Key {
                root: 2,
                scale: Scale::Custom,
                custom: PitchClasses::try_from(mask).unwrap(),
            };
            for note in -12i16..=11 {
                let nearest = (note - 12..=note + 12)
                    .filter(|n| mask & (1 << n.rem_euclid(12)) != 0)
                    .min_by_key(|n| ((n - note).abs(), *n))
                    .unwrap();
                assert_eq!(key.pitch(note), nearest + 2);
            }
        }
    }
}
