use fundsp::prelude32::{AudioUnit, chorus, reverb_stereo, tap_linear};
use music::Performance;

use crate::SAMPLE_RATE;

/// Stereo soft saturation with a dry bypass at zero.
#[derive(Default)]
pub(crate) struct Drive {
    amount: f32,
}

impl Drive {
    pub fn process(&mut self, signal: &mut [[f32; 2]], percent: u8) {
        let target = f32::from(percent) * 0.01;
        if target == 0.0 && self.amount == 0.0 {
            return;
        }
        for frame in signal {
            self.amount += (target - self.amount) * 0.01;
            if (self.amount - target).abs() < 0.00001 {
                self.amount = target;
            }
            let gain = 1.0 + 15.0 * self.amount;
            for sample in frame {
                let wet = fundsp::math::softsign(*sample * gain);
                *sample += self.amount * (wet - *sample);
            }
        }
    }
}

/// Stereo FunDSP stage with a smoothed cutoff and a click-free bypass blend.
pub(crate) struct ChannelFilter {
    node: Box<dyn AudioUnit>,
    high_pass: bool,
    step: u8,
    target: f32,
    cutoff: f32,
    wet: f32,
}

impl ChannelFilter {
    pub fn new(high_pass: bool) -> Self {
        use fundsp::prelude32::{highpole, lowpole};
        let mut node: Box<dyn AudioUnit> = if high_pass {
            Box::new(highpole() | highpole())
        } else {
            Box::new(lowpole() | lowpole())
        };
        node.set_sample_rate(f64::from(SAMPLE_RATE));
        node.allocate();
        Self {
            node,
            high_pass,
            step: 0,
            target: 0.0,
            cutoff: 0.0,
            wet: 0.0,
        }
    }

    pub fn process(&mut self, signal: &mut [[f32; 2]; crate::BLOCK], step: u8) {
        if step == 0 && self.wet == 0.0 {
            return;
        }
        if step != self.step {
            if let Some(hz) = music::modulation::filter_hz(step, self.high_pass) {
                self.target = hz;
                if self.wet == 0.0 {
                    self.node.reset();
                    self.cutoff = hz;
                }
            }
            self.step = step;
        }
        self.cutoff += (self.target - self.cutoff) * 0.0625;
        let target = f32::from(u8::from(step != 0));
        for frame in signal {
            let mut filtered = [0.0; 2];
            self.node.tick(
                &[frame[0], self.cutoff, frame[1], self.cutoff],
                &mut filtered,
            );
            self.wet += (target - self.wet) * 0.005;
            if (target - self.wet).abs() < 0.00001 {
                self.wet = target;
            }
            for side in 0..2 {
                frame[side] += (filtered[side] - frame[side]) * self.wet;
            }
        }
    }
}

impl crate::processors::ChannelProcessor for ChannelFilter {
    fn process_block(
        &mut self,
        audio: &mut crate::processors::StereoBlock,
        channel: &music::modulation::Channel,
    ) {
        self.process(audio, channel.filters[usize::from(self.high_pass)]);
    }
}

struct StereoDelay {
    delay: Box<dyn AudioUnit>,
    feedback: [f32; 2],
    timing: Option<(music::modulation::DelayTime, u8, u8)>,
    times: [f32; 2],
    time_target: [f32; 2],
    time_delta: [f32; 2],
    ramp_left: u16,
    feedback_gain: f32,
    crossfeed: f32,
    filter_step: u8,
    filter_target: f32,
    filter_coefficient: f32,
    filtered: [f32; 2],
}

impl StereoDelay {
    fn new() -> Self {
        let mut delay = Box::new(tap_linear(0.005, 2.4) | tap_linear(0.005, 2.4));
        delay.set_sample_rate(f64::from(SAMPLE_RATE));
        delay.allocate();
        Self {
            delay,
            feedback: [0.0; 2],
            timing: None,
            times: [0.0; 2],
            time_target: [0.0; 2],
            time_delta: [0.0; 2],
            ramp_left: 0,
            feedback_gain: 0.28,
            crossfeed: 1.0,
            filter_step: 0,
            filter_target: 1.0,
            filter_coefficient: 1.0,
            filtered: [0.0; 2],
        }
    }

