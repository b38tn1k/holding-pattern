//! Parameter addresses shared by panel, macro and musical commands.
mod choices;
pub use choices::{FACTORY_SAMPLE_NAMES, MODELS, USER_SAMPLE_SLOTS};

use crate::Performance;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    Integer,
    Choice,
    Switch,
}

/// Current DSP update policy. Channel and master one-poles use coefficients
/// 0.01 and 0.005 respectively at the engine's 48 kHz sample rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    Block,
    NextEvent,
    DelayTimeGlide,
    OnePoleChannel,
    OnePoleMaster,
    /// Cutoff smoothing per DSP block and bypass crossfade per sample.
    SmoothedFilter,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Descriptor {
    pub id: Parameter,
    pub name: &'static str,
    pub description: &'static str,
    pub unit: &'static str,
    pub kind: ValueType,
    pub min: i16,
    pub max: i16,
    pub step: i16,
    pub response: Response,
}

impl Descriptor {
    /// Continuous numeric controls use linear scaling in the parameter's unit.
    pub fn normalize(&self, value: i16) -> f32 {
        f32::from(value.clamp(self.min, self.max) - self.min) / f32::from(self.max - self.min)
    }
    pub fn default_for(&self, channel: usize) -> i16 {
        self.id.value(&Performance::default(), channel)
    }
    pub fn modulatable(&self) -> bool {
        crate::modulation::Route::TARGETS.contains(&self.id)
    }
    pub const fn automatable(&self) -> bool {
        true
    }
    pub const fn persistent(&self) -> bool {
        true
    }
}

/// Serializable registry view for clients. Defaults follow instrument slot order.
#[derive(Serialize)]
pub struct CatalogEntry {
    #[serde(flatten)]
    pub descriptor: &'static Descriptor,
    pub defaults: [i16; crate::VOICES],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    pub scaling: &'static str,
    pub modulatable: bool,
    pub direct_macro: bool,
    pub mapped_macro: bool,
    pub automatable: bool,
    pub persistent: bool,
}

