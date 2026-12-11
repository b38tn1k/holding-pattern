//! A clocked modulation loop of sixteen held control positions.
use serde::{Deserialize, Serialize};

const EMPTY: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gesture {
    pub points: [u8; 16],
    pub reverse: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    /// Sixteenths of a beat or second, modulo the longest eight-unit route cycle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frozen_tick: Option<u8>,
    /// The performer hears their input while recording. Restart resumes the saved loop.
    #[serde(skip)]
    pub live: Option<u8>,
}

impl Default for Gesture {
    fn default() -> Self {
        Self {
            points: [EMPTY; 16],
            reverse: false,
            free: false,
            frozen_tick: None,
            live: None,
        }
    }
}

impl Gesture {
    pub fn is_empty(&self) -> bool {
        self.points == [EMPTY; 16] && !self.reverse && !self.free && self.frozen_tick.is_none()
    }
    pub fn valid(&self) -> bool {
        self.frozen_tick.is_none_or(|tick| tick < 128)
            && self.points.iter().all(|&x| x <= 100 || x == EMPTY)
    }
    pub fn slot(tick: u64, beats: u8) -> usize {
        ((tick / u64::from(beats.max(1))) % 16) as usize
    }
    fn index(self, slot: usize) -> usize {
        if self.reverse { 15 - slot } else { slot }
    }
    pub fn record(&mut self, tick: u64, beats: u8, value: u8) {
        let index = self.index(Self::slot(tick, beats));
        self.points[index] = value.min(100);
        self.live = Some(self.points[index]);
    }
    pub fn value(self, slot: usize) -> u8 {
        if let Some(value) = self.live {
            return value;
        }
        // Reverse traverses the original held steps in reverse, including empty steps.
        let index = self.index(slot);
        (0..16)
            .map(|back| self.points[(index + 16 - back) % 16])
            .find(|&point| point != EMPTY)
            .unwrap_or(50)
    }
}

/// Paired positions on the gesture clock. Empty steps hold the preceding pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct XyLoop {
    pub points: [[u8; 2]; 16],
    pub playing: bool,
}

impl Default for XyLoop {
    fn default() -> Self {
        Self {
            points: [[EMPTY; 2]; 16],
            playing: false,
        }
    }
}

impl XyLoop {
    pub fn is_empty(&self) -> bool {
        self.points == [[EMPTY; 2]; 16]
    }
    pub fn valid(&self) -> bool {
        (!self.playing || !self.is_empty())
            && self
                .points
                .iter()
                .all(|p| *p == [EMPTY; 2] || p.iter().all(|&n| n <= 100))
    }
    pub fn record(&mut self, slot: usize, reverse: bool, position: [u8; 2]) {
        self.points[if reverse { 15 - slot } else { slot }] = position;
    }
    pub fn position(&self, slot: usize, reverse: bool) -> [u8; 2] {
        let index = if reverse { 15 - slot } else { slot };
        (0..16)
            .map(|back| self.points[(index + 16 - back) % 16])
            .find(|p| *p != [EMPTY; 2])
            .unwrap_or([50; 2])
    }
}
