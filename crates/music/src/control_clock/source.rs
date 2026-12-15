//! Compiled modulation sources and the two sampling schedules used by the instrument.
use super::ControlClock;
use crate::{
    Ensemble, Event, Performance,
    gesture::Gesture,
    modulation::{Route, StepMod, Wave},
};

/// Sample the musical phase at the selected control rate, or read live state at the routing stage.
#[derive(Clone, Copy)]
pub enum ModulationSource {
    Off,
    Clocked(fn(PhaseInput<'_>) -> f64),
    Live(fn(&LiveInput<'_>, Route) -> Option<f64>),
}

#[derive(Clone, Copy)]
pub struct PhaseInput<'a> {
    pub phase: f64,
    pub cycle: u64,
    pub stream: u64,
    pub gesture: &'a Gesture,
    pub steps: &'a StepMod,
}

impl PhaseInput<'_> {
    // Index the sequence directly so every control rate reaches the same knots.
    fn word(self, index: u64) -> u64 {
        crate::generative::Random(
            self.stream
                .wrapping_add(index.wrapping_mul(0x9e3779b97f4a7c15)),
        )
        .next_word()
    }
    fn knot(self, index: u64) -> f64 {
        (self.word(index) >> 32) as f64 * (2.0 / f64::from(u32::MAX)) - 1.0
    }
}

/// Inputs visible at this route's grid, pitch or sound stage.
pub struct LiveInput<'a> {
    pub base: &'a Performance,
    pub grid: &'a Performance,
    pub voice: usize,
    pub ensemble: Option<&'a Ensemble>,
    pub macro_inputs: [u8; 2],
    pub(super) clock: &'a ControlClock,
}

impl LiveInput<'_> {
    pub fn event(&self) -> Option<&Event> {
        self.clock.last_events[self.voice].as_ref()
    }
    pub fn step(&self) -> Option<u64> {
        self.clock.steps[self.voice]
    }
    pub fn pulse(&self) -> u64 {
        self.clock.pulse
    }
}

impl Wave {
    pub const fn modulation_source(self) -> ModulationSource {
        use ModulationSource::{Clocked, Live, Off};
        match self {
            Self::Off => Off,
            Self::Sine => Clocked(|input| (input.phase * std::f64::consts::TAU).sin()),
            Self::Triangle => Clocked(|input| 1.0 - 4.0 * (input.phase - 0.5).abs()),
            Self::Square => Clocked(|input| if input.phase < 0.5 { 1.0 } else { -1.0 }),
            Self::Sawtooth | Self::BeatPhase | Self::BarPhase => {
                Clocked(|input| 2.0 * input.phase - 1.0)
            }
            Self::SampleHold => Clocked(|input| input.knot(input.cycle)),
            Self::SmoothRandom => Clocked(smooth_random),
            Self::Chaos => Clocked(chaos),
            Self::Envelope => Clocked(envelope),
            Self::RandomWalk => Clocked(random_walk),
            Self::Gesture => Clocked(|input| {
                f64::from(input.gesture.value(((input.phase * 16.0) as usize).min(15))) / 50.0 - 1.0
            }),
            Self::Steps => Clocked(|input| input.steps.sample(input.phase, false)),
            Self::Function => Clocked(|input| input.steps.sample(input.phase, true)),
            Self::NotePitch | Self::Velocity | Self::Accent => {
                Live(|input, route| route.source.note_value(input.event()?))
            }
            Self::AttackDecay | Self::Adsr => Live(|input, route| {
                input.event()?;
                Some(
                    2.0 * input.clock.gates[input.voice].level(input.clock.note_frame, route) - 1.0,
                )
            }),
            Self::MacroA | Self::MacroB => Live(|input, route| {
                Some(
                    f64::from(input.macro_inputs[usize::from(route.source == Wave::MacroB)]) / 50.0
                        - 1.0,
                )
            }),
            Self::SequencePosition => Live(sequence_position),
            Self::ClockPulse => Live(clock_pulse),
            Self::TouchX | Self::TouchY => Live(touch),
            Self::ButtonUp
            | Self::ButtonDown
            | Self::ButtonLeft
            | Self::ButtonRight
            | Self::ButtonBack
            | Self::ButtonEsc
            | Self::ButtonView
            | Self::ButtonPower
            | Self::ButtonEdit
            | Self::ButtonRun
            | Self::ButtonOk => Live(|input, route| {
                Some(bipolar(
                    input.base.held_buttons & route.source.button_mask()? != 0,
                ))
            }),
            Self::EnigmaRegister | Self::AnalogTap | Self::GeneratorPitch => {
                Live(|input, route| {
                    input.ensemble?.generator_signal(
                        input.grid,
                        route.generator_voice.map_or(input.voice, usize::from),
                        route.source,
                    )
                })
            }
            Self::CvInput => Live(cv),
            Self::GateInput => Live(|input, route| {
                Some(bipolar(
                    input.base.gate_levels & (1 << (route.input_port - 1)) != 0,
                ))
            }),
        }
    }
}

