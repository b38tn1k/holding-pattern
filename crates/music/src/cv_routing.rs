//! Portable calibrated continuous CV assignments.
use crate::Parameter;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Parameter(Parameter),
    Route(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub port: u8,
    pub channel: u8,
    pub source: Source,
    pub range: [i16; 2],
    pub millivolts: [i16; 2],
}

impl Mapping {
    pub fn voltage(self, value: i16) -> i32 {
        let [lo, hi] = self.range.map(f64::from);
        let [a, b] = self.millivolts.map(f64::from);
        (a + (f64::from(value).clamp(lo, hi) - lo) / (hi - lo) * (b - a)).round() as i32
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Mapping>", into = "Vec<Mapping>")]
pub struct Routes([Option<Mapping>; 8]);

impl TryFrom<Vec<Mapping>> for Routes {
    type Error = &'static str;
    fn try_from(routes: Vec<Mapping>) -> Result<Self, Self::Error> {
        let mut result = Self::default();
        if routes.len() > 8 {
            return Err("Choose up to eight continuous CV outputs");
        }
        let mut used = [false; 8];
        for (slot, r) in result.0.iter_mut().zip(routes) {
            if !(1..=8).contains(&r.port)
                || std::mem::replace(&mut used[usize::from(r.port - 1)], true)
                || !(1..=crate::VOICES as u8).contains(&r.channel)
                || r.range[0] >= r.range[1]
                || matches!(r.source, Source::Route(n) if !(1..=2).contains(&n))
            {
                return Err(
                    "Choose distinct ports 1–8, a valid channel and source, and an ascending input range",
                );
            }
            *slot = Some(r);
        }
        Ok(result)
    }
}
impl From<Routes> for Vec<Mapping> {
    fn from(routes: Routes) -> Self {
        routes.iter().copied().collect()
    }
}
impl Routes {
    pub fn iter(&self) -> impl Iterator<Item = &Mapping> {
        self.0.iter().flatten()
    }

    pub fn pack(&self) -> [[u64; 2]; 8] {
        self.0.map(|entry| {
            entry.map_or([0; 2], |m| {
                let source = match m.source {
                    Source::Parameter(p) => p as u8,
                    Source::Route(slot) => 128 + slot,
                };
                let [a, b] = m.range.map(i16::to_le_bytes);
                let [c, d] = m.millivolts.map(i16::to_le_bytes);
                [
                    u64::from_le_bytes([m.port, m.channel, source, 0, a[0], a[1], b[0], b[1]]),
                    u64::from_le_bytes([c[0], c[1], d[0], d[1], 0, 0, 0, 0]),
                ]
            })
        })
    }

    /// Read validated mappings from a coherent audio snapshot produced by pack.
    pub fn unpack(words: [[u64; 2]; 8]) -> Self {
        Self(words.map(|[first, second]| {
            let [port, channel, id, _, a, b, c, d] = first.to_le_bytes();
            let [e, f, g, h, ..] = second.to_le_bytes();
            (port != 0).then(|| Mapping {
                port,
                channel,
                source: if id >= 128 {
                    Source::Route(id - 128)
                } else {
                    Source::Parameter(Parameter::ALL[id as usize])
                },
                range: [i16::from_le_bytes([a, b]), i16::from_le_bytes([c, d])],
                millivolts: [i16::from_le_bytes([e, f]), i16::from_le_bytes([g, h])],
            })
        }))
    }
}
