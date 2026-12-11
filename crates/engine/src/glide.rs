//! A voice-local linear ramp measured in audio frames.
#[derive(Clone, Copy, Default)]
pub(super) struct Glide {
    pub value: f64,
    target: Option<f64>,
    increment: f64,
    remaining: usize,
}

impl Glide {
    pub fn unplayed(value: f64) -> Self {
        Self {
            value,
            ..Default::default()
        }
    }

    pub fn strike(&mut self, target: f64, milliseconds: u8) {
        // Ratchets on the same pitch keep the original arrival time.
        if milliseconds != 0 && self.target == Some(target) {
            return;
        }
        let frames = usize::from(milliseconds) * (super::SAMPLE_RATE as usize / 1000);
        self.remaining = if self.target.is_some() && self.value != target {
            frames
        } else {
            0
        };
        self.target = Some(target);
        if self.remaining == 0 {
            self.value = target;
            self.increment = 0.0;
        } else {
            self.increment = (target - self.value) / frames as f64;
        }
    }

    pub fn advance(&mut self, frames: usize) {
        if self.remaining == 0 {
            return;
        }
        let count = frames.min(self.remaining);
        self.remaining -= count;
        self.value = if self.remaining == 0 {
            self.target.unwrap()
        } else {
            self.value + self.increment * count as f64
        };
    }

    /// For sample playback, the sum of successive rates gives source-frame distance.
    pub fn playback_frames(self, length: usize) -> u64 {
        let distance = |frames: usize| {
            let n = frames as f64;
            n * (self.value + self.increment * (n - 1.0) * 0.5)
        };
        let length = length as f64;
        let ramp_distance = distance(self.remaining);
        if length >= ramp_distance {
            return self.remaining as u64
                + ((length - ramp_distance) / self.target.unwrap()).ceil() as u64;
        }
        let mut low = 0;
        let mut high = self.remaining;
        while low < high {
            let mid = low + (high - low) / 2;
            if distance(mid) < length {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_starts_from_the_current_pitch_and_lands_on_the_requested_frame() {
        let mut glide = Glide::unplayed(48.0);
        glide.strike(60.0, 100);
        assert_eq!(glide.value, 60.0);
        glide.strike(72.0, 100);
        glide.advance(1200);
        glide.strike(72.0, 100);
        glide.advance(1200);
        assert_eq!(glide.value, 66.0);
        glide.strike(54.0, 50);
        glide.advance(1200);
        assert_eq!(glide.value, 60.0);
        glide.advance(1300);
        assert_eq!(glide.value, 54.0);
        glide.strike(80.0, 0);
        assert_eq!(glide.value, 80.0);
    }

    #[test]
    fn sample_release_predicts_end_for_ascending_and_descending_slides() {
        for (start, end) in [(0.5, 2.0), (2.0, 0.5)] {
            for length in [17, 411, 9000] {
                let mut rate = Glide::default();
                rate.strike(start, 0);
                rate.strike(end, 25);
                let expected = rate.playback_frames(length);
                let mut position = 0.0;
                let mut frames = 0;
                while position < length as f64 {
                    position += rate.value;
                    rate.advance(1);
                    frames += 1;
                }
                assert_eq!(frames, expected);
            }
        }
    }
}