fn bipolar(high: bool) -> f64 {
    if high { 1.0 } else { -1.0 }
}

fn sequence_position(input: &LiveInput<'_>, _: Route) -> Option<f64> {
    let length = u64::from(input.grid.lengths[input.voice].max(1));
    let index =
        (input.step()? % length + u64::from(input.grid.channels[input.voice].rotation)) % length;
    Some(2.0 * index as f64 / (length - 1).max(1) as f64 - 1.0)
}

fn clock_pulse(input: &LiveInput<'_>, route: Route) -> Option<f64> {
    let (rate, origin) = if route.clock_rate.is_auto() {
        (
            input.grid.channels[input.voice].rate,
            u64::from(input.grid.offsets[input.voice]) * crate::sequencing::PULSES_PER_STEP,
        )
    } else {
        (route.clock_rate, 0)
    };
    let period = rate.pulses(
        input.voice,
        input.grid.active_pattern(input.voice).is_some(),
    );
    Some(bipolar(
        input.base.running
            && input
                .pulse()
                .checked_sub(origin)
                .is_some_and(|p| p % period < period / 4),
    ))
}

fn touch(input: &LiveInput<'_>, route: Route) -> Option<f64> {
    let xy = if input.base.xy_loop.playing {
        input.base.xy_loop.position(
            Gesture::slot(input.clock.gesture_sample_tick, route.beats),
            input.base.gesture.reverse,
        )
    } else {
        input.base.touch_xy
    };
    Some(f64::from(xy[route.source.touch_axis()?]) / 50.0 - 1.0)
}

fn cv(input: &LiveInput<'_>, route: Route) -> Option<f64> {
    let mv = f64::from(input.base.cv_millivolts[usize::from(route.input_port - 1)]);
    Some(if route.unipolar {
        2.0 * (mv / 5000.0).clamp(0.0, 1.0) - 1.0
    } else {
        (mv / 5000.0).clamp(-1.0, 1.0)
    })
}

fn random_walk(input: PhaseInput<'_>) -> f64 {
    // Replace one of eight signs each cycle. Their sum moves one step up,
    // down, or stays put. Adjacent words reconstruct the walk at any beat.
    let group = input.cycle / 8;
    let mask = (1_u8 << (input.cycle % 8)) - 1;
    let previous = input.word(group) as u8;
    let next = input.word(group + 1) as u8;
    let signs = (previous & !mask) | (next & mask);
    f64::from(signs.count_ones()) * 0.25 - 1.0
}

fn chaos(input: PhaseInput<'_>) -> f64 {
    // Each sixteen-cycle segment has a seed-addressable initial condition.
    // Connecting adjacent knots also keeps the reseed boundary continuous.
    let initial = |segment| 0.5 + 0.4 * input.knot(segment);
    let logistic = |x: f64| 3.97 * x * (1.0 - x);
    let step = input.cycle % 16;
    let mut x = initial(input.cycle / 16);
    for _ in 0..step {
        x = logistic(x);
    }
    let next = if step == 15 {
        initial(input.cycle.wrapping_add(1) / 16)
    } else {
        logistic(x)
    };
    (x + (next - x) * input.phase) * 2.0 - 1.0
}

fn envelope(input: PhaseInput<'_>) -> f64 {
    // Independent seed draws set attack length, peak and release end in each cycle.
    let index = input.cycle.wrapping_mul(3);
    let attack = 0.35 + 0.25 * input.knot(index);
    let peak = 0.75 + 0.25 * input.knot(index.wrapping_add(1));
    let end = 0.86 + 0.14 * input.knot(index.wrapping_add(2));
    let level = if input.phase < attack {
        input.phase / attack
    } else {
        ((end - input.phase) / (end - attack)).max(0.0)
    };
    2.0 * level * peak - 1.0
}

fn smooth_random(input: PhaseInput<'_>) -> f64 {
    let start = input.knot(input.cycle);
    let end = input.knot(input.cycle.wrapping_add(1));
    start + (end - start) * input.phase * input.phase * (3.0 - 2.0 * input.phase)
}
