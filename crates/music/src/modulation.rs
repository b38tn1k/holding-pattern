use crate::{Parameter, VOICES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Harmonics,
    Timbre,
    Morph,
    Gain,
    Delay,
    Reverb,
}

impl Target {
    pub const ALL: [Self; 6] = [
        Self::Harmonics,
        Self::Timbre,
        Self::Morph,
        Self::Gain,
        Self::Delay,
        Self::Reverb,
    ];

    pub fn name(self) -> &'static str {
        self.parameter().descriptor().name
    }

    pub fn parameter(self) -> Parameter {
        match self {
            Self::Harmonics => Parameter::Harmonics,
            Self::Timbre => Parameter::Timbre,
            Self::Morph => Parameter::Morph,
            Self::Gain => Parameter::Gain,
            Self::Delay => Parameter::Delay,
            Self::Reverb => Parameter::Reverb,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assignment {
    pub target: Target,
    pub value: u8,
}

pub const MAX_FILTER_STEP: u8 = 121;

/// Cutoffs move in semitones over ten octaves. Zero bypasses the stage.
pub fn filter_hz(step: u8, high_pass: bool) -> Option<f32> {
    if step == 0 {
        return None;
    }
    let step = step.min(MAX_FILTER_STEP);
    let semitones = if high_pass {
        step - 1
    } else {
        MAX_FILTER_STEP - step
    };
    Some(20.0 * 2.0f32.powf(f32::from(semitones) / 12.0))
}
fn filters_off(value: &[u8; 2]) -> bool {
    *value == [0; 2]
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VoiceSteal {
    #[default]
    Oldest,
    Lowest,
    Highest,
}

impl VoiceSteal {
    pub const ALL: [Self; 3] = [Self::Oldest, Self::Lowest, Self::Highest];
    pub fn name(self) -> &'static str {
        match self {
            Self::Oldest => "Oldest",
            Self::Lowest => "Lowest pitch",
            Self::Highest => "Highest pitch",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlaybackMode {
    #[default]
    Forward,
    Reverse,
    Loop,
    ReverseLoop,
}

impl PlaybackMode {
    pub const ALL: [Self; 4] = [Self::Forward, Self::Reverse, Self::Loop, Self::ReverseLoop];
    pub fn name(self) -> &'static str {
        match self {
            Self::Forward => "Forward",
            Self::Reverse => "Reverse",
            Self::Loop => "Loop",
            Self::ReverseLoop => "Reverse loop",
        }
    }
    pub fn looping(self) -> bool {
        matches!(self, Self::Loop | Self::ReverseLoop)
    }
    pub fn reversed(self) -> bool {
        matches!(self, Self::Reverse | Self::ReverseLoop)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SampleRegion {
    pub start: u8,
    pub end: u8,
    pub mode: PlaybackMode,
}

impl SampleRegion {
    pub const FULL: Self = Self {
        start: 0,
        end: 100,
        mode: PlaybackMode::Forward,
    };
    pub fn is_full(&self) -> bool {
        *self == Self::FULL
    }
    pub fn valid(self) -> bool {
        self.start < self.end && self.end <= 100
    }
}

impl Default for SampleRegion {
    fn default() -> Self {
        Self::FULL
    }
}

/// Attack, decay and release in 10 ms units; sustain in percent.
pub const FLAT_SAMPLE_ENVELOPE: [u8; 4] = [0, 0, 100, 0];
pub const fn flat_sample_envelope() -> [u8; 4] {
    FLAT_SAMPLE_ENVELOPE
}
pub fn sample_envelope_is_flat(shape: &[u8; 4]) -> bool {
    *shape == FLAT_SAMPLE_ENVELOPE
}

pub const CHOKE_GROUPS: u8 = 8;

pub const SAMPLE_SLOTS: u8 =
    (crate::parameters::USER_SAMPLE_SLOTS + crate::parameters::FACTORY_SAMPLE_NAMES.len()) as u8;

pub(crate) fn is_zero(slot: &u8) -> bool {
    *slot == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Channel {
    #[serde(default, skip_serializing_if = "is_centered")]
    pub cv_value: i8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sample_slot: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub midi_channel: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub midi_input: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub morph_position: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub choke_group: u8,
    #[serde(
        default = "flat_sample_envelope",
        skip_serializing_if = "sample_envelope_is_flat"
    )]
    pub sample_envelope: [u8; 4],
    #[serde(default, skip_serializing_if = "SampleRegion::is_full")]
    pub sample_region: SampleRegion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator_role: Option<u8>,
    #[serde(
        default,
        skip_serializing_if = "crate::pattern::PatternSource::is_written"
    )]
    pub pattern_source: crate::pattern::PatternSource,
    #[serde(default)]
    pub drive: u8,
    #[serde(default)]
    pub rate: crate::sequencing::TrackRate,
    #[serde(default, skip_serializing_if = "filters_off")]
    pub filters: [u8; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub euclidean_hits: Option<u8>,
    #[serde(
        default = "crate::pattern::default_register_tap",
        skip_serializing_if = "crate::pattern::is_default_register_tap"
    )]
    pub register_tap: u8,
    #[serde(default, skip_serializing_if = "crate::modulation::is_zero")]
    pub accent_depth: u8,
    #[serde(
        default = "crate::modulation::full_percent",
        skip_serializing_if = "crate::modulation::is_full_percent"
    )]
    pub trigger_chance: u8,
    #[serde(default, skip_serializing_if = "is_centered")]
    pub ratchet_shift: i8,
    #[serde(
        default,
        skip_serializing_if = "crate::harmony::ChordVoice::is_nearest"
    )]
    pub chord_voice: crate::harmony::ChordVoice,
    #[serde(default, skip_serializing_if = "crate::harmony::OctaveRange::is_full")]
    pub octaves: crate::harmony::OctaveRange,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voice_leading: bool,
    #[serde(default)]
    pub key: crate::harmony::Key,
    #[serde(default)]
    pub pitch_mode: crate::harmony::PitchMode,
    #[serde(default = "full_percent")]
    pub delay_send: u8,
    #[serde(default = "full_percent")]
    pub reverb_send: u8,
    #[serde(default)]
    pub shaping: crate::preset::Shaping,
    pub engine: u8,
    pub gain: u8,
    pub pan: i8,
    pub harmonics: u8,
    pub timbre: u8,
    pub morph: u8,
    pub transpose: i8,
    pub rotation: u8,
    pub mute: bool,
    #[serde(default)]
    pub solo: bool,
    pub freeze: bool,
    pub mutations: u32,
    #[serde(default)]
    pub dual_voice: bool,
    #[serde(default)]
    pub voice_steal: VoiceSteal,
    #[serde(default)]
    pub retrigger_pitch: bool,
}

