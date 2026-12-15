//! Non-destructive phrase operations. The caller chooses the slice and retains the reference.
#[derive(Clone, Copy)]
pub enum Transform {
    Transpose(i8),
    RotateLeft,
    RotateRight,
    Reverse,
}

impl Transform {
    /// Zero denotes a rest. Authored pitches span MIDI 24 through 127.
    pub fn apply(self, notes: &mut [u8]) {
        if notes.is_empty() {
            return;
        }
        match self {
            Self::Transpose(delta) => {
                for note in notes.iter_mut().filter(|note| **note != 0) {
                    *note = (i16::from(*note) + i16::from(delta)).clamp(24, 127) as u8;
                }
            }
            Self::RotateLeft => notes.rotate_left(1),
            Self::RotateRight => notes.rotate_right(1),
            Self::Reverse => notes.reverse(),
        }
    }
}

/// Reorder the melody across occupied steps while retaining the rhythm and expression.
pub fn reorder_pitches(notes: &mut [u8], order: Transform) {
    let mut attacks = notes.iter_mut().filter(|n| **n != 0);
    match order {
        Transform::RotateRight => {
            if let Some(first) = attacks.next() {
                for next in attacks {
                    std::mem::swap(first, next);
                }
            }
        }
        Transform::RotateLeft => {
            if let Some(last) = attacks.next_back() {
                for previous in attacks.rev() {
                    std::mem::swap(last, previous);
                }
            }
        }
        Transform::Reverse => {
            while let (Some(first), Some(last)) = (attacks.next(), attacks.next_back()) {
                std::mem::swap(first, last);
            }
        }
        Transform::Transpose(_) => order.apply(notes),
    }
}

/// Apply one step ordering to pitches, expression and patch locks, including rests.
pub fn edit_step_lanes(
    state: &mut crate::Performance,
    voice: usize,
    range: std::ops::RangeInclusive<usize>,
    mut edit: impl FnMut(&mut [u8]),
) {
    let Some(notes) = state.patterns[voice].as_mut() else {
        return;
    };
    let expr = &mut state.expression[voice];
    for lane in [
        &mut notes.0,
        &mut expr.accents.0,
        &mut expr.chance.0,
        &mut expr.ratchets.0,
        &mut expr.gates.0,
        &mut expr.duration.0,
        &mut expr.timing.0,
        &mut expr.velocity.0,
        &mut expr.glide_ms.0,
    ]
    .into_iter()
    .chain(expr.locks.lanes_mut())
    {
        edit(&mut lane[range.clone()]);
    }
}

mod pitch_order;

use std::ops::RangeInclusive;

/// A compiled phrase operation receives the selected instrument, inclusive step
/// range and direction (-1 or +1). Range edits run on the control thread.
/// A transformer must leave the performance intact when it returns an error.
pub type SequenceTransformer =
    fn(&mut crate::Performance, usize, RangeInclusive<usize>, i8) -> Result<(), TransformError>;

pub struct TransformerDescriptor {
    pub tool: PhraseAdjustment,
    pub label: &'static str,
    transform: SequenceTransformer,
}

