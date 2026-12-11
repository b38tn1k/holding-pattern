//! Reversible live morphing between instrument phrases and generator settings.
use crate::{generative::Random, pattern::InstrumentPhrase};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strategy {
    #[default]
    Substitution,
    Pitch,
    Rhythm,
    Structural,
    Probabilistic,
    Generator,
    Composite,
}
impl Strategy {
    pub fn next(self) -> Self {
        match self {
            Self::Substitution => Self::Pitch,
            Self::Pitch => Self::Rhythm,
            Self::Rhythm => Self::Structural,
            Self::Structural => Self::Probabilistic,
            Self::Probabilistic => Self::Generator,
            Self::Generator => Self::Composite,
            Self::Composite => Self::Substitution,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Substitution => "Substitution",
            Self::Pitch => "Scale pitch",
            Self::Rhythm => "Rhythm",
            Self::Structural => "Structure",
            Self::Probabilistic => "Probability",
            Self::Generator => "Generator",
            Self::Composite => "Composite",
        }
    }
}

pub fn phrase_key(state: &crate::Performance, voice: usize) -> crate::harmony::Key {
    use crate::harmony::PitchMode;
    let channel = state.channels[voice];
    let mut key = if channel.pitch_mode == PitchMode::Local {
        channel.key
    } else {
        state.key
    };
    // Written Global and Local modes add the root on playback.
    if matches!(channel.pitch_mode, PitchMode::Global | PitchMode::Local) {
        key.root = 0;
    }
    key
}

/// Track-specific defaults used to resolve Auto rhythm and division during a morph.
pub struct Context {
    key: crate::harmony::Key,
    voice: usize,
    role: usize,
}
impl Context {
    pub fn for_track(state: &crate::Performance, voice: usize) -> Self {
        Self {
            key: phrase_key(state, voice),
            voice,
            role: state.channels[voice].role(voice),
        }
    }
}
/// Standalone note morphs use the supplied key. The default track for Auto is bass.
impl From<crate::harmony::Key> for Context {
    fn from(key: crate::harmony::Key) -> Self {
        Self {
            key,
            voice: 2,
            role: 2,
        }
    }
}

pub fn authored_pair(a: &InstrumentPhrase, b: &InstrumentPhrase) -> bool {
    [a, b].iter().all(|p| !p.use_generator && p.notes.is_some())
}