pub(crate) const fn full_percent() -> u8 {
    100
}

pub(crate) fn is_centered(value: &i8) -> bool {
    *value == 0
}

pub(crate) fn is_full_percent(value: &u8) -> bool {
    *value == 100
}

impl Channel {
    pub fn role(&self, slot: usize) -> usize {
        self.generator_role.map_or(slot, usize::from)
    }

    const fn new(engine: u8, gain: u8, pan: i8, harmonics: u8, timbre: u8, morph: u8) -> Self {
        Self {
            engine,
            sample_slot: 0,
            midi_channel: 0,
            midi_input: 0,
            morph_position: 0,
            cv_value: 0,
            choke_group: 0,
            sample_envelope: FLAT_SAMPLE_ENVELOPE,
            sample_region: SampleRegion::FULL,
            generator_role: None,
            pattern_source: crate::pattern::PatternSource::Written,
            euclidean_hits: None,
            chord_voice: crate::harmony::ChordVoice::Nearest,
            register_tap: crate::pattern::default_register_tap(),
            accent_depth: 0,
            trigger_chance: 100,
            ratchet_shift: 0,
            drive: 0,
            rate: crate::sequencing::TrackRate::Auto,
            filters: [0; 2],
            gain,
            pan,
            harmonics,
            timbre,
            morph,
            transpose: 0,
            rotation: 0,
            mute: false,
            solo: false,
            freeze: false,
            mutations: 0,
            dual_voice: false,
            voice_steal: VoiceSteal::Oldest,
            retrigger_pitch: false,
            key: crate::harmony::Key {
                root: 0,
                scale: crate::harmony::Scale::Minor,
                custom: crate::harmony::PitchClasses::MINOR,
            },
            pitch_mode: crate::harmony::PitchMode::Auto,
            octaves: crate::harmony::OctaveRange::FULL,
            voice_leading: false,
            delay_send: full_percent(),
            reverb_send: full_percent(),
            shaping: crate::preset::Shaping::DEFAULT,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DelayTime {
    #[default]
    Classic,
    Free,
    Sixteenth,
    Eighth,
    DottedEighth,
    Quarter,
    Half,
}

impl DelayTime {
    pub const ALL: [Self; 7] = [
        Self::Classic,
        Self::Free,
        Self::Sixteenth,
        Self::Eighth,
        Self::DottedEighth,
        Self::Quarter,
        Self::Half,
    ];
    pub fn name(self) -> &'static str {
        ["Classic", "Free", "1/16", "1/8", "Dotted 1/8", "1/4", "1/2"][self as usize]
    }
    pub fn seconds(self, tempo: u8, free_time: u8) -> [f32; 2] {
        let beat = 60.0 / f32::from(tempo.clamp(50, 200));
        let time = match self {
            Self::Classic => return [0.1875, 0.28125],
            Self::Free => f32::from(free_time.clamp(1, 200)) / 200.0,
            Self::Sixteenth => beat / 4.0,
            Self::Eighth => beat / 2.0,
            Self::DottedEighth => beat * 0.75,
            Self::Quarter => beat,
            Self::Half => beat * 2.0,
        };
        [time; 2]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DelayLoop {
    pub time: DelayTime,
    pub free_time: u8,
    pub feedback: u8,
    pub crossfeed: u8,
    pub low_pass: u8,
}

impl Default for DelayLoop {
    fn default() -> Self {
        Self {
            time: DelayTime::Classic,
            free_time: 50,
            feedback: 28,
            crossfeed: 100,
            low_pass: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Performance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routed_blend: Option<crate::scene::RoutedBlend>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scene_position: u8,
    #[serde(
        default,
        skip_serializing_if = "crate::note_routing::ClockRoute::is_adapter"
    )]
    pub clock_route: crate::note_routing::ClockRoute,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cv_routes: Option<crate::cv_routing::Routes>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_routes: Option<crate::note_routing::Routes>,
    pub channel_count: u8,
    #[serde(default, skip_serializing_if = "macro_inputs_zero")]
    pub macro_inputs: [u8; 2],
    #[serde(
        default,
        skip_serializing_if = "crate::scene_macros::MacroTargets::empty"
    )]
    pub macro_targets: crate::scene_macros::MacroTargets,
    #[serde(default = "center_xy", skip_serializing_if = "xy_centered")]
    pub touch_xy: [u8; 2],
    #[serde(default, skip_serializing_if = "crate::gesture::XyLoop::is_empty")]
    pub xy_loop: crate::gesture::XyLoop,
    /// Momentary panel inputs always start released on project load.
    #[serde(skip)]
    pub held_buttons: u16,
    #[serde(skip)]
    pub cv_millivolts: [i16; 8],
    #[serde(skip)]
    pub gate_levels: u8,
    #[serde(default, skip_serializing_if = "crate::gesture::Gesture::is_empty")]
    pub gesture: crate::gesture::Gesture,
    #[serde(default)]
    pub routes: [[Route; 2]; VOICES],
    #[serde(default)]
    pub control_rate: ControlRate,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default)]
    pub key: crate::harmony::Key,
    #[serde(default)]
    pub key_boundary: crate::harmony::Boundary,
    #[serde(
        default,
        skip_serializing_if = "crate::harmony::Progression::is_default"
    )]
    pub progression: crate::harmony::Progression,
    /// Live restart request counter; opening a project starts a fresh transport.
    #[serde(skip)]
    pub restart: u32,
    pub patterns: [Option<crate::pattern::Pattern>; VOICES],
    #[serde(default)]
    pub generator_mask: u8,
    #[serde(default)]
    pub expression: [crate::pattern::StepExpression; VOICES],
    #[serde(default = "default_lengths")]
    pub lengths: [u8; VOICES],
    #[serde(default)]
    pub offsets: [u8; VOICES],
    pub channels: [Channel; VOICES],
    pub tempo: u8,
    #[serde(default = "straight_swing")]
    pub swing: u8,
    #[serde(default)]
    pub meter: crate::sequencing::Meter,
    #[serde(default)]
    pub chorus: u8,
    #[serde(default)]
    pub saturation: u8,
    pub master: u8,
    #[serde(default)]
    pub delay_loop: DelayLoop,
    pub delay: u8,
    pub reverb: u8,
    pub running: bool,
}