// Registration order is the panel order. Variant names retain their stable snake_case wire IDs.
macro_rules! register_transformers {
    (builtins { $( $(#[$attr:meta])* $builtin:ident => $name:literal ),+ } modules { $( $module:ident => ($label:literal, $apply:path) ),* }) => {
        #[derive(Clone, Copy, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum PhraseAdjustment { $( $(#[$attr])* $builtin, )+ $( $module, )* }

        #[derive(Clone, Copy, PartialEq)]
        enum Builtin { $( $builtin, )+ }

        impl PhraseAdjustment {
            pub const REGISTRY: &'static [TransformerDescriptor] = &[
                $( TransformerDescriptor {tool: Self::$builtin, label: $name,
                    transform: |state, voice, range, direction| {
                        Builtin::$builtin.apply(state, voice, range, direction)
                    },
                }, )+
                $( TransformerDescriptor {tool: Self::$module, label: $label, transform: $apply}, )*
            ];
            pub const ALL: [Self; Self::REGISTRY.len()] = [$(Self::$builtin,)+ $(Self::$module,)*];
        }
    };
}

register_transformers! {
    builtins {
        #[default] Semitone => "Semitone",
        Octave => "Octave",
        Accent => "Accent",
        Probability => "Chance",
        Ratchets => "Ratchets",
        Invert => "Invert",
        Spread => "Spread",
        ScaleDegree => "Degree",
        SnapToKey => "Snap to key",
        Timing => "Timing",
        Duration => "Duration",
        Velocity => "Velocity",
        Substitute => "Substitute",
        Shuffle => "Shuffle",
        Humanize => "Humanize",
        Interleave => "Interleave",
        RepeatHalf => "Repeat half",
        PingPong => "Ping-pong",
        OctaveDistribution => "Octave dist.",
        HarmonicThird => "Harmonic 3rd",
        Density => "Density",
        Swing => "Swing",
        Gate => "Gate",
        DuplicateCut => "Duplicate/cut",
        Stretch => "Stretch/halve",
        Fill => "Fill",
        Mutate => "Mutate",
        Glide => "Glide"
    }
    modules {
        PitchOrder => ("Pitch order", pitch_order::apply)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TransformError {
    MissingPhrase,
    InvalidRange,
    TooLong,
}

impl PhraseAdjustment {
    pub fn label(self) -> &'static str {
        Self::REGISTRY[self as usize].label
    }

    pub fn try_adjust(
        self,
        state: &mut crate::Performance,
        voice: usize,
        range: RangeInclusive<usize>,
        direction: i8,
    ) -> Result<(), TransformError> {
        let length = state
            .lengths
            .get(voice)
            .copied()
            .ok_or(TransformError::InvalidRange)? as usize;
        if range.is_empty()
            || length > crate::pattern::MAX_STEPS
            || *range.end() >= length
            || !matches!(direction, -1 | 1)
        {
            return Err(TransformError::InvalidRange);
        }
        if state.patterns[voice].is_none() {
            return Err(TransformError::MissingPhrase);
        }
        (Self::REGISTRY[self as usize].transform)(state, voice, range, direction)
    }

    /// Low-level editing also supports stored steps outside the playing loop.
    pub fn adjust(
        self,
        state: &mut crate::Performance,
        voice: usize,
        range: RangeInclusive<usize>,
        direction: i8,
    ) {
        if voice < crate::VOICES && !range.is_empty() && *range.end() < crate::pattern::MAX_STEPS {
            let _ = (Self::REGISTRY[self as usize].transform)(state, voice, range, direction);
        }
    }
}

impl Builtin {
    fn apply(
        self,
        state: &mut crate::Performance,
        voice: usize,
        range: RangeInclusive<usize>,
        direction: i8,
    ) -> Result<(), TransformError> {
        let length = usize::from(state.lengths[voice]);
        if direction > 0
            && matches!(self, Self::DuplicateCut | Self::Stretch)
            && length + range.end() - range.start() + 1 > crate::pattern::MAX_STEPS
        {
            return Err(TransformError::TooLong);
        }
        self.adjust(state, voice, range, direction);
        Ok(())
    }

    fn adjust(
        self,
        state: &mut crate::Performance,
        voice: usize,
        range: std::ops::RangeInclusive<usize>,
        direction: i8,
    ) {
        let Some(pattern) = state.patterns[voice].as_mut() else {
            return;
        };
        let notes = &mut pattern.0[range.clone()];
        let (lane, amount, min, max) = match self {
            Self::Semitone | Self::Octave => {
                let interval = if self == Self::Octave { 12 } else { 1 };
                Transform::Transpose(interval * direction.signum()).apply(notes);
                return;
            }
            Self::DuplicateCut => {
                let length = usize::from(state.lengths[voice]);
                let start = *range.start();
                let end = *range.end() + 1;
                if start >= end || end > length {
                    return;
                }
                let count = end - start;
                if direction > 0 {
                    let extended = length + count;
                    if extended <= crate::pattern::MAX_STEPS {
                        edit_step_lanes(state, voice, 0..=extended - 1, |lane| {
                            lane.copy_within(end..length, end + count);
                            lane.copy_within(start..end, end);
                        });
                        state.lengths[voice] = extended as u8;
                    }
                } else if count == length {
                    // A track always has at least one step. Keep its tail hidden.
                    state.lengths[voice] = 1;
                } else {
                    // Park the cut material just beyond the new end of the loop.
                    edit_step_lanes(state, voice, start..=length - 1, |lane| {
                        lane.rotate_left(count);
                    });
                    state.lengths[voice] = (length - count) as u8;
                }
                return;
            }
            Self::Stretch => {
                let start = *range.start();
                let count = notes.len();
                let end = start + count;
                let length = usize::from(state.lengths[voice]);
                if count == 0 || end > length {
                    return;
                }
                let expanding = direction > 0;
                let resized = if expanding {
                    count * 2
                } else {
                    count.div_ceil(2)
                };
                let new_length = length - count + resized;
                if resized == count || new_length > crate::pattern::MAX_STEPS {
                    return;
                }
                // Select once so pitch, expression and locks all follow the same event.
                let mut sources = [0; crate::pattern::MAX_STEPS];
                for (i, source) in sources[..resized].iter_mut().enumerate() {
                    *source = if expanding {
                        i / 2
                    } else {
                        let first = i * 2;
                        first
                            + usize::from(
                                notes[first] == 0 && first + 1 < count && notes[first + 1] != 0,
                            )
                    };
                }
                edit_step_lanes(state, voice, start..=length.max(new_length) - 1, |lane| {
                    let mut original = [0; crate::pattern::MAX_STEPS];
                    original[..count].copy_from_slice(&lane[..count]);
                    lane.copy_within(count..length - start, resized);
                    for (value, &source) in lane.iter_mut().zip(&sources[..resized]) {
                        *value = original[source];
                    }
                });
                let phrase = &mut state.patterns[voice].as_mut().unwrap().0;
                let expression = &mut state.expression[voice];
                for (offset, note) in phrase[start..start + resized].iter_mut().enumerate() {
                    let i = start + offset;
                    if expanding && offset % 2 == 1 {
                        *note = 0;
                    } else if *note != 0 {
                        let duration = &mut expression.duration.0[i];
                        if expanding && (*duration != 0 || expression.gates.0[i] != 0) {
                            *duration = (*duration).max(1).saturating_mul(2).min(128);
                        } else if !expanding {
                            *duration = duration.div_ceil(2);
                        }
                    }
                }
                state.lengths[voice] = new_length as u8;
                return;
            }
            Self::Mutate => {
                let length = usize::from(state.lengths[voice]);
                let mut seed = state.seed ^ ((voice as u64 + 1) << 40);
                let mut positions = [0; crate::pattern::MAX_STEPS];
                let mut count = 0;
                for (i, &note) in pattern.0[..length].iter().enumerate() {
                    if note != 0 && range.contains(&i) == (direction > 0) {
                        positions[count] = i;
                        count += 1;
                        seed = (seed ^ ((i as u64) << 8) ^ u64::from(note))
                            .wrapping_mul(0x100000001b3);
                    }
                }
                // Sample unique attacks. Incorporating their pitches gives another
                // variation on a second press and the same take after an undo.
                let mut draw = crate::generative::Random(seed);
                for i in 0..count.div_ceil(4) {
                    let partner = i + (draw.next_word() % (count - i) as u64) as usize;
                    positions.swap(i, partner);
                    let pitch = &mut pattern.0[positions[i]];
                    let intervals = [-12, -7, -5, -2, 2, 5, 7, 12];
                    let interval = intervals[(draw.next_word() % 8) as usize];
                    let original = i16::from(*pitch);
                    let shifted = original + interval;
                    *pitch = if (24..=127).contains(&shifted) {
                        shifted
                    } else {
                        original - interval
                    } as u8;
                }
                return;
            }
            Self::Fill => {
                let Some(last_rest) = notes.iter().rposition(|&note| note == 0) else {
                    return;
                };
                let start = *range.start();
                let length = usize::from(state.lengths[voice]);
                if *range.end() >= length {
                    return;
                }
                let phrase = &mut pattern.0;
                let mut pitch = phrase[..start]
                    .iter()
                    .rev()
                    .chain(phrase[start..length].iter().rev())
                    .copied()
                    .find(|&n| n != 0)
                    .unwrap_or(crate::arrangement::ROOTS[voice] as u8);
                let accents = &mut state.expression[voice].accents.0;
                let seed = state.seed
                    ^ ((voice as u64 + 1) << 40)
                    ^ ((start as u64) << 16)
                    ^ ((*range.end() as u64) << 8);
                let chance = if direction > 0 { 75 } else { 25 };
                for (offset, note) in phrase[range].iter_mut().enumerate() {
                    if *note != 0 {
                        pitch = *note;
                    } else if let Some(accent) = crate::generative::pickup_accent(
                        seed ^ offset as u64,
                        chance,
                        offset == last_rest,
                    ) {
                        *note = pitch;
                        accents[start + offset] = accent;
                    }
                }
                return;
            }
            Self::Density => {
                // Treat the selection as a loop. Use distance to the nearest other
                // attack to fill the widest gap or thin the most crowded pair.
                let len = notes.len();
                let adding = direction > 0;
                let candidates = notes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| (**n == 0) == adding);
                let chosen = candidates
                    .map(|(i, _)| {
                        let distance = notes
                            .iter()
                            .enumerate()
                            .filter(|(j, n)| *j != i && **n != 0)
                            .map(|(j, _)| i.abs_diff(j).min(len - i.abs_diff(j)))
                            .min()
                            .unwrap_or(len);
                        // Preserve the earliest attack on ties when thinning.
                        let priority = if adding {
                            (distance, len - i)
                        } else {
                            (len - distance, i)
                        };
                        (priority, i)
                    })
                    .max();
                if let Some((_, i)) = chosen {
                    notes[i] = if adding {
                        (1..=len)
                            .map(|d| notes[(i + len - d) % len])
                            .find(|&n| n != 0)
                            .unwrap_or(60)
                    } else {
                        0
                    };
                }
                return;
            }
            Self::OctaveDistribution => {
                for note in notes.iter_mut().filter(|n| **n != 0).skip(1).step_by(2) {
                    let shifted = i16::from(*note) + 12 * i16::from(direction.signum());
                    if (24..=127).contains(&shifted) {
                        *note = shifted as u8;
                    }
                }
                return;
            }
            Self::Shuffle | Self::Humanize => {
                // The same selection and project seed reproduce the edit after reload.
                let selection =
                    ((voice as u64) << 16) | ((*range.start() as u64) << 8) | *range.end() as u64;
                let mut rng = crate::generative::Random(state.seed ^ selection);
                if self == Self::Humanize {
                    let timing = &mut state.expression[voice].timing.0[range];
                    for (note, value) in notes.iter().zip(timing) {
                        let jitter = (rng.next_word() % 7) as i16 - 3;
                        if *note != 0 {
                            *value = (i16::from(*value) + jitter * i16::from(direction.signum()))
                                .clamp(0, 24) as u8;
                        }
                    }
                    return;
                }
                // Sattolo's shuffle moves every selected step in one cycle. Replaying the
                // swaps backwards gives the inverse, independently of subsequent note edits.
                let len = notes.len();
                let mut partners = [0; crate::pattern::MAX_STEPS];
                for i in (1..len).rev() {
                    partners[i] = (rng.next_word() % i as u64) as usize;
                }
                edit_step_lanes(state, voice, range, |lane| {
                    for n in 1..len {
                        let i = if direction > 0 { len - n } else { n };
                        lane.swap(i, partners[i]);
                    }
                });
                return;
            }
            Self::Interleave | Self::RepeatHalf | Self::PingPong => {
                let len = notes.len();
                let half = len.div_ceil(2);
                let mut order = [0; crate::pattern::MAX_STEPS];
                for (i, from) in order[..len].iter_mut().enumerate() {
                    *from = match self {
                        Self::Interleave if direction > 0 => i / 2 + (i % 2) * half,
                        Self::Interleave if i < half => i * 2,
                        Self::Interleave => (i - half) * 2 + 1,
                        Self::RepeatHalf if direction > 0 => i % half,
                        Self::RepeatHalf if i < len - half => i + half,
                        Self::PingPong
                            if (direction > 0 && i >= half)
                                || (direction < 0 && i < len - half) =>
                        {
                            len - 1 - i
                        }
                        _ => i,
                    };
                }
                edit_step_lanes(state, voice, range, |lane| {
                    let mut original = [0; crate::pattern::MAX_STEPS];
                    original[..len].copy_from_slice(lane);
                    for (value, &from) in lane.iter_mut().zip(&order) {
                        *value = original[from];
                    }
                });
                return;
            }
            Self::Substitute => {
                let mut pitches: Vec<u8> = notes.iter().copied().filter(|&n| n != 0).collect();
                pitches.sort_unstable();
                pitches.dedup();
                for note in notes.iter_mut().filter(|n| **n != 0) {
                    let position = pitches.partition_point(|n| n < note) as isize;
                    let next = (position + isize::from(direction.signum()))
                        .rem_euclid(pitches.len() as isize);
                    *note = pitches[next as usize];
                }
                return;
            }
            Self::Invert | Self::Spread => {
                let mut pitched = notes.iter_mut().filter(|n| **n != 0);
                let Some(first) = pitched.next() else { return };
                let anchor = i16::from(*first);
                for note in pitched {
                    let interval = i16::from(*note) - anchor;
                    let changed = match self {
                        Self::Invert => -interval,
                        Self::Spread if direction > 0 => interval * 2,
                        _ => (interval + interval.signum()) / 2,
                    };
                    *note = (anchor + changed).clamp(24, 127) as u8;
                }
                return;
            }
            Self::ScaleDegree | Self::SnapToKey | Self::HarmonicThird => {
                let channel = state.channels[voice];
                use crate::harmony::PitchMode;
                let mut key = if channel.pitch_mode == PitchMode::Local {
                    channel.key
                } else {
                    state.key
                };
                let live_key = matches!(channel.pitch_mode, PitchMode::Local | PitchMode::Global);
                // The sequencer adds the root at playback in these two modes.
                if live_key {
                    key.root = 0;
                }
                let member = |n: i16| key.pitch(n - i16::from(key.root)) == n;
                let direction = i16::from(direction.signum());
                for note in notes.iter_mut().filter(|n| **n != 0) {
                    let original = i16::from(*note);
                    let origin = if live_key && self != Self::SnapToKey {
                        key.pitch(original)
                    } else {
                        original
                    };
                    let first = i16::from(self != Self::SnapToKey);
                    let third = self == Self::HarmonicThird;
                    if let Some(next) = (first..=if third { 24 } else { 12 })
                        .map(|offset| origin + direction * offset)
                        .filter(|&n| (24..=127).contains(&n) && member(n))
                        .nth(usize::from(third))
                    {
                        *note = next as u8;
                    }
                }
                return;
            }
            Self::Swing => {
                let timing = &mut state.expression[voice].timing.0[range];
                for (note, offset) in notes.iter().zip(timing).skip(1).step_by(2) {
                    if *note != 0 {
                        *offset =
                            (i16::from(*offset) + i16::from(direction.signum())).clamp(0, 24) as u8;
                    }
                }
                return;
            }
            Self::Glide => (&mut state.expression[voice].glide_ms.0, 25, 0, 250),
            Self::Gate => (&mut state.expression[voice].gates.0, 10, 0, 100),
            Self::Timing => (&mut state.expression[voice].timing.0, 1, 0, 24),
            Self::Duration => (&mut state.expression[voice].duration.0, 1, 0, 128),
            Self::Velocity => (
                &mut state.expression[voice].velocity.0,
                10,
                0,
                i16::from(crate::pattern::AUTO_VELOCITY),
            ),
            Self::Accent => (&mut state.expression[voice].accents.0, 10, 0, 100),
            Self::Probability => (&mut state.expression[voice].chance.0, 10, 0, 100),
            Self::Ratchets => (&mut state.expression[voice].ratchets.0, 1, 1, 4),
        };
        for (value, note) in lane[range].iter_mut().zip(notes) {
            if *note != 0 {
                *value = (i16::from(*value) + amount * i16::from(direction.signum()))
                    .clamp(min, max) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registered_modules_share_range_validation_and_stable_selection() {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        for (&tool, entry) in PhraseAdjustment::ALL.iter().zip(PhraseAdjustment::REGISTRY) {
            assert_eq!(entry.tool, tool);
            let id = serde_json::to_string(&tool).unwrap();
            assert!(ids.insert(id.clone()));
            assert_eq!(serde_json::from_str::<PhraseAdjustment>(&id).unwrap(), tool);
            assert!(!entry.label.is_empty());
        }
        let mut state = crate::Performance::default();
        let voice = 7;
        state.patterns[voice] = None;
        let tool: PhraseAdjustment = serde_json::from_str(r#""pitch_order""#).unwrap();
        assert_eq!(
            tool.try_adjust(&mut state, voice, 0..=3, 1),
            Err(TransformError::MissingPhrase)
        );
        let mut notes = [0; 16];
        notes[..4].copy_from_slice(&[42, 0, 50, 60]);
        state.patterns[voice] = Some(notes.into());
        state.lengths[voice] = 4;
        let original = state;
        for (lane, end, direction) in [(voice, 4, 1), (voice + 1, 3, 1), (voice, 3, 0)] {
            assert_eq!(
                tool.try_adjust(&mut state, lane, 0..=end, direction),
                Err(TransformError::InvalidRange)
            );
        }
        assert_eq!(state, original);
        tool.try_adjust(&mut state, voice, 0..=3, 1).unwrap();
        assert_eq!(&state.patterns[voice].unwrap().0[..4], &[60, 0, 42, 50]);
        tool.try_adjust(&mut state, voice, 0..=3, -1).unwrap();
        assert_eq!(state, original);
    }

    #[test]
    fn pitch_order_preserves_rests_at_both_loop_limits() {
        for len in [1, 2, 3, 127, 128] {
            let original: Vec<_> = (0..len)
                .map(|i| if i % 3 == 1 { 24 + (i % 100) as u8 } else { 0 })
                .collect();
            for order in [
                Transform::RotateLeft,
                Transform::RotateRight,
                Transform::Reverse,
            ] {
                let mut expected: Vec<_> = original.iter().copied().filter(|n| *n != 0).collect();
                order.apply(&mut expected);
                let mut actual = original.clone();
                reorder_pitches(&mut actual, order);
                assert_eq!(
                    actual
                        .iter()
                        .copied()
                        .filter(|n| *n != 0)
                        .collect::<Vec<_>>(),
                    expected
                );
                assert!(
                    original
                        .iter()
                        .zip(actual)
                        .all(|(a, b)| (*a == 0) == (b == 0))
                );
            }
        }
    }

    #[test]
    fn mutation_can_protect_either_side_of_the_range_and_replay_a_take() {
        let mut original = crate::Performance::default();
        original.lengths[7] = 15;
        original.patterns[7] = Some(
            [
                24, 127, 0, 64, 60, 72, 0, 55, 24, 127, 65, 67, 0, 99, 100, 56,
            ]
            .into(),
        );
        let range = 3..=10;
        let mutate = |mut state, dir| {
            PhraseAdjustment::Mutate.adjust(&mut state, 7, range.clone(), dir);
            state
        };
        for direction in [-1, 1] {
            let edited = mutate(original, direction);
            assert_eq!(edited, mutate(original, direction));
            assert_ne!(edited, mutate(edited, direction));
            let mut expected = original;
            let mut count = 0usize;
            let mut changed = 0;
            for (i, &pitch) in original.patterns[7].unwrap().0[..15].iter().enumerate() {
                if pitch != 0 && range.contains(&i) == (direction > 0) {
                    count += 1;
                    let new_pitch = edited.patterns[7].unwrap().0[i];
                    if new_pitch != pitch {
                        assert!((24..=127).contains(&new_pitch));
                        assert!([2, 5, 7, 12].contains(&pitch.abs_diff(new_pitch)));
                        expected.patterns[7].as_mut().unwrap().0[i] = new_pitch;
                        changed += 1;
                    }
                }
            }
            assert_eq!(changed, count.div_ceil(4));
            assert_eq!(expected, edited);
        }
        let mut all_protected = original;
        PhraseAdjustment::Mutate.adjust(&mut all_protected, 7, 0..=14, -1);
        assert_eq!(all_protected, original);
    }

    #[test]
    fn seeded_fill_keeps_written_notes_and_only_adds_pickups_to_selected_rests() {
        let mut original = crate::Performance::default();
        original.patterns[7] = Some(Default::default());
        let phrase = &mut original.patterns[7].as_mut().unwrap().0;
        phrase[4] = 72;
        phrase[14] = 55;
        original.expression[7].ratchets.0[12] = 3;
        let edit = |direction| {
            let mut state = original;
            PhraseAdjustment::Fill.adjust(&mut state, 7, 0..=12, direction);
            state
        };
        let busy = edit(1);
        let sparse = edit(-1);
        assert_eq!(busy, edit(1));
        let mut expected = original;
        for i in 0..=12 {
            let note = busy.patterns[7].unwrap().0[i];
            if sparse.patterns[7].unwrap().0[i] != 0 {
                assert_eq!(note, sparse.patterns[7].unwrap().0[i]);
                assert_eq!(
                    busy.expression[7].accents.0[i],
                    sparse.expression[7].accents.0[i]
                );
            }
            if note != 0 && i != 4 {
                assert_eq!(note, if i < 4 { 55 } else { 72 });
                expected.patterns[7].as_mut().unwrap().0[i] = note;
                let accent = busy.expression[7].accents.0[i];
                assert!((55..=79).contains(&accent));
                expected.expression[7].accents.0[i] = accent;
            }
        }
        assert_eq!(busy, expected);
        assert_eq!(sparse.patterns[7].unwrap().0[12], 72);
        let mut silent = crate::Performance::default();
        silent.patterns[0] = Some(Default::default());
        PhraseAdjustment::Fill.adjust(&mut silent, 0, 8..=8, -1);
        assert_eq!(silent.patterns[0].unwrap().0[8], 36);
    }

    #[test]
    fn stretch_and_halve_move_attacks_and_scale_timed_gates() {
        let mut state = crate::Performance::default();
        let voice = 7;
        state.lengths[voice] = 7;
        state.patterns[voice] = Some([50, 0, 62, 63, 64, 65, 66, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        state.expression[voice].gates.0[2] = 75;
        state.expression[voice].duration.0[3] = 99;
        state.expression[voice].locks.timbre.0[2] = 55;
        let original = state;
        let tool = PhraseAdjustment::Stretch;
        tool.adjust(&mut state, voice, 1..=5, 1);
        assert_eq!(state.lengths[voice], 12);
        assert_eq!(
            &state.patterns[voice].unwrap().0[..12],
            &[50, 0, 0, 62, 0, 63, 0, 64, 0, 65, 0, 66]
        );
        assert_eq!(state.expression[voice].duration.0[3], 2);
        assert_eq!(state.expression[voice].duration.0[5], 128);
        assert_eq!(state.expression[voice].duration.0[7], 0);
        state = original;
        tool.adjust(&mut state, voice, 1..=5, -1);
        assert_eq!(state.lengths[voice], 5);
        assert_eq!(
            &state.patterns[voice].unwrap().0[..5],
            &[50, 62, 63, 65, 66]
        );
        assert_eq!(state.expression[voice].locks.timbre.0[1], 55);
        assert_eq!(state.expression[voice].duration.0[2], 50);
        state.lengths[voice] = 128;
        let full = state;
        tool.adjust(&mut state, voice, 0..=0, 1);
        assert_eq!(state, full);
        tool.adjust(&mut state, voice, 127..=127, -1);
        assert_eq!(state, full);
    }

    #[test]
    fn duplicate_and_cut_boundaries_preserve_the_complete_step() {
        let voice = 7;
        let tool = PhraseAdjustment::DuplicateCut;
        let mut state = crate::Performance::default();
        state.patterns[voice] = Some(Default::default());
        let notes = &mut state.patterns[voice].as_mut().unwrap().0;
        notes[125..].copy_from_slice(&[72, 0, 81]);
        state.expression[voice].timing.0[126] = 15;
        state.lengths[voice] = 127;
        tool.adjust(&mut state, voice, 126..=126, 1);
        assert_eq!(state.lengths[voice], 128);
        assert_eq!(state.expression[voice].timing.0[127], 15);
        assert_eq!(state.patterns[voice].unwrap().0[127], 0);
        let full = state;
        tool.adjust(&mut state, voice, 0..=127, 1);
        assert_eq!(state, full);
        tool.adjust(&mut state, voice, 0..=127, -1);
        assert_eq!(state.lengths[voice], 1);
        state.lengths[voice] = 128;
        assert_eq!(state, full);
        tool.adjust(&mut state, voice, 125..=125, -1);
        assert_eq!(state.lengths[voice], 127);
        assert_eq!(&state.patterns[voice].unwrap().0[125..], &[0, 0, 72]);
        assert_eq!(&state.expression[voice].timing.0[125..], &[15, 15, 12]);
    }

    #[test]
    fn swing_and_gate_edit_only_the_selected_attacks() {
        let mut state = crate::Performance::default();
        state.patterns[7] = Some([60, 62, 64, 65, 0, 67, 69, 71, 72, 0, 0, 0, 0, 0, 0, 0].into());
        state.expression[7].timing.0[6] = 24;
        state.expression[7].gates.0[1] = 97;
        let mut expected = state;
        PhraseAdjustment::Swing.adjust(&mut state, 7, 1..=7, 1);
        expected.expression[7].timing.0[2] += 1;
        assert_eq!(state, expected);
        PhraseAdjustment::Gate.adjust(&mut state, 7, 1..=7, 1);
        for i in [1, 2, 3, 5, 6, 7] {
            expected.expression[7].gates.0[i] = if i == 1 { 100 } else { 10 };
        }
        assert_eq!(state, expected);
        PhraseAdjustment::Gate.adjust(&mut state, 7, 1..=7, -1);
        assert_eq!(&state.expression[7].gates.0[1..=7], &[90, 0, 0, 0, 0, 0, 0]);
        PhraseAdjustment::Swing.adjust(&mut state, 7, 6..=6, -1);
        assert_eq!(state.expression[7].timing, expected.expression[7].timing);
    }

    #[test]
    fn density_fills_gaps_and_thins_clusters_within_the_selected_loop() {
        let mut state = crate::Performance::default();
        state.patterns[2] = Some([75, 0, 0, 0, 0, 0, 0, 0, 0, 82, 0, 0, 0, 0, 0, 0].into());
        let mut expected = state;
        for (dir, index, pitch) in [
            (1, 1, 60),
            (1, 5, 60),
            (1, 3, 60),
            (-1, 5, 0),
            (-1, 3, 0),
            (-1, 1, 0),
            (-1, 1, 0),
        ] {
            PhraseAdjustment::Density.adjust(&mut state, 2, 1..=8, dir);
            expected.patterns[2].as_mut().unwrap().0[index] = pitch;
            assert_eq!(state, expected);
        }
        state.patterns[2].as_mut().unwrap().0[7] = 78;
        PhraseAdjustment::Density.adjust(&mut state, 2, 1..=8, 1);
        assert_eq!(state.patterns[2].unwrap().0[3], 78);
        for _ in 0..9 {
            PhraseAdjustment::Density.adjust(&mut state, 2, 1..=8, 1);
        }
        assert_eq!(
            &state.patterns[2].unwrap().0[..10],
            &[75, 78, 78, 78, 78, 78, 78, 78, 78, 82]
        );
    }

    #[test]
    fn seeded_shuffle_reverses_every_length_and_humanization_respects_rests_and_limits() {
        use PhraseAdjustment::{Humanize, Shuffle};
        let mut original = crate::Performance::default();
        original.patterns[2] = Some(Default::default());
        for (i, note) in original.patterns[2]
            .as_mut()
            .unwrap()
            .0
            .iter_mut()
            .enumerate()
        {
            *note = if i % 7 == 0 { 0 } else { 48 + (i % 24) as u8 };
            original.expression[2].velocity.0[i] = i as u8;
        }
        for len in 1..=128 {
            let range = (128 - len)..=127;
            let mut edited = original;
            Shuffle.adjust(&mut edited, 2, range.clone(), 1);
            if len > 1 {
                for i in range.clone() {
                    assert_ne!(edited.expression[2].velocity.0[i], i as u8);
                }
            }
            Shuffle.adjust(&mut edited, 2, range, -1);
            assert_eq!(edited, original);
        }
        let mut edited = original;
        Humanize.adjust(&mut edited, 2, 3..=100, 1);
        assert_ne!(edited, original);
        for i in 0..128 {
            let offset = edited.expression[2].timing.pulses(i);
            assert!(offset.abs() <= 3);
            if !(3..=100).contains(&i) || i % 7 == 0 {
                assert_eq!(offset, 0);
            }
        }
        Humanize.adjust(&mut edited, 2, 3..=100, -1);
        assert_eq!(edited, original);
        for _ in 0..16 {
            Humanize.adjust(&mut edited, 2, 3..=100, 1);
        }
        assert!(edited.expression[2].valid());
        assert!(edited.expression[2].timing.0.contains(&0));
        assert!(edited.expression[2].timing.0.contains(&24));
    }

    #[test]
    fn structural_edits_move_complete_steps_inside_the_selected_range() {
        use PhraseAdjustment::{Interleave, PingPong, RepeatHalf};
        let mut original = crate::Performance::default();
        original.patterns[7] = Some(Default::default());
        edit_step_lanes(&mut original, 7, 0..=127, |lane| {
            for (i, step) in lane.iter_mut().enumerate() {
                *step = i as u8;
            }
        });
        original.patterns[7].as_mut().unwrap().0[122] = 0;
        for (tool, direction, order) in [
            (Interleave, 1, [0, 3, 1, 4, 2]),
            (Interleave, -1, [0, 2, 4, 1, 3]),
            (RepeatHalf, 1, [0, 1, 2, 0, 1]),
            (RepeatHalf, -1, [3, 4, 2, 3, 4]),
            (PingPong, 1, [0, 1, 2, 1, 0]),
            (PingPong, -1, [4, 3, 2, 3, 4]),
        ] {
            let mut edited = original;
            tool.adjust(&mut edited, 7, 121..=125, direction);
            let mut expected = original;
            edit_step_lanes(&mut expected, 7, 121..=125, |lane| {
                let src: [u8; 5] = lane.try_into().unwrap();
                lane.copy_from_slice(&order.map(|i| src[i]));
            });
            assert_eq!(edited, expected);
        }
        for len in 1..=128 {
            let mut edited = original;
            Interleave.adjust(&mut edited, 7, 0..=len - 1, 1);
            Interleave.adjust(&mut edited, 7, 0..=len - 1, -1);
            assert_eq!(edited, original);
        }
    }

    #[test]
    fn pitch_tools_keep_anchor_rests_and_unselected_notes() {
        let mut state = crate::Performance {
            patterns: std::array::from_fn(|i| {
                (i == 2).then(|| [59, 0, 48, 45, 55, 72, 61, 0, 0, 0, 0, 0, 0, 0, 0, 0].into())
            }),
            ..Default::default()
        };
        let original = state;
        for (op, direction, expected) in [
            (PhraseAdjustment::Substitute, 1, [59, 0, 55, 48, 72, 45, 61]),
            (
                PhraseAdjustment::Substitute,
                -1,
                [59, 0, 45, 72, 48, 55, 61],
            ),
            (
                PhraseAdjustment::OctaveDistribution,
                1,
                [59, 0, 48, 57, 55, 84, 61],
            ),
            (
                PhraseAdjustment::OctaveDistribution,
                -1,
                [59, 0, 48, 33, 55, 60, 61],
            ),
            (PhraseAdjustment::Invert, 1, [59, 0, 48, 51, 41, 24, 61]),
            (PhraseAdjustment::Spread, 1, [59, 0, 48, 42, 62, 96, 61]),
            (PhraseAdjustment::Spread, -1, [59, 0, 48, 46, 52, 60, 61]),
        ] {
            state = original;
            op.adjust(&mut state, 2, 1..=5, direction);
            assert_eq!(state.patterns[2].unwrap().0[..7], expected);
        }
    }

    #[test]
    fn scale_edits_follow_the_heard_key_for_absolute_and_relative_notes() {
        let mut state = crate::Performance::default();
        let channel = &mut state.channels[2];
        channel.pitch_mode = crate::harmony::PitchMode::Local;
        channel.key = crate::harmony::Key {
            root: 2,
            scale: crate::harmony::Scale::Custom,
            custom: crate::harmony::PitchClasses::ROOT,
        };
        state.patterns[2] = Some([24, 26, 27, 0, 72, 36, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        PhraseAdjustment::SnapToKey.adjust(&mut state, 2, 0..=4, 1);
        assert_eq!(state.patterns[2].unwrap().0[..6], [24, 36, 36, 0, 72, 36]);
        PhraseAdjustment::ScaleDegree.adjust(&mut state, 2, 0..=4, -1);
        assert_eq!(state.patterns[2].unwrap().0[..6], [24, 24, 24, 0, 60, 36]);
        let previous = state;
        PhraseAdjustment::HarmonicThird.adjust(&mut state, 2, 0..=4, 1);
        assert_eq!(state.patterns[2].unwrap().0[..6], [48, 48, 48, 0, 84, 36]);
        PhraseAdjustment::HarmonicThird.adjust(&mut state, 2, 0..=4, -1);
        assert_eq!(state, previous);
        state.key = state.channels[2].key;
        state.channels[2].pitch_mode = crate::harmony::PitchMode::Auto;
        PhraseAdjustment::SnapToKey.adjust(&mut state, 2, 0..=4, 1);
        assert_eq!(state.patterns[2].unwrap().0[..6], [26, 26, 26, 0, 62, 36]);
    }

    #[test]
    fn transforms_respect_rests_limits_and_slice_boundaries() {
        let mut notes = [60, 24, 0, 127, 48];
        Transform::Transpose(-1).apply(&mut notes[1..4]);
        assert_eq!(notes, [60, 24, 0, 126, 48]);
        Transform::Transpose(12).apply(&mut notes[1..4]);
        Transform::Reverse.apply(&mut notes[1..4]);
        assert_eq!(notes, [60, 127, 0, 36, 48]);
        Transform::RotateLeft.apply(&mut []);
    }
}