pub fn catalog() -> Vec<CatalogEntry> {
    let state = Performance::default();
    Parameter::ALL
        .into_iter()
        .map(|id| {
            let descriptor = id.descriptor();
            CatalogEntry {
                descriptor,
                defaults: std::array::from_fn(|channel| id.value(&state, channel)),
                choices: (descriptor.min..=descriptor.max)
                    .filter_map(|v| id.choice_label(v))
                    .collect(),
                scaling: "linear",
                modulatable: descriptor.modulatable(),
                direct_macro: Parameter::MACRO_TARGETS.contains(&id),
                mapped_macro: crate::macros::Binding::TARGETS.contains(&id),
                automatable: descriptor.automatable(),
                persistent: descriptor.persistent(),
            }
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(usize)]
pub enum Parameter {
    #[serde(rename = "transport.tempo")]
    Tempo,
    #[serde(rename = "voice.model")]
    Model,
    #[serde(rename = "voice.transpose")]
    Pitch,
    #[serde(rename = "voice.harmonics")]
    Harmonics,
    #[serde(rename = "voice.timbre")]
    Timbre,
    #[serde(rename = "voice.morph")]
    Morph,
    #[serde(rename = "voice.gain")]
    Gain,
    #[serde(rename = "voice.pan")]
    Pan,
    #[serde(rename = "mix.master")]
    Master,
    #[serde(rename = "pattern.rotation")]
    Rotation,
    #[serde(rename = "mix.delay")]
    Delay,
    #[serde(rename = "mix.reverb")]
    Reverb,
    #[serde(rename = "voice.mute")]
    Mute,
    #[serde(rename = "pattern.freeze")]
    Freeze,
    #[serde(rename = "transport.running")]
    Running,
    #[serde(rename = "instrument.polyphony")]
    Polyphony,
    #[serde(rename = "voice.decay")]
    Decay,
    #[serde(rename = "voice.lpg")]
    Lpg,
    #[serde(rename = "voice.fm")]
    Fm,
    #[serde(rename = "voice.aux")]
    Aux,
    #[serde(rename = "voice.solo")]
    Solo,
    #[serde(rename = "voice.delay_send")]
    DelaySend,
    #[serde(rename = "voice.reverb_send")]
    ReverbSend,
    #[serde(rename = "transport.swing")]
    Swing,
    #[serde(rename = "transport.beats_per_bar")]
    BeatsPerBar,
    #[serde(rename = "transport.beat_unit")]
    BeatUnit,
    #[serde(rename = "pattern.length")]
    Length,
    #[serde(rename = "pattern.phase_offset")]
    PhaseOffset,
    #[serde(rename = "harmony.root")]
    Root,
    #[serde(rename = "harmony.scale")]
    Scale,
    #[serde(rename = "harmony.boundary")]
    KeyBoundary,
    #[serde(rename = "voice.pitch_mode")]
    PitchMode,
    #[serde(rename = "voice.root")]
    LocalRoot,
    #[serde(rename = "voice.scale")]
    LocalScale,
    #[serde(rename = "voice.octave_low")]
    OctaveLow,
    #[serde(rename = "voice.octave_high")]
    OctaveHigh,
    #[serde(rename = "voice.voice_leading")]
    VoiceLeading,
    #[serde(rename = "pattern.euclidean_hits")]
    EuclideanHits,
    #[serde(rename = "pattern.bass_source")]
    BassSource,
    #[serde(rename = "mix.low_pass")]
    LowPass,
    #[serde(rename = "mix.high_pass")]
    HighPass,
    #[serde(rename = "mix.drive")]
    Drive,
    #[serde(rename = "clock.track_rate")]
    TrackRate,
    #[serde(rename = "mix.delay_feedback")]
    DelayFeedback,
    #[serde(rename = "mix.delay_crossfeed")]
    DelayCrossfeed,
    #[serde(rename = "mix.delay_low_pass")]
    DelayLowPass,
    #[serde(rename = "mix.delay_time")]
    DelayTime,
    #[serde(rename = "mix.delay_free_time")]
    DelayFreeTime,
    #[serde(rename = "mix.chorus")]
    Chorus,
    #[serde(rename = "mix.saturation")]
    Saturation,
    #[serde(rename = "instrument.voice_steal")]
    VoiceSteal,
    #[serde(rename = "instrument.retrigger_pitch")]
    RetriggerPitch,
    #[serde(rename = "pattern.source")]
    PatternSource,
    #[serde(rename = "instrument.sample_slot")]
    SampleSlot,
    #[serde(rename = "sample.mode")]
    SampleMode,
    #[serde(rename = "sample.start")]
    SampleStart,
    #[serde(rename = "sample.end")]
    SampleEnd,
    #[serde(rename = "sample.choke_group")]
    ChokeGroup,
    #[serde(rename = "sample.attack")]
    SampleAttack,
    #[serde(rename = "sample.decay")]
    SampleDecay,
    #[serde(rename = "sample.sustain")]
    SampleSustain,
    #[serde(rename = "sample.release")]
    SampleRelease,
    #[serde(rename = "pattern.register_tap")]
    RegisterTap,
    #[serde(rename = "harmony.chord_voice")]
    ChordVoice,
    #[serde(rename = "pattern.accent_depth")]
    AccentDepth,
    #[serde(rename = "voice.output")]
    Output,
    #[serde(rename = "pattern.morph_position")]
    MorphPosition,
    #[serde(rename = "pattern.trigger_chance")]
    TriggerChance,
    #[serde(rename = "output.cv_value")]
    CvValue,
    #[serde(rename = "pattern.ratchet_shift")]
    RatchetShift,
    #[serde(rename = "scene.position")]
    ScenePosition,
    #[serde(rename = "input.midi_channel")]
    MidiInputChannel,
}

const DESCRIPTORS: &[Descriptor] = &[
    Descriptor {
        id: Parameter::Tempo,
        name: "Tempo",
        description: "Quarter notes per minute",
        unit: "BPM",
        min: 50,
        max: 200,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Model,
        name: "Model",
        description: "Plaits synthesis model",
        unit: "model",
        min: 0,
        max: 23,
        step: 1,
        kind: ValueType::Choice,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Pitch,
        name: "Pitch",
        description: "Transpose triggered notes",
        unit: "semitones",
        min: -24,
        max: 24,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::Harmonics,
        name: "Harmonics",
        description: "Plaits harmonic structure",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Timbre,
        name: "Timbre",
        description: "Plaits timbre control",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Morph,
        name: "Morph",
        description: "Plaits morph control",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Gain,
        name: "Gain",
        description: "Channel output level",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::Pan,
        name: "Pan",
        description: "Stereo position",
        unit: "%",
        min: -100,
        max: 100,
        step: 5,
        kind: ValueType::Integer,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::Master,
        name: "Master",
        description: "Master output level",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleMaster,
    },
    Descriptor {
        id: Parameter::Rotation,
        name: "Rotation",
        description: "Offset the pattern start",
        unit: "steps",
        min: 0,
        max: 31,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::Delay,
        name: "Delay",
        description: "Shared delay return level",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleMaster,
    },
    Descriptor {
        id: Parameter::Reverb,
        name: "Reverb",
        description: "Shared reverb return level",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleMaster,
    },
    Descriptor {
        id: Parameter::Mute,
        name: "Mute",
        description: "Silence the channel",
        unit: "",
        min: 0,
        max: 1,
        step: 1,
        kind: ValueType::Switch,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::Freeze,
        name: "Freeze",
        description: "Hold the generator register and rhythm",
        unit: "",
        min: 0,
        max: 1,
        step: 1,
        kind: ValueType::Switch,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::Running,
        name: "Playing",
        description: "Advance the transport",
        unit: "",
        min: 0,
        max: 1,
        step: 1,
        kind: ValueType::Switch,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Polyphony,
        name: "Polyphony",
        description: "Plaits voices assigned to this instrument",
        kind: ValueType::Integer,
        min: 1,
        max: 2,
        step: 1,
        unit: "voices",
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Decay,
        name: "Decay",
        description: "Plaits envelope decay",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Lpg,
        name: "LPG color",
        description: "Low-pass gate color",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Fm,
        name: "FM amount",
        description: "Signed depth of the internal Plaits pitch envelope",
        unit: "%",
        min: -100,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Aux,
        name: "Aux mix",
        description: "Crossfade from main to auxiliary output",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Solo,
        name: "Solo",
        description: "Include the instrument in the solo group",
        unit: "",
        min: 0,
        max: 1,
        step: 1,
        kind: ValueType::Switch,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::DelaySend,
        name: "Delay send",
        description: "Post-fader stereo send to the shared delay",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::ReverbSend,
        name: "Reverb send",
        description: "Post-fader stereo send to the shared reverb",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::Swing,
        name: "Swing",
        description: "Share of a sixteenth-note pair before the offbeat",
        unit: "%",
        min: 50,
        max: 75,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::BeatsPerBar,
        name: "Beats per bar",
        description: "Numerator of the time signature",
        unit: "beats",
        min: 1,
        max: 16,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::BeatUnit,
        name: "Beat unit",
        description: "Half, quarter, eighth, or sixteenth note",
        unit: "note",
        min: 0,
        max: 3,
        step: 1,
        kind: ValueType::Choice,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::Length,
        name: "Loop length",
        description: "Steps in this instrument’s repeating pattern",
        unit: "steps",
        min: 1,
        max: 128,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::PhaseOffset,
        name: "Phase offset",
        description: "Sixteenth notes of delay from transport start",
        unit: "steps",
        min: 0,
        max: 127,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::Root,
        name: "Global root",
        description: "Shared tonal center",
        unit: "",
        min: 0,
        max: 11,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::Scale,
        name: "Global scale",
        description: "Shared melodic scale",
        unit: "",
        min: 0,
        max: crate::harmony::Scale::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::KeyBoundary,
        name: "Key change",
        description: "Boundary for shared key and chord edits",
        unit: "",
        min: 0,
        max: crate::harmony::Boundary::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::PitchMode,
        name: "Pitch mode",
        description: "Source of this channel’s harmonic context",
        unit: "",
        min: 0,
        max: 3,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::LocalRoot,
        name: "Local root",
        description: "Independent channel tonal center",
        unit: "",
        min: 0,
        max: 11,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::LocalScale,
        name: "Local scale",
        description: "Independent channel scale",
        unit: "",
        min: 0,
        max: crate::harmony::Scale::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::OctaveLow,
        name: "Lowest octave",
        description: "Lowest C-to-B register",
        unit: "",
        min: -1,
        max: 8,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::OctaveHigh,
        name: "Highest octave",
        description: "Highest C-to-B register",
        unit: "",
        min: -1,
        max: 8,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::VoiceLeading,
        name: "Voice leading",
        description: "Place each pitch nearest the previous note",
        unit: "",
        min: 0,
        max: 1,
        step: 1,
        kind: ValueType::Switch,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::EuclideanHits,
        name: "Generated hits",
        description: "Euclidean pulses per track cycle, or Auto for the seeded rhythm",
        unit: "hits",
        min: -1,
        max: 128,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::BassSource,
        name: "Bass source",
        description: "Pitch and rhythm sources for the entered bass phrase",
        unit: "",
        min: 0,
        max: crate::pattern::PatternSource::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::LowPass,
        name: "Low-pass",
        description: "Low-pass cutoff in semitone increments from bypass",
        unit: "",
        min: 0,
        max: crate::modulation::MAX_FILTER_STEP as i16,
        step: 1,
        kind: ValueType::Integer,
        response: Response::SmoothedFilter,
    },
    Descriptor {
        id: Parameter::HighPass,
        name: "High-pass",
        description: "High-pass cutoff in semitone increments from bypass",
        unit: "",
        min: 0,
        max: crate::modulation::MAX_FILTER_STEP as i16,
        step: 1,
        kind: ValueType::Integer,
        response: Response::SmoothedFilter,
    },
    Descriptor {
        id: Parameter::Drive,
        name: "Drive",
        description: "Channel soft saturation before filters and sends",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::TrackRate,
        name: "Track rate",
        description: "Duration of one step on the selected track",
        unit: "",
        min: 0,
        max: crate::sequencing::TrackRate::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::DelayFeedback,
        name: "Echo feedback",
        description: "Level returned to the delay inputs",
        unit: "%",
        min: 0,
        max: 95,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleMaster,
    },
    Descriptor {
        id: Parameter::DelayCrossfeed,
        name: "Echo crossfeed",
        description: "Feedback sent to the opposite side",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleMaster,
    },
    Descriptor {
        id: Parameter::DelayLowPass,
        name: "Echo low-pass",
        description: "Low-pass cutoff inside the feedback loop",
        unit: "",
        min: 0,
        max: 121,
        step: 1,
        kind: ValueType::Integer,
        response: Response::SmoothedFilter,
    },
    Descriptor {
        id: Parameter::DelayTime,
        name: "Echo time",
        description: "Classic, free or tempo-synchronized stereo delay",
        unit: "",
        min: 0,
        max: crate::modulation::DelayTime::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::DelayTimeGlide,
    },
    Descriptor {
        id: Parameter::DelayFreeTime,
        name: "Free time",
        description: "Delay time in five-millisecond increments",
        unit: "5 ms",
        min: 1,
        max: 200,
        step: 1,
        kind: ValueType::Integer,
        response: Response::DelayTimeGlide,
    },
    Descriptor {
        id: Parameter::Chorus,
        name: "Chorus",
        description: "Stereo chorus blend on the instrument mix",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleMaster,
    },
    Descriptor {
        id: Parameter::Saturation,
        name: "Master drive",
        description: "Master soft saturation before limiting",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::OnePoleChannel,
    },
    Descriptor {
        id: Parameter::VoiceSteal,
        name: "Steal voice",
        description: "Voice to replace when both have played",
        kind: ValueType::Choice,
        min: 0,
        max: 2,
        step: 1,
        unit: "",
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::RetriggerPitch,
        name: "Repeat pitch",
        description: "Reuse a voice already playing the incoming pitch",
        kind: ValueType::Switch,
        min: 0,
        max: 1,
        step: 1,
        unit: "",
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::PatternSource,
        name: "Pattern source",
        description: "Pitch and rhythm sources of the selected instrument’s written part",
        unit: "",
        min: 0,
        max: crate::pattern::PatternSource::ALL.len() as i16 - 1,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleSlot,
        name: "Channel sound",
        description: "Plaits or a user or factory sample slot",
        unit: "",
        min: 0,
        max: crate::modulation::SAMPLE_SLOTS as i16,
        step: 1,
        kind: ValueType::Choice,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::SampleMode,
        name: "Sample playback",
        description: "Direction and repetition of the trimmed sample",
        unit: "",
        min: 0,
        max: 3,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleStart,
        name: "Sample start",
        description: "First position of the sample region",
        unit: "%",
        min: 0,
        max: 99,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleEnd,
        name: "Sample end",
        description: "Exclusive end of the sample region",
        unit: "%",
        min: 1,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::ChokeGroup,
        name: "Choke group",
        description: "Sample group in which only the newest hit sounds",
        unit: "",
        min: 0,
        max: crate::modulation::CHOKE_GROUPS as i16,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleAttack,
        name: "Sample attack",
        description: "Time from silence to peak",
        unit: "ms",
        min: 0,
        max: 2550,
        step: 10,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleDecay,
        name: "Sample decay",
        description: "Time from peak to sustain level",
        unit: "ms",
        min: 0,
        max: 2550,
        step: 10,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleSustain,
        name: "Sample sustain",
        description: "Held amplitude relative to peak",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::SampleRelease,
        name: "Sample release",
        description: "Fade time at gate release or sample end",
        unit: "ms",
        min: 0,
        max: 2550,
        step: 10,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::RegisterTap,
        name: "Register tap",
        description: "Read a pitch this many instrument clock steps back",
        unit: "steps",
        min: 0,
        max: crate::pattern::MAX_REGISTER_TAP as i16,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::ChordVoice,
        name: "Chord voice",
        description: "Chord member followed by this instrument",
        unit: "",
        min: 0,
        max: 4,
        step: 1,
        kind: ValueType::Choice,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::AccentDepth,
        name: "Accent variation",
        description: "Maximum seeded change in accent strength per sounding step",
        unit: "%",
        min: 0,
        max: 100,
        step: 5,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::Output,
        name: "Output",
        description: "Play the internal sound or send notes to a MIDI channel",
        unit: "",
        min: 0,
        max: 16,
        step: 1,
        kind: ValueType::Choice,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::MorphPosition,
        name: "Morph position",
        description: "Blend a routed pattern preview between A and B",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::TriggerChance,
        name: "Trigger chance",
        description: "Chance of playing an otherwise sounding trigger",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::CvValue,
        name: "CV value",
        description: "Bipolar control sent to calibrated continuous CV outputs",
        unit: "%",
        min: -100,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::RatchetShift,
        name: "Ratchet shift",
        description: "Add or remove subdivisions from each sounding step",
        unit: "hits",
        min: -3,
        max: 3,
        step: 1,
        kind: ValueType::Integer,
        response: Response::NextEvent,
    },
    Descriptor {
        id: Parameter::ScenePosition,
        name: "Scene position",
        description: "Position between the endpoints of the routed scene blend",
        unit: "%",
        min: 0,
        max: 100,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
    Descriptor {
        id: Parameter::MidiInputChannel,
        name: "MIDI note input",
        description: "Listen for live notes on this MIDI channel (zero disables input)",
        unit: "",
        min: 0,
        max: 16,
        step: 1,
        kind: ValueType::Integer,
        response: Response::Block,
    },
];

impl Parameter {
    pub const ALL: [Self; 72] = [
        Self::Tempo,
        Self::Model,
        Self::Pitch,
        Self::Harmonics,
        Self::Timbre,
        Self::Morph,
        Self::Gain,
        Self::Pan,
        Self::Master,
        Self::Rotation,
        Self::Delay,
        Self::Reverb,
        Self::Mute,
        Self::Freeze,
        Self::Running,
        Self::Polyphony,
        Self::Decay,
        Self::Lpg,
        Self::Fm,
        Self::Aux,
        Self::Solo,
        Self::DelaySend,
        Self::ReverbSend,
        Self::Swing,
        Self::BeatsPerBar,
        Self::BeatUnit,
        Self::Length,
        Self::PhaseOffset,
        Self::Root,
        Self::Scale,
        Self::KeyBoundary,
        Self::PitchMode,
        Self::LocalRoot,
        Self::LocalScale,
        Self::OctaveLow,
        Self::OctaveHigh,
        Self::VoiceLeading,
        Self::EuclideanHits,
        Self::BassSource,
        Self::LowPass,
        Self::HighPass,
        Self::Drive,
        Self::TrackRate,
        Self::DelayFeedback,
        Self::DelayCrossfeed,
        Self::DelayLowPass,
        Self::DelayTime,
        Self::DelayFreeTime,
        Self::Chorus,
        Self::Saturation,
        Self::VoiceSteal,
        Self::RetriggerPitch,
        Self::PatternSource,
        Self::SampleSlot,
        Self::SampleMode,
        Self::SampleStart,
        Self::SampleEnd,
        Self::ChokeGroup,
        Self::SampleAttack,
        Self::SampleDecay,
        Self::SampleSustain,
        Self::SampleRelease,
        Self::RegisterTap,
        Self::ChordVoice,
        Self::AccentDepth,
        Self::Output,
        Self::MorphPosition,
        Self::TriggerChance,
        Self::CvValue,
        Self::RatchetShift,
        Self::ScenePosition,
        Self::MidiInputChannel,
    ];
    pub const PANEL: [Self; 10] = [
        Self::Tempo,
        Self::Model,
        Self::Pitch,
        Self::Harmonics,
        Self::Timbre,
        Self::Morph,
        Self::Gain,
        Self::Pan,
        Self::Master,
        Self::Rotation,
    ];
    // Indices in this list were persisted by the V1 panel slot.
    pub const MACRO_TARGETS: [Self; 19] = [
        Self::Harmonics,
        Self::Timbre,
        Self::Morph,
        Self::Gain,
        Self::Delay,
        Self::Reverb,
        Self::LowPass,
        Self::HighPass,
        Self::Drive,
        Self::DelayFeedback,
        Self::DelayCrossfeed,
        Self::DelayLowPass,
        Self::Chorus,
        Self::Saturation,
        Self::Decay,
        Self::Lpg,
        Self::Fm,
        Self::Aux,
        Self::Model,
    ];
    pub fn descriptor(self) -> &'static Descriptor {
        &DESCRIPTORS[self as usize]
    }
    pub fn value(self, state: &Performance, channel: usize) -> i16 {
        match self {
            Self::Decay => i16::from(state.channels[channel].shaping.decay),
            Self::Lpg => i16::from(state.channels[channel].shaping.lpg),
            Self::Fm => i16::from(state.channels[channel].shaping.fm),
            Self::Aux => i16::from(state.channels[channel].shaping.aux),
            Self::BeatsPerBar => state.meter.beats.into(),
            Self::BeatUnit => state.meter.unit as i16,
            Self::Swing => state.swing.into(),
            Self::Length => state.lengths[channel].into(),
            Self::TrackRate => state.channels[channel].rate as i16,
            Self::Chorus => state.chorus.into(),
            Self::Saturation => state.saturation.into(),
            Self::DelayTime => state.delay_loop.time as i16,
            Self::DelayFreeTime => state.delay_loop.free_time.into(),
            Self::DelayFeedback => state.delay_loop.feedback.into(),
            Self::DelayCrossfeed => state.delay_loop.crossfeed.into(),
            Self::DelayLowPass => state.delay_loop.low_pass.into(),
            Self::Drive => state.channels[channel].drive.into(),
            Self::LowPass => state.channels[channel].filters[0].into(),
            Self::HighPass => state.channels[channel].filters[1].into(),
            Self::PatternSource => state.channels[channel].pattern_source as i16,
            Self::BassSource => state.channels[2].pattern_source as i16,
            Self::ChordVoice => state.channels[channel].chord_voice as i16,
            Self::AccentDepth => i16::from(state.channels[channel].accent_depth),
            Self::CvValue => i16::from(state.channels[channel].cv_value),
            Self::ScenePosition => state.scene_position.into(),
            Self::RatchetShift => i16::from(state.channels[channel].ratchet_shift),
            Self::TriggerChance => i16::from(state.channels[channel].trigger_chance),
            Self::RegisterTap => i16::from(state.channels[channel].register_tap),
            Self::EuclideanHits => state.channels[channel].euclidean_hits.map_or(-1, i16::from),
            Self::PhaseOffset => state.offsets[channel].into(),
            Self::Root => state.key.root as i16,
            Self::Scale => state.key.scale as i16,
            Self::KeyBoundary => state.key_boundary as i16,
            Self::PitchMode => state.channels[channel].pitch_mode as i16,
            Self::OctaveLow => state.channels[channel].octaves.low.into(),
            Self::OctaveHigh => state.channels[channel].octaves.high.into(),
            Self::VoiceLeading => state.channels[channel].voice_leading.into(),
            Self::LocalRoot => state.channels[channel].key.root as i16,
            Self::LocalScale => state.channels[channel].key.scale as i16,
            Self::Tempo => i16::from(state.tempo),
            Self::SampleAttack => i16::from(state.channels[channel].sample_envelope[0]) * 10,
            Self::SampleDecay => i16::from(state.channels[channel].sample_envelope[1]) * 10,
            Self::SampleSustain => i16::from(state.channels[channel].sample_envelope[2]),
            Self::SampleRelease => i16::from(state.channels[channel].sample_envelope[3]) * 10,
            Self::ChokeGroup => state.channels[channel].choke_group.into(),
            Self::SampleMode => state.channels[channel].sample_region.mode as i16,
            Self::SampleStart => state.channels[channel].sample_region.start as i16,
            Self::SampleEnd => state.channels[channel].sample_region.end as i16,
            Self::MorphPosition => state.channels[channel].morph_position.into(),
            Self::MidiInputChannel => state.channels[channel].midi_input.into(),
            Self::Output => state.channels[channel].midi_channel.into(),
            Self::SampleSlot => state.channels[channel].sample_slot.into(),
            Self::Model => i16::from(state.channels[channel].engine),
            Self::Pitch => i16::from(state.channels[channel].transpose),
            Self::Harmonics => i16::from(state.channels[channel].harmonics),
            Self::Timbre => i16::from(state.channels[channel].timbre),
            Self::Morph => i16::from(state.channels[channel].morph),
            Self::Gain => i16::from(state.channels[channel].gain),
            Self::Pan => i16::from(state.channels[channel].pan),
            Self::Master => i16::from(state.master),
            Self::Rotation => i16::from(state.channels[channel].rotation),
            Self::Delay => i16::from(state.delay),
            Self::Reverb => i16::from(state.reverb),
            Self::DelaySend => state.channels[channel].delay_send.into(),
            Self::ReverbSend => state.channels[channel].reverb_send.into(),
            Self::Solo => i16::from(state.channels[channel].solo),
            Self::Mute => i16::from(state.channels[channel].mute),
            Self::Freeze => i16::from(state.channels[channel].freeze),
            Self::Running => i16::from(state.running),
            Self::VoiceSteal => state.channels[channel].voice_steal as i16,
            Self::RetriggerPitch => state.channels[channel].retrigger_pitch.into(),
            Self::Polyphony => 1 + i16::from(state.channels[channel].dual_voice),
        }
    }
    pub fn set(self, state: &mut Performance, channel: usize, value: i16) {
        let def = self.descriptor();
        let value = value.clamp(def.min, def.max);
        match self {
            Self::Decay => state.channels[channel].shaping.decay = value as u8,
            Self::Lpg => state.channels[channel].shaping.lpg = value as u8,
            Self::Fm => state.channels[channel].shaping.fm = value as i8,
            Self::Aux => state.channels[channel].shaping.aux = value as u8,
            Self::BeatsPerBar => state.meter.beats = value as u8,
            Self::BeatUnit => state.meter.unit = crate::sequencing::BeatUnit::ALL[value as usize],
            Self::Swing => state.swing = value as u8,
            Self::Length => state.lengths[channel] = value as u8,
            Self::TrackRate => {
                state.channels[channel].rate = crate::sequencing::TrackRate::ALL[value as usize]
            }
            Self::DelayTime => {
                state.delay_loop.time = crate::modulation::DelayTime::ALL[value as usize]
            }
            Self::Chorus => state.chorus = value as u8,
            Self::Saturation => state.saturation = value as u8,
            Self::DelayFreeTime => state.delay_loop.free_time = value as u8,
            Self::DelayFeedback => state.delay_loop.feedback = value as u8,
            Self::DelayCrossfeed => state.delay_loop.crossfeed = value as u8,
            Self::DelayLowPass => state.delay_loop.low_pass = value as u8,
            Self::Drive => state.channels[channel].drive = value as u8,
            Self::LowPass => state.channels[channel].filters[0] = value as u8,
            Self::HighPass => state.channels[channel].filters[1] = value as u8,
            Self::PatternSource => {
                state.channels[channel].pattern_source =
                    crate::pattern::PatternSource::ALL[value as usize]
            }
            Self::BassSource => {
                state.channels[2].pattern_source =
                    crate::pattern::PatternSource::ALL[value as usize]
            }
            Self::ChordVoice => {
                state.channels[channel].chord_voice =
                    crate::harmony::ChordVoice::ALL[value as usize]
            }
            Self::AccentDepth => state.channels[channel].accent_depth = value as u8,
            Self::CvValue => state.channels[channel].cv_value = value as i8,
            Self::ScenePosition => state.scene_position = value as u8,
            Self::RatchetShift => state.channels[channel].ratchet_shift = value as i8,
            Self::TriggerChance => state.channels[channel].trigger_chance = value as u8,
            Self::RegisterTap => state.channels[channel].register_tap = value as u8,
            Self::EuclideanHits => {
                state.channels[channel].euclidean_hits = u8::try_from(value).ok()
            }
            Self::PhaseOffset => state.offsets[channel] = value as u8,
            Self::Root => state.key.root = value as u8,
            Self::Scale => state.key.scale = crate::harmony::Scale::ALL[value as usize],
            Self::KeyBoundary => state.key_boundary = crate::harmony::Boundary::ALL[value as usize],
            Self::PitchMode => {
                state.channels[channel].pitch_mode = crate::harmony::PitchMode::ALL[value as usize]
            }
            Self::LocalRoot => state.channels[channel].key.root = value as u8,
            Self::OctaveLow => {
                let range = &mut state.channels[channel].octaves;
                range.low = value as i8;
                range.high = range.high.max(range.low);
            }
            Self::OctaveHigh => {
                let range = &mut state.channels[channel].octaves;
                range.high = value as i8;
                range.low = range.low.min(range.high);
            }
            Self::VoiceLeading => state.channels[channel].voice_leading = value != 0,
            Self::LocalScale => {
                state.channels[channel].key.scale = crate::harmony::Scale::ALL[value as usize]
            }
            Self::Tempo => state.tempo = value as u8,
            Self::SampleAttack => state.channels[channel].sample_envelope[0] = (value / 10) as u8,
            Self::SampleDecay => state.channels[channel].sample_envelope[1] = (value / 10) as u8,
            Self::SampleSustain => state.channels[channel].sample_envelope[2] = value as u8,
            Self::SampleRelease => state.channels[channel].sample_envelope[3] = (value / 10) as u8,
            Self::ChokeGroup => state.channels[channel].choke_group = value as u8,
            Self::SampleMode => {
                state.channels[channel].sample_region.mode =
                    crate::modulation::PlaybackMode::ALL[value as usize]
            }
            Self::SampleStart => {
                let region = &mut state.channels[channel].sample_region;
                region.start = (value as u8).min(region.end - 1);
            }
            Self::SampleEnd => {
                let region = &mut state.channels[channel].sample_region;
                region.end = (value as u8).max(region.start + 1);
            }
            Self::MorphPosition => state.channels[channel].morph_position = value as u8,
            Self::MidiInputChannel => state.channels[channel].midi_input = value as u8,
            Self::Output => state.channels[channel].midi_channel = value as u8,
            Self::SampleSlot => state.channels[channel].sample_slot = value as u8,
            Self::Model => state.channels[channel].engine = value as u8,
            Self::Pitch => state.channels[channel].transpose = value as i8,
            Self::Harmonics => state.channels[channel].harmonics = value as u8,
            Self::Timbre => state.channels[channel].timbre = value as u8,
            Self::Morph => state.channels[channel].morph = value as u8,
            Self::Gain => state.channels[channel].gain = value as u8,
            Self::Pan => state.channels[channel].pan = value as i8,
            Self::Master => state.master = value as u8,
            Self::Rotation => state.channels[channel].rotation = value as u8,
            Self::Delay => state.delay = value as u8,
            Self::Reverb => state.reverb = value as u8,
            Self::DelaySend => state.channels[channel].delay_send = value as u8,
            Self::ReverbSend => state.channels[channel].reverb_send = value as u8,
            Self::Solo => state.channels[channel].solo = value != 0,
            Self::Mute => state.channels[channel].mute = value != 0,
            Self::Freeze => state.channels[channel].freeze = value != 0,
            Self::Running => state.running = value != 0,
            Self::VoiceSteal => {
                state.channels[channel].voice_steal =
                    crate::modulation::VoiceSteal::ALL[value as usize]
            }
            Self::RetriggerPitch => state.channels[channel].retrigger_pitch = value != 0,
            Self::Polyphony => state.channels[channel].dual_voice = value == 2,
        }
    }
    pub fn adjust(self, state: &mut Performance, channel: usize, direction: i16) {
        let def = self.descriptor();
        if self == Self::EuclideanHits {
            let ch = &mut state.channels[channel];
            let length = state.lengths[channel];
            let current = ch
                .euclidean_hits
                .unwrap_or(crate::arrangement::DEFAULT_HITS[ch.role(channel)])
                .min(length);
            let next = (i16::from(current) + direction).clamp(-1, i16::from(length));
            ch.euclidean_hits = u8::try_from(next).ok();
            return;
        }
        let value = self
            .value(state, channel)
            .saturating_add(direction.saturating_mul(def.step));
        let value = if def.kind == ValueType::Choice {
            value.rem_euclid(def.max + 1)
        } else {
            value
        };
        self.set(state, channel, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choice_labels_cover_each_valid_native_index() {
        for entry in catalog() {
            let d = entry.descriptor;
            if d.kind == ValueType::Choice {
                assert_eq!(
                    entry.choices.len(),
                    (d.max - d.min + 1) as usize,
                    "{:?}",
                    d.id
                );
                for (index, label) in entry.choices.iter().enumerate() {
                    assert_eq!(
                        d.id.choice_label(d.min + index as i16).as_ref(),
                        Some(label)
                    );
                    assert!(!label.is_empty());
                }
            } else {
                assert!(entry.choices.is_empty());
            }
            assert!(d.id.choice_label(d.min - 1).is_none());
            assert!(d.id.choice_label(d.max + 1).is_none());
        }
    }

    #[test]
    fn catalog_distinguishes_route_direct_and_mapped_macro_destinations() {
        let entries = catalog();
        assert_eq!(entries.len(), Parameter::ALL.len());
        for (entry, id) in entries.iter().zip(Parameter::ALL) {
            assert_eq!(entry.descriptor.id, id);
            assert_eq!(
                entry.defaults,
                std::array::from_fn(|voice| id.descriptor().default_for(voice))
            );
        }
        for (id, flags) in [
            (Parameter::Pan, (true, false, true)),
            (Parameter::Delay, (true, true, false)),
            (Parameter::EuclideanHits, (true, false, true)),
            (Parameter::Tempo, (false, false, false)),
        ] {
            let entry = &entries[id as usize];
            assert_eq!(
                (entry.modulatable, entry.direct_macro, entry.mapped_macro),
                flags
            );
        }
    }

    #[test]
    fn registry_bounds_defaults_and_commands_agree_for_each_channel() {
        for (index, id) in Parameter::ALL.into_iter().enumerate() {
            let spec = id.descriptor();
            assert_eq!(id as usize, index);
            assert_eq!(spec.id, id);
            for channel in 0..crate::VOICES {
                let mut state = Performance::default();
                assert!((spec.min..=spec.max).contains(&spec.default_for(channel)));
                for (input, expected, normalized) in
                    [(i16::MIN, spec.min, 0.0), (i16::MAX, spec.max, 1.0)]
                {
                    id.set(&mut state, channel, input);
                    assert_eq!(id.value(&state, channel), expected);
                    assert_eq!(spec.normalize(expected), normalized);
                }
            }
        }
    }
}