/// Build a preview from both original phrases. Nothing advances the transport or its RNG.
/// Repeat shorter phrases on their own grid as the output length changes.
pub fn preview(
    a: &InstrumentPhrase,
    b: &InstrumentPhrase,
    amount: u8,
    seed: u64,
    strategy: Strategy,
    context: impl Into<Context>,
) -> Option<InstrumentPhrase> {
    let generators = matches!(strategy, Strategy::Generator | Strategy::Composite);
    let authored = authored_pair(a, b);
    if !authored && strategy != Strategy::Generator {
        return None;
    }
    if amount == 0 {
        return Some(*a);
    }
    if amount >= 100 {
        return Some(*b);
    }

    let amount = usize::from(amount);
    let blend = |x: u8, y: u8| {
        ((usize::from(x) * (100 - amount) + usize::from(y) * amount + 50) / 100) as u8
    };
    let mut out = if amount < 50 { *a } else { *b };
    out.length = blend(a.length, b.length);
    out.phase_offset = blend(a.phase_offset, b.phase_offset);
    out.rotation = blend(a.rotation, b.rotation);
    let context = context.into();
    let key = context.key;
    if generators {
        use crate::sequencing::TrackRate;
        let hits = |p: &InstrumentPhrase| {
            p.euclidean_hits
                .unwrap_or(crate::arrangement::DEFAULT_HITS[context.role])
                .min(p.length)
        };
        if a.euclidean_hits.is_some() || b.euclidean_hits.is_some() {
            out.euclidean_hits = Some(blend(hits(a), hits(b)).min(out.length));
        }
        out.accent_depth = blend(a.accent_depth, b.accent_depth);
        out.ratchet_shift =
            blend((a.ratchet_shift + 3) as u8, (b.ratchet_shift + 3) as u8) as i8 - 3;
        out.trigger_chance = blend(a.trigger_chance, b.trigger_chance);
        out.register_tap = blend(a.register_tap, b.register_tap);
        let pulses = |p: &InstrumentPhrase| {
            p.rate
                .pulses(context.voice, p.notes.is_some() && !p.use_generator)
        };
        if a.rate != b.rate || pulses(a) != pulses(b) {
            let desired = u64::from(blend(pulses(a) as u8, pulses(b) as u8));
            out.rate = TrackRate::ALL
                .into_iter()
                .filter(|r| !r.is_auto())
                .min_by_key(|r| r.pulses(context.voice, false).abs_diff(desired))
                .unwrap();
        }
        if strategy == Strategy::Generator {
            return Some(out);
        }
    }
    let (a_notes, b_notes) = (a.notes.as_ref()?, b.notes.as_ref()?);
    let structural = matches!(strategy, Strategy::Structural | Strategy::Composite);
    let length = usize::from(out.length);
    let mut selected = [false; crate::pattern::MAX_STEPS];
    if structural {
        // Keep the beginning of A and bring B in from the end of the phrase.
        let tail = (length * amount + 50) / 100;
        selected[length - tail..length].fill(true);
    } else if strategy == Strategy::Probabilistic {
        let mut random = Random(seed);
        for target in &mut selected[..length] {
            *target = random.chance(amount as u8);
        }
    } else {
        // Give each position a stable rank over the longer endpoint. An event that
        // has switched to B stays on B as the performer increases the amount.
        let span = usize::from(a.length.max(b.length));
        let mut order: [usize; crate::pattern::MAX_STEPS] = std::array::from_fn(|i| i);
        let mut random = Random(seed);
        for i in (1..span).rev() {
            let j = (random.next_word() % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        for &i in &order[..(span * amount + 50) / 100] {
            selected[i] = true;
        }
    }
    let notes = out.notes.as_mut()?;
    let mut locks = out.locks.lanes_mut();
    let (al, bl) = (a.locks.lanes(), b.locks.lanes());
    for (step, &use_b) in selected[..usize::from(out.length)].iter().enumerate() {
        let (source, pitches, source_locks) = if use_b {
            (b, b_notes, &bl)
        } else {
            (a, a_notes, &al)
        };
        let source_index = |n: u8| {
            if structural {
                step * (usize::from(n) - 1) / length.saturating_sub(1).max(1)
            } else {
                step % usize::from(n)
            }
        };
        let i = source_index(source.length);
        let (ai, bi) = (source_index(a.length), source_index(b.length));
        let x = a_notes.0[ai];
        let y = b_notes.0[bi];
        notes.0[step] = match strategy {
            Strategy::Pitch | Strategy::Composite if x != 0 && y != 0 => {
                let pitch = key.pitch(i16::from(blend(x, y)) - i16::from(key.root));
                // Keep the pitch class playable even at the editor's limits.
                (if pitch < 24 {
                    pitch + 12
                } else if pitch > 127 {
                    pitch - 12
                } else {
                    pitch
                }) as u8
            }
            Strategy::Rhythm if use_b && y != 0 && x != 0 => x,
            _ => pitches.0[i],
        };
        out.accents.0[step] = source.accents.0[i];
        out.chance.0[step] = source.chance.0[i];
        out.ratchets.0[step] = source.ratchets.0[i];
        out.gates.0[step] = source.gates.0[i];
        out.duration.0[step] = source.duration.0[i];
        out.timing.0[step] = source.timing.0[i];
        out.glide_ms.0[step] = source.glide_ms.0[i];
        out.velocity.0[step] = source.velocity.0[i];
        if strategy == Strategy::Composite {
            out.accents.0[step] = blend(a.accents.0[ai], b.accents.0[bi]);
            out.chance.0[step] = blend(a.chance.0[ai], b.chance.0[bi]);
            out.timing.0[step] = blend(a.timing.0[ai], b.timing.0[bi]);
            out.ratchets.0[step] = blend(a.ratchets.0[ai], b.ratchets.0[bi]);
        }
        for (dst, src) in locks.iter_mut().zip(source_locks) {
            dst[step] = src[i];
        }
    }
    Some(out)
}

/// Panel-selected time for a transition or a complete triangle LFO cycle.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SweepTime {
    #[default]
    Manual,
    Beats(u8),
    Bars(u8),
    Seconds(u8),
    LfoBeats(u8),
    Scenes,
    Routed,
}

impl SweepTime {
    pub const OPTIONS: [Self; 19] = [
        Self::Manual,
        Self::Beats(1),
        Self::Beats(2),
        Self::Beats(4),
        Self::Beats(8),
        Self::Bars(1),
        Self::Bars(2),
        Self::Bars(4),
        Self::Bars(8),
        Self::Seconds(1),
        Self::Seconds(2),
        Self::Seconds(4),
        Self::Seconds(8),
        Self::Scenes,
        Self::Routed,
        Self::LfoBeats(1),
        Self::LfoBeats(2),
        Self::LfoBeats(4),
        Self::LfoBeats(8),
    ];
    pub fn label(self) -> String {
        match self {
            Self::Manual => "Manual".into(),
            Self::Scenes => "Scenes".into(),
            Self::Routed => "Routed".into(),
            Self::Beats(n) => format!("{n} beat{}", if n == 1 { "" } else { "s" }),
            Self::Bars(n) => format!("{n} bar{}", if n == 1 { "" } else { "s" }),
            Self::Seconds(n) => format!("{n} s"),
            Self::LfoBeats(1) => "LFO 1 beat".into(),
            Self::LfoBeats(n) => format!("LFO {n} beats"),
        }
    }
    pub fn change(self, delta: i16) -> Self {
        let i = Self::OPTIONS.iter().position(|t| *t == self).unwrap_or(0);
        Self::OPTIONS[(i as i16 + delta).rem_euclid(Self::OPTIONS.len() as i16) as usize]
    }
}

/// Clock units at the next DSP block, including the routed value from the prior block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SweepPhase {
    pub elapsed: u64,
    pub span: u64,
    pub position: u8,
    pub routed_position: Option<u8>,
}
impl SweepPhase {
    pub fn valid(&self) -> bool {
        self.span > 0
            && self.span <= u64::from(u32::MAX)
            && self.elapsed <= self.span
            && self.position <= 100
            && self.routed_position.is_none_or(|p| p <= 100)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sweep {
    #[serde(skip)]
    pub id: u32,
    pub voice: usize,
    pub a: InstrumentPhrase,
    pub b: InstrumentPhrase,
    pub strategy: Strategy,
    pub seed: u64,
    pub from: u8,
    pub to: u8,
    pub time: SweepTime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<SweepPhase>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Performance, pattern::Pattern};
    #[test]
    fn generator_blends_auto_defaults_and_preserves_running_tracks() {
        use crate::{Ensemble, pattern::PatternSource, sequencing::TrackRate};
        let mut state = Performance {
            channel_count: 8,
            ..Default::default()
        };
        let voice = 7;
        state.channels[voice].generator_role = Some(5);
        let mut a = InstrumentPhrase::capture(&state, voice);
        a.notes = None;
        a.use_generator = true;
        a.length = 8;
        a.register_tap = 0;
        a.source = PatternSource::Brownian;
        let mut b = a;
        b.length = 24;
        b.register_tap = 16;
        b.rotation = 10;
        b.phase_offset = 4;
        b.euclidean_hits = Some(15);
        b.rate = TrackRate::ThirtySecond;
        b.source = PatternSource::AnalogRegister;
        let make = |amt| {
            preview(
                &a,
                &b,
                amt,
                77,
                Strategy::Generator,
                Context {
                    key: Default::default(),
                    voice,
                    role: 5,
                },
            )
            .unwrap()
        };
        assert!(make(0) == a && make(100) == b);
        let m = make(50);
        assert_eq!(
            (m.length, m.register_tap, m.rotation, m.phase_offset),
            (16, 8, 5, 2)
        );
        assert_eq!(m.euclidean_hits, Some(9));
        assert_eq!(m.rate, TrackRate::Eighth); // halfway between 72 and 12 pulses
        assert!(m.notes.is_none() && m.use_generator && m.source == b.source);
        let fixed = state;
        let (mut live, mut reference) = (Ensemble::new(77), Ensemble::new(77));
        for pulse in 0..1536 {
            if pulse % 24 == 0 {
                make(((pulse / 24 * 5) % 101) as u8).apply(&mut state, voice);
            }
            let (actual, expected) = (live.pulse(pulse, &state), reference.pulse(pulse, &fixed));
            assert_eq!(&actual[..voice], &expected[..voice]);
        }
    }

    #[test]
    fn composite_combines_structure_scale_and_step_expression() {
        let mut a = InstrumentPhrase::capture(&Performance::default(), 2);
        a.notes = Some(Pattern([60; 128]));
        a.length = 3;
        let mut b = a;
        b.notes = Some(Pattern([72; 128]));
        b.length = 9;
        a.chance.0.fill(30);
        b.chance.0.fill(90);
        a.timing.0.fill(6);
        b.timing.0.fill(16);
        a.locks.morph.0.fill(11);
        b.locks.morph.0.fill(81);
        let key = crate::harmony::Key {
            root: 0,
            scale: crate::harmony::Scale::Major,
            ..Default::default()
        };
        let mix = |amt| preview(&a, &b, amt, 12, Strategy::Composite, key).unwrap();
        assert!(mix(0) == a && mix(100) == b);
        let m = mix(50);
        assert_eq!(m.length, 6);
        assert_eq!(&m.notes.unwrap().0[..6], &[65; 6]);
        assert_eq!(&m.chance.0[..6], &[60; 6]);
        assert_eq!(&m.timing.0[..6], &[11; 6]);
        assert_eq!(&m.locks.morph.0[..6], &[11, 11, 11, 81, 81, 81]);
    }
    #[test]
    fn probability_draws_each_step_independently_and_repeats_a_selected_take() {
        let mut a = InstrumentPhrase::capture(&Performance::default(), 2);
        a.length = 32;
        a.notes = Some(Pattern([40; 128]));
        let mut b = a;
        b.notes = Some(Pattern([72; 128]));
        let draw = |amount, seed| {
            preview(
                &a,
                &b,
                amount,
                seed,
                Strategy::Probabilistic,
                crate::harmony::Key::default(),
            )
            .unwrap()
        };
        assert!(draw(0, 22) == a && draw(100, 22) == b);
        let mut total = 0;
        for seed in 0..100 {
            let mid = draw(50, seed);
            let high = draw(75, seed);
            for i in 0..32 {
                if mid.notes.unwrap().0[i] == 72 {
                    total += 1;
                    assert_eq!(high.notes.unwrap().0[i], 72);
                }
            }
            assert!(draw(50, seed) == mid);
        }
        assert!((1450..1750).contains(&total));
        assert!(draw(50, 22) != draw(50, 23));
        assert_ne!(
            draw(50, 22).notes.unwrap().0[..32]
                .iter()
                .filter(|n| **n == 72)
                .count(),
            16
        );
    }

    #[test]
    fn structural_splice_stretches_whole_steps_and_returns_to_both_endpoints() {
        let mut a = InstrumentPhrase::capture(&Performance::default(), 2);
        a.notes = Some([40, 41, 42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        a.length = 3;
        let mut b = a;
        b.notes = Some([60, 61, 62, 63, 64, 65, 66, 67, 68, 0, 0, 0, 0, 0, 0, 0].into());
        b.length = 9;
        for phrase in [&mut a, &mut b] {
            for i in 0..usize::from(phrase.length) {
                phrase.locks.morph.0[i] = phrase.notes.unwrap().0[i];
                phrase.velocity.0[i] = phrase.notes.unwrap().0[i];
            }
        }
        fn structural(a: &InstrumentPhrase, b: &InstrumentPhrase, p: u8) -> InstrumentPhrase {
            preview(
                a,
                b,
                p,
                7,
                Strategy::Structural,
                crate::harmony::Key::default(),
            )
            .unwrap()
        }
        for (start, end, expected) in [
            (&a, &b, [40, 40, 40, 64, 66, 68]),
            (&b, &a, [60, 61, 63, 41, 41, 42]),
        ] {
            let mid = structural(start, end, 50);
            assert_eq!(&mid.notes.unwrap().0[..6], &expected);
            assert_eq!(&mid.locks.morph.0[..6], &expected);
            assert_eq!(&mid.velocity.0[..6], &expected);
            assert!(structural(start, end, 100) == *end && structural(start, end, 0) == *start);
        }
        a.length = 1;
        b.length = 1;
        assert_eq!(structural(&a, &b, 50).notes.unwrap().0[0], 60);
    }

    #[test]
    fn rhythm_keeps_shared_attack_pitches_and_pitch_morph_uses_the_scale() {
        let mut a = InstrumentPhrase::capture(&crate::Performance::default(), 2);
        a.length = 4;
        let mut b = a;
        a.notes = Some([60, 0, 64, 72, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        b.notes = Some([72, 67, 0, 84, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        let key = crate::harmony::Key {
            root: 2,
            scale: crate::harmony::Scale::Major,
            ..Default::default()
        };
        for strategy in [Strategy::Pitch, Strategy::Rhythm] {
            assert!(preview(&a, &b, 0, 42, strategy, key).unwrap() == a);
            assert!(preview(&a, &b, 100, 42, strategy, key).unwrap() == b);
        }
        let pitch = preview(&a, &b, 50, 42, Strategy::Pitch, key)
            .unwrap()
            .notes
            .unwrap();
        assert_eq!((pitch.0[0], pitch.0[3]), (66, 78));
        let chromatic = crate::harmony::Key {
            root: 0,
            scale: crate::harmony::Scale::Chromatic,
            ..key
        };
        let chrom = preview(&a, &b, 50, 42, Strategy::Pitch, chromatic)
            .unwrap()
            .notes
            .unwrap();
        let diatonic = preview(
            &a,
            &b,
            50,
            42,
            Strategy::Pitch,
            crate::harmony::Key {
                root: 0,
                scale: crate::harmony::Scale::Major,
                ..key
            },
        )
        .unwrap()
        .notes
        .unwrap();
        assert_ne!(chrom.0[0], diatonic.0[0]);
        let rhythm = preview(&a, &b, 95, 42, Strategy::Rhythm, key)
            .unwrap()
            .notes
            .unwrap();
        assert_eq!(&rhythm.0[..4], &[60, 67, 0, 72]);
    }

    #[test]
    fn substitution_transfers_whole_events_and_replays_every_position_backwards() {
        let state = Performance::default();
        let mut a = InstrumentPhrase::capture(&state, 2);
        let mut b = a;
        a.notes = Some(Pattern::default());
        b.notes = a.notes;
        a.length = 3;
        b.length = 128;
        for (phrase, base) in [(&mut a, 30), (&mut b, 64)] {
            for i in 0..128 {
                let tag = base + (i % 17) as u8;
                phrase.notes.as_mut().unwrap().0[i] = if i % 5 == 4 { 0 } else { tag };
                phrase.accents.0[i] = tag;
                phrase.gates.0[i] = tag;
                phrase.timing.0[i] = tag % 25;
                phrase.locks.morph.0[i] = tag;
            }
        }
        let seed = 311;
        let forward: Vec<_> = (0..=100)
            .map(|p| {
                preview(
                    &a,
                    &b,
                    p,
                    seed,
                    Strategy::Substitution,
                    crate::harmony::Key::default(),
                )
                .unwrap()
            })
            .collect();
        assert!(forward[0] == a && forward[100] == b);
        let mut switched = [false; 128];
        for (p, phrase) in forward.iter().enumerate() {
            for (i, was_b) in switched
                .iter_mut()
                .enumerate()
                .take(usize::from(phrase.length))
            {
                let is_b = phrase.accents.0[i] >= 64;
                assert!(!*was_b || is_b);
                *was_b = is_b;
                let src = if is_b { &b } else { &a };
                let index = i % usize::from(src.length);
                assert_eq!(phrase.notes.unwrap().0[i], src.notes.unwrap().0[index]);
                assert_eq!(phrase.locks.morph.0[i], src.locks.morph.0[index]);
                assert_eq!(phrase.timing.0[i], src.timing.0[index]);
            }
            assert_eq!(phrase.length, ((3 * (100 - p) + 128 * p + 50) / 100) as u8);
        }
        for p in (0..=100).rev() {
            assert!(
                preview(
                    &a,
                    &b,
                    p,
                    seed,
                    Strategy::Substitution,
                    crate::harmony::Key::default()
                )
                .unwrap()
                    == forward[p as usize]
            );
        }
    }
}