fn center_xy() -> [u8; 2] {
    [50, 50]
}
fn xy_centered(v: &[u8; 2]) -> bool {
    *v == center_xy()
}

fn macro_inputs_zero(values: &[u8; 2]) -> bool {
    *values == [0, 0]
}
impl Performance {
    /// Named macro values override the two simple controls while their banks are enabled.
    pub fn with_macro_controls(
        mut self,
        banks: &[Option<crate::macros::PerformanceMacro>; 2],
        assignments: [Parameter; 2],
        voice: usize,
    ) -> Self {
        self.macro_targets =
            crate::scene_macros::MacroTargets::for_controls(banks, assignments, voice);
        self.macro_inputs = self.effective_macro_inputs(banks);
        self
    }

    pub fn effective_macro_inputs(
        &self,
        banks: &[Option<crate::macros::PerformanceMacro>; 2],
    ) -> [u8; 2] {
        std::array::from_fn(|i| {
            banks[i]
                .as_ref()
                .filter(|m| m.enabled)
                .map_or(self.macro_inputs[i], |m| m.value)
        })
    }
    pub fn active_pattern(&self, voice: usize) -> Option<&crate::pattern::Pattern> {
        self.patterns[voice]
            .as_ref()
            .filter(|_| self.generator_mask & (1 << voice) == 0)
    }
    pub fn active_channels(&self) -> usize {
        usize::from(self.channel_count).clamp(1, VOICES)
    }
}