    fn update_time(&mut self, settings: music::modulation::DelayLoop, tempo: u8) {
        let timing = (settings.time, tempo, settings.free_time);
        if self.timing != Some(timing) {
            let target = settings.time.seconds(tempo, settings.free_time);
            if self.timing.is_none() {
                self.times = target;
            } else if target != self.time_target {
                // Glide the read heads over 20 ms without clearing the echo tail.
                self.ramp_left = (SAMPLE_RATE / 50) as u16;
                self.time_delta = std::array::from_fn(|i| {
                    (target[i] - self.times[i]) / f32::from(self.ramp_left)
                });
            }
            self.time_target = target;
            self.timing = Some(timing);
        }
        if self.ramp_left > 0 {
            self.ramp_left -= 1;
            self.times = if self.ramp_left == 0 {
                self.time_target
            } else {
                std::array::from_fn(|i| self.times[i] + self.time_delta[i])
            };
        }
    }

    fn process(
        &mut self,
        delay_send: [f32; 2],
        settings: music::modulation::DelayLoop,
        tempo: u8,
    ) -> [f32; 2] {
        self.update_time(settings, tempo);
        let mut echo = [0.0; 2];
        if settings.low_pass != self.filter_step {
            self.filter_step = settings.low_pass;
            self.filter_target = music::modulation::filter_hz(settings.low_pass, false)
                .map_or(1.0, |hz| {
                    1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp()
                });
        }
        let approach = |current: &mut f32, target: f32| {
            let difference = target - *current;
            *current = if difference.abs() < 0.00001 {
                target
            } else {
                *current + difference * 0.005
            };
        };
        approach(
            &mut self.feedback_gain,
            f32::from(settings.feedback) / 100.0,
        );
        approach(&mut self.crossfeed, f32::from(settings.crossfeed) / 100.0);
        approach(&mut self.filter_coefficient, self.filter_target);
        if self.filter_coefficient == 1.0 {
            self.filtered = self.feedback;
        } else {
            for (value, input) in self.filtered.iter_mut().zip(self.feedback) {
                *value += self.filter_coefficient * (input - *value);
            }
        }
        let delay_input = std::array::from_fn::<_, 2, _>(|i| {
            let repeat =
                self.filtered[i] * (1.0 - self.crossfeed) + self.filtered[1 - i] * self.crossfeed;
            delay_send[i] + repeat * self.feedback_gain
        });
        self.delay.tick(
            &[delay_input[0], self.times[0], delay_input[1], self.times[1]],
            &mut echo,
        );
        self.feedback = echo;
        echo
    }
}

pub struct Mixer {
    chorus: Box<dyn AudioUnit>,
    chorus_mix: f32,
    saturation: Drive,
    delay: StereoDelay,
    reverb: Box<dyn AudioUnit>,
    master: f32,
    delay_gain: f32,
    pub overload: bool,
    reverb_gain: f32,
}

impl Mixer {
    pub fn new() -> Self {
        let mut chorus = Box::new(chorus(1, 0.008, 0.005, 0.35) | chorus(2, 0.008, 0.005, 0.35));
        chorus.set_sample_rate(f64::from(SAMPLE_RATE));
        chorus.allocate();
        let mut reverb = Box::new(reverb_stereo(12.0, 1.7, 0.55));
        reverb.set_sample_rate(f64::from(SAMPLE_RATE));
        reverb.allocate();
        Self {
            chorus,
            chorus_mix: 0.0,
            saturation: Drive::default(),
            delay: StereoDelay::new(),
            reverb,
            master: 0.0,
            delay_gain: 0.0,
            overload: false,
            reverb_gain: 0.0,
        }
    }

