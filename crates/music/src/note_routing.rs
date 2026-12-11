//! Project-owned musical routes. The adapter destination belongs to the host.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub channel: u8,
    pub pitch_port: u8,
    pub trigger_port: u8,
    #[serde(default, skip_serializing_if = "gate_disabled")]
    pub gate_port: u8,
    pub zero_note: u8,
    pub mv_per_octave: i16,
}

fn gate_disabled(port: &u8) -> bool {
    *port == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "Vec<Route>", into = "Vec<Route>")]
pub struct Routes([Option<Route>; 4]);

impl TryFrom<Vec<Route>> for Routes {
    type Error = &'static str;
    fn try_from(entries: Vec<Route>) -> Result<Self, Self::Error> {
        if entries.len() > 4 {
            return Err("At most four pitch/trigger pairs");
        }
        let mut slots = Self::default();
        let mut used = [false; 8];
        for (slot, r) in slots.0.iter_mut().zip(entries) {
            if !(1..=crate::VOICES as u8).contains(&r.channel)
                || r.zero_note > 127
                || r.mv_per_octave == 0
            {
                return Err("Invalid channel, zero-volt note or octave calibration");
            }
            for port in [r.pitch_port, r.trigger_port]
                .into_iter()
                .chain((r.gate_port != 0).then_some(r.gate_port))
            {
                if !(1..=8).contains(&port)
                    || std::mem::replace(&mut used[usize::from(port - 1)], true)
                {
                    return Err("Choose distinct pitch, trigger and gate ports from 1 to 8");
                }
            }
            *slot = Some(r);
        }
        Ok(slots)
    }
}
impl From<Routes> for Vec<Route> {
    fn from(routes: Routes) -> Self {
        routes.iter().copied().collect()
    }
}
impl Routes {
    pub fn iter(&self) -> impl Iterator<Item = &Route> {
        self.0.iter().flatten()
    }
    pub fn pack(&self) -> [u64; 4] {
        self.0.map(|route| {
            route.map_or(0, |r| {
                let [lo, hi] = r.mv_per_octave.to_le_bytes();
                u64::from_le_bytes([
                    r.channel,
                    r.pitch_port,
                    r.trigger_port,
                    r.zero_note,
                    lo,
                    hi,
                    r.gate_port,
                    0,
                ])
            })
        })
    }
    /// Restore words from a coherent snapshot previously emitted by pack.
    pub fn unpack(words: [u64; 4]) -> Self {
        Self(words.map(|w| {
            let [
                channel,
                pitch_port,
                trigger_port,
                zero_note,
                lo,
                hi,
                gate_port,
                _,
            ] = w.to_le_bytes();
            (w != 0).then_some(Route {
                channel,
                pitch_port,
                trigger_port,
                zero_note,
                gate_port,
                mv_per_octave: i16::from_le_bytes([lo, hi]),
            })
        }))
    }
}

/// Clock output uses the same 96-pulse quarter as the internal transport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "mode", deny_unknown_fields)]
pub enum ClockRoute {
    #[default]
    Adapter,
    Off,
    Project {
        port: u8,
        ppqn: u8,
    },
}
impl ClockRoute {
    pub const RESOLUTIONS: [u8; 12] = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 96];
    pub fn is_adapter(&self) -> bool {
        matches!(self, Self::Adapter)
    }
    pub fn valid(self) -> bool {
        match self {
            Self::Project { port, ppqn } => {
                (1..=8).contains(&port) && Self::RESOLUTIONS.contains(&ppqn)
            }
            _ => true,
        }
    }
    pub fn pack(self) -> u16 {
        match self {
            Self::Adapter => 0,
            Self::Off => 1,
            Self::Project { port, ppqn } => u16::from_le_bytes([port, ppqn]),
        }
    }
    pub fn unpack(word: u16) -> Self {
        match word {
            0 => Self::Adapter,
            1 => Self::Off,
            _ => {
                let [port, ppqn] = word.to_le_bytes();
                Self::Project { port, ppqn }
            }
        }
    }
}
