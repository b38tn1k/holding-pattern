//! Tap quarter notes on the UI thread. The audio sample clock still schedules events.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct TapTempo {
    last: Option<Instant>,
    intervals: [Duration; 4],
    count: usize,
}

impl TapTempo {
    pub fn tap(&mut self, now: Instant) -> Option<i16> {
        let Some(last) = self.last else {
            self.last = Some(now);
            return None;
        };
        let elapsed = now.saturating_duration_since(last);
        if elapsed < Duration::from_millis(240) {
            return None;
        }
        self.last = Some(now);
        if elapsed > Duration::from_millis(1500) {
            self.count = 0;
            return None;
        }
        self.intervals.rotate_right(1);
        self.intervals[0] = elapsed;
        self.count = (self.count + 1).min(self.intervals.len());
        let sum: Duration = self.intervals[..self.count].iter().sum();
        Some((60.0 * self.count as f64 / sum.as_secs_f64()).round() as i16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smooths_recent_beats_ignores_bounce_and_restarts_after_pause() {
        let origin = Instant::now();
        let mut input = TapTempo::default();
        let mut tap = |ms| input.tap(origin + Duration::from_millis(ms));
        assert_eq!(tap(0), None);
        assert_eq!(tap(490), Some(122));
        assert_eq!(tap(530), None);
        assert_eq!(tap(1000), Some(120));
        assert_eq!(tap(1500), Some(120));
        assert_eq!(tap(2000), Some(120));
        assert_eq!(tap(2500), Some(119));
        assert_eq!(tap(5000), None);
        assert_eq!(tap(5750), Some(80));
    }
}