const fn default_seed() -> u64 {
    crate::persistence::DEFAULT_SEED
}

const fn default_lengths() -> [u8; VOICES] {
    [16, 16, 16, 12, 16, 16, 16, 16]
}

const fn straight_swing() -> u8 {
    50
}

impl Default for Performance {
    fn default() -> Self {
        Self {
            routed_blend: None,
            scene_position: 0,
            clock_route: Default::default(),
            cv_routes: None,
            note_routes: None,
            macro_inputs: [0; 2],
            macro_targets: Default::default(),
            touch_xy: center_xy(),
            xy_loop: Default::default(),
            held_buttons: 0,
            cv_millivolts: [0; 8],
            gate_levels: 0,
            channel_count: crate::DEFAULT_CHANNELS,
            gesture: Default::default(),
            routes: Default::default(),
            control_rate: Default::default(),
            seed: default_seed(),
            restart: 0,
            key: Default::default(),
            key_boundary: Default::default(),
            progression: Default::default(),
            patterns: [None; VOICES],
            generator_mask: 0,
            expression: Default::default(),
            lengths: default_lengths(),
            offsets: [0; VOICES],
            channels: [
                Channel::new(21, 86, 0, 48, 40, 46),
                Channel::new(23, 54, 32, 48, 62, 42),
                Channel::new(0, 60, -28, 44, 56, 44),
                Channel::new(6, 44, 35, 52, 45, 50),
                Channel::new(8, 48, -16, 55, 46, 60),
                Channel::new(2, 44, 16, 48, 50, 50),
                Channel::new(11, 40, -32, 54, 52, 42),
                Channel::new(1, 42, 28, 48, 54, 46),
            ],
            tempo: 124,
            swing: straight_swing(),
            meter: Default::default(),
            chorus: 0,
            saturation: 0,
            master: 76,
            delay_loop: Default::default(),
            delay: 20,
            reverb: 17,
            running: true,
        }
    }
}

impl Performance {
    pub fn assign(&mut self, channel: usize, assignment: Assignment) {
        assignment
            .target
            .parameter()
            .set(self, channel, i16::from(assignment.value));
    }

