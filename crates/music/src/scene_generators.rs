//! Per-instrument generator controls. Running clocks and random streams stay live.
use crate::{Performance, VOICES, modulation::Channel, pattern::PatternSource};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SceneGenerators {
    enabled: u8,
    pub(super) channels: [Generator; VOICES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Generator {
    source: PatternSource,
    role: Option<u8>,
    hits: Option<u8>,
    tap: u8,
    rotation: u8,
    accent: u8,
    chance: u8,
    ratchet: i8,
    freeze: bool,
    mutations: u32,
}

impl Generator {
    pub(crate) fn valid(&self) -> bool {
        self.role.is_none_or(|v| usize::from(v) < VOICES)
            && self.hits.is_none_or(|v| v <= 128)
            && self.tap <= crate::pattern::MAX_REGISTER_TAP
            && self.rotation <= 31
            && self.accent <= 100
            && self.chance <= 100
            && (-3..=3).contains(&self.ratchet)
    }

    fn capture(c: Channel) -> Self {
        Self {
            source: c.pattern_source,
            role: c.generator_role,
            hits: c.euclidean_hits,
            tap: c.register_tap,
            rotation: c.rotation,
            accent: c.accent_depth,
            chance: c.trigger_chance,
            ratchet: c.ratchet_shift,
            freeze: c.freeze,
            mutations: c.mutations,
        }
    }

    pub(crate) fn apply(self, c: &mut Channel) {
        c.pattern_source = self.source;
        c.generator_role = self.role;
        c.euclidean_hits = self.hits;
        c.register_tap = self.tap;
        c.rotation = self.rotation;
        c.accent_depth = self.accent;
        c.trigger_chance = self.chance;
        c.ratchet_shift = self.ratchet;
        c.freeze = self.freeze;
        c.mutations = self.mutations;
    }
}

impl SceneGenerators {
    pub(super) const WORDS: usize = 1 + VOICES * 2;

    pub(super) fn capture(s: &Performance) -> Self {
        Self {
            enabled: s.generator_mask,
            channels: s.channels.map(Generator::capture),
        }
    }

    pub(super) fn apply(self, s: &mut Performance) {
        s.generator_mask = self.enabled;
        for (generator, channel) in self.channels.into_iter().zip(&mut s.channels) {
            generator.apply(channel);
        }
    }

    pub(super) fn valid(&self) -> bool {
        self.channels.iter().all(Generator::valid)
    }

    pub(super) fn write(self, words: &mut [u64]) {
        words[0] = self.enabled.into();
        for (pair, c) in words[1..].chunks_exact_mut(2).zip(self.channels) {
            pair[0] = u64::from_le_bytes([
                c.source as u8,
                c.role.unwrap_or(255),
                c.hits.unwrap_or(255),
                c.tap,
                c.rotation,
                c.accent,
                c.chance,
                c.ratchet as u8,
            ]);
            pair[1] = u64::from(c.mutations) | (u64::from(c.freeze) << 32);
        }
    }

    pub(super) fn read(words: &[u64]) -> Self {
        Self {
            enabled: words[0] as u8,
            channels: std::array::from_fn(|i| {
                let [source, role, hits, tap, rotation, accent, chance, ratchet] =
                    words[1 + 2 * i].to_le_bytes();
                let flags = words[2 + 2 * i];
                Generator {
                    source: PatternSource::ALL[usize::from(source)],
                    role: (role != 255).then_some(role),
                    hits: (hits != 255).then_some(hits),
                    tap,
                    rotation,
                    accent,
                    chance,
                    ratchet: ratchet as i8,
                    freeze: flags >> 32 != 0,
                    mutations: flags as u32,
                }
            }),
        }
    }
}
