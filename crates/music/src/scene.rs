//! Selective mixer snapshots for live recall.
use crate::modulation::Route;
use crate::{Parameter, Performance, VOICES};
use serde::{Deserialize, Serialize};

/// Selected recall groups, also used as the fixed-size audio transfer mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MixScope(u16);

impl Default for MixScope {
    fn default() -> Self {
        Self::All
    }
}

// Retain the original public scope names and the project-file spellings.
#[allow(non_upper_case_globals)]
impl MixScope {
    pub const Mutes: Self = Self(1);
    pub const Levels: Self = Self(2);
    pub const MutesLevels: Self = Self(3);
    pub const Effects: Self = Self(4);
    pub const MutesEffects: Self = Self(5);
    pub const LevelsEffects: Self = Self(6);
    pub const All: Self = Self(7);
    pub const Synth: Self = Self(8);
    pub const MutesSynth: Self = Self(9);
    pub const LevelsSynth: Self = Self(10);
    pub const MutesLevelsSynth: Self = Self(11);
    pub const EffectsSynth: Self = Self(12);
    pub const MutesEffectsSynth: Self = Self(13);
    pub const LevelsEffectsSynth: Self = Self(14);
    pub const MixSynth: Self = Self(15);
    pub const Harmony: Self = Self(16);
    pub const Morph: Self = Self(32);
    pub const Generators: Self = Self(64);
    pub const Modulation: Self = Self(128);
    pub const Macros: Self = Self(256);
    pub const Phrases: Self = Self(512);
    pub const Transport: Self = Self(1024);
    pub const Routing: Self = Self(2048);
    pub const GROUPS: [Self; 12] = [
        Self::Mutes,
        Self::Levels,
        Self::Effects,
        Self::Synth,
        Self::Harmony,
        Self::Morph,
        Self::Generators,
        Self::Modulation,
        Self::Macros,
        Self::Phrases,
        Self::Transport,
        Self::Routing,
    ];
    pub const fn without(self, group: Self) -> Option<Self> {
        let mask = self.0 & !group.0;
        if mask == 0 { None } else { Some(Self(mask)) }
    }

    const NAMES: [&'static str; 16] = [
        "",
        "Mutes",
        "Levels",
        "MutesLevels",
        "Effects",
        "MutesEffects",
        "LevelsEffects",
        "All",
        "Synth",
        "MutesSynth",
        "LevelsSynth",
        "MutesLevelsSynth",
        "EffectsSynth",
        "MutesEffectsSynth",
        "LevelsEffectsSynth",
        "MixSynth",
    ];
    const LABELS: [&'static str; 16] = [
        "",
        "Mutes",
        "Levels",
        "Mutes+levels",
        "FX",
        "Mutes+FX",
        "Levels+FX",
        "Full mix",
        "Synth",
        "Mutes+synth",
        "Levels+synth",
        "Mutes+levels+synth",
        "FX+synth",
        "Mutes+FX+synth",
        "Levels+FX+synth",
        "Mix+synth",
    ];
    pub const OPTIONS: [Self; 4095] = {
        let previous = [
            Self::All,
            Self::Mutes,
            Self::Levels,
            Self::Effects,
            Self::MutesLevels,
            Self::MutesEffects,
            Self::LevelsEffects,
            Self::Synth,
            Self::MixSynth,
            Self::MutesSynth,
            Self::LevelsSynth,
            Self::EffectsSynth,
            Self::MutesLevelsSynth,
            Self::MutesEffectsSynth,
            Self::LevelsEffectsSynth,
        ];
        let mut scopes = [Self::Harmony; 4095];
        let mut i = 0;
        while i < previous.len() {
            scopes[i] = previous[i];
            scopes[i + 16] = previous[i].union(Self::Harmony);
            i += 1;
        }
        scopes[31] = Self::Morph;
        i = 0;
        while i < 31 {
            scopes[i + 32] = scopes[i].union(Self::Morph);
            i += 1;
        }
        i = 0;
        while i < 63 {
            scopes[63 + i] = scopes[i].union(Self::Generators);
            i += 1;
        }
        scopes[126] = Self::Generators.union(Self::Modulation);
        i = 0;
        while i < 126 {
            scopes[127 + i] = scopes[i].union(Self::Modulation);
            i += 1;
        }
        // Keep the standalone groups one and two reverse presses from Full mix.
        scopes[253] = Self::Modulation;
        scopes[254] = Self::Generators;
        i = 0;
        while i < 255 {
            scopes[255 + i] = scopes[i].union(Self::Macros);
            i += 1;
        }
        scopes[253] = scopes[509];
        scopes[254] = scopes[508];
        // Insert phrase scopes ahead of the existing reverse shortcuts.
        i = 0;
        while i < scopes.len() - 511 {
            scopes[508 + i] = Self(512 + i as u16);
            i += 1;
        }
        scopes[4092] = Self::Macros;
        scopes[4093] = Self::Modulation;
        scopes[4094] = Self::Generators;
        scopes
    };

    fn describe(self, names: &[&str; 16]) -> String {
        let mut name = names[usize::from(self.0 & 15)].to_owned();
        for (group, suffix) in [
            (Self::Harmony, "Harmony"),
            (Self::Morph, "Morph"),
            (Self::Generators, "Generators"),
            (Self::Modulation, "Modulation"),
            (Self::Macros, "Macros"),
            (Self::Phrases, "Phrases"),
            (Self::Transport, "Transport"),
            (Self::Routing, "Routing"),
        ] {
            if self.includes(group) {
                if !name.is_empty() {
                    name.push('+');
                }
                name.push_str(suffix);
            }
        }
        name
    }

    pub fn label(self) -> String {
        self.describe(&Self::LABELS)
    }
    fn from_mask(mask: u16) -> Self {
        if mask != 0 { Self(mask) } else { Self::All }
    }
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub const fn includes(self, group: Self) -> bool {
        self.0 & group.0 != 0
    }
    fn is_full(&self) -> bool {
        *self == Self::All
    }
}

impl From<MixScope> for String {
    fn from(value: MixScope) -> Self {
        value.describe(&MixScope::NAMES)
    }
}

