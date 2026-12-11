//! Discrete tonal settings captured together at a scene boundary.
use crate::{
    Performance, VOICES,
    harmony::{
        Boundary, ChordVoice, Key, OctaveRange, PitchClasses, PitchMode, Progression, Scale,
    },
    modulation::Channel,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SceneHarmony {
    key: Key,
    boundary: Boundary,
    progression: Progression,
    channels: [ChannelHarmony; VOICES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ChannelHarmony {
    key: Key,
    pitch_mode: PitchMode,
    chord_voice: ChordVoice,
    octaves: OctaveRange,
    voice_leading: bool,
}

fn key_bytes(key: Key) -> [u8; 4] {
    let [lo, hi] = key.custom.bits().to_le_bytes();
    [key.root, key.scale as u8, lo, hi]
}

fn read_key(bytes: &[u8; 8]) -> Key {
    Key {
        root: bytes[0],
        scale: Scale::ALL[usize::from(bytes[1])],
        custom: PitchClasses::try_from(u16::from_le_bytes([bytes[2], bytes[3]]))
            .unwrap_or_default(),
    }
}

impl ChannelHarmony {
    fn capture(c: Channel) -> Self {
        Self {
            key: c.key,
            pitch_mode: c.pitch_mode,
            chord_voice: c.chord_voice,
            octaves: c.octaves,
            voice_leading: c.voice_leading,
        }
    }

    fn pack(self) -> u64 {
        let [root, scale, lo, hi] = key_bytes(self.key);
        u64::from_le_bytes([
            root,
            scale,
            lo,
            hi,
            self.pitch_mode as u8,
            self.chord_voice as u8 | (u8::from(self.voice_leading) << 7),
            self.octaves.low as u8,
            self.octaves.high as u8,
        ])
    }

    fn unpack(word: u64) -> Self {
        let bytes = word.to_le_bytes();
        Self {
            key: read_key(&bytes),
            pitch_mode: PitchMode::ALL[usize::from(bytes[4])],
            chord_voice: ChordVoice::ALL[usize::from(bytes[5] & 127)],
            voice_leading: bytes[5] & 128 != 0,
            octaves: OctaveRange {
                low: bytes[6] as i8,
                high: bytes[7] as i8,
            },
        }
    }
}

impl SceneHarmony {
    pub(super) const WORDS: usize = VOICES + 2;

    pub(super) fn capture(state: &Performance) -> Self {
        Self {
            key: state.key,
            boundary: state.key_boundary,
            progression: state.progression,
            channels: state.channels.map(ChannelHarmony::capture),
        }
    }
    pub(super) fn apply(self, state: &mut Performance) {
        state.key = self.key;
        state.key_boundary = self.boundary;
        state.progression = self.progression;
        for (c, h) in state.channels.iter_mut().zip(self.channels) {
            c.key = h.key;
            c.pitch_mode = h.pitch_mode;
            c.chord_voice = h.chord_voice;
            c.octaves = h.octaves;
            c.voice_leading = h.voice_leading;
        }
    }
    pub(super) fn valid(&self) -> bool {
        self.key.root < 12
            && self.progression.valid()
            && self.channels.iter().all(|h| {
                h.key.root < 12
                    && h.octaves.low >= -1
                    && h.octaves.high <= 8
                    && h.octaves.low <= h.octaves.high
            })
    }
    pub(super) fn write(self, words: &mut [u64]) {
        let [root, scale, lo, hi] = key_bytes(self.key);
        words[0] = u64::from_le_bytes([root, scale, lo, hi, self.boundary as u8, 0, 0, 0]);
        words[1] = self.progression.pack();
        words[2..].copy_from_slice(&self.channels.map(ChannelHarmony::pack));
    }
    pub(super) fn read(words: &[u64]) -> Self {
        let bytes = words[0].to_le_bytes();
        Self {
            key: read_key(&bytes),
            boundary: Boundary::ALL[usize::from(bytes[4])],
            progression: Progression::unpack(words[1]),
            channels: std::array::from_fn(|i| ChannelHarmony::unpack(words[2 + i])),
        }
    }
}