    pub fn value(&self, channel: usize, target: Target) -> u8 {
        target.parameter().value(self, channel) as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wave {
    #[default]
    Off,
    Sine,
    Triangle,
    Square,
    Sawtooth,
    SampleHold,
    SmoothRandom,
    Gesture,
    Chaos,
    Envelope,
    NotePitch,
    Velocity,
    Accent,
    AttackDecay,
    Adsr,
    RandomWalk,
    BeatPhase,
    BarPhase,
    SequencePosition,
    Steps,
    ClockPulse,
    Function,
    MacroA,
    MacroB,
    ButtonUp,
    ButtonDown,
    ButtonLeft,
    ButtonRight,
    ButtonBack,
    ButtonEsc,
    ButtonView,
    ButtonPower,
    ButtonEdit,
    ButtonRun,
    ButtonOk,
    TouchX,
    TouchY,
    EnigmaRegister,
    AnalogTap,
    GeneratorPitch,
    CvInput,
    GateInput,
}
impl Wave {
    pub const ALL: [Self; 42] = [
        Self::Off,
        Self::Sine,
        Self::Triangle,
        Self::Square,
        Self::Sawtooth,
        Self::SampleHold,
        Self::SmoothRandom,
        Self::Gesture,
        Self::Chaos,
        Self::Envelope,
        Self::NotePitch,
        Self::Velocity,
        Self::Accent,
        Self::AttackDecay,
        Self::Adsr,
        Self::RandomWalk,
        Self::BeatPhase,
        Self::BarPhase,
        Self::SequencePosition,
        Self::Steps,
        Self::ClockPulse,
        Self::Function,
        Self::MacroA,
        Self::MacroB,
        Self::ButtonUp,
        Self::ButtonDown,
        Self::ButtonLeft,
        Self::ButtonRight,
        Self::ButtonBack,
        Self::ButtonEsc,
        Self::ButtonView,
        Self::ButtonPower,
        Self::ButtonEdit,
        Self::ButtonRun,
        Self::ButtonOk,
        Self::TouchX,
        Self::TouchY,
        Self::EnigmaRegister,
        Self::AnalogTap,
        Self::GeneratorPitch,
        Self::CvInput,
        Self::GateInput,
    ];
    pub fn name(self) -> &'static str {
        [
            "Off",
            "Sine",
            "Triangle",
            "Square",
            "Sawtooth",
            "Sample & hold",
            "Smooth random",
            "Gesture",
            "Logistic chaos",
            "Gen envelope",
            "Note pitch",
            "Velocity",
            "Note accent",
            "Attack-decay",
            "Gate ADSR",
            "Random walk",
            "Beat phase",
            "Bar phase",
            "Sequence pos",
            "Step mod",
            "Clock pulse",
            "Function",
            "Macro A",
            "Macro B",
            "Button Up",
            "Button Down",
            "Button Left",
            "Button Right",
            "Button Back",
            "Button Esc",
            "Button View",
            "Button Power",
            "Button Edit",
            "Button Run",
            "Button Ok",
            "Touch X",
            "Touch Y",
            "Enigma register",
            "Analog tap",
            "Generator pitch",
            "CV input",
            "Gate input",
        ][self as usize]
    }
    pub fn external(self) -> bool {
        matches!(self, Self::CvInput | Self::GateInput)
    }

    pub fn uses_generator(self) -> bool {
        matches!(
            self,
            Self::EnigmaRegister | Self::AnalogTap | Self::GeneratorPitch
        )
    }

    pub fn touch_axis(self) -> Option<usize> {
        match self {
            Self::TouchX => Some(0),
            Self::TouchY => Some(1),
            _ => None,
        }
    }

    /// Bit positions match the panel controls. Code 10 exits the desktop simulator.
    pub fn button_mask(self) -> Option<u16> {
        let code = match self {
            Self::ButtonUp => 0,
            Self::ButtonDown => 1,
            Self::ButtonLeft => 2,
            Self::ButtonRight => 3,
            Self::ButtonBack => 4,
            Self::ButtonEsc => 5,
            Self::ButtonView => 6,
            Self::ButtonPower => 7,
            Self::ButtonEdit => 8,
            Self::ButtonRun => 9,
            Self::ButtonOk => 11,
            _ => return None,
        };
        Some(1 << code)
    }

    pub fn uses_points(self) -> bool {
        matches!(self, Self::Steps | Self::Function)
    }
    pub fn is_gate_envelope(self) -> bool {
        matches!(self, Self::AttackDecay | Self::Adsr)
    }
    pub fn follows_note(self) -> bool {
        self.is_gate_envelope() || matches!(self, Self::NotePitch | Self::Velocity | Self::Accent)
    }

    pub fn note_value(self, event: &crate::Event) -> Option<f64> {
        let unit = match self {
            Self::NotePitch => f64::from(event.note.clamp(0, 127)) / 127.0,
            Self::Velocity => f64::from(event.velocity.min(127)) / 127.0,
            Self::Accent => f64::from(event.accent.min(100)) / 100.0,
            _ => return None,
        };
        Some(2.0 * unit - 1.0)
    }

    pub fn sample(
        self,
        phase: f64,
        cycle: u64,
        stream: u64,
        gesture: &crate::gesture::Gesture,
    ) -> f64 {
        // Index the seeded sequence directly so every control rate reaches the same knots.
        let word_at = |index: u64| {
            crate::generative::Random(stream.wrapping_add(index.wrapping_mul(0x9e3779b97f4a7c15)))
                .next_word()
        };
        let knot = |index| (word_at(index) >> 32) as f64 * (2.0 / f64::from(u32::MAX)) - 1.0;
        match self {
            Self::Off
            | Self::NotePitch
            | Self::Velocity
            | Self::Accent
            | Self::SequencePosition
            | Self::Steps
            | Self::ClockPulse
            | Self::Function
            | Self::MacroA
            | Self::MacroB
            | Self::ButtonUp
            | Self::ButtonDown
            | Self::ButtonLeft
            | Self::ButtonRight
            | Self::ButtonBack
            | Self::ButtonEsc
            | Self::ButtonView
            | Self::ButtonPower
            | Self::ButtonEdit
            | Self::ButtonRun
            | Self::ButtonOk
            | Self::TouchX
            | Self::TouchY
            | Self::EnigmaRegister
            | Self::AnalogTap
            | Self::GeneratorPitch
            | Self::CvInput
            | Self::GateInput
            | Self::AttackDecay
            | Self::Adsr => 0.0,
            Self::Gesture => {
                f64::from(gesture.value(((phase * 16.0) as usize).min(15))) / 50.0 - 1.0
            }
            Self::Sine => (phase * std::f64::consts::TAU).sin(),
            Self::Sawtooth | Self::BeatPhase | Self::BarPhase => 2.0 * phase - 1.0,
            Self::SampleHold => knot(cycle),
            Self::RandomWalk => {
                // Replace one of eight signs each cycle. Their sum moves one step up,
                // down, or stays put. Adjacent words reconstruct the walk at any beat.
                let group = cycle / 8;
                let mask = (1_u8 << (cycle % 8)) - 1;
                let previous = word_at(group) as u8;
                let next = word_at(group + 1) as u8;
                let signs = (previous & !mask) | (next & mask);
                f64::from(signs.count_ones()) * 0.25 - 1.0
            }
            Self::Chaos => {
                // Each sixteen-cycle segment has a seed-addressable initial condition.
                // Connecting adjacent knots also keeps the reseed boundary continuous.
                let initial = |segment| 0.5 + 0.4 * knot(segment);
                let logistic = |x: f64| 3.97 * x * (1.0 - x);
                let step = cycle % 16;
                let mut x = initial(cycle / 16);
                for _ in 0..step {
                    x = logistic(x);
                }
                let next = if step == 15 {
                    initial(cycle.wrapping_add(1) / 16)
                } else {
                    logistic(x)
                };
                (x + (next - x) * phase) * 2.0 - 1.0
            }
            Self::Envelope => {
                // Independent seed draws set attack length, peak and release end in each cycle.
                let index = cycle.wrapping_mul(3);
                let attack = 0.35 + 0.25 * knot(index);
                let peak = 0.75 + 0.25 * knot(index.wrapping_add(1));
                let end = 0.86 + 0.14 * knot(index.wrapping_add(2));
                let level = if phase < attack {
                    phase / attack
                } else {
                    ((end - phase) / (end - attack)).max(0.0)
                };
                2.0 * level * peak - 1.0
            }
            Self::SmoothRandom => {
                let start = knot(cycle);
                let end = knot(cycle.wrapping_add(1));
                start + (end - start) * phase * phase * (3.0 - 2.0 * phase)
            }
            Self::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            Self::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Curve {
    #[default]
    Linear,
    Square,
    Root,
}

impl Curve {
    pub const ALL: [Self; 3] = [Self::Linear, Self::Square, Self::Root];
    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Square => "Squared",
            Self::Root => "Square root",
        }
    }
    pub(crate) fn shape(self, x: f64) -> f64 {
        match self {
            Self::Linear => x,
            Self::Square => x * x.abs(),
            Self::Root => x.abs().sqrt().copysign(x),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Combine {
    #[default]
    Add,
    Multiply,
    Replace,
}
impl Combine {
    pub const ALL: [Self; 3] = [Self::Add, Self::Multiply, Self::Replace];
    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Multiply => "Multiply",
            Self::Replace => "Replace",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StepMod {
    pub length: u8,
    pub levels: [u8; 16],
}
impl Default for StepMod {
    fn default() -> Self {
        Self {
            length: 16,
            levels: [50; 16],
        }
    }
}
impl StepMod {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    fn sample(&self, phase: f64, interpolate: bool) -> f64 {
        let length = usize::from(self.length.clamp(1, 16));
        let position = phase * length as f64;
        let step = (position as usize).min(length - 1);
        let start = f64::from(self.levels[step]);
        let level = if interpolate {
            let next = f64::from(self.levels[(step + 1) % length]);
            start + (next - start) * (position - step as f64)
        } else {
            start
        };
        level / 50.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Route {
    /// None follows the destination instrument, including after instrument transfer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generator_voice: Option<u8>,
    /// One-based CV or gate jack on the input provider.
    #[serde(default = "first_input", skip_serializing_if = "is_first_input")]
    pub input_port: u8,
    #[serde(skip_serializing_if = "crate::sequencing::TrackRate::is_auto")]
    pub clock_rate: crate::sequencing::TrackRate,
    #[serde(skip_serializing_if = "StepMod::is_default")]
    pub steps: StepMod,
    /// Attack, decay and release use 10 ms units; sustain is a percentage.
    #[serde(skip_serializing_if = "default_envelope")]
    pub envelope: [u8; 4],
    /// Milliseconds to slew through one complete destination range.
    #[serde(skip_serializing_if = "smoothing_off")]
    pub slew_ms: u16,
    #[serde(skip_serializing_if = "full_range")]
    pub limits: [u8; 2],
    pub combine: Combine,
    pub enabled: bool,
    pub unipolar: bool,
    pub curve: Curve,
    pub offset: i8,
    pub source: Wave,
    pub target: Parameter,
    pub depth: i8,
    pub beats: u8,
}

const DEFAULT_ENVELOPE: [u8; 4] = [2, 10, 60, 16];
fn default_envelope(shape: &[u8; 4]) -> bool {
    *shape == DEFAULT_ENVELOPE
}

fn first_input() -> u8 {
    1
}
fn is_first_input(port: &u8) -> bool {
    *port == 1
}

fn full_range(limits: &[u8; 2]) -> bool {
    *limits == [0, 100]
}

fn smoothing_off(ms: &u16) -> bool {
    *ms == 0
}

impl Default for Route {
    fn default() -> Self {
        Self {
            generator_voice: None,
            input_port: 1,
            clock_rate: Default::default(),
            steps: StepMod::default(),
            envelope: DEFAULT_ENVELOPE,
            slew_ms: 0,
            limits: [0, 100],
            combine: Combine::Add,
            enabled: true,
            unipolar: false,
            curve: Curve::Linear,
            offset: 0,
            source: Wave::Off,
            target: Parameter::Timbre,
            depth: 25,
            beats: 1,
        }
    }
}

impl Route {
    pub const WORDS: usize = 5;

    /// Fixed-size audio transfer for live routing and saved scene recalls.
    pub fn pack(self) -> [u64; Self::WORDS] {
        let [lo, hi] = self.slew_ms.to_le_bytes();
        let levels = self.steps.levels.as_chunks::<8>().0;
        [
            u64::from_le_bytes([
                self.source as u8,
                self.target as u8,
                self.curve as u8,
                self.combine as u8,
                self.depth as u8,
                self.offset as u8,
                self.beats,
                u8::from(self.enabled) | (u8::from(self.unipolar) << 1),
            ]),
            u64::from_le_bytes([
                self.input_port,
                self.generator_voice.unwrap_or(255),
                self.clock_rate as u8,
                self.steps.length,
                self.limits[0],
                self.limits[1],
                lo,
                hi,
            ]),
            u64::from(u32::from_le_bytes(self.envelope)),
            u64::from_le_bytes(levels[0]),
            u64::from_le_bytes(levels[1]),
        ]
    }

    pub fn unpack(words: [u64; Self::WORDS]) -> Self {
        let [source, target, curve, combine, depth, offset, beats, flags] = words[0].to_le_bytes();
        let [input_port, voice, rate, length, low, high, lo, hi] = words[1].to_le_bytes();
        let mut levels = [0; 16];
        levels[..8].copy_from_slice(&words[3].to_le_bytes());
        levels[8..].copy_from_slice(&words[4].to_le_bytes());
        Self {
            source: Wave::ALL[usize::from(source)],
            target: Parameter::ALL[usize::from(target)],
            curve: Curve::ALL[usize::from(curve)],
            combine: Combine::ALL[usize::from(combine)],
            depth: depth as i8,
            offset: offset as i8,
            beats,
            enabled: flags & 1 != 0,
            unipolar: flags & 2 != 0,
            input_port,
            generator_voice: (voice != 255).then_some(voice),
            clock_rate: crate::sequencing::TrackRate::ALL[usize::from(rate)],
            steps: StepMod { length, levels },
            limits: [low, high],
            slew_ms: u16::from_le_bytes([lo, hi]),
            envelope: (words[2] as u32).to_le_bytes(),
        }
    }
    pub const TARGETS: [Parameter; 38] = [
        Parameter::Timbre,
        Parameter::Morph,
        Parameter::Harmonics,
        Parameter::Gain,
        Parameter::Pan,
        Parameter::Pitch,
        Parameter::Drive,
        Parameter::LowPass,
        Parameter::HighPass,
        Parameter::DelaySend,
        Parameter::ReverbSend,
        Parameter::Decay,
        Parameter::Lpg,
        Parameter::Fm,
        Parameter::Aux,
        Parameter::Model,
        Parameter::MorphPosition,
        Parameter::Length,
        Parameter::TrackRate,
        Parameter::PhaseOffset,
        Parameter::Rotation,
        Parameter::EuclideanHits,
        Parameter::RegisterTap,
        Parameter::AccentDepth,
        Parameter::TriggerChance,
        Parameter::Master,
        Parameter::Delay,
        Parameter::Reverb,
        Parameter::Chorus,
        Parameter::Saturation,
        Parameter::DelayFeedback,
        Parameter::DelayCrossfeed,
        Parameter::DelayLowPass,
        Parameter::DelayTime,
        Parameter::DelayFreeTime,
        Parameter::CvValue,
        Parameter::RatchetShift,
        Parameter::ScenePosition,
    ];
    pub const SLEW_TIMES: [u16; 6] = [0, 10, 50, 100, 250, 1000];
    pub const PERIODS: [u8; 4] = [1, 2, 4, 8];
    /// Signed change in native parameter units. Clamp after summing both slots.
    pub fn displacement(
        self,
        phase: f64,
        cycle: u64,
        stream: u64,
        gesture: &crate::gesture::Gesture,
    ) -> i16 {
        if !self.enabled || self.source == Wave::Off {
            return 0;
        }
        let wave = if self.source.uses_points() {
            self.steps.sample(phase, self.source == Wave::Function)
        } else {
            self.source.sample(phase, cycle, stream, gesture)
        };
        self.scale_input(wave)
    }

    pub fn scale_input(self, wave: f64) -> i16 {
        let input = if self.unipolar {
            (wave + 1.0) * 0.5
        } else {
            wave
        };
        let percent = self.curve.shape(input) * f64::from(self.depth) + f64::from(self.offset);
        let descriptor = self.target.descriptor();
        (percent * f64::from(descriptor.max - descriptor.min) / 100.0).round() as i16
    }
    /// Combine in slot order, leaving descriptor clamping to the final write.
    pub fn apply(self, current: i16, displacement: i16) -> i16 {
        if !self.enabled || self.source == Wave::Off {
            return current;
        }
        let desc = self.target.descriptor();
        let combined = match self.combine {
            Combine::Add => current + displacement,
            Combine::Multiply => {
                current
                    + (f64::from(current) * f64::from(displacement)
                        / f64::from(desc.max - desc.min))
                    .round() as i16
            }
            Combine::Replace => desc.min + displacement,
        };
        if full_range(&self.limits) {
            return combined;
        }
        let [low, high] = self.limits.map(|pct| {
            desc.min + ((i32::from(desc.max - desc.min) * i32::from(pct) + 50) / 100) as i16
        });
        combined.clamp(low, high)
    }

    pub fn valid(self) -> bool {
        (1..=8).contains(&self.input_port)
            && self.generator_voice.is_none_or(|v| usize::from(v) < VOICES)
            && (1..=16).contains(&self.steps.length)
            && self.steps.levels.iter().all(|&level| level <= 100)
            && self.envelope[2] <= 100
            && (-100..=100).contains(&self.offset)
            && Self::TARGETS.contains(&self.target)
            && Self::PERIODS.contains(&self.beats)
            && Self::SLEW_TIMES.contains(&self.slew_ms)
            && self.limits[0] <= self.limits[1]
            && self.limits[1] <= 100
            && (-100..=100).contains(&self.depth)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ControlRate {
    Hz250,
    Hz500,
    #[default]
    Hz1000,
    Hz2000,
}
impl ControlRate {
    pub const ALL: [Self; 4] = [Self::Hz250, Self::Hz500, Self::Hz1000, Self::Hz2000];
    pub fn hz(self) -> u32 {
        [250, 500, 1000, 2000][self as usize]
    }
}
