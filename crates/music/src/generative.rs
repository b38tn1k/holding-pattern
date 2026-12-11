//! Euclidean pulse distribution, scale quantization and Enigma shift registers.

pub fn euclidean(step: u64, length: u8, pulses: u8, rotation: u8) -> bool {
    if length == 0 {
        return false;
    }
    let length = u64::from(length);
    let pulses = u64::from(pulses).min(length);
    let position = (step % length + u64::from(rotation)) % length;
    position * pulses % length < pulses
}

pub const MINOR: [i16; 7] = [0, 2, 3, 5, 7, 8, 10];

pub fn quantize(note: i16, root: i16) -> i16 {
    quantize_to(note, root, &MINOR)
}

pub(crate) fn quantize_to(note: i16, root: i16, scale: &[i16]) -> i16 {
    quantize_where(note, root, |class| scale.contains(&class))
}

pub(crate) fn quantize_where(note: i16, root: i16, allowed: impl Fn(i16) -> bool) -> i16 {
    let note = i32::from(note);
    let root = i32::from(root);
    for distance in 0..=6 {
        for candidate in [note - distance, note + distance] {
            if allowed((candidate - root).rem_euclid(12) as i16) {
                return candidate.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
            }
        }
    }
    unreachable!("each supported scale includes a pitch within six semitones")
}

/// A seeded pickup with the same accent range as the live drum-fill generator.
pub(crate) fn pickup_accent(seed: u64, chance: u8, guaranteed: bool) -> Option<u8> {
    let mut draw = Random(seed);
    (guaranteed || draw.chance(chance)).then(|| 55 + (draw.next_word() % 25) as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Random(pub u64);

impl Random {
    pub fn next_word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut word = self.0;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d049bb133111eb);
        word ^ (word >> 31)
    }

    pub fn chance(&mut self, percent: u8) -> bool {
        self.next_word() % 100 < u64::from(percent)
    }
}

/// Eight-bit adaptation of Enigma's `TuringMachineState::Advance`.
/// Copyright 2018 Jason Justian (chysn), Beize Maze. MIT license in
/// docs/Ornament-Crime-Enigma-LICENSE.txt.
pub fn shift(register: u8, flip: bool) -> u8 {
    let outgoing = (register >> 7) & 1;
    let incoming = outgoing ^ u8::from(flip);
    (register << 1) | incoming
}

/// Clocked pitch history. A rest leaves the input voltage at its previous pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct AnalogRegister {
    history: [u8; 32],
    current: u8,
    head: usize,
}
impl AnalogRegister {
    pub(crate) fn valid(&self) -> bool {
        self.head < self.history.len()
            && self.current < 128
            && self.history.iter().all(|&n| n < 128)
    }

    pub fn clock(&mut self, input: u8, tap: u8, freeze: bool) -> Option<i16> {
        if !freeze {
            self.head = (self.head + self.history.len() - 1) % self.history.len();
            self.history[self.head] = self.current;
            if input != 0 {
                self.current = input;
            }
        }
        self.tap(tap).map(i16::from)
    }
    pub fn tap(&self, tap: u8) -> Option<u8> {
        let note = if tap == 0 {
            self.current
        } else {
            self.history[(self.head + usize::from(tap) - 1) % self.history.len()]
        };
        (note != 0).then_some(note)
    }
}

/// Seeded pitch selection over the sounding notes in phrase order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PitchPicker {
    rng: Random,
    position: Option<usize>,
    arp: Option<(crate::pattern::PatternSource, usize)>,
    mutation: u32,
}

impl PitchPicker {
    pub(crate) fn valid(&self) -> bool {
        self.position.is_none_or(|p| p < crate::pattern::MAX_STEPS)
            && self
                .arp
                .is_none_or(|(mode, phase)| mode.is_arpeggio() && phase < 254)
    }

    pub fn new(seed: u64) -> Self {
        Self {
            rng: Random(seed ^ 0xa251_d0c3_439b_1267),
            position: None,
            arp: None,
            mutation: 0,
        }
    }

