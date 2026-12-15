//! Interpolate a sender's timestamped transport edges on a 48 kHz receiver.
use crate::{control_clock::BLOCK, sequencing::PULSES_PER_STEP};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub frame: u64,
    pub pulse: u64,
}

/// Position in the interval between two external edges, relative to acquisition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Position {
    pub(crate) pulse: u64,
    pub(crate) remainder: u64,
    pub(crate) denominator: u64,
    bpm: u8,
    pub(crate) straight: bool,
}

impl Position {
    /// Convert a continuous peer beat into straight 96 PPQN transport time.
    pub fn from_quarter_beats(beat: f64, bpm: f64) -> Option<Self> {
        let ticks = beat * (4 * PULSES_PER_STEP) as f64;
        if !ticks.is_finite()
            || ticks < 0.0
            || ticks >= (u64::MAX / 96) as f64
            || !bpm.is_finite()
            || bpm <= 0.0
        {
            return None;
        }
        let denominator = 1_000_000;
        Some(Self {
            pulse: ticks as u64,
            remainder: (ticks.fract() * denominator as f64) as u64,
            denominator,
            bpm: bpm.round().clamp(1., 255.) as u8,
            straight: true,
        })
    }

    pub fn valid(&self) -> bool {
        (1..=2_880_000).contains(&self.denominator)
            && self.remainder < self.denominator
            && self.bpm != 0
            && self.pulse < u64::MAX / 96
    }
    /// Musical phase in the same units used by the modulation and morph clocks.
    pub fn beat_phase(self) -> u64 {
        let unit = u64::from(crate::control_clock::SAMPLE_RATE) * 60 / (4 * PULSES_PER_STEP);
        self.pulse
            .wrapping_mul(unit)
            .wrapping_add(self.remainder * unit / self.denominator)
    }
    /// MIDI timing clocks divide the quarter uniformly. Redistribute notes
    /// with the local swing setting while retaining this straight phase.
    pub fn with_local_swing(mut self) -> Self {
        self.straight = true;
        self
    }
    pub fn tempo(self) -> u8 {
        self.bpm
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Timing {
    #[default]
    Internal,
    Waiting,
    External(Position),
}

#[derive(Default)]
pub struct Follower {
    origin: u64,
    left: Option<Edge>,
    right: Option<Edge>,
    elapsed: u64,
    quarter: Option<Edge>,
    bpm: u8,
}

impl Follower {
    /// Only take another edge from the input queue when the current interval is spent.
    pub fn needs_edge(&self) -> bool {
        self.right.is_none()
    }

    /// Start on a quarter-note boundary. Invalid or stale edges leave the interval intact.
    pub fn offer(&mut self, edge: Edge) -> bool {
        if !self.needs_edge() {
            return false;
        }
        let Some(left) = self.left else {
            if !edge.pulse.is_multiple_of(4 * PULSES_PER_STEP) {
                return false;
            }
            self.quarter = Some(edge);
            self.origin = edge.pulse;
            self.left = Some(edge);
            return true;
        };
        let Some(frames) = edge.frame.checked_sub(left.frame) else {
            return false;
        };
        let Some(pulses) = edge.pulse.checked_sub(left.pulse) else {
            return false;
        };
        // Bound multiplication and ensure one DSP block can cross at most one pulse.
        if !(1..=4 * PULSES_PER_STEP).contains(&pulses)
            || frames < pulses * BLOCK as u64
            || frames > 48_000 * 60
        {
            return false;
        }
        // Average over a quarter so alternating swung subdivisions do not retune the delay.
        let quarter = self.quarter.unwrap_or(left);
        if self.bpm == 0 || edge.pulse - quarter.pulse >= 4 * PULSES_PER_STEP {
            let span = edge.frame - quarter.frame;
            let ticks = edge.pulse - quarter.pulse;
            let divisor = span * (4 * PULSES_PER_STEP);
            self.bpm = ((u64::from(crate::control_clock::SAMPLE_RATE) * 60 * ticks + divisor / 2)
                / divisor)
                .clamp(1, 255) as u8;
            if ticks >= 4 * PULSES_PER_STEP {
                self.quarter = Some(edge);
            }
        }
        self.right = Some(edge);
        true
    }

    /// Position for the start of this block. Hold the last endpoint until more data arrives.
    pub fn block(&mut self) -> Option<Position> {
        let left = self.left?;
        let Some(right) = self.right else {
            return (left.pulse != self.origin).then_some(Position {
                pulse: left.pulse - self.origin,
                remainder: 0,
                denominator: 1,
                bpm: self.bpm,
                straight: false,
            });
        };
        let frames = right.frame - left.frame;
        let scaled = self.elapsed * (right.pulse - left.pulse);
        let pos = Position {
            pulse: left.pulse - self.origin + scaled / frames,
            remainder: scaled % frames,
            denominator: frames,
            bpm: self.bpm,
            straight: false,
        };
        self.elapsed += BLOCK as u64;
        if self.elapsed >= frames {
            self.elapsed -= frames;
            self.left = Some(right);
            self.right = None;
        }
        Some(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uneven_edges_follow_sender_frames_and_hold_through_a_stall() {
        let mut f = Follower::default();
        assert!(!f.offer(Edge {
            frame: 0,
            pulse: 24
        }));
        assert!(f.offer(Edge {
            frame: 500,
            pulse: 96
        }));
        assert_eq!(f.block(), None);
        assert!(!f.offer(Edge {
            frame: 499,
            pulse: 100
        }));
        assert!(f.offer(Edge {
            frame: 1501,
            pulse: 100
        }));
        let mut pulses = vec![];
        for frame in (0..1001).step_by(BLOCK) {
            let p = f.block().unwrap().pulse;
            if pulses.last().is_none_or(|&(_, prev)| prev != p) {
                pulses.push((frame, p));
            }
        }
        assert_eq!(pulses, [(0, 0), (264, 1), (504, 2), (768, 3)]);
        for _ in 0..10 {
            assert_eq!(f.block().unwrap().pulse, 4);
        }
        assert!(f.offer(Edge {
            frame: 2301,
            pulse: 104
        }));
        let first = f.block().unwrap();
        assert_eq!(
            first,
            Position {
                pulse: 4,
                remainder: 28,
                denominator: 800,
                bpm: 120,
                straight: false
            }
        );
    }
}
