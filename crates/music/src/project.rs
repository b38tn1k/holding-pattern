//! Versioned settings for a playable ensemble.
use crate::{Parameter, Performance, scene::MixerScene};
use serde::{Deserialize, Serialize};
use std::io;

pub const PROJECT_VERSION: u32 = 7;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    #[serde(default, skip_serializing_if = "crate::jam::empty_banks")]
    pub loop_banks: crate::jam::Banks,
    #[serde(default, skip_serializing_if = "crate::chord_pad::default_tracks")]
    pub pad_tracks: [crate::chord_pad::Track; crate::VOICES],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch_grid_pulses: Option<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "default_channel_names")]
    pub channel_names: [String; crate::VOICES],
    #[serde(default)]
    pub mixer_scenes: [Option<MixerScene>; 4],
    #[serde(default, skip_serializing_if = "empty_pattern_slots")]
    pub scene_patterns: crate::scene_patterns::PatternSlots,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routed_phrases: Option<crate::scene_patterns::RoutedPhrases>,
    /// Recoverable editor baselines keyed by the one-based instrument number.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub phrase_references: std::collections::BTreeMap<u8, InstrumentState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_mappings: Vec<crate::control_input::InputMapping>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi_mappings: Vec<crate::midi::Mapping>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub osc_mappings: Vec<crate::osc::Mapping>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gpio_mappings: Vec<crate::control_input::GpioMapping>,
    #[serde(
        default,
        skip_serializing_if = "crate::gpio::TransportInputs::is_empty"
    )]
    pub gpio_transport: crate::gpio::TransportInputs,
    #[serde(default, skip_serializing_if = "crate::gpio::SceneInputs::is_empty")]
    pub gpio_scenes: crate::gpio::SceneInputs,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scene_chain: Vec<crate::scene_chain::ChainStep>,
    #[serde(default)]
    pub scene_timing: crate::scene::RecallTime,
    #[serde(default = "crate::scene::default_recall_bars")]
    pub scene_bars: u8,
    /// One-based mixer slot used by the live return gesture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_scene: Option<u8>,
    /// One-based scene slots for Build, Breakdown, Fill and Drop, respectively.
    #[serde(default, skip_serializing_if = "empty_arrangement_actions")]
    pub arrangement_actions: [Option<u8>; 4],
    #[serde(default, skip_serializing_if = "empty_track_mask")]
    pub generator_targets: u8,
    #[serde(default, skip_serializing_if = "empty_track_mask")]
    pub voice_targets: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback: Option<crate::playback::PlaybackCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_morph: Option<Box<ActiveMorph>>,
    pub version: u32,
    pub performance: Performance,
    #[serde(default, skip_serializing_if = "empty_macros")]
    pub macros: [Option<crate::macros::PerformanceMacro>; 2],
    pub assignments: [Parameter; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveMorph {
    pub sweep: crate::morph::Sweep,
    pub slot: usize,
    pub name: String,
    pub draw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstrumentState {
    #[serde(default, skip_serializing_if = "no_ratchet_routes")]
    ratchet_routes: [Option<bool>; 2],
    phrase: crate::pattern::InstrumentPhrase,
    pub sample_slot: u8,
    model: u8,
}

fn no_ratchet_routes(routes: &[Option<bool>; 2]) -> bool {
    routes.iter().all(Option::is_none)
}

impl InstrumentState {
    pub fn capture(sound: &Performance, voice: usize) -> Self {
        Self {
            ratchet_routes: sound.routes[voice]
                .map(|r| (r.target == Parameter::RatchetShift).then_some(r.enabled)),
            phrase: crate::pattern::InstrumentPhrase::capture(sound, voice),
            sample_slot: sound.channels[voice].sample_slot,
            model: sound.channels[voice].engine,
        }
    }
    pub fn restore(self, sound: &mut Performance, voice: usize) {
        for (route, saved) in sound.routes[voice].iter_mut().zip(self.ratchet_routes) {
            if route.target == Parameter::RatchetShift
                && let Some(enabled) = saved
            {
                route.enabled = enabled;
            }
        }
        self.phrase.apply(sound, voice);
        sound.channels[voice].sample_slot = self.sample_slot;
        sound.channels[voice].engine = self.model;
    }
}

pub fn default_channel_names() -> [String; crate::VOICES] {
    [
        "Kick",
        "Hats",
        "Bass",
        "Strings",
        "Lead",
        "Pad",
        "Percussion",
        "Keys",
    ]
    .map(str::to_owned)
}

fn empty_track_mask(mask: &u8) -> bool {
    *mask == 0
}

fn empty_arrangement_actions(actions: &[Option<u8>; 4]) -> bool {
    actions.iter().all(Option::is_none)
}

fn empty_pattern_slots(slots: &crate::scene_patterns::PatternSlots) -> bool {
    slots.iter().all(Option::is_none)
}

fn empty_macros(bank: &[Option<crate::macros::PerformanceMacro>; 2]) -> bool {
    bank.iter().all(Option::is_none)
}

impl Project {
    pub fn validate(&self) -> io::Result<()> {
        if self
            .touch_grid_pulses
            .is_some_and(|p| !matches!(p, 0 | 12 | 16 | 24 | 48 | 96))
        {
            return Err(invalid("Unsupported touch quantise division"));
        }
        if self.pad_tracks.iter().any(|t| {
            t.low > 100
                || t.high > 100
                || !matches!(t.bars, 1 | 2 | 4 | 8)
                || !(-2..=3).contains(&t.octave)
                || t.chord.is_some_and(|c| c.root >= 12)
                || t.hits.iter().any(|h| *h > 16)
        }) {
            return Err(invalid("Invalid performance pad track"));
        }
        let s = &self.performance;
        if self
            .scene_patterns
            .iter()
            .flatten()
            .any(|sc| !sc.valid_loop_refs(&self.loop_banks))
        {
            return Err(invalid("Invalid loop scene references"));
        }
        for (v, bank) in self.loop_banks.iter().enumerate() {
            if bank.len() > crate::jam::SLOTS
                || s.jam.slots[v] as usize > bank.len()
                || s.jam.motion[v].is_some_and(|m| !m.valid())
            {
                return Err(invalid("Invalid loop bank"));
            }
            for entry in bank {
                let mut song = *s;
                entry.apply(&mut song, v);
                if !(1..=128).contains(&entry.phrase.length)
                    || entry.phrase.phase_offset >= 128
                    || entry.phrase.rotation > 31
                    || entry.motion.is_some_and(|m| !m.valid())
                {
                    return Err(invalid("Invalid loop version"));
                }
                validate_channel(&song, v)?;
            }
        }
        if s.routed_blend.is_some_and(|blend| !blend.valid()) {
            return Err(invalid("Invalid routed scene endpoints"));
        }
        if let Some(p) = &self.routed_phrases
            && (s.routed_blend.is_none() || !p.start.valid() || !p.target.valid())
        {
            return Err(invalid("Invalid routed phrase endpoints"));
        }
        if self
            .reference_scene
            .is_some_and(|n| !(1..=self.mixer_scenes.len()).contains(&usize::from(n)))
        {
            return Err(invalid("Invalid reference scene slot"));
        }
        if self
            .arrangement_actions
            .iter()
            .flatten()
            .any(|&n| !(1..=self.mixer_scenes.len()).contains(&usize::from(n)))
        {
            return Err(invalid("Invalid arrangement action scene"));
        }
        if !self.gpio_scenes.valid() {
            return Err(invalid("Invalid GPIO scene slot"));
        }
        if !s.gpio_outputs.valid() {
            return Err(invalid("Invalid GPIO output assignment"));
        }
        if !s.clock_route.valid() {
            return Err(invalid("Invalid project clock output"));
        }
        if self.version != PROJECT_VERSION {
            return Err(invalid(format!("Unsupported project v{}", self.version)));
        }
        if let Some(saved) = &self.playback {
            if saved.generators.seed() != s.seed {
                return Err(invalid("Playback seed differs from project"));
            }
            saved.restore()?;
        }
        if !(1..=crate::VOICES as u8).contains(&s.channel_count) {
            return Err(invalid("Channel count must be 1–8"));
        }
        if let Some(active) = &self.active_morph {
            let m = &active.sweep;
            if m.voice >= s.active_channels()
                || active.slot > 16
                || !valid_name(&active.name)
                || m.from > 100
                || !matches!(m.to, 0 | 100)
                || m.time == crate::morph::SweepTime::Manual
                || !crate::morph::SweepTime::OPTIONS.contains(&m.time)
                || m.resume.is_some_and(|p| !p.valid())
                || (m.strategy != crate::morph::Strategy::Generator
                    && !crate::morph::authored_pair(&m.a, &m.b))
            {
                return Err(invalid("Invalid active pattern morph"));
            }
            for endpoint in [m.a, m.b] {
                let mut restored = *s;
                endpoint.apply(&mut restored, m.voice);
                validate_channel(&restored, m.voice)?;
            }
        }
        if !valid_name(&self.name) {
            return Err(invalid("Invalid project name"));
        }
        for (voice, name) in self.channel_names.iter().enumerate() {
            if name.trim().is_empty() || !valid_name(name) {
                return Err(invalid(format!("Invalid name for channel {}", voice + 1)));
            }
            validate_channel(s, voice)?;
        }
        for (&channel, reference) in &self.phrase_references {
            if !(1..=crate::VOICES as u8).contains(&channel) {
                return Err(invalid("Reference channel must be 1–8"));
            }
            let voice = usize::from(channel - 1);
            let mut restored = *s;
            reference.restore(&mut restored, voice);
            validate_channel(&restored, voice).map_err(|e| invalid(format!("Reference: {e}")))?;
        }
        for (ok, message) in [
            (
                self.macros.iter().flatten().all(|m| m.valid()),
                "Invalid macro binding",
            ),
            (
                self.assignments
                    .iter()
                    .all(|a| Parameter::MACRO_TARGETS.contains(a)),
                "Invalid macro assignment",
            ),
            (
                s.xy_loop.valid() && s.touch_xy.iter().all(|v| *v <= 100),
                "Invalid XY gesture",
            ),
            (
                s.macro_inputs.iter().all(|v| *v <= 100),
                "Invalid macro position",
            ),
            (s.progression.valid(), "Invalid chord progression"),
            (s.gesture.valid(), "Invalid recorded gesture"),
            (
                (1..=crate::scene::MAX_RECALL_BARS).contains(&self.scene_bars),
                "Invalid scene recall length",
            ),
            (
                self.input_mappings.len() <= crate::control_input::MAX_MAPPINGS
                    && self
                        .input_mappings
                        .iter()
                        .all(crate::control_input::InputMapping::valid),
                "Invalid input mapping",
            ),
            (
                self.midi_mappings.len() <= crate::control_input::MAX_MAPPINGS
                    && self.midi_mappings.iter().all(crate::midi::Mapping::valid),
                "Invalid MIDI mapping",
            ),
            (
                self.osc_mappings.len() <= crate::control_input::MAX_MAPPINGS
                    && self.osc_mappings.iter().all(crate::osc::Mapping::valid),
                "Invalid OSC mapping",
            ),
            (
                self.gpio_mappings.len() <= crate::control_input::MAX_MAPPINGS
                    && self
                        .gpio_mappings
                        .iter()
                        .all(crate::control_input::GpioMapping::valid),
                "Invalid GPIO mapping",
            ),
            (
                self.scene_chain.len() <= crate::scene_chain::MAX_STEPS
                    && self
                        .scene_chain
                        .iter()
                        .all(crate::scene_chain::ChainStep::valid),
                "Invalid scene chain",
            ),
        ] {
            if !ok {
                return Err(invalid(message));
            }
        }
        for (i, scene) in self.mixer_scenes.iter().enumerate() {
            if self.scene_patterns[i]
                .as_ref()
                .is_some_and(|p| scene.is_none() || !p.valid())
            {
                return Err(invalid(format!("Invalid pattern scene in slot {}", i + 1)));
            }
            if scene.as_ref().is_some_and(|v| !v.valid()) {
                return Err(invalid(format!("Invalid scene in slot {}", i + 1)));
            }
        }
        Ok(())
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn valid_name(name: &str) -> bool {
    name.chars().count() <= 16 && !name.chars().any(char::is_control)
}

pub(crate) fn validate_channel(s: &Performance, voice: usize) -> io::Result<()> {
    let channel = s.channels[voice];
    let n = voice + 1;
    for id in Parameter::ALL {
        let desc = id.descriptor();
        let value = id.value(s, voice);
        if !(desc.min..=desc.max).contains(&value) {
            return Err(invalid(format!(
                "Ch {n} {}: {value} ({}–{})",
                desc.name, desc.min, desc.max
            )));
        }
    }
    for (ok, field) in [
        (channel.sample_region.valid(), "sample region"),
        (channel.role(voice) < crate::VOICES, "generator role"),
        (
            s.routes[voice].iter().all(|r| r.valid()),
            "modulation route",
        ),
        (s.expression[voice].valid(), "step expression"),
        (channel.octaves.low <= channel.octaves.high, "octave range"),
        (
            s.patterns[voice]
                .iter()
                .flat_map(|p| p.0.iter())
                .all(|&n| n == 0 || (24..=127).contains(&n)),
            "pattern pitch",
        ),
    ] {
        if !ok {
            return Err(invalid(format!("Ch {n}: invalid {field}")));
        }
    }
    Ok(())
}