    pub fn process(
        &mut self,
        dry: [f32; 2],
        delay_send: [f32; 2],
        reverb_send: [f32; 2],
        state: &Performance,
        delay_tempo: u8,
    ) -> [f32; 2] {
        let echo = self
            .delay
            .process(delay_send, state.delay_loop, delay_tempo);
        let mut room = [0.0; 2];
        self.reverb.tick(
            &[
                reverb_send[0] + echo[0] * 0.15,
                reverb_send[1] + echo[1] * 0.15,
            ],
            &mut room,
        );
        self.master += (f32::from(state.master) * 0.018 - self.master) * 0.005;
        self.delay_gain += (f32::from(state.delay) * 0.01 - self.delay_gain) * 0.005;
        self.reverb_gain += (f32::from(state.reverb) * 0.01 - self.reverb_gain) * 0.005;
        let mut ensemble = dry;
        let target = f32::from(state.chorus) / 100.0;
        self.chorus_mix += (target - self.chorus_mix) * 0.005;
        if (target - self.chorus_mix).abs() < 0.00001 {
            self.chorus_mix = target;
        }
        // Keep the modulation and delay lines running through bypass for live entry.
        let mut widened = [0.0; 2];
        self.chorus.tick(&dry, &mut widened);
        for i in 0..2 {
            ensemble[i] += self.chorus_mix * (widened[i] - dry[i]);
            ensemble[i] = (ensemble[i] + self.delay_gain * echo[i] + self.reverb_gain * room[i])
                * self.master;
        }
        self.saturation
            .process(std::slice::from_mut(&mut ensemble), state.saturation);
        ensemble.map(|signal| {
            // Soft limiter with a linear region for normal signals.
            let magnitude = signal.abs();
            self.overload |= magnitude >= 1.0;
            if magnitude <= 0.78 {
                signal
            } else {
                signal.signum() * (0.78 + 0.20 * (magnitude - 0.78) / (magnitude - 0.58))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_smooths_into_symmetric_saturation_and_returns_to_exact_bypass() {
        let mut drive = Drive::default();
        let input = [0.25, -0.25];
        let mut block = [input; crate::BLOCK];
        drive.process(&mut block, 0);
        assert_eq!(block, [input; crate::BLOCK]);
        drive.process(&mut block, 100);
        assert!((block[0][0] - input[0]).abs() < 0.01);
        for _ in 0..80 {
            block.fill(input);
            drive.process(&mut block, 100);
        }
        assert!((block[0][0] - 0.8).abs() < 0.00001);
        assert_eq!(block[0][0], -block[0][1]);
        for _ in 0..80 {
            block.fill(input);
            drive.process(&mut block, 0);
        }
        assert_eq!(block, [input; crate::BLOCK]);
    }

    #[test]
    fn delay_taps_follow_the_clock_or_free_time_and_preserve_pending_audio() {
        use music::modulation::{DelayLoop, DelayTime::*};
        for (time, bpm, free_time, frames) in [
            (Free, 120, 1, 240),
            (Free, 50, 200, 48000),
            (Sixteenth, 120, 50, 6000),
            (Eighth, 120, 50, 12000),
            (DottedEighth, 120, 50, 18000),
            (Quarter, 200, 50, 14400),
            (Half, 50, 50, 115200),
        ] {
            let settings = DelayLoop {
                time,
                free_time,
                ..Default::default()
            };
            let mut delay = StereoDelay::new();
            for i in 0..=frames {
                let input = if i == 0 { [0.5, -0.25] } else { [0.0; 2] };
                let echo = delay.process(input, settings, bpm);
                let expected = if i == frames { [0.5, -0.25] } else { [0.0; 2] };
                assert!(
                    (echo[0] - expected[0]).abs() < 0.006 && (echo[1] - expected[1]).abs() < 0.006
                );
            }
        }
        let mut delay = StereoDelay::new();
        let settings = DelayLoop {
            time: Quarter,
            ..Default::default()
        };
        delay.process([1.0, 0.0], settings, 120);
        for i in 1..=14400 {
            let echo = delay.process([0.0; 2], settings, 200);
            if i == 1 {
                assert!(delay.times[0] < 0.5 && delay.times[0] > 0.49);
            }
            if i == 960 {
                assert_eq!(delay.times, [0.3; 2]);
            }
            if i == 14400 {
                assert!((echo[0] - 1.0).abs() < 0.002);
            }
        }
    }

    #[test]
    fn synced_delay_echo_uses_the_clock_tempo() {
        let mut state = Performance {
            tempo: 60,
            master: 50,
            delay: 100,
            reverb: 0,
            ..Default::default()
        };
        state.delay_loop.time = music::modulation::DelayTime::Quarter;
        let mut mixer = Mixer::new();
        let mut first = None;
        for frame in 0..=24_100 {
            let input = if frame == 0 { [0.4, 0.0] } else { [0.; 2] };
            let echo = mixer.process([0.; 2], input, [0.; 2], &state, 120);
            if echo[0].abs() > 0.01 {
                first.get_or_insert(frame);
            }
        }
        assert_eq!(first, Some(24_000));
    }

    #[test]
    fn feedback_controls_only_change_repeats_of_the_stereo_delay() {
        use music::modulation::DelayLoop;
        for (crossfeed, feedback, filter, expected_left, expected_right) in [
            (100, 50, 0, 0.0, 0.5),
            (0, 50, 0, 0.5, 0.0),
            (50, 50, 0, 0.25, 0.25),
            (100, 0, 0, 0.0, 0.0),
            (
                100,
                50,
                121,
                0.0,
                0.5 * (1.0 - (-std::f32::consts::TAU * 20.0 / SAMPLE_RATE as f32).exp()),
            ),
        ] {
            let state = Performance {
                delay_loop: DelayLoop {
                    crossfeed,
                    feedback,
                    low_pass: filter,
                    ..Default::default()
                },
                master: 50,
                delay: 100,
                reverb: 0,
                ..Default::default()
            };
            let mut mixer = Mixer::new();
            for _ in 0..4000 {
                mixer.process([0.0; 2], [0.0; 2], [0.0; 2], &state, state.tempo);
            }
            for sample in 0..=22501 {
                let input = if sample == 0 { [0.4, 0.0] } else { [0.0; 2] };
                let out = mixer.process([0.0; 2], input, [0.0; 2], &state, state.tempo);
                let check = |value: f32, gain: f32| {
                    assert!(
                        (value - 0.36 * gain).abs() < 0.0001,
                        "sample={sample}, measured={value}, gain={gain}"
                    )
                };
                match sample {
                    9000 => check(out[0], 1.0),
                    18001 => check(out[0], expected_left),
                    22501 => check(out[1], expected_right),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn shared_chorus_has_stereo_tails_and_master_drive_precedes_limiting() {
        let mut mixer = Mixer::new();
        let mut state = Performance {
            master: 50,
            delay: 0,
            reverb: 0,
            chorus: 100,
            ..Default::default()
        };
        let mut tail = 0.0;
        let mut stereo_difference = 0.0;
        for frame in 0..8000 {
            let sample = if frame < 6000 {
                (frame as f32 * 0.039).sin() * 0.2
            } else {
                0.0
            };
            let out = mixer.process([sample; 2], [0.0; 2], [0.0; 2], &state, state.tempo);
            if frame >= 6000 {
                tail += out[0].abs();
            }
            stereo_difference += (out[0] - out[1]).abs();
        }
        assert!(tail > 1.0 && stereo_difference > 1.0);
        state.chorus = 0;
        state.saturation = 100;
        let mut out = [0.0; 2];
        for _ in 0..5000 {
            out = mixer.process([0.3, -0.3], [0.0; 2], [0.0; 2], &state, state.tempo);
        }
        let driven = fundsp::math::softsign(0.3 * mixer.master * 16.0);
        let limited = 0.78 + 0.20 * (driven - 0.78) / (driven - 0.58);
        assert!((out[0] - limited).abs() < 0.00001 && out[1] == -out[0]);
        state.saturation = 0;
        for _ in 0..5000 {
            out = mixer.process([0.3, -0.3], [0.0; 2], [0.0; 2], &state, state.tempo);
        }
        assert_eq!(out, [0.3 * mixer.master, -0.3 * mixer.master]);
    }

    #[test]
    fn overload_latches_before_limiting() {
        let mut mixer = Mixer::new();
        let state = Performance::default();
        let process = |m: &mut Mixer, dry| m.process(dry, [0.0; 2], [0.0; 2], &state, state.tempo);
        process(&mut mixer, [0.0; 2]);
        assert!(!mixer.overload);
        let output = process(&mut mixer, [-1000.0, 0.0]);
        assert!(output[0].abs() < 1.0);
        process(&mut mixer, [0.0; 2]);
        assert!(mixer.overload);
    }

    #[test]
    fn channel_filters_attenuate_the_expected_band_and_return_to_dry() {
        for high_pass in [false, true] {
            let mut filter = ChannelFilter::new(high_pass);
            let mut power = [0.0; 2];
            for block in 0..200 {
                let mut signal = std::array::from_fn(|i| {
                    let t = std::f32::consts::TAU * (block * crate::BLOCK + i) as f32
                        / SAMPLE_RATE as f32;
                    [(80.0 * t).sin(), (8000.0 * t).sin()]
                });
                // Both stages use 1280 Hz, six octaves above 20 Hz.
                filter.process(&mut signal, if high_pass { 73 } else { 49 });
                if block >= 100 {
                    for sample in signal {
                        for side in 0..2 {
                            power[side] += sample[side] * sample[side];
                        }
                    }
                }
            }
            let (pass, stop) = if high_pass { (1, 0) } else { (0, 1) };
            assert!(power[pass] > 800.0 && power[stop] < 60.0, "{power:?}");
            for _ in 0..110 {
                filter.process(&mut [[0.2, -0.1]; crate::BLOCK], 0);
            }
            let dry = [[0.17, -0.38]; crate::BLOCK];
            let mut signal = dry;
            filter.process(&mut signal, 0);
            assert_eq!(signal, dry);
        }
    }

    #[test]
    fn dry_signal_does_not_leak_into_zero_sends() {
        let state = Performance {
            delay: 100,
            reverb: 100,
            ..Performance::default()
        };
        let mut mixer = Mixer::new();
        let first = mixer.process([0.25, -0.25], [0.0; 2], [0.0; 2], &state, state.tempo);
        assert!(first[0] > 0.0 && first[1] < 0.0);
        for _ in 0..SAMPLE_RATE {
            assert_eq!(
                mixer.process([0.0; 2], [0.0; 2], [0.0; 2], &state, state.tempo),
                [0.0; 2]
            );
        }
    }
}
