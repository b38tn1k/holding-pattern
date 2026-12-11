pub const STEPS_PER_BEAT: u64 = 4;

pub const PULSES_PER_STEP: u64 = 24;

/// Explicit durations are measured against the shared sixteenth-note grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TrackRate {
    #[default]
    Auto,
    Quarter,
    Eighth,
    DottedEighth,
    EighthTriplet,
    Sixteenth,
    DottedSixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
}
impl TrackRate {
    pub fn is_auto(&self) -> bool {
        *self == Self::Auto
    }

    pub const ALL: [Self; 10] = [
        Self::Auto,
        Self::Quarter,
        Self::Eighth,
        Self::DottedEighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::DottedSixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
    ];
    pub fn name(self) -> &'static str {
        [
            "Auto",
            "1/4",
            "1/8",
            "1/8 dotted",
            "1/8 triplet",
            "1/16",
            "1/16 dotted",
            "1/16 triplet",
            "1/32",
            "1/32 triplet",
        ][self as usize]
    }
    pub fn resolved(self, voice: usize, written: bool) -> Self {
        use TrackRate::*;
        match self {
            Auto if voice == 2 && written => Sixteenth,
            Auto => [
                Sixteenth,
                Sixteenth,
                Eighth,
                DottedEighth,
                Eighth,
                Quarter,
                Sixteenth,
                DottedEighth,
            ][voice],
            rate => rate,
        }
    }
    pub fn pulses(self, voice: usize, written: bool) -> u64 {
        match self.resolved(voice, written) {
            Self::Auto => unreachable!(),
            Self::Quarter => 96,
            Self::Eighth => 48,
            Self::DottedEighth => 72,
            Self::EighthTriplet => 32,
            Self::Sixteenth => 24,
            Self::DottedSixteenth => 36,
            Self::SixteenthTriplet => 16,
            Self::ThirtySecond => 12,
            Self::ThirtySecondTriplet => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BeatUnit {
    Half,
    Quarter,
    Eighth,
    Sixteenth,
}
impl BeatUnit {
    pub const ALL: [Self; 4] = [Self::Half, Self::Quarter, Self::Eighth, Self::Sixteenth];
    pub fn denominator(self) -> u8 {
        2 << self as u8
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Meter {
    pub beats: u8,
    pub unit: BeatUnit,
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            beats: 4,
            unit: BeatUnit::Quarter,
        }
    }
}
impl Meter {
    pub fn steps_per_beat(self) -> u64 {
        u64::from(16 / self.unit.denominator())
    }

    pub fn steps_per_bar(self) -> u64 {
        self.steps_per_beat() * u64::from(self.beats.max(1))
    }

    /// One-based bar and beat on the sequencer's sixteenth-note grid.
    pub fn position(self, step: u64) -> (u64, u8) {
        let beat = step / self.steps_per_beat();
        let count = u64::from(self.beats.max(1));
        (beat / count + 1, (beat % count + 1) as u8)
    }
}

/// Integer phase accumulator expressed in BPM-frames, with no per-step rounding.
#[derive(Clone)]
pub struct Clock {
    phase: u64,
    period: u64,
    tick: u64,
    first_half: u64,
    start: bool,
}

/// Audio-clock phase between blocks. The saved period identifies the sample rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClockCheckpoint {
    phase: u64,
    period: u64,
    tick: u64,
    first_half: u64,
    start: bool,
}

impl Clock {
    pub fn new(sample_rate: u32) -> Self {
        assert!(sample_rate > 0);
        Self {
            phase: 0,
            period: u64::from(sample_rate) * 60,
            tick: 0,
            first_half: 0,
            start: true,
        }
    }

    pub fn checkpoint(&self) -> ClockCheckpoint {
        ClockCheckpoint {
            phase: self.phase,
            period: self.period,
            tick: self.tick,
            first_half: self.first_half,
            start: self.start,
        }
    }

    pub fn from_checkpoint(sample_rate: u32, saved: &ClockCheckpoint) -> std::io::Result<Self> {
        let clock = Self {
            phase: saved.phase,
            period: saved.period,
            tick: saved.tick,
            first_half: saved.first_half,
            start: saved.start,
        };
        if sample_rate == 0
            || clock.period != u64::from(sample_rate) * 60
            || clock.tick > (i64::MAX as u64 / PULSES_PER_STEP)
            || if clock.start {
                clock.tick != 0 || clock.first_half != 0 || clock.phase != 0
            } else {
                clock.tick == 0
                    || !(clock.period..=clock.period * 3 / 2).contains(&clock.first_half)
                    || clock.phase >= clock.interval()
            }
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid transport checkpoint",
            ));
        }
        Ok(clock)
    }

    /// Zero-based index of the most recently scheduled sixteenth note.
    pub fn position(&self) -> u64 {
        self.tick.saturating_sub(1)
    }

    fn interval(&self) -> u64 {
        if self.tick % 2 == 1 {
            self.first_half
        } else {
            2 * self.period - self.first_half
        }
    }

    /// Phase within the current swung sixteenth, in equal subdivisions.
    pub fn subdivision(&self, divisions: u8) -> u8 {
        (self.phase * u64::from(divisions) / self.interval()) as u8
    }

    /// Continuous musical position, following the current swung interval.
    pub fn pulse_position(&self) -> f64 {
        (self.position() as f64 + self.phase as f64 / self.interval() as f64)
            * PULSES_PER_STEP as f64
    }

    /// Straight 24 PPQN clock. Swing redistributes the two sixteenths
    /// in an eighth without changing the elapsed time through the pair.
    pub fn midi_tick(&self) -> Option<u64> {
        if self.start {
            return None;
        }
        let position = self.position();
        let within = self.phase
            + if position % 2 == 1 {
                self.first_half
            } else {
                0
            };
        Some(position / 2 * 12 + within * 6 / self.period)
    }

    pub(crate) fn current_pulse(&self) -> u64 {
        self.position() * PULSES_PER_STEP + u64::from(self.subdivision(PULSES_PER_STEP as u8))
    }

    pub fn schedule_block(
        &mut self,
        frames: usize,
        tempo: u8,
        running: bool,
        swing: u8,
        timing: crate::external_clock::Timing,
    ) -> Option<u64> {
        use crate::external_clock::Timing;
        if !running {
            return None;
        }
        match timing {
            Timing::Internal => self.advance_pulse(frames, tempo, true, swing),
            Timing::Waiting => None,
            Timing::External(pos) if pos.straight => {
                let previous = (!self.start).then(|| self.current_pulse());
                let pair = pos.pulse / (2 * PULSES_PER_STEP);
                if self.start || self.position() / 2 != pair {
                    self.first_half = 2 * self.period * u64::from(swing.clamp(50, 75)) / 100;
                }
                let within = (pos.pulse % (2 * PULSES_PER_STEP)) * pos.denominator + pos.remainder;
                let phase = within * self.period / (PULSES_PER_STEP * pos.denominator);
                let second = phase >= self.first_half;
                self.start = false;
                self.tick = pair * 2 + 1 + u64::from(second);
                self.phase = if second {
                    phase - self.first_half
                } else {
                    phase
                };
                let pulse = self.current_pulse();
                (previous != Some(pulse)).then_some(pulse)
            }
            Timing::External(pos) => {
                let changed = self.start || self.current_pulse() != pos.pulse;
                self.start = false;
                self.tick = pos.pulse / PULSES_PER_STEP + 1;
                // The source already placed its swung edges on the audio timeline.
                self.first_half = self.period;
                let within = (pos.pulse % PULSES_PER_STEP) * pos.denominator + pos.remainder;
                self.phase = within * self.period / (PULSES_PER_STEP * pos.denominator);
                changed.then_some(pos.pulse)
            }
        }
    }

    /// Audio blocks are shorter than one pulse even at maximum tempo and swing.
    pub fn advance_pulse(
        &mut self,
        frames: usize,
        tempo: u8,
        running: bool,
        swing: u8,
    ) -> Option<u64> {
        let before = self.current_pulse();
        let downbeat = self.advance_swung(frames, tempo, running, swing).is_some();
        let after = self.current_pulse();
        (downbeat || after != before).then_some(after)
    }

    pub fn ratchet_index(&self, start: u64, length: u64, count: u8) -> u8 {
        if self.current_pulse().saturating_sub(start) >= length {
            return count;
        }
        let unit = self.interval();
        let elapsed = (self.position() - start / PULSES_PER_STEP) * PULSES_PER_STEP * unit
            + self.phase * PULSES_PER_STEP
            - (start % PULSES_PER_STEP) * unit;
        (elapsed * u64::from(count) / (length * unit)).min(u64::from(count)) as u8
    }

    pub fn advance(&mut self, frames: usize, tempo: u8, running: bool) -> Option<u64> {
        self.advance_swung(frames, tempo, running, 50)
    }

    pub fn advance_swung(
        &mut self,
        frames: usize,
        tempo: u8,
        running: bool,
        swing: u8,
    ) -> Option<u64> {
        if !running {
            return None;
        }
        self.phase += frames as u64 * u64::from(tempo) * STEPS_PER_BEAT;
        let interval = self.interval();
        if self.start || self.phase >= interval {
            if !self.start {
                self.phase -= interval;
            }
            self.start = false;
            // Latch on each eighth note so a live edit cannot move the next downbeat.
            if self.tick.is_multiple_of(2) {
                self.first_half = 2 * self.period * u64::from(swing.clamp(50, 75)) / 100;
            }
            let tick = self.tick;
            self.tick = self.tick.wrapping_add(1);
            Some(tick)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn straight_external_clock_swings_notes_and_keeps_midi_output_straight() {
        use crate::external_clock::{Edge, Follower, Timing};
        let mut follower = Follower::default();
        let mut clock = Clock::new(48_000);
        let mut next = 0;
        for frame in (0..24_000).step_by(24) {
            while follower.needs_edge() {
                assert!(follower.offer(Edge {
                    frame: next * 1000,
                    pulse: next * 4
                }));
                next += 1;
            }
            let pos = follower.block().unwrap().with_local_swing();
            clock.schedule_block(24, 120, true, 75, Timing::External(pos));
            assert_eq!(clock.midi_tick(), Some(frame / 1000));
            assert_eq!(
                clock.position(),
                frame / 12_000 * 2 + u64::from(frame % 12_000 >= 9000)
            );
        }
    }

    #[test]
    fn midi_clock_stays_straight_through_swing_and_checkpoint_recall() {
        let mut straight = Clock::new(48_000);
        let mut swung = Clock::new(48_000);
        for block in 0..8000 {
            let tempo = if block < 3100 { 120 } else { 175 };
            straight.advance_pulse(24, tempo, true, 50);
            swung.advance_pulse(24, tempo, true, 75);
            assert_eq!(straight.midi_tick(), swung.midi_tick());
            if block == 4000 {
                swung = Clock::from_checkpoint(48_000, &swung.checkpoint()).unwrap();
            }
        }
    }
    #[test]
    fn meters_count_their_own_beat_units() {
        for beats in 1..=16 {
            for unit in BeatUnit::ALL {
                let meter = Meter { beats, unit };
                let length = u64::from(beats) * u64::from(16 / unit.denominator());
                assert_eq!(meter.position(length - 1), (1, beats));
                assert_eq!(meter.position(length), (2, 1));
            }
        }
    }
    #[test]
    fn live_swing_delays_offbeats_and_keeps_even_ticks_across_tempo_change() {
        for frames in [1, 7, 24, 128, 256] {
            let mut straight = Clock::new(48000);
            let mut swung = Clock::new(48000);
            let mut baseline = Vec::new();
            let mut actual = Vec::new();
            for frame in (0..120000).step_by(frames) {
                let tempo = if frame < 37000 { 120 } else { 137 };
                if let Some(tick) = straight.advance(frames, tempo, true) {
                    baseline.push((tick, frame));
                }
                if let Some(tick) =
                    swung.advance_swung(frames, tempo, true, if frame < 9000 { 70 } else { 61 })
                {
                    actual.push((tick, frame));
                }
            }
            for ((tick, expected), (other, observed)) in baseline.iter().zip(&actual) {
                assert_eq!(tick, other);
                if tick % 2 == 0 {
                    assert_eq!(observed, expected)
                } else {
                    assert!(observed > expected)
                }
            }
            if frames == 1 {
                assert_eq!(actual[1], (1, 8399));
                assert_eq!(actual[2], (2, 11999));
                assert_eq!(actual[3], (3, 19319));
            }
        }
    }
}
