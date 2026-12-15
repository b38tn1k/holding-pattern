//! Tempo-synchronized modulation sampled on audio block boundaries.
pub mod source;
use source::{LiveInput, ModulationSource};
pub const BLOCK: usize = 24;
pub const SAMPLE_RATE: u32 = 48_000;
use crate::{
    Performance, VOICES,
    modulation::{ControlRate, Route, Wave},
    sequencing::Meter,
};

const BEAT: u64 = SAMPLE_RATE as u64 * 60;

pub fn held_envelope(age: u64, attack: f64, decay: f64, sustain: f64) -> f64 {
    let elapsed = age as f64;
    if elapsed < attack {
        return elapsed / attack;
    }
    if decay == 0.0 {
        return sustain;
    }
    sustain + (1.0 - sustain) * (1.0 - (elapsed - attack) / decay).max(0.0)
}

#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct NoteGate {
    start: u64,
    end_pulse: f64,
    release: Option<u64>,
}

impl NoteGate {
    fn level(self, frame: u64, route: Route) -> f64 {
        let [attack, decay, sustain, release] = route.envelope;
        let frames = |n| f64::from(n) * f64::from(SAMPLE_RATE) / 100.0;
        let ad = route.source == crate::modulation::Wave::AttackDecay;
        let held = |at: u64| {
            held_envelope(
                at - self.start,
                frames(attack),
                frames(decay),
                if ad { 0.0 } else { f64::from(sustain) / 100.0 },
            )
        };
        if !ad && let Some(off) = self.release {
            if release == 0 {
                return 0.0;
            }
            return held(off) * (1.0 - (frame - off) as f64 / frames(release)).max(0.0);
        }
        held(frame)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ControlClock {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scene_switches: Option<[u8; 2]>,
    /// The preceding block resolves the position used by a route-controlled routing matrix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    route_scene_position: Option<(u8, u8)>,
    phase: u64,
    note_frame: u64,
    gates: [NoteGate; VOICES],
    channel_count: u8,
    roles: [Option<u8>; VOICES],
    free_frames: u64,
    gesture_sample_tick: u64,
    frames_left: u32,
    rate: ControlRate,
    meter: Meter,
    seed: u64,
    gesture: crate::gesture::Gesture,
    routes: [[Route; 2]; VOICES],
    offsets: [[i16; 2]; VOICES],
    pulse: u64,
    steps: [Option<u64>; VOICES],
    last_events: [Option<crate::Event>; VOICES],
    slew: [[Option<f64>; 2]; VOICES],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RouteStage {
    Grid,
    Pitch,
    Sound,
}

impl RouteStage {
    fn for_target(target: crate::Parameter) -> Self {
        use crate::Parameter::*;
        match target {
            Length | TrackRate | PhaseOffset | Rotation | EuclideanHits | RegisterTap
            | AccentDepth | ScenePosition => Self::Grid,
            Pitch | TriggerChance | RatchetShift => Self::Pitch,
            _ => Self::Sound,
        }
    }
}

impl ControlClock {
    pub(crate) fn valid(&self) -> bool {
        usize::from(self.channel_count) <= VOICES
            && self
                .roles
                .iter()
                .flatten()
                .all(|&r| usize::from(r) < VOICES)
            && self
                .route_scene_position
                .is_none_or(|(slot, pos)| (1..=4).contains(&slot) && pos <= 100)
            && self.note_frame <= i64::MAX as u64
            && self.gates.iter().all(|g| {
                g.start <= self.note_frame
                    && g.release
                        .is_none_or(|r| (g.start..=self.note_frame).contains(&r))
                    && g.end_pulse.is_finite()
                    && g.end_pulse >= 0.0
            })
            && self.free_frames < 8 * u64::from(SAMPLE_RATE)
            && self.frames_left <= SAMPLE_RATE / self.rate.hz()
            && self.frames_left.is_multiple_of(BLOCK as u32)
            && self.gesture.valid()
            && self.routes.iter().flatten().all(|r| r.valid())
            && self.last_events.iter().flatten().all(crate::Event::valid)
            && self
                .offsets
                .iter()
                .flatten()
                .all(|v| (-4096..=4096).contains(v))
            && self
                .slew
                .iter()
                .flatten()
                .flatten()
                .all(|v| (-4096.0..=4096.0).contains(v))
    }

    pub fn restart_transport(&mut self) {
        *self = Self {
            free_frames: self.free_frames,
            ..Default::default()
        };
    }

    pub fn scene_switches(&self) -> [u8; 2] {
        self.scene_switches.unwrap_or_default()
    }

    pub fn route_offsets(&self, voice: usize) -> [Option<i16>; 2] {
        if voice >= usize::from(self.channel_count) {
            return [None; 2];
        }
        self.slew[voice].map(|value| value.map(|v| v.round() as i16))
    }

    pub fn gesture_tick(&self, free: bool) -> u64 {
        if free {
            return self.free_frames * 16 / u64::from(SAMPLE_RATE);
        }
        (self.phase / BEAT) * 16 + (self.phase % BEAT) * 16 / BEAT
    }

    pub fn advance_with_clock(
        &mut self,
        base: &Performance,
        timing: crate::external_clock::Timing,
    ) {
        self.advance_with_transport(base, timing, self.transport(base));
    }

    fn previous_position(&self, slot: u8, fallback: u8) -> u8 {
        self.route_scene_position
            .filter(|(n, _)| *n == slot)
            .map_or(fallback, |(_, p)| p)
    }

    pub fn transport(&self, base: &Performance) -> crate::scene::SceneTransport {
        base.routed_blend
            .as_ref()
            .and_then(|blend| {
                blend.transport_at(self.previous_position(blend.slot, base.scene_position))
            })
            .unwrap_or(crate::scene::SceneTransport {
                tempo: base.tempo,
                swing: base.swing,
                meter: base.meter,
            })
    }

    pub fn advance(&mut self, base: &Performance) {
        self.advance_with_clock(base, crate::external_clock::Timing::Internal);
    }

    pub fn advance_with_transport(
        &mut self,
        base: &Performance,
        timing: crate::external_clock::Timing,
        transport: crate::scene::SceneTransport,
    ) {
        use crate::external_clock::Timing;
        let external_phase = match timing {
            Timing::Internal => None,
            Timing::External(pos) if base.running => Some(pos.beat_phase()),
            _ => Some(self.phase),
        };
        if let Some(phase) = external_phase {
            self.phase = phase;
        }
        let count = base
            .routed_blend
            .as_ref()
            .and_then(|blend| {
                blend.channel_count_at(self.previous_position(blend.slot, base.scene_position))
            })
            .unwrap_or(base.channel_count);
        let scene_routes = base.routed_blend.as_ref().and_then(|blend| {
            let position = self.previous_position(blend.slot, base.scene_position);
            let mut routes = blend.target.routes_at(&blend.start, position)?;
            // A live scene-position controller must keep driving the blend even if the
            // recalled slot contains a different destination.
            for (lane, live) in routes
                .iter_mut()
                .flatten()
                .zip(base.routes.iter().flatten())
            {
                if live.enabled
                    && live.source != Wave::Off
                    && live.target == crate::Parameter::ScenePosition
                {
                    *lane = *live;
                }
            }
            Some(routes)
        });
        let routes = scene_routes.as_ref().unwrap_or(&base.routes);
        let roles = std::array::from_fn(|i| base.channels[i].generator_role);
        if self.frames_left == 0
            || self.roles != roles
            || self.channel_count != count
            || self.rate != base.control_rate
            || self.routes != *routes
            || self.gesture != base.gesture
            || self.meter != transport.meter
            || self.seed != base.seed
        {
            for (i, role) in roles.iter().enumerate() {
                if *role != self.roles[i] || i >= usize::from(count) {
                    self.last_events[i] = None;
                    self.steps[i] = None;
                }
            }
            self.roles = roles;
            self.channel_count = count;
            self.gesture = base.gesture;
            self.meter = transport.meter;
            self.seed = base.seed;
            self.rate = base.control_rate;
            if self.routes != *routes {
                for (voice, routes) in routes.iter().enumerate() {
                    for (slot, route) in routes.iter().enumerate() {
                        if self.routes[voice][slot].target != route.target {
                            self.slew[voice][slot] = None;
                        }
                    }
                }
                self.routes = *routes;
            }
            self.frames_left = SAMPLE_RATE / self.rate.hz();
            let gesture_tick = base
                .gesture
                .frozen_tick
                .map_or_else(|| self.gesture_tick(base.gesture.free), u64::from);
            self.gesture_sample_tick = gesture_tick;
            for (voice, (offsets, routes)) in self
                .offsets
                .iter_mut()
                .zip(self.routes)
                .take(usize::from(count.max(base.channel_count)))
                .enumerate()
            {
                for (slot, (offset, route)) in offsets.iter_mut().zip(routes).enumerate() {
                    if matches!(route.source.modulation_source(), ModulationSource::Live(_)) {
                        continue;
                    }
                    let unit = match route.source {
                        Wave::BeatPhase => (BEAT / 4) * transport.meter.steps_per_beat(),
                        Wave::BarPhase => (BEAT / 4) * transport.meter.steps_per_bar(),
                        _ => BEAT,
                    };
                    let cycle = unit * u64::from(route.beats.max(1));
                    let phase = if route.source == crate::modulation::Wave::Gesture {
                        crate::gesture::Gesture::slot(gesture_tick, route.beats) as f64 / 16.0
                    } else {
                        (self.phase % cycle) as f64 / cycle as f64
                    };
                    let role = base.channels[voice].role(voice);
                    let stream =
                        base.seed ^ ((role * 2 + slot) as u64).wrapping_mul(0xd1342543de82ef95);
                    *offset = route.displacement(phase, self.phase / cycle, stream, &base.gesture);
                }
            }
        }
        if base.running {
            self.note_frame += BLOCK as u64;
            self.phase = self
                .phase
                .wrapping_add(BLOCK as u64 * u64::from(transport.tempo));
        }
        self.free_frames = (self.free_frames + BLOCK as u64) % (8 * u64::from(SAMPLE_RATE));
        if base.running || base.gesture.free {
            self.frames_left -= BLOCK as u32;
        }
        if let Some(phase) = external_phase {
            self.phase = phase;
        }
    }

    pub fn latch_steps(&mut self, ensemble: &crate::Ensemble, active: usize) {
        for (voice, step) in self.steps.iter_mut().take(active).enumerate() {
            if let Some(current) = ensemble.onset_step(voice) {
                *step = Some(current);
            }
        }
    }

    pub fn latch(
        &mut self,
        events: &[Option<crate::Event>; VOICES],
        pulse: f64,
        divisions: &[u64; VOICES],
    ) {
        for (i, event) in events.iter().enumerate() {
            if let Some(hit) = event {
                self.last_events[i] = Some(*hit);
                let duration = hit
                    .sounding_pulses(divisions[i])
                    .unwrap_or_else(|| divisions[i] as f64 / f64::from(hit.ratchets));
                self.gates[i] = NoteGate {
                    start: self.note_frame,
                    end_pulse: pulse + duration,
                    release: None,
                };
            } else if self.gates[i].release.is_none() && pulse >= self.gates[i].end_pulse {
                self.gates[i].release = Some(self.note_frame);
            }
        }
    }

    #[cfg(test)]
    fn apply(&mut self, base: &Performance) -> Option<Performance> {
        self.advance(base);
        let mut result = None;
        self.route_grid_into(base, &mut result, None, None);
        self.route_into(base, &mut result, true, None);
        self.route_into(base, &mut result, false, None);
        result
    }

    pub fn route_into(
        &mut self,
        base: &Performance,
        result: &mut Option<Performance>,
        pitch: bool,
        ensemble: Option<&crate::Ensemble>,
    ) {
        self.apply_routes(
            base,
            result,
            if pitch {
                RouteStage::Pitch
            } else {
                RouteStage::Sound
            },
            ensemble,
        );
    }

    /// Resolve track controls before the ensemble looks up the next onset.
    /// A grid driven by its own step or note uses the preceding latched event.
    pub fn route_grid_into(
        &mut self,
        base: &Performance,
        result: &mut Option<Performance>,
        ensemble: Option<&crate::Ensemble>,
        pulse: Option<u64>,
    ) {
        if let Some(pulse) = pulse {
            self.pulse = pulse;
        }
        self.apply_routes(base, result, RouteStage::Grid, ensemble);
        if let Some(blend) = &base.routed_blend {
            let state = result.get_or_insert_with(|| *base);
            let boundary = pulse.is_some_and(|p| {
                p.is_multiple_of(self.meter.steps_per_bar() * crate::sequencing::PULSES_PER_STEP)
            });
            self.route_scene_position = Some((blend.slot, state.scene_position));
            blend.apply(
                state,
                state.scene_position,
                boundary,
                &mut self.scene_switches,
            );
        } else {
            self.scene_switches = None;
            self.route_scene_position = None;
        }
    }

    fn apply_routes(
        &mut self,
        base: &Performance,
        result: &mut Option<Performance>,
        stage: RouteStage,
        ensemble: Option<&crate::Ensemble>,
    ) {
        let macro_inputs = if stage == RouteStage::Grid {
            base.routed_blend
                .as_ref()
                .and_then(|blend| {
                    let at = self.previous_position(blend.slot, base.scene_position);
                    blend.target.macro_positions_at(&blend.start, at)
                })
                .unwrap_or(base.macro_inputs)
        } else {
            result.as_ref().unwrap_or(base).macro_inputs
        };
        let count = if stage == RouteStage::Grid {
            usize::from(self.channel_count)
        } else {
            result.as_ref().unwrap_or(base).active_channels()
        };
        // A controller on an outgoing instrument can still reverse the scene change.
        let lanes = if stage == RouteStage::Grid {
            count.max(base.active_channels())
        } else {
            count
        };
        for (voice, (routes, offsets)) in
            self.routes.iter().zip(self.offsets).take(lanes).enumerate()
        {
            let grid = if stage == RouteStage::Grid {
                base
            } else {
                result.as_ref().unwrap_or(base)
            };
            let selected = routes.map(|r| {
                RouteStage::for_target(r.target) == stage
                    && (voice < count || r.target == crate::Parameter::ScenePosition)
            });
            if !selected[0] && !selected[1] {
                continue;
            }
            let input = LiveInput {
                base,
                grid,
                voice,
                ensemble,
                macro_inputs,
                clock: self,
            };
            let values = std::array::from_fn::<_, 2, _>(|i| {
                let route = routes[i];
                if !selected[i] || !route.enabled {
                    return None;
                }
                match route.source.modulation_source() {
                    ModulationSource::Off => None,
                    ModulationSource::Clocked(_)
                        if route.source == Wave::Gesture
                            && base.gesture.live.is_none()
                            && !base.gesture.points.iter().any(|&v| v <= 100) =>
                    {
                        None
                    }
                    ModulationSource::Clocked(_) => Some(offsets[i]),
                    ModulationSource::Live(sample) => {
                        sample(&input, route).map(|v| route.scale_input(v))
                    }
                }
            });
            let enabled = values.map(|v| v.is_some());
            let offsets: [i16; 2] = std::array::from_fn(|i| {
                if !selected[i] {
                    return 0;
                }
                let route = routes[i];
                let previous = &mut self.slew[voice][i];
                let Some(wanted) = values[i] else {
                    *previous = None;
                    return 0;
                };
                let wanted = f64::from(wanted);
                let mut value = wanted;
                if route.slew_ms != 0
                    && let Some(last) = *previous
                {
                    let desc = route.target.descriptor();
                    let step = f64::from(desc.max - desc.min) * BLOCK as f64 * 1000.0
                        / (f64::from(SAMPLE_RATE) * f64::from(route.slew_ms));
                    value = wanted.clamp(last - step, last + step);
                }
                *previous = Some(value);
                value.round() as i16
            });
            for (i, route) in routes.iter().enumerate() {
                if !enabled[i] {
                    continue;
                }
                let pair = enabled[0] && enabled[1] && routes[0].target == routes[1].target;
                if i == 1 && pair {
                    continue;
                }
                // Shared effects carry the previous instrument’s result into this pair.
                let base_value = route.target.value(result.as_ref().unwrap_or(base), voice);
                let mut value = route.apply(base_value, offsets[i]);
                if i == 0 && pair {
                    value = routes[1].apply(value, offsets[1]);
                }
                if value != base_value {
                    route.target.set(result.get_or_insert(*base), voice, value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Parameter, modulation::Wave};
    #[test]
    fn routed_size_changes_activate_new_routes_and_keep_the_controller_reachable() {
        use crate::scene::{MixScope, MixerScene, RoutedBlend};
        for (start, end, controller) in [(2, 6, 0), (6, 2, 5)] {
            let mut base = Performance {
                channel_count: start,
                ..Default::default()
            };
            let a = MixerScene::capture_scoped(&base, MixScope::Mutes);
            base.channel_count = end;
            let b = MixerScene::capture_scoped(&base, MixScope::Mutes);
            base.channel_count = start;
            base.routed_blend = Some(RoutedBlend {
                start: a,
                target: b,
                slot: 1,
            });
            let x = Route {
                source: Wave::TouchX,
                target: Parameter::ScenePosition,
                unipolar: true,
                depth: 100,
                combine: crate::modulation::Combine::Replace,
                ..Default::default()
            };
            base.routes[controller][0] = x;
            base.routes[5][1] = Route {
                source: Wave::TouchY,
                target: Parameter::CvValue,
                ..x
            };
            base.touch_xy = [100, 100];
            let mut clock = ControlClock::default();
            for _ in 0..3 {
                let effective = clock.apply(&base).unwrap();
                assert_eq!(effective.channel_count, end);
                assert_eq!(
                    effective.channels[5].cv_value,
                    if end == 6 { 100 } else { 0 }
                );
            }
            base.touch_xy[0] = 0;
            assert_eq!(clock.apply(&base).unwrap().channel_count, start);
        }
    }

    #[test]
    fn a_live_controller_can_drive_a_scene_of_modulation_routes() {
        use crate::{
            modulation::Combine,
            scene::{MixScope, MixerScene, RoutedBlend},
        };
        let mut state = Performance::default();
        state.routes[0] = [Route::default(); 2];
        let start = MixerScene::capture_scoped(&state, MixScope::Modulation);
        state.routes[0][1] = Route {
            source: Wave::TouchY,
            target: Parameter::Gain,
            enabled: true,
            unipolar: true,
            depth: 100,
            combine: Combine::Replace,
            ..Default::default()
        };
        let target = MixerScene::capture_scoped(&state, MixScope::Modulation);
        state.routes[0][1] = Route::default();
        state.routes[0][0] = Route {
            source: Wave::TouchX,
            target: Parameter::ScenePosition,
            unipolar: true,
            depth: 100,
            combine: Combine::Replace,
            ..Default::default()
        };
        state.routed_blend = Some(RoutedBlend {
            start,
            target,
            slot: 1,
        });
        let mut clock = ControlClock::default();
        state.touch_xy = [100, 17];
        clock.apply(&state);
        assert_eq!(clock.apply(&state).unwrap().channels[0].gain, 17);
        state.touch_xy = [100, 83];
        assert_eq!(clock.apply(&state).unwrap().channels[0].gain, 83);
        state.touch_xy = [0, 83];
        clock.apply(&state);
        assert_eq!(
            clock.apply(&state).unwrap().channels[0].gain,
            state.channels[0].gain
        );
    }

    #[test]
    fn external_sources_read_selected_ports_with_transport_running_or_paused() {
        let mut base = Performance::default();
        for (voice, source, port) in [(0, Wave::CvInput, 8), (1, Wave::GateInput, 3)] {
            base.routes[voice][0] = Route {
                source,
                input_port: port,
                target: Parameter::Gain,
                depth: 100,
                combine: crate::modulation::Combine::Replace,
                unipolar: true,
                ..Default::default()
            };
        }
        let mut clock = ControlClock::default();
        base.cv_millivolts.fill(5000);
        for running in [true, false] {
            base.running = running;
            for (mv, gain) in [(-5000, 0), (0, 0), (2500, 50), (5000, 100), (7000, 100)] {
                base.cv_millivolts[7] = mv;
                for (bits, gate) in [(0xfb, 0), (4, 100)] {
                    base.gate_levels = bits;
                    let effective = clock.apply(&base).unwrap_or(base);
                    assert_eq!(
                        [effective.channels[0].gain, effective.channels[1].gain],
                        [gain, gate]
                    );
                    assert_eq!(effective.channels[2..], base.channels[2..]);
                }
            }
        }
    }

    #[test]
    fn physical_buttons_gate_independently_while_running_or_paused() {
        use crate::modulation::Combine;
        for source in Wave::ALL.into_iter().filter(|w| w.button_mask().is_some()) {
            let mask = source.button_mask().unwrap();
            let mut base = Performance::default();
            base.routes[1][0] = Route {
                source,
                target: crate::Parameter::Gain,
                depth: 100,
                combine: Combine::Replace,
                unipolar: true,
                ..Default::default()
            };
            let mut clock = ControlClock::default();
            for running in [true, false] {
                base.running = running;
                for (held, gain) in [(0, 0), (mask, 100), (!mask, 0), (u16::MAX, 100)] {
                    base.held_buttons = held;
                    let effective = clock.apply(&base).unwrap_or(base);
                    assert_eq!(effective.channels[1].gain, gain);
                    assert_eq!(effective.channels[0], base.channels[0]);
                }
            }
        }
    }

    #[test]
    fn switching_sampling_schedules_discards_unavailable_input_even_with_held_offsets() {
        let mut state = Performance {
            running: false,
            control_rate: ControlRate::Hz250,
            macro_inputs: [23, 0],
            ..Default::default()
        };
        state.routes[0][0] = Route {
            target: Parameter::Gain,
            unipolar: true,
            depth: 100,
            combine: crate::modulation::Combine::Replace,
            ..Default::default()
        };
        let mut clock = ControlClock::default();
        for (source, expected) in [
            (Wave::Square, Some(100)),
            (Wave::Velocity, None),
            (Wave::MacroA, Some(23)),
            (Wave::GeneratorPitch, None),
            (Wave::Sawtooth, Some(0)),
            (Wave::Off, None),
        ] {
            state.routes[0][0].source = source;
            let effective = clock.apply(&state).unwrap_or(state);
            assert_eq!(clock.route_offsets(0)[0], expected, "{source:?}");
            assert_eq!(
                effective.channels[0].gain,
                expected.map_or(state.channels[0].gain, |v| v as u8)
            );
        }
    }

    #[test]
    fn both_macro_sources_reach_routes_on_the_next_block_while_paused() {
        let mut base = Performance {
            running: false,
            ..Default::default()
        };
        for (i, source) in [Wave::MacroA, Wave::MacroB].into_iter().enumerate() {
            base.routes[i][0] = Route {
                source,
                target: Parameter::Gain,
                unipolar: true,
                combine: crate::modulation::Combine::Replace,
                depth: 100,
                ..Default::default()
            };
        }
        let mut clock = ControlClock::default();
        for values in [[0, 100], [23, 82], [100, 0]] {
            base.macro_inputs = values;
            let effective = clock.apply(&base).unwrap();
            assert_eq!(
                [effective.channels[0].gain, effective.channels[1].gain],
                values
            );
            assert_eq!(effective.channels[2..], base.channels[2..]);
            for (voice, value) in values.into_iter().enumerate() {
                assert_eq!(clock.route_offsets(voice), [Some(i16::from(value)), None]);
            }
        }
        base.channel_count = 1;
        base.routes[0][0].enabled = false;
        let _ = clock.apply(&base);
        assert_eq!(clock.route_offsets(0), [None; 2]);
        assert_eq!(clock.route_offsets(1), [None; 2]);
    }

    #[test]
    fn custom_limits_bound_each_slots_result_before_following_routes() {
        let mut s = Performance::default();
        let route = Route {
            source: Wave::Square,
            target: Parameter::Pan,
            depth: 75,
            limits: [25, 60],
            ..Default::default()
        };
        s.routes[0] = [
            route,
            Route {
                depth: -10,
                limits: [0, 100],
                ..route
            },
        ];
        let mut clock = ControlClock::default();
        assert!(clock.apply(&s).is_none());
        s.routes[0][0].depth = -75;
        assert_eq!(clock.apply(&s).unwrap().channels[0].pan, -70);
        s.routes[0][1].limits = [60, 60];
        assert_eq!(clock.apply(&s).unwrap().channels[0].pan, 20);
        assert!(
            !Route {
                limits: [60, 59],
                ..route
            }
            .valid()
        );
        assert!(
            !Route {
                limits: [0, 101],
                ..route
            }
            .valid()
        );
        assert!(
            !Route {
                slew_ms: 251,
                ..route
            }
            .valid()
        );
    }

    #[test]
    fn slew_time_depends_on_audio_frames_and_destination_range() {
        let rise_blocks = SAMPLE_RATE as usize / 10 / BLOCK;
        for rate in ControlRate::ALL {
            let mut state = Performance {
                control_rate: rate,
                ..Default::default()
            };
            let route = Route {
                source: Wave::Gesture,
                target: Parameter::Pan,
                depth: 50,
                slew_ms: 100,
                ..Default::default()
            };
            state.routes[0][0] = route;
            state.routes[1][0] = Route {
                slew_ms: 0,
                ..route
            };
            state.gesture.live = Some(0);
            let mut clock = ControlClock::default();
            assert_eq!(clock.apply(&state).unwrap().channels[0].pan, -100);
            state.gesture.live = Some(100);
            for block in 1..=rise_blocks {
                let result = clock.apply(&state).unwrap();
                assert_eq!(
                    i32::from(result.channels[0].pan),
                    -100 + (200 * block / rise_blocks) as i32
                );
                assert_eq!(result.channels[1].pan, 100);
            }
            state.running = false;
            state.gesture.live = Some(0);
            for _ in 0..rise_blocks / 2 {
                clock.apply(&state);
            }
            assert_eq!(clock.slew[0][0], Some(0.0));
            state.routes[0][0].enabled = false;
            clock.apply(&state);
            assert!(clock.slew[0][0].is_none());
            state.routes[0][0].enabled = true;
            assert_eq!(clock.apply(&state).unwrap().channels[0].pan, -100);
            state.routes[0][0].target = Parameter::Timbre;
            clock.apply(&state);
            assert_eq!(clock.slew[0][0], Some(-50.0));
        }
    }

    #[test]
    fn seconds_and_freeze_preserve_each_routes_position_through_transport_changes() {
        let mut state = Performance {
            control_rate: ControlRate::Hz2000,
            ..Default::default()
        };
        state.gesture.points = std::array::from_fn(|i| 50 + i as u8);
        state.gesture.free = true;
        let route = Route {
            source: Wave::Gesture,
            depth: 50,
            ..Default::default()
        };
        state.routes[0] = [route, Route { beats: 8, ..route }];
        let mut clock = ControlClock::default();
        for block in 0..18_000 {
            if block == 500 {
                state.tempo = 197;
            }
            if block == 1400 {
                state.running = false;
            }
            if block == 1600 {
                assert_eq!(clock.gesture_tick(true), 12);
                state.gesture.frozen_tick = Some(12);
            }
            if block == 2000 {
                clock.restart_transport();
            }
            if block == 2850 {
                state.gesture.frozen_tick = None;
            }
            if block == 4800 {
                state.running = true;
            }
            clock.apply(&state);
            let tick = state.gesture.frozen_tick.map_or(block / 125, usize::from);
            assert_eq!(
                clock.offsets[0],
                [(tick % 16) as i16, ((tick / 8) % 16) as i16]
            );
        }
        assert!(clock.gesture_tick(false) != clock.gesture_tick(true));
    }

    #[test]
    fn recorded_motion_replays_across_destinations_rates_and_direction() {
        let mut state = Performance::default();
        let route = Route {
            source: Wave::Gesture,
            target: Parameter::Pan,
            depth: 50,
            ..Default::default()
        };
        // One beat for pan, two for timbre. Both hear the same physical gesture.
        state.routes[0][0] = route;
        state.routes[2][1] = Route {
            target: Parameter::Timbre,
            beats: 2,
            depth: -25,
            ..route
        };
        state.gesture.record(0, 1, 10);
        state.gesture.record(8, 1, 90);
        state.gesture.live = None;
        for rate in ControlRate::ALL {
            state.control_rate = rate;
            for (reverse, sign) in [(false, 1i16), (true, -1)] {
                state.gesture.reverse = reverse;
                let mut clock = ControlClock::default();
                for sixteenth in 0..32 {
                    clock.phase = sixteenth * BEAT / 16;
                    clock.frames_left = 0;
                    assert_eq!(clock.gesture_tick(false), sixteenth);
                    let moved = clock.apply(&state).unwrap();
                    let pan = if sixteenth % 16 < 8 { -80 } else { 80 };
                    let timbre = if sixteenth % 32 < 16 { 20 } else { -20 };
                    assert_eq!(i16::from(moved.channels[0].pan), sign * pan);
                    assert_eq!(
                        i16::from(moved.channels[2].timbre),
                        i16::from(state.channels[2].timbre) + sign * timbre
                    );
                }
            }
        }
        let mut clock = ControlClock::default();
        state.gesture = Default::default();
        state.routes[0][0].combine = crate::modulation::Combine::Replace;
        assert!(clock.apply(&state).is_none());
    }

    #[test]
    fn shared_phase_adds_signed_routes_before_clamping_and_preserves_base() {
        let mut base = Performance::default();
        let route = Route {
            source: Wave::Square,
            target: Parameter::Timbre,
            depth: 80,
            beats: 1,
            ..Default::default()
        };
        base.routes[0] = [
            route,
            Route {
                depth: -50,
                ..route
            },
        ];
        base.routes[1][0] = Route {
            target: Parameter::Pan,
            depth: -20,
            ..route
        };
        let mut clock = ControlClock::default();
        let moved = clock.apply(&base).unwrap();
        assert_eq!(moved.channels[0].timbre, base.channels[0].timbre + 30);
        assert_eq!(moved.channels[1].pan, base.channels[1].pan - 40);
        assert_eq!(base.channels[0].timbre, 40);
        base.routes[0][1].depth = 80;
        assert_eq!(clock.apply(&base).unwrap().channels[0].timbre, 100);
        base.routes = Default::default();
        assert!(clock.apply(&base).is_none());
    }
    #[test]
    fn shaped_offsets_add_before_clamping_and_bypass_preserves_configuration() {
        use crate::modulation::Curve;
        let route = Route {
            source: Wave::Triangle,
            target: Parameter::Pan,
            depth: 80,
            offset: -10,
            ..Default::default()
        };
        // A triangle at phase 5/16 is +0.25. Pan spans 200 native units.
        assert_eq!(route.displacement(0.3125, 0, 0, &Default::default()), 20);
        assert_eq!(
            Route {
                curve: Curve::Square,
                ..route
            }
            .displacement(0.3125, 0, 0, &Default::default()),
            -10
        );
        assert_eq!(
            Route {
                curve: Curve::Root,
                ..route
            }
            .displacement(0.3125, 0, 0, &Default::default()),
            60
        );
        assert_eq!(
            Route {
                curve: Curve::Root,
                ..route
            }
            .displacement(0.1875, 0, 0, &Default::default()),
            -100
        );
        let positive = Route {
            unipolar: true,
            ..route
        };
        assert_eq!(positive.displacement(0.0, 0, 0, &Default::default()), -20);
        assert_eq!(positive.displacement(0.25, 0, 0, &Default::default()), 60);
        assert_eq!(positive.displacement(0.5, 0, 0, &Default::default()), 140);
        let mut base = Performance::default();
        let mut clock = ControlClock::default();
        base.routes[0][0] = Route {
            depth: 0,
            offset: 100,
            ..positive
        };
        base.routes[0][1] = Route {
            depth: 0,
            offset: -65,
            ..positive
        };
        assert_eq!(clock.apply(&base).unwrap().channels[0].pan, 70);
        base.routes[0][0].enabled = false;
        assert_eq!(clock.apply(&base).unwrap().channels[0].pan, -100);
        base.routes[0][1].source = Wave::Off;
        assert!(clock.apply(&base).is_none());
        assert_eq!(base.routes[0][0].offset, 100);
    }

    #[test]
    fn ordered_add_multiply_and_replace_use_the_current_base() {
        use crate::modulation::Combine;
        let mut base = Performance::default();
        let route = Route {
            source: Wave::Square,
            depth: 50,
            ..Default::default()
        };
        base.routes[0] = [
            route,
            Route {
                combine: Combine::Multiply,
                ..route
            },
        ];
        let mut clock = ControlClock::default();
        assert_eq!(clock.apply(&base).unwrap().channels[0].timbre, 100);
        base.routes[0].swap(0, 1);
        base.routes[0][1].depth = -25;
        assert_eq!(clock.apply(&base).unwrap().channels[0].timbre, 35);
        base.routes[0][1].combine = Combine::Replace;
        base.routes[0][1].depth = 0;
        assert_eq!(clock.apply(&base).unwrap().channels[0].timbre, 0);
        base.routes[0][0].enabled = false;
        base.routes[0][1].combine = Combine::Add;
        base.routes[0][1].offset = 10;
        base.channels[0].timbre = 58;
        assert_eq!(clock.apply(&base).unwrap().channels[0].timbre, 68);
    }

    #[test]
    fn gated_envelopes_release_from_current_level_and_retrigger_per_ratchet() {
        let mut clock = ControlClock::default();
        let state = Performance::default();
        let mut hits = [None; VOICES];
        let mut hit = crate::Event {
            note: 60,
            accent: 100,
            velocity: 98,
            glide_ms: 0,
            ratchets: 2,
            duration: 2,
            gate: 50,
            patch_locks: Default::default(),
        };
        hits[0] = Some(hit);
        let adsr = Route {
            source: Wave::Adsr,
            envelope: [10, 10, 50, 10],
            ..Default::default()
        };
        let ad = Route {
            source: Wave::AttackDecay,
            ..adsr
        };
        clock.latch(&hits, 0.0, &[24; VOICES]);
        assert_eq!(clock.gates[0].end_pulse, 12.0);
        let level = |clock: &ControlClock, route| clock.gates[0].level(clock.note_frame, route);
        assert_eq!(level(&clock, adsr), 0.0);
        clock.note_frame = 2400;
        clock.latch(&[None; VOICES], 12.0, &[24; VOICES]);
        assert_eq!(level(&clock, adsr), 0.5);
        clock.note_frame = 4800;
        assert_eq!(level(&clock, adsr), 0.25);
        assert_eq!(level(&clock, ad), 1.0);
        clock.latch(&hits, 12.0, &[24; VOICES]);
        assert_eq!(level(&clock, adsr), 0.0);
        hit.ratchets = 1;
        hit.gate = 0;
        hit.duration = 0;
        hits[0] = Some(hit);
        clock.latch(&hits, 50.0, &[96; VOICES]);
        assert_eq!(clock.gates[0].end_pulse, 146.0);
        clock.note_frame += 7200;
        assert_eq!(level(&clock, adsr), 0.75);
        assert_eq!(level(&clock, ad), 0.5);
        clock.note_frame += 7200;
        assert_eq!(level(&clock, adsr), 0.5);
        clock.latch(&[None; VOICES], 146.0, &[96; VOICES]);
        clock.note_frame += 2400;
        assert_eq!(level(&clock, adsr), 0.25);
        let paused = Performance {
            running: false,
            ..state
        };
        clock.advance(&paused);
        assert_eq!(level(&clock, adsr), 0.25);
        clock.note_frame += 2400;
        assert_eq!(level(&clock, adsr), 0.0);
        let instant = Route {
            envelope: [0, 0, 75, 0],
            ..adsr
        };
        clock.latch(&hits, 147.0, &[24; VOICES]);
        assert_eq!(level(&clock, instant), 0.75);
        clock.latch(&[None; VOICES], 171.0, &[24; VOICES]);
        assert_eq!(level(&clock, instant), 0.0);
    }

    #[test]
    fn note_sources_hold_per_voice_apply_at_the_hit_and_clear_on_restart() {
        let mut state = Performance::default();
        let make = |source, target| Route {
            source,
            target,
            depth: 100,
            unipolar: true,
            combine: crate::modulation::Combine::Replace,
            ..Default::default()
        };
        state.routes[2] = [
            make(Wave::Velocity, crate::Parameter::Pitch),
            make(Wave::Accent, crate::Parameter::Gain),
        ];
        state.routes[0][0] = make(Wave::NotePitch, crate::Parameter::Timbre);
        let mut clock = ControlClock::default();
        clock.advance(&state);
        let mut effective = None;
        clock.route_into(&state, &mut effective, true, None);
        assert!(effective.is_none());
        let bass = crate::Event {
            glide_ms: 0,
            note: 64,
            accent: 19,
            velocity: 0,
            ratchets: 1,
            duration: 0,
            gate: 0,
            patch_locks: Default::default(),
        };
        let mut hits = [None; VOICES];
        hits[2] = Some(bass);
        hits[0] = Some(crate::Event { note: 127, ..bass });
        clock.latch(&hits, 0.0, &[24; VOICES]);
        clock.route_into(&state, &mut effective, false, None);
        let current = effective.unwrap();
        assert_eq!(current.channels[2].gain, 19);
        assert_eq!(current.channels[2].transpose, state.channels[2].transpose);
        assert_eq!(current.channels[0].timbre, 100);
        clock.latch(&[None; VOICES], 1.0, &[24; VOICES]);
        assert_eq!(clock.apply(&state).unwrap().channels[2].transpose, -24);
        hits[2] = Some(crate::Event {
            velocity: crate::pattern::AUTO_VELOCITY,
            ..bass
        });
        clock.latch(&hits, 0.0, &[24; VOICES]);
        assert_eq!(clock.apply(&state).unwrap().channels[2].transpose, 24);
        clock.restart_transport();
        assert!(clock.apply(&state).is_none());
    }

    #[test]
    fn chaos_and_envelope_follow_musical_phase_across_rates_and_restarts() {
        let mut reference = Vec::new();
        for rate in ControlRate::ALL {
            let mut state = Performance {
                control_rate: rate,
                ..Default::default()
            };
            for (route, wave) in state.routes[1]
                .iter_mut()
                .zip([Wave::Chaos, Wave::Envelope])
            {
                route.source = wave;
                route.depth = 100;
            }
            let mut clock = ControlClock::default();
            for pass in 0..2 {
                let mut values = Vec::new();
                for cycle in 0..32 {
                    let at =
                        |wave: Wave, phase| wave.sample(phase, cycle, state.seed, &state.gesture);
                    let next = Wave::Chaos.sample(0.0, cycle + 1, state.seed, &state.gesture);
                    assert!((at(Wave::Chaos, 1.0) - next).abs() < 1e-12);
                    if cycle % 16 != 15 {
                        let x = 0.5 * (at(Wave::Chaos, 0.0) + 1.0);
                        assert!((0.5 * (next + 1.0) - 3.97 * x * (1.0 - x)).abs() < 1e-12);
                    }
                    assert_eq!(at(Wave::Envelope, 0.0), -1.0);
                    assert_eq!(at(Wave::Envelope, 1.0), -1.0);
                    let mut falling = false;
                    let mut last = -1.0;
                    for i in 1..=64 {
                        let current = at(Wave::Envelope, f64::from(i) / 64.0);
                        falling |= current < last;
                        assert!(!falling || current <= last);
                        assert!((-1.0..=1.0).contains(&current));
                        last = current;
                    }
                    assert!(falling);
                    clock.phase = BEAT * cycle + BEAT / 3;
                    clock.frames_left = 0;
                    clock.apply(&state);
                    values.push(clock.offsets[1]);
                }
                if reference.is_empty() {
                    reference = values.clone();
                }
                assert_eq!(values, reference);
                assert_ne!(values[..16], values[16..]);
                if pass == 0 {
                    clock.restart_transport();
                }
            }
        }
    }

    #[test]
    fn random_sources_follow_seed_slot_and_absolute_musical_cycle() {
        let mut state = Performance::default();
        let hold = Route {
            source: Wave::SampleHold,
            depth: 100,
            ..Route::default()
        };
        state.routes[0] = [hold; 2];
        state.routes[3] = [hold; 2];
        state.channels[3].generator_role = Some(0);
        let mut clock = ControlClock::default();
        let mut values = Vec::new();
        for beat in 0..16 {
            clock.phase = beat * BEAT;
            clock.frames_left = 0;
            clock.apply(&state);
            assert_eq!(clock.offsets[3], clock.offsets[0]);
            values.push(clock.offsets[0]);
            clock.phase += BEAT / 2;
            clock.frames_left = 0;
            clock.apply(&state);
            assert_eq!(clock.offsets[0], values[beat as usize]);
        }
        assert_ne!(values[..8], values[8..]);
        assert!(values.iter().any(|pair| pair[0] != pair[1]));
        clock.phase = 0;
        clock.frames_left = 0;
        clock.apply(&state);
        assert_eq!(clock.offsets[0], values[0]);
        state.seed ^= 1;
        clock.apply(&state);
        assert_ne!(clock.offsets[0], values[0]);
        for cycle in 0..16 {
            let at =
                |phase| Wave::SmoothRandom.sample(phase, cycle, state.seed, &Default::default());
            let start = Wave::SampleHold.sample(0.0, cycle, state.seed, &Default::default());
            let end = Wave::SampleHold.sample(0.0, cycle + 1, state.seed, &Default::default());
            assert_eq!(at(0.0), start);
            assert!((at(0.5) - (start + end) * 0.5).abs() < 1e-12);
            assert!((at(1.0) - end).abs() < 1e-12);
        }
        assert_eq!(Wave::Sawtooth.sample(0.0, 0, 0, &Default::default()), -1.0);
        assert_eq!(Wave::Sawtooth.sample(0.75, 0, 0, &Default::default()), 0.5);
    }

    #[test]
    fn phase_routes_follow_meter_even_when_edited_while_paused() {
        use crate::sequencing::BeatUnit;
        let mut state = Performance {
            running: false,
            ..Default::default()
        };
        state.routes[0] = [Wave::BeatPhase, Wave::BarPhase].map(|source| Route {
            source,
            depth: 100,
            unipolar: true,
            ..Default::default()
        });
        for (unit, sixteenths) in [
            (BeatUnit::Half, 8),
            (BeatUnit::Quarter, 4),
            (BeatUnit::Eighth, 2),
            (BeatUnit::Sixteenth, 1),
        ] {
            state.meter = Meter { beats: 3, unit };
            for span in Route::PERIODS {
                for r in &mut state.routes[0] {
                    r.beats = span;
                }
                let period = BEAT / 4 * sixteenths * u64::from(span);
                let mut clock = ControlClock {
                    phase: period * 3 / 2,
                    ..Default::default()
                };
                clock.advance(&state);
                assert_eq!(clock.offsets[0], [50, 50]);
                state.meter.beats = 6;
                clock.advance(&state);
                assert_eq!(clock.offsets[0], [50, 25]);
                state.meter.beats = 3;
                clock.phase = period * 3;
                clock.advance(&state);
                assert_eq!(clock.offsets[0], [0, 0]);
                clock.restart_transport();
                clock.advance(&state);
                assert_eq!(clock.offsets[0], [0, 0]);
            }
        }
    }

    #[test]
    fn function_interpolates_all_segments_including_the_return_to_point_one() {
        use crate::modulation::StepMod;
        let mut state = Performance {
            running: false,
            ..Default::default()
        };
        let mut points = StepMod {
            length: 3,
            ..Default::default()
        };
        points.levels[..3].copy_from_slice(&[10, 90, 50]);
        let route = Route {
            source: Wave::Function,
            steps: points,
            depth: 100,
            unipolar: true,
            ..Default::default()
        };
        state.routes[0] = [
            route,
            Route {
                source: Wave::Steps,
                ..route
            },
        ];
        let mut clock = ControlClock::default();
        for (n, smooth, held) in [
            (0, 10, 10),
            (1, 50, 10),
            (2, 90, 90),
            (3, 70, 90),
            (4, 50, 50),
            (5, 30, 50),
            (6, 10, 10),
        ] {
            clock.phase = n * BEAT / 6;
            clock.frames_left = 0;
            clock.advance(&state);
            assert_eq!(clock.offsets[0], [smooth, held]);
        }
        state.routes[0][0].steps.length = 1;
        clock.phase = BEAT / 2;
        clock.advance(&state);
        assert_eq!(clock.offsets[0][0], 10);
    }

    #[test]
    fn step_modulation_holds_authored_levels_and_wraps_each_route_independently() {
        use crate::modulation::StepMod;
        let mut state = Performance {
            running: false,
            ..Default::default()
        };
        let levels = std::array::from_fn(|i| (i * 6 + 3) as u8);
        let route = Route {
            source: Wave::Steps,
            steps: StepMod { length: 5, levels },
            unipolar: true,
            depth: 100,
            ..Default::default()
        };
        state.routes[0] = [
            route,
            Route {
                beats: 2,
                steps: StepMod { length: 16, levels },
                ..route
            },
        ];
        let mut clock = ControlClock::default();
        for tick in 0..=320 {
            clock.phase = tick * BEAT / 80;
            clock.frames_left = 0;
            clock.advance(&state);
            assert_eq!(
                clock.offsets[0],
                [
                    i16::from(levels[(tick as usize / 16) % 5]),
                    i16::from(levels[(tick as usize / 10) % 16])
                ]
            );
        }
        state.routes[0][0].steps.length = 1;
        state.routes[0][0].steps.levels[0] = 100;
        clock.advance(&state);
        assert_eq!(clock.offsets[0], [100, 3]);
        clock.restart_transport();
        clock.advance(&state);
        assert_eq!(clock.offsets[0], [100, 3]);
    }

    #[test]
    fn random_walk_stays_on_adjacent_levels_across_cycle_groups() {
        let walk =
            |cycle, seed, phase| Wave::RandomWalk.sample(phase, cycle, seed, &Default::default());
        let mut directions = [false; 3];
        for start in [0, u64::MAX - 512] {
            for cycle in start..start + 511 {
                let current = walk(cycle, 373, 0.0);
                assert_eq!(walk(cycle, 373, 0.99), current);
                assert!((-1.0..=1.0).contains(&current));
                let delta = walk(cycle + 1, 373, 0.0) - current;
                assert!([-0.25, 0.0, 0.25].contains(&delta));
                directions[(delta * 4.0 + 1.0) as usize] = true;
            }
        }
        assert_eq!(directions, [true; 3]);
        assert!((0..32).any(|cycle| walk(cycle, 1, 0.0) != walk(cycle, 2, 0.0)));
    }

    #[test]
    fn wave_is_held_for_selected_interval_and_pause_holds_phase() {
        for rate in ControlRate::ALL {
            let mut state = Performance {
                tempo: 120,
                control_rate: rate,
                ..Default::default()
            };
            state.routes[2][0] = Route {
                source: Wave::Sine,
                depth: 100,
                ..Default::default()
            };
            let mut clock = ControlClock::default();
            let blocks = SAMPLE_RATE / rate.hz() / BLOCK as u32;
            for i in 0..500 {
                clock.apply(&state);
                let p = f64::from(i / blocks * blocks) / 1000.0;
                assert_eq!(
                    clock.offsets[2][0],
                    (Wave::Sine.sample(p, 0, 0, &Default::default()) * 100.0).round() as i16
                );
            }
            state.running = false;
            let phase = clock.phase;
            for _ in 0..12 {
                clock.apply(&state);
            }
            assert_eq!(phase, clock.phase);
        }
    }
}