    pub fn next(
        &mut self,
        source: crate::pattern::PatternSource,
        notes: &[u8],
        weights: &[u8],
        freeze: bool,
        mutation: u32,
    ) -> Option<i16> {
        use crate::pattern::PatternSource;
        if source.is_arpeggio() {
            return self.arpeggiate(source, notes, freeze, mutation);
        }
        self.arp = None;
        let mut pool = notes
            .iter()
            .copied()
            .zip(weights.iter().copied())
            .filter(|&(n, w)| n != 0 && (source != PatternSource::Weighted || w != 0));
        let count = pool.clone().count();
        if count == 0 {
            return None;
        }
        let current = self.position.unwrap_or(0) % count;
        let changed = mutation != self.mutation;
        let index = if freeze {
            current
        } else if source == PatternSource::Brownian {
            if changed {
                (self.rng.next_word() % count as u64) as usize
            } else if self.position.is_none() {
                0
            } else {
                // MiniArp's Brownian mode moves forward, holds or moves back around the note pool.
                match self.rng.next_word() % 4 {
                    0 | 1 => (current + 1) % count,
                    2 => current,
                    _ => (current + count - 1) % count,
                }
            }
        } else {
            if changed {
                self.rng.next_word();
            }
            let sum: u64 = pool.clone().map(|(_, w)| u64::from(w)).sum();
            let mut ticket = self.rng.next_word() % sum;
            pool.clone().position(|(_, w)| {
                if ticket < u64::from(w) {
                    true
                } else {
                    ticket -= u64::from(w);
                    false
                }
            })?
        };
        if !freeze {
            self.mutation = mutation;
        }
        self.position = Some(index);
        pool.nth(index).map(|(note, _)| i16::from(note))
    }
    fn arpeggiate(
        &mut self,
        source: crate::pattern::PatternSource,
        notes: &[u8],
        freeze: bool,
        mutation: u32,
    ) -> Option<i16> {
        use crate::pattern::PatternSource::{ArpDown, ArpPendulum};
        // One bit per MIDI pitch deduplicates and orders the pool without heap allocation.
        let mut chord = notes.iter().fold(0u128, |set, &n| set | (1u128 << n)) & !1;
        let count = chord.count_ones() as usize;
        if count == 0 {
            return None;
        }
        let period = if source == ArpPendulum {
            (2 * (count - 1)).max(1)
        } else {
            count
        };
        let phase = match self.arp {
            Some((mode, phase)) if mode == source => {
                let advance = if freeze {
                    0
                } else {
                    1 + (mutation.wrapping_sub(self.mutation) % period as u32) as usize
                };
                (phase + advance) % period
            }
            _ => 0,
        };
        if !freeze {
            self.mutation = mutation;
        }
        self.arp = Some((source, phase));
        let rank = if source == ArpDown {
            count - 1 - phase
        } else if phase >= count {
            period - phase
        } else {
            phase
        };
        for _ in 0..rank {
            chord &= chord - 1;
        }
        Some(chord.trailing_zeros() as i16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arpeggios_order_unique_pitches_hold_and_handle_live_pool_edits() {
        use crate::pattern::PatternSource::{ArpDown, ArpPendulum, ArpUp};
        let notes = [67, 0, 60, 127, 60, 67, 64];
        for (source, expected) in [
            (ArpUp, [60, 64, 67, 127, 60, 64, 67]),
            (ArpDown, [127, 67, 64, 60, 127, 67, 64]),
            (ArpPendulum, [60, 64, 67, 127, 67, 64, 60]),
        ] {
            let mut picker = PitchPicker::new(15);
            for n in expected {
                assert_eq!(picker.next(source, &notes, &[], false, 0), Some(n));
                assert_eq!(picker.next(source, &notes, &[], true, 0), Some(n));
            }
            assert_eq!(picker.next(source, &[0, 0], &[], false, 0), None);
            assert_eq!(picker.next(source, &[72, 72], &[], false, 0), Some(72));
        }
    }
    #[test]
    fn brownian_neighbors_and_weighted_pitch_shares_follow_their_controls() {
        use crate::pattern::PatternSource::{Brownian, Weighted};
        let notes = [60, 0, 62, 64, 67];
        let weights = [0, 100, 10, 30, 60];
        let mut picker = PitchPicker::new(123);
        let mut last = 0;
        let mut moves = [0; 4];
        let mut shares = [0; 3];
        let mut weighted = PitchPicker::new(123);
        for _ in 0..10_000 {
            let note = picker.next(Brownian, &notes, &weights, false, 0).unwrap();
            let position = [60, 62, 64, 67].iter().position(|n| *n == note).unwrap();
            moves[(position + 4 - last) % 4] += 1;
            last = position;
            let draw = weighted.next(Weighted, &notes, &weights, false, 0).unwrap();
            shares[[62, 64, 67].iter().position(|n| *n == draw).unwrap()] += 1;
            assert_eq!(
                weighted.next(Weighted, &notes, &weights, true, 0),
                Some(draw)
            );
        }
        assert_eq!(moves[2], 0);
        for (observed, expected) in moves
            .into_iter()
            .zip([2500, 5000, 0, 2500])
            .chain(shares.into_iter().zip([1000, 3000, 6000]))
        {
            assert!(
                i32::abs(observed - expected) < 200,
                "{observed} vs {expected}"
            );
        }
        assert_eq!(weighted.next(Weighted, &notes, &[0; 5], false, 0), None);
        let held = picker.next(Brownian, &notes, &weights, true, 0);
        assert_eq!(picker.next(Brownian, &notes, &weights, true, 1), held);
    }

    #[test]
    fn every_rotation_preserves_pulse_count() {
        for length in 1..=32 {
            for pulses in 0..=length {
                for rotation in 0..length {
                    let count = (0..u64::from(length))
                        .filter(|&step| euclidean(step, length, pulses, rotation))
                        .count();
                    assert_eq!(count, usize::from(pulses));
                }
            }
        }
    }

    #[test]
    fn quantizer_keeps_scale_notes_and_breaks_ties_downward() {
        assert_eq!(quantize(59, 60), 58);
        assert_eq!(quantize(63, 60), 63);
        assert_eq!(quantize(62, 60), 62);
    }
}
