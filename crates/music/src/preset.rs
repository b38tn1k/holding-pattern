//! Portable Plaits patches. Mixer and musical sequence state belong to the channel.
use crate::{generative::Random, modulation::Channel};
use serde::{Deserialize, Serialize};

/// Additional Plaits controls shared by the live instrument and its portable patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shaping {
    pub decay: u8,
    pub lpg: u8,
    pub fm: i8,
    pub aux: u8,
}
impl Shaping {
    pub const DEFAULT: Self = Self {
        decay: 42,
        lpg: 50,
        fm: 0,
        aux: 0,
    };
    pub fn valid(self) -> bool {
        self.decay <= 100 && self.lpg <= 100 && self.aux <= 100 && (-100..=100).contains(&self.fm)
    }
}
impl Default for Shaping {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    #[serde(default, skip_serializing_if = "crate::modulation::is_zero")]
    pub sample_slot: u8,
    #[serde(default, skip_serializing_if = "crate::modulation::is_zero")]
    pub choke_group: u8,
    #[serde(
        default = "crate::modulation::flat_sample_envelope",
        skip_serializing_if = "crate::modulation::sample_envelope_is_flat"
    )]
    pub sample_envelope: [u8; 4],
    #[serde(
        default,
        skip_serializing_if = "crate::modulation::SampleRegion::is_full"
    )]
    pub sample_region: crate::modulation::SampleRegion,
    #[serde(default)]
    pub shaping: Shaping,
    pub model: u8,
    pub harmonics: u8,
    pub timbre: u8,
    pub morph: u8,
    pub transpose: i8,
}

impl Patch {
    pub fn capture(channel: &Channel) -> Self {
        Self {
            sample_slot: channel.sample_slot,
            choke_group: channel.choke_group,
            sample_envelope: channel.sample_envelope,
            sample_region: channel.sample_region,
            shaping: channel.shaping,
            model: channel.engine,
            harmonics: channel.harmonics,
            timbre: channel.timbre,
            morph: channel.morph,
            transpose: channel.transpose,
        }
    }
    pub fn valid(&self) -> bool {
        self.sample_envelope[2] <= 100
            && self.choke_group <= crate::modulation::CHOKE_GROUPS
            && self.sample_region.valid()
            && self.sample_slot <= crate::modulation::SAMPLE_SLOTS
            && self.shaping.valid()
            && self.model < 24
            && (-24..=24).contains(&self.transpose)
            && [self.harmonics, self.timbre, self.morph]
                .iter()
                .all(|&v| v <= 100)
    }
    pub fn apply(self, channel: &mut Channel) {
        channel.sample_slot = self.sample_slot;
        channel.choke_group = self.choke_group;
        channel.sample_envelope = self.sample_envelope;
        channel.sample_region = self.sample_region;
        channel.shaping = self.shaping;
        channel.engine = self.model;
        channel.harmonics = self.harmonics;
        channel.timbre = self.timbre;
        channel.morph = self.morph;
        channel.transpose = self.transpose;
    }
    pub fn vary(&mut self, rng: &mut Random) {
        if self.sample_slot != 0 {
            let shifts = [-7, -5, -2, 2, 5, 7];
            let shift = shifts[rng.next_word() as usize % shifts.len()];
            self.transpose = (self.transpose + shift).clamp(-24, 24);
            return;
        }
        for v in [&mut self.harmonics, &mut self.timbre, &mut self.morph] {
            *v = (i16::from(*v) + (rng.next_word() % 31) as i16 - 15).clamp(0, 100) as u8;
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SoundPreset {
    pub version: u8,
    pub name: String,
    pub patch: Patch,
}

impl SoundPreset {
    pub fn valid(&self) -> bool {
        self.version == 1
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 16
            && !self.name.chars().any(char::is_control)
            && self.patch.valid()
    }
}

pub const FACTORY: [(&str, Patch); 9] = [
    factory("Round bass", 0, 35, 42, 30),
    factory("Wire lead", 8, 60, 56, 68),
    factory("Soft pad", 16, 40, 34, 48),
    factory("Glass drone", 12, 48, 59, 36),
    factory("Low kick", 21, 46, 40, 38),
    factory("Open chord", 14, 55, 43, 70),
    factory("Tin bell", 20, 72, 66, 32),
    factory("Dust noise", 17, 45, 62, 55),
    factory("Broken terrain", 5, 62, 48, 77),
];
const fn factory(
    name: &'static str,
    model: u8,
    harmonics: u8,
    timbre: u8,
    morph: u8,
) -> (&'static str, Patch) {
    (
        name,
        Patch {
            sample_slot: 0,
            choke_group: 0,
            sample_envelope: crate::modulation::FLAT_SAMPLE_ENVELOPE,
            sample_region: crate::modulation::SampleRegion::FULL,
            shaping: Shaping::DEFAULT,
            model,
            harmonics,
            timbre,
            morph,
            transpose: 0,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Performance;

    #[test]
    fn sample_patch_transfers_and_varies_in_pitch() {
        let mut state = Performance::default();
        state.channels[0].sample_slot = 19;
        let mut patch = Patch::capture(&state.channels[0]);
        patch.vary(&mut Random(42));
        assert_ne!(patch.transpose, 0);
        patch.apply(&mut state.channels[1]);
        assert_eq!(Patch::capture(&state.channels[1]), patch);
        assert_eq!(patch.sample_slot, 19);
        FACTORY[0].1.apply(&mut state.channels[1]);
        assert_eq!(state.channels[1].sample_slot, 0);
    }

    #[test]
    fn every_factory_patch_varies_within_bounds_and_preserves_channel_state() {
        let mut sound = Performance::default();
        let ch = &mut sound.channels[1];
        ch.mute = true;
        ch.freeze = true;
        ch.rotation = 14;
        ch.mutations = 3;
        let original = *ch;
        for (_, mut patch) in FACTORY {
            let mut rng = Random(42);
            for _ in 0..64 {
                patch.vary(&mut rng);
                assert!(patch.valid());
                patch.apply(ch);
                assert_eq!(Patch::capture(ch), patch);
                let mut expected = original;
                expected.engine = patch.model;
                expected.transpose = patch.transpose;
                expected.timbre = patch.timbre;
                expected.harmonics = patch.harmonics;
                expected.morph = patch.morph;
                assert_eq!(*ch, expected);
            }
        }
    }
}
