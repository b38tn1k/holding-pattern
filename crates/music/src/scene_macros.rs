//! Macro positions and the native parameter values heard at capture time.
use crate::{Parameter, Performance, VOICES, macros::PerformanceMacro};
use serde::{Deserialize, Serialize};

const TARGETS: [Parameter; 26] = {
    use Parameter::*;
    [
        Gain,
        Drive,
        Pan,
        Harmonics,
        Timbre,
        Morph,
        Decay,
        Lpg,
        LowPass,
        HighPass,
        DelaySend,
        ReverbSend,
        DelayFeedback,
        Reverb,
        Chorus,
        Saturation,
        EuclideanHits,
        Fm,
        Aux,
        Model,
        TriggerChance,
        CvValue,
        RatchetShift,
        Delay,
        DelayCrossfeed,
        DelayLowPass,
    ]
};

const fn shared(target: Parameter) -> bool {
    matches!(
        target,
        Parameter::Delay
            | Parameter::DelayFeedback
            | Parameter::DelayCrossfeed
            | Parameter::DelayLowPass
            | Parameter::Reverb
            | Parameter::Chorus
            | Parameter::Saturation
    )
}

const SHARED_MASK: u32 = {
    let mut mask = 0;
    let mut i = 0;
    while i < TARGETS.len() {
        if shared(TARGETS[i]) {
            mask |= 1 << i;
        }
        i += 1;
    }
    mask
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[u32; VOICES]")]
pub struct MacroTargets([u32; VOICES]);

impl TryFrom<[u32; VOICES]> for MacroTargets {
    type Error = &'static str;
    fn try_from(words: [u32; VOICES]) -> Result<Self, Self::Error> {
        if words.iter().any(|m| m >> TARGETS.len() != 0)
            || words[1..].iter().any(|m| m & SHARED_MASK != 0)
        {
            return Err("unknown macro destination");
        }
        Ok(Self(words))
    }
}

impl MacroTargets {
    pub fn words(self) -> [u32; VOICES] {
        self.0
    }
    pub fn empty(&self) -> bool {
        self.0 == [0; VOICES]
    }
    pub fn for_controls(
        banks: &[Option<PerformanceMacro>; 2],
        assignments: [Parameter; 2],
        voice: usize,
    ) -> Self {
        let mut targets = Self::default();
        let mut add = |target: Parameter, channel: usize| {
            let index = TARGETS
                .iter()
                .position(|p| *p == target)
                .expect("registered macro target");
            targets.0[if shared(target) {
                0
            } else {
                channel.min(VOICES - 1)
            }] |= 1 << index;
        };
        for (bank, simple) in banks.iter().zip(assignments) {
            if let Some(m) = bank.as_ref().filter(|m| m.enabled) {
                for b in m.bindings.iter().filter(|b| b.enabled) {
                    add(b.target, b.voice);
                }
            } else {
                add(simple, voice);
            }
        }
        targets
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedValues", into = "SavedValues")]
pub(crate) struct MacroValues {
    pub(crate) positions: [u8; 2],
    targets: MacroTargets,
    // Descriptor-relative values include negative pan/FM and the Auto pulse count.
    values: [[u8; 32]; VOICES],
}

// Project files use the same stable parameter IDs as macro assignments. Only
// bound destinations are serialized; the fixed matrix stays on the audio side.
#[derive(Serialize, Deserialize)]
struct SavedValues {
    positions: [u8; 2],
    destinations: Vec<Destination>,
}
#[derive(Serialize, Deserialize)]
struct Destination {
    voice: usize,
    target: Parameter,
    value: i16,
}
impl From<MacroValues> for SavedValues {
    fn from(m: MacroValues) -> Self {
        let mut destinations = Vec::new();
        for (voice, row) in m.values.iter().enumerate() {
            for (j, &target) in TARGETS.iter().enumerate() {
                if m.targets.0[voice] & (1 << j) != 0 {
                    destinations.push(Destination {
                        voice,
                        target,
                        value: target.descriptor().min + i16::from(row[j]),
                    });
                }
            }
        }
        Self {
            positions: m.positions,
            destinations,
        }
    }
}
impl TryFrom<SavedValues> for MacroValues {
    type Error = &'static str;
    fn try_from(s: SavedValues) -> Result<Self, Self::Error> {
        let mut m = Self {
            positions: s.positions,
            targets: Default::default(),
            values: [[0; 32]; VOICES],
        };
        for dest in s.destinations {
            let j = TARGETS
                .iter()
                .position(|p| *p == dest.target)
                .ok_or("invalid macro scene target")?;
            let d = dest.target.descriptor();
            if dest.voice >= VOICES
                || (shared(dest.target) && dest.voice != 0)
                || !(d.min..=d.max).contains(&dest.value)
                || m.targets.0[dest.voice] & (1 << j) != 0
            {
                return Err("invalid macro scene destination");
            }
            m.targets.0[dest.voice] |= 1 << j;
            m.values[dest.voice][j] = (dest.value - d.min) as u8;
        }
        m.valid().then_some(m).ok_or("invalid macro scene values")
    }
}

impl MacroValues {
    pub const WORDS: usize = 1 + VOICES * 5;
    pub fn capture(s: &Performance) -> Self {
        let mut values = [[0; 32]; VOICES];
        for (i, row) in values.iter_mut().enumerate() {
            for (j, p) in TARGETS.iter().enumerate() {
                if s.macro_targets.0[i] & (1 << j) != 0 {
                    row[j] = (p.value(s, i) - p.descriptor().min) as u8;
                }
            }
        }
        Self {
            positions: s.macro_inputs,
            targets: s.macro_targets,
            values,
        }
    }
    pub fn apply(&self, s: &mut Performance) {
        s.macro_inputs = self.positions;
        s.macro_targets = self.targets;
        for (i, mask) in self.targets.0.iter().copied().enumerate() {
            let mut bits = mask;
            while bits != 0 {
                let j = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let p = TARGETS[j];
                p.set(s, i, p.descriptor().min + i16::from(self.values[i][j]));
            }
        }
    }
    pub fn blend(&self, start: &Self, at: u8) -> Self {
        if at >= 100 {
            return *self;
        }
        let mut out = *start;
        let mix = |a: u8, b: u8| {
            ((u16::from(a) * u16::from(100 - at) + u16::from(b) * u16::from(at) + 50) / 100) as u8
        };
        out.positions = std::array::from_fn(|i| mix(start.positions[i], self.positions[i]));
        for (i, row) in out.values.iter_mut().enumerate() {
            for (j, p) in TARGETS.iter().enumerate() {
                if (self.targets.0[i] & start.targets.0[i]) & (1 << j) != 0
                    && *p != Parameter::Model
                    && !(*p == Parameter::EuclideanHits && (row[j] == 0 || self.values[i][j] == 0))
                {
                    row[j] = mix(row[j], self.values[i][j]);
                }
            }
        }
        out
    }
    pub fn valid(&self) -> bool {
        self.positions.iter().all(|&v| v <= 100)
            && self.values.iter().enumerate().all(|(i, row)| {
                row.iter().enumerate().all(|(j, &v)| {
                    if self.targets.0[i] & (1 << j) == 0 {
                        v == 0
                    } else {
                        let d = TARGETS[j].descriptor();
                        i16::from(v) <= d.max - d.min
                    }
                })
            })
    }
    pub fn write(&self, words: &mut [u64]) {
        words[0] = u64::from(u16::from_le_bytes(self.positions));
        for (i, chunk) in words[1..].chunks_exact_mut(5).enumerate() {
            chunk[0] = u64::from(self.targets.0[i]);
            for (word, bytes) in chunk[1..].iter_mut().zip(self.values[i].as_chunks::<8>().0) {
                *word = u64::from_le_bytes(*bytes);
            }
        }
    }
    pub fn read(words: &[u64]) -> Self {
        let mut targets = MacroTargets::default();
        let mut values = [[0; 32]; VOICES];
        for (i, chunk) in words[1..].chunks_exact(5).enumerate() {
            targets.0[i] = chunk[0] as u32;
            for (bytes, word) in values[i].as_chunks_mut::<8>().0.iter_mut().zip(&chunk[1..]) {
                *bytes = word.to_le_bytes();
            }
        }
        Self {
            positions: (words[0] as u16).to_le_bytes(),
            targets,
            values,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        macros::{Binding, Template},
        scene::{MixScope, MixerScene},
    };
    #[test]
    fn named_and_direct_macro_scenes_capture_native_values_and_interpolate_positions() {
        for id in Binding::TARGETS.into_iter().chain(Parameter::MACRO_TARGETS) {
            assert!(TARGETS.contains(&id));
            let d = id.descriptor();
            assert!(d.max - d.min <= 255);
        }
        let mut bank = Template::Intensity.build();
        bank.value = 17;
        let mut base = Performance::default().with_macro_controls(
            &[Some(bank), None],
            [Parameter::Timbre, Parameter::Fm],
            6,
        );
        base.channels[6].shaping.fm = -91;
        base.channels[1].euclidean_hits = None;
        let initial = MixerScene::capture_scoped(&base, MixScope::Macros);
        let mut end = base;
        end.macro_inputs = [99, 86];
        end.channels[6].shaping.fm = 73;
        end.channels[0].gain = 40;
        end.channels[1].euclidean_hits = Some(5);
        end.reverb = 79;
        let target = MixerScene::capture_scoped(&end, MixScope::Macros);
        assert!(target.valid());
        let target = MixerScene::unpack(target.pack());
        let mut live = base;
        live.tempo = 142;
        live.channels[7].gain = 91;
        target.blend_from(&initial, 50, &mut live);
        assert_eq!(live.macro_inputs, [58, 43]);
        assert_eq!(live.channels[6].shaping.fm, -9);
        assert_eq!(live.channels[1].euclidean_hits, None);
        target.recall(&mut live);
        end.tempo = 142;
        end.channels[7].gain = 91;
        assert_eq!(live, end);
    }
}