impl TryFrom<String> for MixScope {
    type Error = &'static str;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let mut parts = value.split('+');
        let first = parts.next().ok_or("empty scene scope")?;
        let mut scope = match first {
            "Harmony" => Self::Harmony,
            "Morph" => Self::Morph,
            "Generators" => Self::Generators,
            "Modulation" => Self::Modulation,
            "Macros" => Self::Macros,
            "Phrases" => Self::Phrases,
            "Transport" => Self::Transport,
            "Routing" => Self::Routing,
            name => Self(
                Self::NAMES
                    .iter()
                    .position(|&v| v == name && !name.is_empty())
                    .ok_or("unknown scene scope")? as u16,
            ),
        };
        for name in parts {
            let group = match name {
                "Harmony" => Self::Harmony,
                "Morph" => Self::Morph,
                "Generators" => Self::Generators,
                "Modulation" => Self::Modulation,
                "Macros" => Self::Macros,
                "Phrases" => Self::Phrases,
                "Transport" => Self::Transport,
                "Routing" => Self::Routing,
                _ => return Err("unknown scene group"),
            };
            if scope.0 >= group.0 {
                return Err("noncanonical scene scope");
            }
            scope = scope.union(group);
        }
        Ok(scope)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SampleSound {
    slot: u8,
    region: crate::modulation::SampleRegion,
    envelope: [u8; 4],
    choke: u8,
}

impl SampleSound {
    fn capture(ch: crate::modulation::Channel) -> Self {
        Self {
            slot: ch.sample_slot,
            region: ch.sample_region,
            envelope: ch.sample_envelope,
            choke: ch.choke_group,
        }
    }
    fn apply(self, ch: &mut crate::modulation::Channel) {
        ch.sample_slot = self.slot;
        ch.sample_region = self.region;
        ch.sample_envelope = self.envelope;
        ch.choke_group = self.choke;
    }
    fn valid(&self) -> bool {
        self.slot <= crate::modulation::SAMPLE_SLOTS
            && self.region.valid()
            && self.envelope[2] <= 100
            && self.choke <= crate::modulation::CHOKE_GROUPS
    }
    fn pack(self) -> u64 {
        let [a, d, s, r] = self.envelope;
        u64::from_le_bytes([
            self.slot,
            self.region.start,
            self.region.end,
            (self.choke << 2) | self.region.mode as u8,
            a,
            d,
            s,
            r,
        ])
    }
    fn unpack(word: u64) -> Self {
        let [slot, start, end, flags, a, d, s, r] = word.to_le_bytes();
        Self {
            slot,
            region: crate::modulation::SampleRegion {
                start,
                end,
                mode: crate::modulation::PlaybackMode::ALL[(flags & 3) as usize],
            },
            envelope: [a, d, s, r],
            choke: flags >> 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SceneVoicing {
    transpose: i8,
    dual_voice: bool,
    voice_steal: crate::modulation::VoiceSteal,
    retrigger_pitch: bool,
}

impl SceneVoicing {
    fn flags(self) -> u8 {
        0x80 | (self.voice_steal as u8) << 2
            | u8::from(self.retrigger_pitch) << 1
            | u8::from(self.dual_voice)
    }
}

/// One Plaits engine and its continuous timbral controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SynthSound {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    voicing: Option<SceneVoicing>,
    model: u8,
    harmonics: u8,
    timbre: u8,
    morph: u8,
    shaping: crate::preset::Shaping,
}

impl SynthSound {
    fn capture(c: crate::modulation::Channel) -> Self {
        Self {
            voicing: Some(SceneVoicing {
                transpose: c.transpose,
                dual_voice: c.dual_voice,
                voice_steal: c.voice_steal,
                retrigger_pitch: c.retrigger_pitch,
            }),
            model: c.engine,
            harmonics: c.harmonics,
            timbre: c.timbre,
            morph: c.morph,
            shaping: c.shaping,
        }
    }

    fn apply(self, c: &mut crate::modulation::Channel) {
        if let Some(v) = self.voicing {
            c.transpose = v.transpose;
            c.dual_voice = v.dual_voice;
            c.voice_steal = v.voice_steal;
            c.retrigger_pitch = v.retrigger_pitch;
        }
        c.engine = self.model;
        c.harmonics = self.harmonics;
        c.timbre = self.timbre;
        c.morph = self.morph;
        c.shaping = self.shaping;
    }

    fn pack(self) -> u64 {
        let s = self.shaping;
        u64::from_le_bytes([
            self.model,
            self.harmonics,
            self.timbre,
            self.morph,
            s.decay,
            s.lpg,
            s.fm as u8,
            s.aux,
        ])
    }

    fn unpack(word: u64, transpose: i8, flags: u8) -> Self {
        let [model, harmonics, timbre, morph, decay, lpg, fm, aux] = word.to_le_bytes();
        Self {
            voicing: (flags & 0x80 != 0).then(|| SceneVoicing {
                transpose,
                dual_voice: flags & 1 != 0,
                retrigger_pitch: flags & 2 != 0,
                voice_steal: crate::modulation::VoiceSteal::ALL[usize::from((flags >> 2) & 3)],
            }),
            model,
            harmonics,
            timbre,
            morph,
            shaping: crate::preset::Shaping {
                decay,
                lpg,
                fm: fm as i8,
                aux,
            },
        }
    }
}

#[path = "scene_harmony.rs"]
mod scene_harmony;
use scene_harmony::SceneHarmony;
const HARMONY_START: usize = 2 * VOICES + 2;
#[path = "scene_generators.rs"]
mod scene_generators;
pub(crate) use scene_generators::Generator;
use scene_generators::SceneGenerators;
const GENERATORS_START: usize = HARMONY_START + SceneHarmony::WORDS;
const ROUTES_START: usize = GENERATORS_START + SceneGenerators::WORDS;
const MACROS_START: usize = ROUTES_START + VOICES * 2 * Route::WORDS;
use crate::scene_macros::MacroValues;
const SAMPLES_START: usize = MACROS_START + MacroValues::WORDS;
const TRANSPORT_WORD: usize = SAMPLES_START + VOICES;
const TRANSPOSE_WORD: usize = TRANSPORT_WORD + 1;
const VOICING_FLAGS: usize = TRANSPOSE_WORD + 1;
const ROUTING_START: usize = VOICING_FLAGS + 1;
pub const SCENE_WORDS: usize = ROUTING_START + 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ChannelRouting {
    midi_input: u8,
    midi_channel: u8,
    cv_value: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneTransport {
    pub tempo: u8,
    pub swing: u8,
    pub meter: crate::sequencing::Meter,
}

impl SceneTransport {
    pub fn valid(self) -> bool {
        [
            (Parameter::Tempo, self.tempo),
            (Parameter::Swing, self.swing),
            (Parameter::BeatsPerBar, self.meter.beats),
        ]
        .into_iter()
        .all(|(parameter, value)| {
            let d = parameter.descriptor();
            (d.min..=d.max).contains(&i16::from(value))
        })
    }

    fn blend(self, target: Self, amount: u8) -> Self {
        let at = u16::from(amount.min(100));
        let interpolate =
            |a: u8, b: u8| ((u16::from(a) * (100 - at) + u16::from(b) * at + 50) / 100) as u8;
        Self {
            tempo: interpolate(self.tempo, target.tempo),
            swing: interpolate(self.swing, target.swing),
            meter: if at == 100 { target.meter } else { self.meter },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixerScene {
    #[serde(default, skip_serializing_if = "MixScope::is_full")]
    pub scope: MixScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transport: Option<SceneTransport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    routing: Option<[ChannelRouting; VOICES]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    synth: Option<[SynthSound; VOICES]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    samples: Option<[SampleSound; VOICES]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    harmony: Option<SceneHarmony>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generators: Option<SceneGenerators>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    routes: Option<[[Route; 2]; VOICES]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    macros: Option<MacroValues>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    morph_positions: Option<[u8; VOICES]>,
    #[serde(default)]
    drive: [u8; VOICES],
    #[serde(default)]
    filters: [[u8; 2]; VOICES],
    gains: [u8; VOICES],
    #[serde(default = "full_sends")]
    delay_sends: [u8; VOICES],
    #[serde(default = "full_sends")]
    reverb_sends: [u8; VOICES],
    pans: [i8; VOICES],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    removed_voices: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    channel_count: Option<u8>,
    mutes: [bool; VOICES],
    #[serde(default)]
    solos: [bool; VOICES],
    #[serde(default)]
    chorus: u8,
    #[serde(default)]
    saturation: u8,
    master: u8,
    #[serde(default)]
    delay_loop: crate::modulation::DelayLoop,
    delay: u8,
    reverb: u8,
}

fn full_sends() -> [u8; VOICES] {
    [100; VOICES]
}

/// Immutable endpoints of a performance-controlled scene transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutedBlend {
    pub start: MixerScene,
    pub target: MixerScene,
    /// One-based panel scene slot, retained even if the library is later edited.
    pub slot: u8,
}

impl RoutedBlend {
    pub(crate) fn channel_count_at(&self, position: u8) -> Option<u8> {
        let target = self.target.channel_count?;
        if position >= 100 {
            Some(target)
        } else {
            self.start.channel_count
        }
    }

    pub fn transport_at(&self, position: u8) -> Option<SceneTransport> {
        Some(
            self.start
                .transport?
                .blend(self.target.transport?, position),
        )
    }
    pub(crate) fn valid(&self) -> bool {
        (1..=4).contains(&self.slot)
            && self.start.scope == self.target.scope
            && self.start.valid()
            && self.target.valid()
    }

    /// Continuous parameters follow the position. Mute and solo transitions
    /// wait for a bar boundary while the transport is running.
    pub fn apply(
        &self,
        state: &mut Performance,
        position: u8,
        boundary: bool,
        held: &mut Option<[u8; 2]>,
    ) {
        self.target.blend_from(&self.start, position, state);
        if self.target.scope.includes(MixScope::Mutes) {
            let endpoint = if position == 100 {
                &self.target
            } else {
                &self.start
            };
            let mask = |bits: [bool; VOICES]| {
                bits.iter()
                    .enumerate()
                    .fold(0, |v, (i, b)| v | (u8::from(*b) << i))
            };
            let masks =
                held.get_or_insert_with(|| [mask(self.start.mutes), mask(self.start.solos)]);
            if !state.running || boundary {
                *masks = [mask(endpoint.mutes), mask(endpoint.solos)];
            }
            for (i, ch) in state.channels.iter_mut().enumerate() {
                ch.mute = masks[0] & (1 << i) != 0;
                ch.solo = masks[1] & (1 << i) != 0;
            }
        } else {
            *held = None;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecallTime {
    #[default]
    Immediate,
    Beat,
    Bar,
    Pattern,
    Bars,
    Fade,
}
impl RecallTime {
    pub const ALL: [Self; 6] = [
        Self::Immediate,
        Self::Beat,
        Self::Bar,
        Self::Pattern,
        Self::Bars,
        Self::Fade,
    ];
    pub fn name(self) -> &'static str {
        [
            "Immediate",
            "Next beat",
            "Next bar",
            "Pattern end",
            "After bars",
            "Bar fade",
        ][self as usize]
    }
    pub fn due(self, state: &Performance, voice: usize, tick: u64) -> bool {
        self.due_pulse(state, voice, tick * crate::sequencing::PULSES_PER_STEP)
    }
    pub fn due_pulse(self, state: &Performance, voice: usize, pulse: u64) -> bool {
        use crate::sequencing::PULSES_PER_STEP;
        if self != Self::Pattern && !pulse.is_multiple_of(PULSES_PER_STEP) {
            return false;
        }
        let tick = pulse / PULSES_PER_STEP;
        use crate::harmony::Boundary;
        match self {
            Self::Immediate => true,
            Self::Beat => Boundary::Beat.due(tick, state.meter),
            Self::Bar | Self::Fade => Boundary::Bar.due(tick, state.meter),
            Self::Bars => tick > 0 && Boundary::Bar.due(tick, state.meter),
            Self::Pattern => crate::arrangement::track_step(state, voice, pulse)
                .is_some_and(|(step, length)| step > 0 && step.is_multiple_of(u64::from(length))),
        }
    }
}

pub const MAX_RECALL_BARS: u8 = 64;
pub const fn default_recall_bars() -> u8 {
    2
}

/// Count crossed boundaries for one queued recall. UI refreshes retain its ID.
#[derive(Default)]
pub struct RecallCountdown {
    request: Option<u64>,
    crossed: u8,
}
impl RecallCountdown {
    pub fn at_boundary(&mut self, request: u64, required: u8) -> bool {
        if self.request != Some(request) {
            self.request = Some(request);
            self.crossed = 0;
        }
        self.crossed = self.crossed.saturating_add(1);
        self.crossed >= required
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Deserialize, Serialize)]
pub enum FadeCurve {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
}

impl FadeCurve {
    pub const ALL: [Self; 3] = [Self::Linear, Self::EaseIn, Self::EaseOut];

    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::EaseIn => "Ease in",
            Self::EaseOut => "Ease out",
        }
    }

    fn position(self, percent: u8) -> u8 {
        let t = u16::from(percent);
        // Floor the result so discrete targets cannot switch before the final pulse.
        match self {
            Self::Linear => percent,
            Self::EaseIn => (t * t / 100) as u8,
            Self::EaseOut => (t * (200 - t) / 100) as u8,
        }
    }
}

/// One mixer transition, starting on a transport downbeat. Keep only the
/// target's groups in the cached mix so concurrent edits to other groups survive.
pub struct SceneFade {
    pub id: u64,
    start: MixerScene,
    current: MixerScene,
    pub(crate) curve: FadeCurve,
    first_pulse: u64,
    length: u64,
    pub percent: u8,
    pub restart: u32,
}

impl SceneFade {
    pub fn start(id: u64, pulse: u64, bars: u8, scope: MixScope, state: &Performance) -> Self {
        Self::from_start(
            id,
            pulse,
            bars,
            MixerScene::capture_scoped(state, scope),
            state,
        )
    }

    pub fn start_for_scene(
        id: u64,
        pulse: u64,
        bars: u8,
        target: &MixerScene,
        state: &Performance,
    ) -> Self {
        Self::from_start(id, pulse, bars, target.capture_applied(state, None), state)
    }

    fn from_start(id: u64, pulse: u64, bars: u8, start: MixerScene, state: &Performance) -> Self {
        let length = u64::from(bars.max(1))
            * state.meter.steps_per_bar()
            * crate::sequencing::PULSES_PER_STEP;
        Self {
            id,
            start,
            current: start,
            curve: FadeCurve::Linear,
            first_pulse: pulse,
            length,
            percent: 0,
            restart: state.restart,
        }
    }

    pub fn current(&self) -> MixerScene {
        self.current
    }

    pub fn advance(&mut self, pulse: u64, target: &MixerScene, state: &mut Performance) -> bool {
        if self.percent == 100 {
            return false;
        }
        let elapsed = pulse.saturating_sub(self.first_pulse).min(self.length);
        let at = (100 * elapsed / self.length) as u8;
        let at = if at == 100 && !RecallTime::Bar.due_pulse(state, 0, pulse) {
            99
        } else {
            at
        };
        if self.percent == at {
            return false;
        }
        if at == 100 {
            target.recall(state);
        } else {
            target.blend_from(&self.start, self.curve.position(at), state);
        }
        self.current = target.capture_applied(state, None);
        self.percent = at;
        true
    }
}

impl MixerScene {
    /// Prepare a playback copy off the audio thread. A combined scene gives
    /// each outgoing track one boundary for both its generator and its notes.
    pub fn schedule_with_phrases(
        &mut self,
        phrases: &mut std::sync::Arc<crate::scene_patterns::ScenePatterns>,
    ) {
        if self.scope.includes(MixScope::Phrases)
            && let Some(generators) = self.generators.take()
        {
            std::sync::Arc::make_mut(phrases).set_generators(generators.channels);
            self.scope = self
                .scope
                .without(MixScope::Generators)
                .expect("phrases selected");
        }
    }

    pub fn sample_slots(&self) -> impl Iterator<Item = u8> + '_ {
        self.samples.iter().flatten().map(|s| s.slot)
    }
    pub fn remap_samples(&mut self, mapping: &std::collections::BTreeMap<u8, u8>) {
        for s in self.samples.iter_mut().flatten() {
            if let Some(&slot) = mapping.get(&s.slot) {
                s.slot = slot;
            }
        }
    }

    /// Fixed-size transfer through the panel's atomic parameter snapshot.
    pub fn pack(self) -> [u64; SCENE_WORDS] {
        let mut words = [0; SCENE_WORDS];
        if let Some(harmony) = self.harmony
            && self.scope.includes(MixScope::Harmony)
        {
            harmony.write(&mut words[HARMONY_START..GENERATORS_START]);
        }
        if let Some(generators) = self.generators {
            generators.write(&mut words[GENERATORS_START..ROUTES_START]);
        }
        if let Some(routes) = &self.routes {
            for (slot, route) in words[ROUTES_START..MACROS_START]
                .chunks_exact_mut(Route::WORDS)
                .zip(routes.iter().flatten())
            {
                slot.copy_from_slice(&route.pack());
            }
        }
        if let Some(values) = &self.macros {
            values.write(&mut words[MACROS_START..SAMPLES_START]);
        }
        if let Some(samples) = self.samples {
            words[SAMPLES_START..TRANSPORT_WORD].copy_from_slice(&samples.map(SampleSound::pack));
        }
        if let Some(routing) = self.routing {
            words[ROUTING_START] = u64::from_le_bytes(routing.map(|r| r.midi_input));
            words[ROUTING_START + 1] = u64::from_le_bytes(routing.map(|r| r.midi_channel));
            words[ROUTING_START + 2] = u64::from_le_bytes(routing.map(|r| r.cv_value as u8));
        }
        if let Some(t) = self.transport {
            words[TRANSPORT_WORD] = u64::from_le_bytes([
                t.tempo,
                t.swing,
                t.meter.beats,
                t.meter.unit as u8,
                0,
                0,
                0,
                0,
            ]);
        }
        if let Some(synth) = self.synth {
            words[TRANSPOSE_WORD] =
                u64::from_le_bytes(synth.map(|s| s.voicing.map_or(0, |v| v.transpose as u8)));
            words[VOICING_FLAGS] =
                u64::from_le_bytes(synth.map(|s| s.voicing.map_or(0, SceneVoicing::flags)));
            words[VOICES + 2..HARMONY_START].copy_from_slice(&synth.map(SynthSound::pack));
        }
        for (i, word) in words[..VOICES].iter_mut().enumerate() {
            *word = u64::from_le_bytes([
                self.gains[i],
                self.pans[i] as u8,
                self.delay_sends[i],
                self.reverb_sends[i],
                (self.drive[i] << 1) | u8::from(self.mutes[i]),
                u8::from(self.solos[i]) | (self.morph_positions.map_or(0, |v| v[i]) << 1),
                self.filters[i][0],
                self.filters[i][1],
            ]);
        }
        words[VOICES] = u64::from_le_bytes([
            self.master,
            self.delay,
            self.reverb,
            self.delay_loop.feedback,
            self.delay_loop.crossfeed,
            self.delay_loop.low_pass,
            self.delay_loop.time as u8,
            self.delay_loop.free_time,
        ]);
        words[VOICES + 1] = u64::from_le_bytes([
            self.chorus,
            self.saturation,
            self.scope.0 as u8,
            (self.scope.0 >> 8) as u8,
            self.removed_voices.unwrap_or(0),
            u8::from(self.removed_voices.is_some()),
            u8::from(self.samples.is_some()),
            self.channel_count.unwrap_or(0),
        ]);
        words
    }
    pub fn unpack(words: [u64; SCENE_WORDS]) -> Self {
        let channels = words.map(u64::to_le_bytes);
        let column = |j: usize| std::array::from_fn(|i| channels[i][j]);
        let [
            master,
            delay,
            reverb,
            feedback,
            crossfeed,
            low_pass,
            time,
            free_time,
        ] = channels[VOICES];
        let scope = MixScope::from_mask(u16::from_le_bytes([
            channels[VOICES + 1][2],
            channels[VOICES + 1][3],
        ]));
        Self {
            scope,
            routing: scope.includes(MixScope::Routing).then(|| {
                std::array::from_fn(|i| ChannelRouting {
                    midi_input: channels[ROUTING_START][i],
                    midi_channel: channels[ROUTING_START + 1][i],
                    cv_value: channels[ROUTING_START + 2][i] as i8,
                })
            }),
            transport: scope.includes(MixScope::Transport).then(|| {
                let [tempo, swing, beats, unit, ..] = channels[TRANSPORT_WORD];
                SceneTransport {
                    tempo,
                    swing,
                    meter: crate::sequencing::Meter {
                        beats,
                        unit: crate::sequencing::BeatUnit::ALL[usize::from(unit)],
                    },
                }
            }),
            macros: scope
                .includes(MixScope::Macros)
                .then(|| MacroValues::read(&words[MACROS_START..SAMPLES_START])),
            routes: scope.includes(MixScope::Modulation).then(|| {
                std::array::from_fn(|i| {
                    std::array::from_fn(|j| {
                        let pos = ROUTES_START + (2 * i + j) * Route::WORDS;
                        Route::unpack(std::array::from_fn(|k| words[pos + k]))
                    })
                })
            }),
            generators: scope
                .includes(MixScope::Generators)
                .then(|| SceneGenerators::read(&words[GENERATORS_START..])),
            harmony: scope
                .includes(MixScope::Harmony)
                .then(|| SceneHarmony::read(&words[HARMONY_START..])),
            samples: (channels[VOICES + 1][6] != 0)
                .then(|| std::array::from_fn(|i| SampleSound::unpack(words[SAMPLES_START + i]))),
            synth: scope.includes(MixScope::Synth).then(|| {
                std::array::from_fn(|i| {
                    SynthSound::unpack(
                        words[VOICES + 2 + i],
                        channels[TRANSPOSE_WORD][i] as i8,
                        channels[VOICING_FLAGS][i],
                    )
                })
            }),
            filters: std::array::from_fn(|i| [channels[i][6], channels[i][7]]),
            gains: column(0),
            pans: column(1).map(|v| v as i8),
            delay_sends: column(2),
            reverb_sends: column(3),
            drive: column(4).map(|v| v >> 1),
            channel_count: (channels[VOICES + 1][7] != 0).then_some(channels[VOICES + 1][7]),
            removed_voices: (channels[VOICES + 1][5] != 0).then_some(channels[VOICES + 1][4]),
            mutes: column(4).map(|v| v & 1 != 0),
            solos: column(5).map(|v| v & 1 != 0),
            morph_positions: scope
                .includes(MixScope::Morph)
                .then(|| column(5).map(|v| v >> 1)),
            chorus: channels[VOICES + 1][0],
            saturation: channels[VOICES + 1][1],
            master,
            delay_loop: crate::modulation::DelayLoop {
                feedback,
                crossfeed,
                low_pass,
                time: crate::modulation::DelayTime::ALL[time as usize],
                free_time,
            },
            delay,
            reverb,
        }
    }

    pub fn capture(state: &Performance) -> Self {
        Self::capture_scoped(state, MixScope::All)
    }

    /// Snapshot only fields owned by the active scenes, including older captures
    /// that predate sample settings, voicing or the arrangement membership mask.
    pub fn capture_applied(&self, state: &Performance, previous: Option<&Self>) -> Self {
        let scope = previous.map_or(self.scope, |p| p.scope.union(self.scope));
        let mut current = Self::capture_scoped(state, scope);
        if self.samples.is_none() && previous.is_none_or(|p| p.samples.is_none()) {
            current.samples = None;
        }
        if self.channel_count.is_none() && previous.is_none_or(|p| p.channel_count.is_none()) {
            current.channel_count = None;
        }
        if self.removed_voices.is_none() && previous.is_none_or(|p| p.removed_voices.is_none()) {
            current.removed_voices = None;
        }
        if let Some(synth) = &mut current.synth {
            for (i, voice) in synth.iter_mut().enumerate() {
                let has_voicing =
                    |scene: &Self| scene.synth.as_ref().is_some_and(|s| s[i].voicing.is_some());
                if !has_voicing(self) && !previous.is_some_and(has_voicing) {
                    voice.voicing = None;
                }
            }
        }
        current
    }

    pub fn capture_scoped(state: &Performance, scope: MixScope) -> Self {
        Self {
            scope,
            routing: scope.includes(MixScope::Routing).then(|| {
                state.channels.map(|c| ChannelRouting {
                    midi_input: c.midi_input,
                    midi_channel: c.midi_channel,
                    cv_value: c.cv_value,
                })
            }),
            transport: scope
                .includes(MixScope::Transport)
                .then_some(SceneTransport {
                    tempo: state.tempo,
                    swing: state.swing,
                    meter: state.meter,
                }),
            harmony: scope
                .includes(MixScope::Harmony)
                .then(|| SceneHarmony::capture(state)),
            generators: scope
                .includes(MixScope::Generators)
                .then(|| SceneGenerators::capture(state)),
            macros: scope
                .includes(MixScope::Macros)
                .then(|| MacroValues::capture(state)),
            routes: scope.includes(MixScope::Modulation).then_some(state.routes),
            samples: scope
                .includes(MixScope::Synth)
                .then(|| state.channels.map(SampleSound::capture)),
            synth: scope
                .includes(MixScope::Synth)
                .then(|| state.channels.map(SynthSound::capture)),
            morph_positions: scope
                .includes(MixScope::Morph)
                .then(|| state.channels.map(|c| c.morph_position)),
            drive: state.channels.map(|c| c.drive),
            filters: state.channels.map(|c| c.filters),
            delay_sends: state.channels.map(|c| c.delay_send),
            reverb_sends: state.channels.map(|c| c.reverb_send),
            gains: state.channels.map(|c| c.gain),
            pans: state.channels.map(|c| c.pan),
            channel_count: scope
                .includes(MixScope::Mutes)
                .then_some(state.channel_count),
            removed_voices: scope
                .includes(MixScope::Mutes)
                .then_some(state.removed_voices),
            mutes: state.channels.map(|c| c.mute),
            solos: state.channels.map(|c| c.solo),
            chorus: state.chorus,
            saturation: state.saturation,
            master: state.master,
            delay_loop: state.delay_loop,
            delay: state.delay,
            reverb: state.reverb,
        }
    }

    pub(crate) fn macro_positions_at(&self, from: &Self, amount: u8) -> Option<[u8; 2]> {
        let (a, b) = (from.macros.as_ref()?, self.macros.as_ref()?);
        let at = u16::from(amount.min(100));
        Some(std::array::from_fn(|i| {
            ((u16::from(a.positions[i]) * (100 - at) + u16::from(b.positions[i]) * at + 50) / 100)
                as u8
        }))
    }
    pub(crate) fn routes_at(&self, from: &Self, amount: u8) -> Option<[[Route; 2]; VOICES]> {
        let (start, end) = (from.routes.as_ref()?, self.routes.as_ref()?);
        if amount == 0 {
            return Some(*start);
        }
        if amount >= 100 {
            return Some(*end);
        }
        let mut routes = *start;
        for (route, target) in routes.iter_mut().flatten().zip(end.iter().flatten()) {
            // Different routing laws switch the entire slot at the endpoint.
            if (Route {
                depth: target.depth,
                offset: target.offset,
                ..*route
            }) == *target
            {
                let at = i32::from(amount);
                let mix = |a: i8, b: i8| {
                    ((i32::from(a) * (100 - at) + i32::from(b) * at + 50).div_euclid(100)) as i8
                };
                route.depth = mix(route.depth, target.depth);
                route.offset = mix(route.offset, target.offset);
            }
        }
        Some(routes)
    }

    /// Apply a position relative to a fixed starting mix. While playing, return
    /// any mute/solo change for the audio scheduler to apply on a downbeat.
    pub fn blend_from(&self, from: &Self, amount: u8, state: &mut Performance) -> Option<Self> {
        let at = i32::from(amount.min(100));
        let lerp = |a: i32, b: i32| (a * (100 - at) + b * at + 50).div_euclid(100);
        let mix = |a: u8, b: u8| lerp(a.into(), b.into()) as u8;
        let mut result = if at == 100 { *self } else { *from };
        result.scope = self.scope;
        if let (Some(a), Some(b), Some(current)) = (
            from.routing.as_ref(),
            self.routing.as_ref(),
            result.routing.as_mut(),
        ) {
            for i in 0..VOICES {
                current[i].cv_value = lerp(a[i].cv_value.into(), b[i].cv_value.into()) as i8;
            }
        }
        result.transport = from
            .transport
            .zip(self.transport)
            .map(|(a, b)| a.blend(b, amount));
        if let (Some(a), Some(b)) = (&from.samples, &self.samples) {
            result.samples = Some(std::array::from_fn(|i| {
                let mut v = if at == 100 { b[i] } else { a[i] };
                if a[i].slot == b[i].slot {
                    v.region.start = mix(a[i].region.start, b[i].region.start);
                    v.region.end = mix(a[i].region.end, b[i].region.end);
                }
                v.envelope = std::array::from_fn(|j| mix(a[i].envelope[j], b[i].envelope[j]));
                v
            }));
        } else if self.samples.is_none() {
            result.samples = None;
        }
        if self.channel_count.is_none() {
            result.channel_count = None;
        }
        if self.removed_voices.is_none() {
            result.removed_voices = None;
        }
        for i in 0..VOICES {
            result.gains[i] = mix(from.gains[i], self.gains[i]);
            result.pans[i] = lerp(from.pans[i].into(), self.pans[i].into()) as i8;
            result.drive[i] = mix(from.drive[i], self.drive[i]);
            result.delay_sends[i] = mix(from.delay_sends[i], self.delay_sends[i]);
            result.reverb_sends[i] = mix(from.reverb_sends[i], self.reverb_sends[i]);
            for axis in 0..2 {
                result.filters[i][axis] = mix(from.filters[i][axis], self.filters[i][axis]);
            }
        }
        result.routes = self.routes_at(from, amount);
        if let (Some(start), Some(end)) = (&from.macros, &self.macros) {
            result.macros = Some(end.blend(start, amount));
        }
        if let (Some(a), Some(b)) = (from.morph_positions, self.morph_positions) {
            result.morph_positions = Some(std::array::from_fn(|i| mix(a[i], b[i])));
        }
        if let (Some(a), Some(b)) = (&from.synth, &self.synth) {
            result.synth = Some(std::array::from_fn(|i| SynthSound {
                voicing: b[i]
                    .voicing
                    .and_then(|v| if at == 100 { Some(v) } else { a[i].voicing }),
                model: if at == 100 { b[i].model } else { a[i].model },
                harmonics: mix(a[i].harmonics, b[i].harmonics),
                timbre: mix(a[i].timbre, b[i].timbre),
                morph: mix(a[i].morph, b[i].morph),
                shaping: crate::preset::Shaping {
                    decay: mix(a[i].shaping.decay, b[i].shaping.decay),
                    lpg: mix(a[i].shaping.lpg, b[i].shaping.lpg),
                    fm: lerp(a[i].shaping.fm.into(), b[i].shaping.fm.into()) as i8,
                    aux: mix(a[i].shaping.aux, b[i].shaping.aux),
                },
            }));
        }
        result.master = mix(from.master, self.master);
        result.chorus = mix(from.chorus, self.chorus);
        result.saturation = mix(from.saturation, self.saturation);
        result.reverb = mix(from.reverb, self.reverb);
        result.delay = mix(from.delay, self.delay);
        result.delay_loop.free_time = mix(from.delay_loop.free_time, self.delay_loop.free_time);
        result.delay_loop.feedback = mix(from.delay_loop.feedback, self.delay_loop.feedback);
        result.delay_loop.crossfeed = mix(from.delay_loop.crossfeed, self.delay_loop.crossfeed);
        result.delay_loop.low_pass = mix(from.delay_loop.low_pass, self.delay_loop.low_pass);

        let mut pending = None;
        if state.running && self.scope.includes(MixScope::Mutes) {
            let live_mutes = state.channels.map(|c| c.mute);
            let live_solos = state.channels.map(|c| c.solo);
            if result.mutes != live_mutes || result.solos != live_solos {
                pending = Some(Self {
                    scope: MixScope::Mutes,
                    removed_voices: None,
                    channel_count: None,
                    transport: None,
                    routing: None,
                    synth: None,
                    samples: None,
                    harmony: None,
                    generators: None,
                    macros: None,
                    routes: None,
                    morph_positions: None,
                    ..result
                });
                result.mutes = live_mutes;
                result.solos = live_solos;
            }
        }
        result.recall(state);
        pending
    }

    pub fn recall(&self, state: &mut Performance) {
        if let Some(t) = self.transport {
            state.tempo = t.tempo;
            state.swing = t.swing;
            state.meter = t.meter;
        }
        if let Some(count) = self.channel_count {
            state.channel_count = count;
        }
        if self.scope.includes(MixScope::Mutes)
            && let Some(mask) = self.removed_voices
        {
            state.removed_voices = mask;
        }
        if let Some(values) = &self.macros
            && self.scope.includes(MixScope::Macros)
        {
            values.apply(state);
        }
        if let Some(routes) = &self.routes
            && self.scope.includes(MixScope::Modulation)
        {
            state.routes = *routes;
        }
        if let Some(generators) = self.generators
            && self.scope.includes(MixScope::Generators)
        {
            generators.apply(state);
        }
        if let Some(harmony) = self.harmony
            && self.scope.includes(MixScope::Harmony)
        {
            harmony.apply(state);
        }
        for (index, channel) in state.channels.iter_mut().enumerate() {
            if let Some(routing) = &self.routing {
                channel.midi_input = routing[index].midi_input;
                channel.midi_channel = routing[index].midi_channel;
                channel.cv_value = routing[index].cv_value;
            }
            if let Some(values) = self.morph_positions
                && self.scope.includes(MixScope::Morph)
            {
                channel.morph_position = values[index];
            }
            if let Some(synth) = &self.synth
                && self.scope.includes(MixScope::Synth)
            {
                synth[index].apply(channel);
                if let Some(samples) = &self.samples {
                    samples[index].apply(channel);
                }
            }
            if self.scope.includes(MixScope::Effects) {
                channel.drive = self.drive[index];
                channel.filters = self.filters[index];
                channel.delay_send = self.delay_sends[index];
                channel.reverb_send = self.reverb_sends[index];
            }
            if self.scope.includes(MixScope::Levels) {
                channel.gain = self.gains[index];
                channel.pan = self.pans[index];
            }
            if self.scope.includes(MixScope::Mutes) {
                channel.mute = self.mutes[index];
                channel.solo = self.solos[index];
            }
        }
        if self.scope.includes(MixScope::Levels) {
            state.master = self.master;
        }
        if self.scope.includes(MixScope::Effects) {
            state.chorus = self.chorus;
            state.saturation = self.saturation;
            state.delay_loop = self.delay_loop;
            state.delay = self.delay;
            state.reverb = self.reverb;
        }
    }

    pub(crate) fn valid(&self) -> bool {
        let in_range = |id: Parameter, value: i16| {
            let descriptor = id.descriptor();
            (descriptor.min..=descriptor.max).contains(&value)
        };
        self.channel_count
            .is_none_or(|n| self.scope.includes(MixScope::Mutes) && (1..=VOICES as u8).contains(&n))
            && self.routing.is_some() == self.scope.includes(MixScope::Routing)
            && self.routing.as_ref().is_none_or(|r| {
                r.iter().all(|c| {
                    c.midi_input <= 16 && c.midi_channel <= 16 && (-100..=100).contains(&c.cv_value)
                })
            })
            && self.transport.is_some() == self.scope.includes(MixScope::Transport)
            && self.transport.is_none_or(SceneTransport::valid)
            && self.macros.is_some() == self.scope.includes(MixScope::Macros)
            && self.macros.as_ref().is_none_or(MacroValues::valid)
            && self.routes.is_some() == self.scope.includes(MixScope::Modulation)
            && self
                .routes
                .as_ref()
                .is_none_or(|routes| routes.iter().flatten().all(|route| route.valid()))
            && self.generators.is_some() == self.scope.includes(MixScope::Generators)
            && self.generators.as_ref().is_none_or(SceneGenerators::valid)
            && self.morph_positions.is_some() == self.scope.includes(MixScope::Morph)
            && self
                .morph_positions
                .is_none_or(|values| values.into_iter().all(|v| v <= 100))
            && self.harmony.is_some() == self.scope.includes(MixScope::Harmony)
            && self.harmony.as_ref().is_none_or(SceneHarmony::valid)
            && self.samples.as_ref().is_none_or(|s| {
                self.scope.includes(MixScope::Synth) && s.iter().all(SampleSound::valid)
            })
            && self.synth.is_some() == self.scope.includes(MixScope::Synth)
            && self.synth.as_ref().is_none_or(|s| {
                s.iter().all(|v| {
                    v.voicing
                        .is_none_or(|v| in_range(Parameter::Pitch, v.transpose.into()))
                        && v.model < 24
                        && v.harmonics <= 100
                        && v.timbre <= 100
                        && v.morph <= 100
                        && v.shaping.valid()
                })
            })
            && self.drive.iter().all(|v| *v <= 100)
            && self
                .filters
                .iter()
                .flatten()
                .all(|v| *v <= crate::modulation::MAX_FILTER_STEP)
            && self
                .gains
                .iter()
                .all(|&v| in_range(Parameter::Gain, v.into()))
            && self
                .pans
                .iter()
                .all(|&v| in_range(Parameter::Pan, v.into()))
            && self
                .delay_sends
                .iter()
                .all(|&v| in_range(Parameter::DelaySend, v.into()))
            && self
                .reverb_sends
                .iter()
                .all(|&v| in_range(Parameter::ReverbSend, v.into()))
            && in_range(Parameter::DelayFreeTime, self.delay_loop.free_time.into())
            && in_range(Parameter::DelayFeedback, self.delay_loop.feedback.into())
            && in_range(Parameter::DelayCrossfeed, self.delay_loop.crossfeed.into())
            && in_range(Parameter::DelayLowPass, self.delay_loop.low_pass.into())
            && in_range(Parameter::Chorus, self.chorus.into())
            && in_range(Parameter::Saturation, self.saturation.into())
            && in_range(Parameter::Master, self.master.into())
            && in_range(Parameter::Delay, self.delay.into())
            && in_range(Parameter::Reverb, self.reverb.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modulation_scene_blends_matching_slots_and_switches_other_routes_at_the_endpoint() {
        use crate::modulation::{Combine, Wave};
        let mut live = Performance::default();
        let mut dest = live;
        for voice in 0..VOICES {
            live.routes[voice][0] = Route {
                source: Wave::Triangle,
                depth: -80,
                offset: -20,
                ..Route::default()
            };
            dest.routes[voice][0] = Route {
                depth: 60,
                offset: 40,
                ..live.routes[voice][0]
            };
            dest.routes[voice][1] = Route {
                source: Wave::Steps,
                target: Parameter::Pan,
                generator_voice: Some(7 - voice as u8),
                input_port: 8,
                combine: Combine::Replace,
                enabled: voice % 2 == 0,
                limits: [12, 79],
                slew_ms: 250,
                envelope: [1, 12, 73, 40],
                ..Route::default()
            };
            dest.routes[voice][1].steps.levels[voice + 8] = 81;
        }
        let target = MixerScene::capture_scoped(&dest, MixScope::Modulation);
        assert!(target.valid());
        assert_eq!(target, MixerScene::unpack(target.pack()));
        let mut invalid = target;
        invalid.routes.as_mut().unwrap()[7][1].limits = [74, 30];
        assert!(!invalid.valid());
        let start = MixerScene::capture_scoped(&live, MixScope::Modulation);
        live.tempo = 141;
        live.channels[3].gain = 37;
        target.blend_from(&start, 50, &mut live);
        for (slots, original) in live.routes.iter().zip(start.routes.unwrap()) {
            assert_eq!((slots[0].depth, slots[0].offset), (-10, 10));
            assert_eq!(slots[1], original[1]);
        }
        target.blend_from(&start, 100, &mut live);
        assert_eq!(live.routes, dest.routes);
        assert_eq!((live.tempo, live.channels[3].gain), (141, 37));
        target.blend_from(&start, 0, &mut live);
        assert_eq!(live.routes, start.routes.unwrap());
    }

    #[test]
    fn generator_scene_recall_preserves_written_music_and_switches_on_the_final_downbeat() {
        use crate::pattern::PatternSource;
        let mut destination = Performance {
            generator_mask: 0x55,
            ..Performance::default()
        };
        for (i, c) in destination.channels.iter_mut().enumerate() {
            c.pattern_source = PatternSource::ALL[i + 2];
            c.generator_role = Some((7 - i) as u8);
            c.euclidean_hits = Some(if i == 0 { 128 } else { i as u8 });
            c.register_tap = i as u8;
            c.rotation = 31;
            c.accent_depth = 71;
            c.trigger_chance = 46;
            c.ratchet_shift = -2;
            c.freeze = i % 2 == 0;
            c.mutations = u32::MAX - i as u32;
        }
        let target = MixerScene::capture_scoped(&destination, MixScope::Generators);
        assert!(target.valid());
        let target = MixerScene::unpack(target.pack());
        let mut live = Performance::default();
        live.patterns[0] = Some([60; 16].into());
        live.tempo = 137;
        live.channels[2].gain = 41;
        let original = live;
        let bar = live.meter.steps_per_bar() * crate::sequencing::PULSES_PER_STEP;
        let mut fade = SceneFade::start(1, 0, 2, target.scope, &live);
        assert!(fade.advance(bar, &target, &mut live));
        assert_eq!(live, original);
        assert!(fade.advance(2 * bar, &target, &mut live));
        destination.patterns = original.patterns;
        destination.tempo = original.tempo;
        destination.channels[2].gain = 41;
        assert_eq!(live, destination);
    }

    #[test]
    fn pattern_end_follows_each_tracks_clock_offset_and_live_length() {
        let mut state = Performance {
            lengths: [2, 3, 5, 7, 16, 16, 16, 16],
            offsets: [0, 1, 2, 3, 0, 0, 0, 0],
            ..Performance::default()
        };
        // Internal pattern rotation changes which note sounds, not when a cycle ends.
        state.channels[2].rotation = 4;
        let ends = |s: &Performance, voice| {
            (0..=46)
                .filter(|&tick| RecallTime::Pattern.due(s, voice, tick))
                .collect::<Vec<_>>()
        };
        assert_eq!(ends(&state, 3), [24, 45]);
        assert_eq!(ends(&state, 2), [12, 22, 32, 42]);
        state.patterns[2] = Some([0; 16].into());
        assert_eq!(ends(&state, 2), [7, 12, 17, 22, 27, 32, 37, 42]);
        state.lengths[2] = 11;
        assert_eq!(ends(&state, 2), [13, 24, 35, 46]);
    }

    #[test]
    fn effects_blend_round_trips_every_position_without_interpolating_delay_modes() {
        let start = Performance::default();
        let mut end = start;
        end.channels[0].filters = [121, 45];
        end.channels[0].delay_send = 17;
        end.channels[0].gain = 7;
        end.channels[0].solo = true;
        end.delay_loop.feedback = 92;
        end.delay_loop.time = crate::modulation::DelayTime::Free;
        let a = MixerScene::capture(&start);
        let mut b = MixerScene::capture(&end);
        b.scope = MixScope::Effects;
        let mut live = start;
        for at in (0..=100).chain((0..100).rev()) {
            assert!(b.blend_from(&a, at, &mut live).is_none());
            let mut expected = start;
            let mix = |a: u8, b: u8| {
                ((u16::from(a) * u16::from(100 - at) + u16::from(b) * u16::from(at) + 50) / 100)
                    as u8
            };
            expected.channels[0].filters = [mix(0, 121), mix(0, 45)];
            expected.channels[0].delay_send = mix(start.channels[0].delay_send, 17);
            expected.delay_loop.feedback = mix(start.delay_loop.feedback, 92);
            if at == 100 {
                expected.delay_loop.time = end.delay_loop.time;
            }
            assert_eq!(live, expected);
        }
        live.running = false;
        let b = MixerScene::capture(&end);
        assert!(b.blend_from(&a, 100, &mut live).is_none());
        assert!(live.channels[0].solo);
    }

    #[test]
    fn sampled_scenes_keep_regions_and_legacy_sources_intact() {
        use crate::modulation::{PlaybackMode::ReverseLoop, SampleRegion};
        let mut state = Performance::default();
        let original = MixerScene::capture_scoped(&state, MixScope::Synth);
        let c = &mut state.channels[0];
        c.sample_slot = 18;
        c.sample_region = SampleRegion {
            start: 17,
            end: 67,
            mode: ReverseLoop,
        };
        c.sample_envelope = [220, 130, 40, 250];
        c.choke_group = 4;
        let target = MixerScene::capture_scoped(&state, MixScope::Synth);
        let target = MixerScene::unpack(target.pack());
        target.blend_from(&original, 50, &mut state);
        assert_eq!(state.channels[0].sample_slot, 0);
        assert_eq!(state.channels[0].sample_region, SampleRegion::FULL);
        target.blend_from(&original, 100, &mut state);
        assert_eq!(state.channels[0].sample_slot, 18);
        assert_eq!(state.channels[0].sample_envelope, [220, 130, 40, 250]);
        assert_eq!(state.channels[0].choke_group, 4);
        state.channels[0].sample_region = SampleRegion::FULL;
        let start = MixerScene::capture_scoped(&state, MixScope::Synth);
        target.blend_from(&start, 50, &mut state);
        assert_eq!(state.channels[0].sample_region.start, 9);
        assert_eq!(state.channels[0].sample_region.end, 84);
        let mut legacy = serde_json::to_value(original).unwrap();
        legacy.as_object_mut().unwrap().remove("samples");
        let legacy: MixerScene = serde_json::from_value(legacy).unwrap();
        MixerScene::unpack(legacy.pack()).recall(&mut state);
        assert_eq!(state.channels[0].sample_slot, 18);
        let mut invalid = serde_json::to_value(target).unwrap();
        invalid["samples"][0]["region"]["start"] = 99.into();
        assert!(
            !serde_json::from_value::<MixerScene>(invalid)
                .unwrap()
                .valid()
        );
    }

    #[test]
    fn routing_scene_round_trips_and_blends_signed_cv_on_all_channels() {
        let mut live = Performance::default();
        for (i, c) in live.channels.iter_mut().enumerate() {
            c.midi_input = i as u8;
            c.midi_channel = 16 - i as u8;
            c.cv_value = -100 + i as i8;
        }
        let original = live;
        let start = MixerScene::capture_scoped(&live, MixScope::Routing);
        let mut end = live;
        for c in &mut end.channels {
            std::mem::swap(&mut c.midi_input, &mut c.midi_channel);
            c.cv_value = -c.cv_value;
        }
        let target = MixerScene::capture_scoped(&end, MixScope::Routing);
        assert!(target.valid());
        let doc = serde_json::to_value(target).unwrap();
        let target = MixerScene::unpack(
            serde_json::from_value::<MixerScene>(doc.clone())
                .unwrap()
                .pack(),
        );
        target.blend_from(&start, 50, &mut live);
        for (c, old) in live.channels.iter().zip(original.channels) {
            assert_eq!(
                (c.midi_input, c.midi_channel, c.cv_value),
                (old.midi_input, old.midi_channel, 0)
            );
        }
        target.blend_from(&start, 100, &mut live);
        assert_eq!(live, end);
        for (field, value) in [("midi_channel", 17), ("midi_input", 17), ("cv_value", -101)] {
            let mut invalid = doc.clone();
            invalid["routing"][0][field] = value.into();
            assert!(
                !serde_json::from_value::<MixerScene>(invalid)
                    .unwrap()
                    .valid()
            );
        }
    }

    #[test]
    fn mute_scenes_resize_only_at_the_endpoint_and_legacy_scenes_preserve_size() {
        let mut live = Performance {
            channel_count: 6,
            ..Default::default()
        };
        let target = MixerScene::capture_scoped(&live, MixScope::Mutes);
        assert_eq!(target, MixerScene::unpack(target.pack()));
        live.channel_count = 2;
        let from = MixerScene::capture_scoped(&live, MixScope::Mutes);
        target.blend_from(&from, 99, &mut live);
        assert_eq!(live.channel_count, 2);
        target.blend_from(&from, 100, &mut live);
        assert_eq!(live.channel_count, 6);
        let mut json = serde_json::to_value(target).unwrap();
        for invalid in [0, 9] {
            json["channel_count"] = invalid.into();
            assert!(
                !serde_json::from_value::<MixerScene>(json.clone())
                    .unwrap()
                    .valid()
            );
        }
        json.as_object_mut().unwrap().remove("channel_count");
        let legacy = MixerScene::unpack(serde_json::from_value::<MixerScene>(json).unwrap().pack());
        live.channel_count = 4;
        legacy.capture_applied(&live, None).recall(&mut live);
        legacy.blend_from(&from, 80, &mut live);
        legacy.recall(&mut live);
        assert_eq!(live.channel_count, 4);
    }

    #[test]
    fn voice_membership_follows_the_mute_scope_and_the_discrete_blend_endpoint() {
        let mut live = Performance::default();
        let from = MixerScene::capture_scoped(&live, MixScope::Mutes);
        live.removed_voices = 0x81;
        let target = MixerScene::capture_scoped(&live, MixScope::Mutes);
        let levels = MixerScene::capture_scoped(&live, MixScope::Levels);
        let target = MixerScene::unpack(target.pack());
        live.removed_voices = 0;
        levels.recall(&mut live);
        assert_eq!(live.removed_voices, 0);
        target.blend_from(&from, 99, &mut live);
        assert_eq!(live.removed_voices, 0);
        target.blend_from(&from, 100, &mut live);
        assert_eq!(live.removed_voices, 0x81);
        let mut legacy = serde_json::to_value(target).unwrap();
        legacy.as_object_mut().unwrap().remove("removed_voices");
        let legacy: MixerScene = serde_json::from_value(legacy).unwrap();
        live.removed_voices = 4;
        MixerScene::unpack(legacy.pack()).recall(&mut live);
        assert_eq!(live.removed_voices, 4);
    }

    #[test]
    fn synth_voicing_switches_at_the_endpoint_and_legacy_scenes_preserve_it() {
        use crate::modulation::VoiceSteal;
        let mut live = Performance::default();
        let a = MixerScene::capture_scoped(&live, MixScope::Synth);
        let mut end = live;
        for (i, c) in end.channels.iter_mut().enumerate() {
            c.transpose = -24 + 6 * i as i8;
            c.dual_voice = i % 2 == 0;
            c.retrigger_pitch = i % 3 == 0;
            c.voice_steal = VoiceSteal::ALL[i % 3];
        }
        let b = MixerScene::capture_scoped(&end, MixScope::Synth);
        assert!(b.valid());
        assert_eq!(MixerScene::unpack(b.pack()), b);
        b.blend_from(&a, 99, &mut live);
        assert_eq!(live, Performance::default());
        b.blend_from(&a, 100, &mut live);
        assert_eq!(live, end);
        let mut doc = serde_json::to_value(a).unwrap();
        for ch in doc["synth"].as_array_mut().unwrap() {
            ch.as_object_mut().unwrap().remove("voicing");
        }
        let old = MixerScene::unpack(serde_json::from_value::<MixerScene>(doc).unwrap().pack());
        old.blend_from(&a, 50, &mut live);
        old.recall(&mut live);
        let mut fade = SceneFade::start_for_scene(1, 0, 1, &old, &live);
        fade.advance(96, &old, &mut live);
        live.channels[0].transpose = 4;
        fade.current().recall(&mut live);
        assert_eq!(live.channels[0].transpose, 4);
        live.channels[0].transpose = end.channels[0].transpose;
        assert_eq!(live, end);
        let mut bad = serde_json::to_value(b).unwrap();
        bad["synth"][0]["voicing"]["transpose"] = 25.into();
        assert!(!serde_json::from_value::<MixerScene>(bad).unwrap().valid());
    }

    #[test]
    fn transport_fade_uses_outgoing_bars_and_keeps_playback_running() {
        use crate::sequencing::{BeatUnit, Meter};
        let mut live = Performance {
            tempo: 160,
            swing: 50,
            meter: Meter {
                beats: 5,
                unit: BeatUnit::Eighth,
            },
            ..Default::default()
        };
        let original = live;
        let end = Performance {
            tempo: 80,
            swing: 74,
            meter: Meter {
                beats: 7,
                unit: BeatUnit::Sixteenth,
            },
            running: false,
            ..live
        };
        let target = MixerScene::capture_scoped(&end, MixScope::Transport);
        assert_eq!(MixerScene::unpack(target.pack()), target);
        let mut bad = serde_json::to_value(target).unwrap();
        bad["transport"]["meter"]["beats"] = 0.into();
        assert!(!serde_json::from_value::<MixerScene>(bad).unwrap().valid());
        let legacy: MixerScene =
            serde_json::from_value(serde_json::to_value(MixerScene::capture(&end)).unwrap())
                .unwrap();
        legacy.recall(&mut live);
        assert_eq!(live, original);
        let mut fade = SceneFade::start(1, 240, 1, target.scope, &live);
        assert!(fade.advance(360, &target, &mut live));
        assert_eq!(
            (live.tempo, live.swing, live.meter),
            (120, 62, original.meter)
        );
        assert!(fade.advance(480, &target, &mut live));
        assert_eq!((live.tempo, live.swing, live.meter), (80, 74, end.meter));
        assert!(live.running);
        assert_eq!(live.restart, original.restart);
    }

    #[test]
    fn packed_scopes_restore_only_the_selected_groups() {
        let mut captured = Performance::default();
        for channel in &mut captured.channels {
            channel.mute = true;
            channel.solo = true;
            channel.gain = 23;
            channel.pan = -55;
            channel.shaping.fm = -67;
            channel.timbre = 73;
            channel.engine = 17;
            channel.filters = [17, 43];
            channel.morph_position = 72;
            channel.drive = 31;
            channel.delay_send = 14;
            channel.reverb_send = 71;
        }
        captured.master = 27;
        captured.reverb = 81;
        captured.delay = 67;
        captured.chorus = 19;
        captured.saturation = 29;
        captured.delay_loop.feedback = 42;
        for scope in MixScope::OPTIONS {
            let scene = MixerScene::capture_scoped(&captured, scope);
            assert!(scene.valid());
            let scene = MixerScene::unpack(scene.pack());
            assert_eq!(scene.scope, scope);
            let mut live = Performance::default();
            let mut expected = live;

            if scope.includes(MixScope::Morph) {
                for ch in &mut expected.channels {
                    ch.morph_position = 72;
                }
            }
            if scope.includes(MixScope::Synth) {
                for ch in &mut expected.channels {
                    ch.shaping.fm = -67;
                    ch.timbre = 73;
                    ch.engine = 17;
                }
            }
            if scope.includes(MixScope::Mutes) {
                for channel in &mut expected.channels {
                    channel.mute = true;
                    channel.solo = true;
                }
            }
            if scope.includes(MixScope::Levels) {
                for channel in &mut expected.channels {
                    channel.gain = 23;
                    channel.pan = -55;
                }
                expected.master = 27;
            }
            if scope.includes(MixScope::Effects) {
                for channel in &mut expected.channels {
                    channel.filters = [17, 43];
                    channel.drive = 31;
                    channel.delay_send = 14;
                    channel.reverb_send = 71;
                }
                expected.reverb = 81;
                expected.delay = 67;
                expected.chorus = 19;
                expected.saturation = 29;
                expected.delay_loop.feedback = 42;
            }
            scene.recall(&mut live);
            assert_eq!(live, expected, "{scope:?}");
        }
    }

    #[test]
    fn scene_fade_interpolates_each_pattern_position_and_leaves_the_patches_alone() {
        let mut live = Performance::default();
        live.channels[2].morph_position = 100;
        let mut dest = live;
        dest.channels[2].morph_position = 20;
        dest.channels[0].morph_position = 80;
        dest.channels[2].morph = 99;
        let target = MixerScene::capture_scoped(&dest, MixScope::Morph);
        let mut fade = SceneFade::start(3, 0, 1, target.scope, &live);
        let bar = live.meter.steps_per_bar() * crate::sequencing::PULSES_PER_STEP;
        for (pulse, kick, bass) in [(bar / 4, 20, 80), (bar / 2, 40, 60), (bar, 80, 20)] {
            assert!(fade.advance(pulse, &target, &mut live));
            assert_eq!(
                (
                    live.channels[0].morph_position,
                    live.channels[2].morph_position
                ),
                (kick, bass)
            );
            assert_ne!(live.channels[2].morph, 99);
        }
    }
    #[test]
    fn harmony_scope_round_trips_and_switches_at_the_fade_endpoint() {
        use crate::harmony::{Boundary, ChordVoice, PitchClasses, PitchMode, Scale};
        let mut live = Performance::default();
        let mut destination = live;
        destination.key.root = 9;
        destination.key.scale = Scale::Custom;
        destination.key.custom = PitchClasses::try_from(0x541).unwrap();
        destination.key_boundary = Boundary::Beat;
        destination.progression.length = 3;
        destination.progression.chords[2].root = 7;
        for (i, c) in destination.channels.iter_mut().enumerate() {
            c.key = destination.key;
            c.key.root = i as u8;
            c.pitch_mode = PitchMode::ALL[i % PitchMode::ALL.len()];
            c.chord_voice = ChordVoice::ALL[i % ChordVoice::ALL.len()];
            c.voice_leading = i % 2 == 0;
            c.octaves.low = -1;
            c.octaves.high = i as i8 + 1;
        }
        for scope in MixScope::OPTIONS {
            let target = MixerScene::capture_scoped(&destination, scope);
            assert!(target.valid());
            assert_eq!(target, MixerScene::unpack(target.pack()));
            assert_eq!(scope, MixScope::try_from(String::from(scope)).unwrap());
        }
        let target = MixerScene::capture_scoped(&destination, MixScope::Harmony);
        let bar = live.meter.steps_per_bar() * crate::sequencing::PULSES_PER_STEP;
        let mut fade = SceneFade::start(9, 0, 2, target.scope, &live);
        live.channels[2].transpose = -7;
        let original = live;
        assert!(fade.advance(bar, &target, &mut live));
        assert_eq!(live, original);
        assert!(fade.advance(2 * bar, &target, &mut live));
        destination.channels[2].transpose = -7;
        assert_eq!(live, destination);
    }

    #[test]
    fn synth_fade_moves_knobs_and_switches_the_model_at_the_final_downbeat() {
        let mut live = Performance::default();
        live.channels[2].engine = 3;
        live.channels[2].harmonics = 20;
        live.channels[2].shaping.fm = -75;
        let mut destination = live;
        destination.channels[2].engine = 19;
        destination.channels[2].harmonics = 80;
        destination.channels[2].shaping.fm = 25;
        let target = MixerScene::capture_scoped(&destination, MixScope::Synth);
        assert_eq!(target, MixerScene::unpack(target.pack()));
        let bar = live.meter.steps_per_bar() * crate::sequencing::PULSES_PER_STEP;
        let mut fade = SceneFade::start(9, 0, 2, target.scope, &live);
        live.channels[2].pan = -55;
        assert!(fade.advance(bar, &target, &mut live));
        let channel = live.channels[2];
        assert_eq!(
            (channel.engine, channel.harmonics, channel.shaping.fm),
            (3, 50, -25)
        );
        assert_eq!(channel.pan, -55);
        assert!(fade.advance(2 * bar, &target, &mut live));
        destination.channels[2].pan = -55;
        assert_eq!(live, destination);
        assert_eq!(fade.current().synth, target.synth);
    }

    #[test]
    fn recall_preserves_current_notes_transport_and_instruments() {
        let original = Performance::default();
        let scene = MixerScene::capture(&original);
        let mut live = original;
        live.patterns[2] = Some([47; 16].into());
        live.tempo = 133;
        live.channels[2].engine = 4;
        let expected = live;
        live.channels[2].delay_send = 23;
        live.channels[2].reverb_send = 0;
        live.channels[2].pan = 80;
        live.channels[2].mute = true;
        live.channels[3].solo = true;
        live.master = 10;
        live.reverb = 5;
        scene.recall(&mut live);
        assert_eq!(live, expected);
    }
    #[test]
    fn routed_scene_switches_latch_at_bars_and_resume_from_checkpoint() {
        use crate::{
            control_clock::ControlClock,
            scene::{MixScope, MixerScene, RoutedBlend},
            sequencing::PULSES_PER_STEP,
        };
        let mut live = Performance::default();
        let start = MixerScene::capture_scoped(&live, MixScope::Mutes);
        live.channels[0].mute = true;
        live.channels[1].solo = true;
        let target = MixerScene::capture_scoped(&live, MixScope::Mutes);
        live = Performance::default();
        live.routed_blend = Some(RoutedBlend {
            start,
            target,
            slot: 1,
        });
        live.scene_position = 100;
        let mut clock = ControlClock::default();
        let resolve = |clock: &mut ControlClock, base: &Performance, pulse| {
            let mut mix = None;
            clock.route_grid_into(base, &mut mix, None, pulse);
            let state = mix.unwrap();
            (state.channels[0].mute, state.channels[1].solo)
        };
        assert_eq!(resolve(&mut clock, &live, Some(1)), (false, false));
        let bar = 16 * PULSES_PER_STEP;
        assert_eq!(resolve(&mut clock, &live, Some(bar)), (true, true));
        live.scene_position = 0;
        let mut restored: ControlClock =
            serde_json::from_slice(&serde_json::to_vec(&clock).unwrap()).unwrap();
        assert_eq!(resolve(&mut restored, &live, None), (true, true));
        assert_eq!(resolve(&mut restored, &live, Some(bar * 2)), (false, false));
        live.running = false;
        live.scene_position = 100;
        assert_eq!(resolve(&mut restored, &live, None), (true, true));
    }
}
