//! Relative chord navigation and pitches for the two performance surfaces.
use crate::harmony::{Key, ROOTS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Triad {
    pub root: u8,
    pub minor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub chord: Option<Triad>,
    pub hits: [u8; 2],
    #[serde(default)]
    pub octave: i8,
    #[serde(default)]
    pub axis: crate::jam::Axis,
    #[serde(default = "one_bar")]
    pub bars: u8,
    #[serde(default)]
    pub secondary: Option<crate::jam::Axis>,
    #[serde(default)]
    pub curve: crate::modulation::Curve,
    #[serde(default)]
    pub low: u8,
    #[serde(default = "full")]
    pub high: u8,
}
fn full() -> u8 {
    100
}
fn one_bar() -> u8 {
    1
}
impl Default for Track {
    fn default() -> Self {
        Self {
            chord: None,
            hits: [4, 0],
            octave: 0,
            axis: Default::default(),
            bars: 1,
            secondary: None,
            curve: Default::default(),
            low: 0,
            high: 100,
        }
    }
}
impl Track {
    pub fn map_y(self, y: i32) -> u8 {
        let weight = self.curve.shape(f64::from(y.clamp(0, 100)) / 100.);
        (f64::from(self.low) + (f64::from(self.high) - f64::from(self.low)) * weight).round() as u8
    }
}
pub fn default_tracks(tracks: &[Track; crate::VOICES]) -> bool {
    tracks.iter().all(|t| *t == Track::default())
}

impl Triad {
    pub fn neighbour(self, direction: u8) -> Self {
        let offset = match (direction, self.minor) {
            (0, false) => 9, // Relative
            (0, true) => 3,
            (3, false) => 4, // Leading-tone exchange
            (3, true) => 8,
            _ => 0, // Parallel
        };
        Self {
            root: (self.root + offset) % 12,
            minor: !self.minor,
        }
    }

    pub fn label(self) -> String {
        format!(
            "{}{}",
            ROOTS[self.root as usize],
            if self.minor { "m" } else { "" }
        )
    }

    pub fn string(self, slot: usize) -> u8 {
        48 + self.root + [0, if self.minor { 3 } else { 4 }, 7][slot % 3] + 12 * (slot / 3) as u8
    }
}

/// Lay out the degrees of the selected scale evenly, including the upper tonic.
pub fn keybed(key: Key) -> Vec<u8> {
    (0..=12)
        .filter(|n| key.pitch(*n) == *n + i16::from(key.root))
        .map(|n| 48 + key.root + n as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explore_walk_and_common_tones() {
        let c = Triad::default();
        let am = c.neighbour(0);
        let f = am.neighbour(3);
        assert_eq!(
            [am.label(), f.label(), f.neighbour(2).label()],
            ["Am", "F", "Fm"]
        );
        for root in 0..12 {
            for minor in [false, true] {
                let chord = Triad { root, minor };
                for d in [0, 2, 3] {
                    let other = chord.neighbour(d);
                    assert_eq!(other.neighbour(d), chord);
                    assert_eq!(
                        (0..3)
                            .filter(
                                |s| (0..3).any(|t| chord.string(*s) % 12 == other.string(t) % 12)
                            )
                            .count(),
                        2
                    );
                }
            }
        }
    }
}
