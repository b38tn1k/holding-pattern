//! Stable display labels for discrete parameter addresses.
use super::Parameter;
use crate::{harmony, modulation, pattern, sequencing};

pub const MODELS: [&str; 24] = [
    "Analog VCF",
    "Phase distortion",
    "Six-op A",
    "Six-op B",
    "Six-op C",
    "Wave terrain",
    "Strings",
    "Chiptune",
    "Virtual analog",
    "Waveshaper",
    "Two-op FM",
    "Grains",
    "Additive",
    "Wavetable",
    "Chord",
    "Speech",
    "Swarm",
    "Noise",
    "Particles",
    "String model",
    "Modal",
    "Bass drum",
    "Snare",
    "Hi-hat",
];

pub const USER_SAMPLE_SLOTS: usize = 16;
pub const FACTORY_SAMPLE_NAMES: [&str; 4] = ["Kick", "Snare", "Closed hat", "Zap"];

impl Parameter {
    /// Label a native choice value. Out-of-range and continuous values have no choice label.
    pub fn choice_label(self, value: i16) -> Option<String> {
        let i = usize::try_from(value).ok()?;
        let label = match self {
            Self::Model => *MODELS.get(i)?,
            Self::Root | Self::LocalRoot => *harmony::ROOTS.get(i)?,
            Self::Scale | Self::LocalScale => harmony::Scale::ALL.get(i)?.name(),
            Self::KeyBoundary => harmony::Boundary::ALL.get(i)?.name(),
            Self::PitchMode => harmony::PitchMode::ALL.get(i)?.name(),
            Self::ChordVoice => harmony::ChordVoice::ALL.get(i)?.name(),
            Self::PatternSource | Self::BassSource => pattern::PatternSource::ALL.get(i)?.name(),
            Self::DelayTime => modulation::DelayTime::ALL.get(i)?.name(),
            Self::VoiceSteal => modulation::VoiceSteal::ALL.get(i)?.name(),
            Self::SampleMode => modulation::PlaybackMode::ALL.get(i)?.name(),
            Self::TrackRate => sequencing::TrackRate::ALL.get(i)?.name(),
            Self::BeatUnit => {
                return Some(format!(
                    "1/{}",
                    sequencing::BeatUnit::ALL.get(i)?.denominator()
                ));
            }
            Self::SampleSlot => match i {
                0 => "Plaits",
                1..=USER_SAMPLE_SLOTS => return Some(format!("Slot {i:02}")),
                _ => *FACTORY_SAMPLE_NAMES.get(i - USER_SAMPLE_SLOTS - 1)?,
            },
            Self::Output => match i {
                0 => "Internal",
                1..=16 => return Some(format!("MIDI {i}")),
                _ => return None,
            },
            Self::ChokeGroup => match i {
                0 => "Off",
                _ if i <= usize::from(modulation::CHOKE_GROUPS) => {
                    return Some(format!("Group {i}"));
                }
                _ => return None,
            },
            _ => return None,
        };
        Some(label.into())
    }
}
