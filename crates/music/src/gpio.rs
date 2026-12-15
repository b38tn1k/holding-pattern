//! Project assignments for eight logical digital output lines.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Off,
    Transport,
    Gate(u8),
    Trigger(u8),
    Clock(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outputs(pub [Source; 8]);

impl Outputs {
    pub fn is_empty(&self) -> bool {
        self.0 == [Source::Off; 8]
    }

    pub fn valid(&self) -> bool {
        self.0.iter().all(|s| match s {
            Source::Off | Source::Transport => true,
            Source::Gate(ch) | Source::Trigger(ch) => (1..=crate::VOICES as u8).contains(ch),
            Source::Clock(ppqn) => crate::note_routing::ClockRoute::RESOLUTIONS.contains(ppqn),
        })
    }

    pub fn pack(self) -> u64 {
        u64::from_le_bytes(self.0.map(|s| match s {
            Source::Off => 0,
            Source::Transport => 1,
            Source::Gate(ch @ 1..=8) => 1 + ch,
            Source::Trigger(ch @ 1..=8) => 9 + ch,
            Source::Clock(ppqn @ 1..=96) => 32 + ppqn,
            _ => 0,
        }))
    }

    pub fn unpack(word: u64) -> Self {
        Self(word.to_le_bytes().map(|v| match v {
            1 => Source::Transport,
            2..=9 => Source::Gate(v - 1),
            10..=17 => Source::Trigger(v - 9),
            33..=128 => Source::Clock(v - 32),
            _ => Source::Off,
        }))
    }
}

/// Actions run on transitions, independently of continuous high/low parameter mappings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TransportEdges {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rising: Option<crate::midi::Transport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub falling: Option<crate::midi::Transport>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportInputs(pub [TransportEdges; 8]);

impl TransportInputs {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Scene slots are one-based, matching the panel's scene actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SceneEdges {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rising: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub falling: Option<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneInputs(pub [SceneEdges; 8]);

impl SceneInputs {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(&self) -> bool {
        self.0
            .iter()
            .flat_map(|edges| [edges.rising, edges.falling])
            .flatten()
            .all(|slot| (1..=4).contains(&slot))
    }
}
