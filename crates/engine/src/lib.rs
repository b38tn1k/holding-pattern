//! Fixed-block synthesis and stereo effects shared by realtime and offline hosts.
use music::control_clock;
pub mod factory_samples;
mod glide;
mod mixer;
mod sampler;
mod synth;
pub use sampler::SampleBank;

use mixer::Mixer;
use music::{Ensemble, Performance, VOICES, sequencing::Clock};
use synth::Synth;

use music::control_clock::BLOCK;
pub use music::control_clock::SAMPLE_RATE;

#[derive(Default)]
struct VoiceAllocation {
    pitches: [Option<i16>; 2],
    oldest: usize,
}

impl VoiceAllocation {
    fn trigger(
        &mut self,
        note: i16,
        retrigger: bool,
        steal: music::modulation::VoiceSteal,
    ) -> usize {
        use music::modulation::VoiceSteal;
        let [a, b] = self.pitches;
        let slot = match (a, b) {
            (Some(x), Some(y)) if x == y && x == note => self.oldest,
            (Some(x), _) if retrigger && x == note => 0,
            (_, Some(y)) if retrigger && y == note => 1,
            (None, _) => 0,
            (_, None) => 1,
            (Some(x), Some(y)) if x != y => match steal {
                VoiceSteal::Oldest => self.oldest,
                VoiceSteal::Lowest => usize::from(y < x),
                VoiceSteal::Highest => usize::from(y > x),
            },
            _ => self.oldest,
        };
        self.pitches[slot] = Some(note);
        self.oldest = 1 - slot;
        slot
    }
}

/// Two preallocated Plaits instances per instrument.
struct InstrumentVoices {
    sampler: sampler::Sampler,
    primary: Synth,
    second: Synth,
    allocation: VoiceAllocation,
    live_keys: [Option<u8>; 2],
    gate_ends: [f64; 2],
    fade_blocks: u8,
    channel_release: u8,
    sends: Option<[f32; 2]>,
    drive: mixer::Drive,
    filters: [mixer::ChannelFilter; 2],
}

impl InstrumentVoices {
    fn new() -> Self {
        Self {
            sampler: Default::default(),
            primary: Synth::new(),
            second: Synth::new(),
            allocation: Default::default(),
            live_keys: [None; 2],
            gate_ends: [f64::INFINITY; 2],
            fade_blocks: 0,
            channel_release: 0,
            sends: None,
            drive: mixer::Drive::default(),
            filters: [
                mixer::ChannelFilter::new(false),
                mixer::ChannelFilter::new(true),
            ],
        }
    }
    fn release_live(&mut self, key: Option<u8>) {
        for (held, end) in self.live_keys.iter().zip(&mut self.gate_ends) {
            if held.is_some() && (key.is_none() || *held == key) {
                *end = f64::NEG_INFINITY;
            }
        }
        self.sampler.release_live(key);
    }
    fn render(
        &mut self,
        mix: &mut [[f32; 2]; BLOCK],
        channel: music::modulation::Channel,
        event: Option<music::Event>,
        running: bool,
        live_hit: bool,
        timing: (f64, u64),
    ) -> u8 {
        let (pulse, step_pulses) = timing;
        let use_second = channel.dual_voice
            && event.is_some_and(|e| {
                for (pitch, end) in self.allocation.pitches.iter_mut().zip(self.gate_ends) {
                    if pulse >= end {
                        *pitch = None;
                    }
                }
                self.allocation
                    .trigger(e.note, channel.retrigger_pitch, channel.voice_steal)
                    == 1
            });
        if let Some(hit) = event {
            let slot = usize::from(use_second);
            self.live_keys[slot] = live_hit.then_some(hit.note as u8);
            self.gate_ends[slot] = if live_hit {
                f64::INFINITY
            } else {
                hit.sounding_pulses(step_pulses)
                    .map_or(f64::INFINITY, |duration| pulse + duration)
            };
        }
        let primary = self.primary.render(
            mix,
            channel,
            event.filter(|_| !use_second),
            running || self.live_keys[0].is_some(),
            pulse < self.gate_ends[0],
        );
        let secondary = if channel.dual_voice {
            self.fade_blocks = 28;
            self.second.render(
                mix,
                channel,
                event.filter(|_| use_second),
                running || self.live_keys[1].is_some(),
                pulse < self.gate_ends[1],
            )
        } else {
            self.allocation = Default::default();
            self.live_keys[1] = None;
            if self.fade_blocks > 0 {
                // Let the previous second voice finish its gain ramp.
                self.fade_blocks -= 1;
                self.second.render(mix, channel, None, false, false)
            } else {
                false
            }
        };
        u8::from(primary) + u8::from(secondary)
    }
}

mod morph;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strike {
    pub note: i16,
    pub velocity: u8,
    pub accent: u8,
}

pub struct Engine {
    live_strikes: [Option<music::Event>; VOICES],
    live_inputs: [u8; VOICES],
    timing: music::external_clock::Timing,
    external_gate_ends: [f64; VOICES],
    external_gates: u8,
    strikes: [Option<Strike>; VOICES],
    sweep: Option<morph::SweepPlayer>,
    samples: std::sync::Arc<SampleBank>,
    seed: u64,
    restart: u32,
    synths: [InstrumentVoices; VOICES],
    ensemble: Ensemble,
    clock: Clock,
    scheduled_pulse: Option<u64>,
    repeats: [Option<(music::Event, u64, u64, u64)>; VOICES],
    last_subdivision: [u8; VOICES],
    channel_peaks: [f32; VOICES],
    cv_values: [Option<i8>; VOICES],
    pub routed_scene_progress: [u8; 4],
    rendered_plaits: u8,
    modulation: control_clock::ControlClock,
    mixer: Mixer,
    block: [[f32; 2]; BLOCK],
    position: usize,
}

impl Engine {
    pub fn new(seed: u64) -> Self {
        Self::with_samples(seed, Default::default())
    }

    pub fn with_samples(seed: u64, samples: std::sync::Arc<SampleBank>) -> Self {
        Self {
            live_strikes: [None; VOICES],
            live_inputs: [0; VOICES],
            timing: Default::default(),
            external_gate_ends: [0.; VOICES],
            external_gates: 0,
            strikes: [None; VOICES],
            sweep: None,
            samples,
            seed,
            restart: 0,
            synths: std::array::from_fn(|_| InstrumentVoices::new()),
            ensemble: Ensemble::new(seed),
            clock: Clock::new(SAMPLE_RATE),
            scheduled_pulse: None,
            repeats: [None; VOICES],
            last_subdivision: [0; VOICES],
            channel_peaks: [0.0; VOICES],
            cv_values: [None; VOICES],
            routed_scene_progress: [0; 4],
            rendered_plaits: 0,
            modulation: Default::default(),
            mixer: Mixer::new(),
            block: [[0.0; 2]; BLOCK],
            position: BLOCK,
        }
    }

    /// Musical state after the most recently scheduled DSP block.
    pub fn playback_checkpoint(&self) -> music::playback::PlaybackCheckpoint {
        music::playback::PlaybackCheckpoint {
            sweep: self.sweep.as_ref().map(|s| s.checkpoint()),
            generators: self.ensemble.checkpoint(),
            clock: self.clock.checkpoint(),
            modulation: self.modulation,
            repeats: self.repeats,
            last_subdivision: self.last_subdivision,
        }
    }

    /// Resume at the next block with fresh synthesis and effect tails.
    pub fn resume_playback(
        &mut self,
        saved: &music::playback::PlaybackCheckpoint,
        restart: u32,
    ) -> std::io::Result<()> {
        let (clock, ensemble) = saved.restore()?;
        self.clock = clock;
        self.ensemble = ensemble;
        self.seed = saved.generators.seed();
        self.modulation = saved.modulation;
        self.repeats = saved.repeats;
        self.last_subdivision = saved.last_subdivision;
        self.position = BLOCK;
        self.restart = restart;
        self.sweep = None;
        self.release_voices();
        Ok(())
    }

    fn release_voices(&mut self) {
        self.external_gate_ends.fill(0.);
        self.external_gates = 0;
        for voices in &mut self.synths {
            voices.release_live(None);
            voices.sampler = Default::default();
            voices.allocation = Default::default();
            for end in &mut voices.gate_ends {
                if end.is_finite() {
                    *end = 0.0;
                }
            }
        }
    }

    /// Reinitialize the musical generators while keeping the transport and DSP running.
    pub fn set_seed(&mut self, seed: u64) {
        if self.seed != seed {
            self.ensemble = Ensemble::new(seed);
            self.seed = seed;
        }
    }

    /// Plaits instances rendered in the latest DSP block and sample playheads
    /// still allocated at its end, including any releasing voices.
    pub fn voice_activity(&self) -> (u8, u8) {
        (
            self.rendered_plaits,
            self.synths.iter().map(|v| v.sampler.active_voices()).sum(),
        )
    }

    /// Effective bipolar CV control for an active instrument in the rendered block.
    pub fn cv_value(&self, voice: usize) -> Option<i16> {
        self.cv_values[voice].map(i16::from)
    }

    /// Current post-slew route displacements, in each destination's native units.
    pub fn route_offsets(&self, voice: usize) -> [Option<i16>; 2] {
        self.modulation.route_offsets(voice)
    }

    pub fn display_step(&self, voice: usize) -> Option<u8> {
        self.ensemble.display_step(voice)
    }

    pub fn cycle_number(&self, voice: usize) -> u64 {
        self.ensemble.cycle_number(voice)
    }

    pub fn take_cycle(&mut self, voice: usize) -> Option<music::cycle_capture::InstrumentCycle> {
        self.ensemble.take_cycle(voice)
    }

    pub fn gesture_tick(&self, free: bool) -> u64 {
        self.modulation.gesture_tick(free)
    }

    pub fn transport_step(&self) -> u64 {
        self.clock.position()
    }

    /// Whether the block about to be rendered starts on this musical boundary.
    pub fn recall_due(
        &self,
        state: &Performance,
        timing: music::scene::RecallTime,
        voice: usize,
    ) -> bool {
        self.upcoming_pulse(state)
            .is_some_and(|pulse| timing.due_pulse(state, voice, pulse))
    }

    pub fn reset_transport(&mut self) {
        self.modulation.restart_transport();
        self.clock = Clock::new(SAMPLE_RATE);
        self.repeats.fill(None);
        self.last_subdivision.fill(0);
        self.ensemble = Ensemble::new(self.seed);
        self.release_voices();
    }

    pub fn at_block_start(&self) -> bool {
        self.position == BLOCK
    }

    pub fn set_clock_timing(&mut self, timing: music::external_clock::Timing) {
        self.timing = timing;
    }

    pub fn upcoming_pulse(&self, state: &Performance) -> Option<u64> {
        if self.position != BLOCK || !state.running {
            return None;
        }
        let mut clock = if self.restart == state.restart {
            self.clock.clone()
        } else {
            Clock::new(SAMPLE_RATE)
        };
        clock.schedule_block(BLOCK, state.tempo, true, state.swing, self.timing)
    }

    /// The scheduler pulse at the frame just returned, present once per boundary.
    pub fn frame_pulse(&self) -> Option<u64> {
        if self.position == 1 {
            self.scheduled_pulse
        } else {
            None
        }
    }

    pub fn midi_tick(&self) -> Option<u64> {
        if matches!(self.timing, music::external_clock::Timing::Waiting) {
            None
        } else {
            self.clock.midi_tick()
        }
    }

    /// Strikes at the frame just returned, after channel mute, solo and sample choke.
    pub fn frame_strikes(&self) -> Option<&[Option<Strike>; VOICES]> {
        (self.position == 1).then_some(&self.strikes)
    }

    /// Per-instrument held gate levels after scheduling the current DSP block.
    pub fn external_gates(&self) -> u8 {
        self.external_gates
    }

    /// Submit one key edge at a DSP block boundary. Key input shares the
    /// instrument's voice allocation, synthesis, sample playback and mixer.
    pub fn live_note(&mut self, instrument: usize, key: u8, velocity: u8) {
        let Some(voices) = self.synths.get_mut(instrument) else {
            return;
        };
        if key > 127 || velocity > 127 {
            return;
        }
        if velocity == 0 {
            voices.release_live(Some(key));
        } else {
            self.live_strikes[instrument] = Some(music::Event {
                note: i16::from(key),
                velocity,
                accent: 100,
                gate: 100,
                ratchets: 1,
                duration: 1,
                glide_ms: 0,
                patch_locks: [None; 8],
            });
        }
    }

    pub fn route_live_note(&mut self, state: &Performance, note: Option<music::midi::Note>) {
        for (index, channel) in state.channels.iter().enumerate() {
            let input = if index < state.active_channels() && channel.midi_channel == 0 {
                channel.midi_input
            } else {
                0
            };
            if self.live_inputs[index] != input {
                self.synths[index].release_live(None);
                self.live_inputs[index] = input;
            }
            if let Some(note) = note.filter(|n| input != 0 && input == n.channel) {
                self.live_note(index, note.key, note.velocity);
            }
        }
    }

    pub fn release_live_notes(&mut self) {
        self.live_strikes.fill(None);
        for voices in &mut self.synths {
            voices.release_live(None);
        }
    }

    pub fn frame(&mut self, state: &Performance) -> [f32; 2] {
        self.frame_observed(state, |_, _, _| {})
    }

    /// Observe the exact musical input to a new block after pattern morphing and
    /// before the scheduler advances. Existing frames in a block are buffered.
    pub fn frame_observed(
        &mut self,
        state: &Performance,
        observe: impl FnOnce(&Performance, &Self, music::external_clock::Timing),
    ) -> [f32; 2] {
        if self.position == BLOCK {
            if let Some(sweep) = &mut self.sweep {
                let mut changed = *state;
                sweep.apply(&mut changed, self.timing);
                observe(&changed, self, self.timing);
                self.render_instruments(&changed);
            } else {
                observe(state, self, self.timing);
                self.render_instruments(state);
            }
            self.position = 0;
        }
        let sample = self.block[self.position];
        self.position += 1;
        sample
    }

    /// Post-filter channel maxima since the previous read, before effect sends.
    pub fn take_channel_peaks(&mut self) -> [f32; VOICES] {
        std::mem::take(&mut self.channel_peaks)
    }

    /// True if either side reached full scale at the input to the limiter.
    pub fn take_overload(&mut self) -> bool {
        std::mem::take(&mut self.mixer.overload)
    }

    #[cfg(test)]
    fn schedule(&mut self, state: &Performance) -> [Option<music::Event>; VOICES] {
        self.schedule_with_modulation(state, &mut None)
    }

    fn schedule_with_modulation(
        &mut self,
        state: &Performance,
        effective: &mut Option<Performance>,
    ) -> [Option<music::Event>; VOICES] {
        if state.restart != self.restart {
            self.reset_transport();
            self.restart = state.restart;
        }
        self.modulation.advance_with_clock(state, self.timing);
        let mut events = [None; VOICES];
        let pulse =
            self.clock
                .schedule_block(BLOCK, state.tempo, state.running, state.swing, self.timing);
        self.scheduled_pulse = pulse;
        self.modulation
            .route_grid_into(state, effective, Some(&self.ensemble), pulse);
        if let Some(pulse) = pulse {
            self.ensemble
                .prepare_pulse(pulse, effective.as_ref().unwrap_or(state));
            self.modulation
                .latch_steps(&self.ensemble, state.active_channels());
        }
        // Sequence position is current at note onset. Note-derived pitch uses the preceding strike.
        self.modulation
            .route_into(state, effective, true, Some(&self.ensemble));
        let state = effective.as_ref().unwrap_or(state);
        if let Some(pulse) = pulse {
            events = self.ensemble.dispatch_pulse(pulse, state);
        }
        if !state.running {
            return events;
        }
        let active = state.active_channels();
        self.repeats[active..].fill(None);
        for (voice, event) in events[..active].iter_mut().enumerate() {
            if let Some((start, (duration, window))) = pulse.and_then(|p| {
                self.ensemble
                    .onset_window(state, voice, event.is_some_and(|e| e.ratchets > 1))
                    .map(|w| (p, w))
            }) {
                self.repeats[voice] = event
                    .filter(|e| e.ratchets > 1)
                    .map(|e| (e, start, window, duration));
                self.last_subdivision[voice] = 0;
            } else if let Some((hit, start, window, _)) = self.repeats[voice] {
                let subdivision = self.clock.ratchet_index(start, window, hit.ratchets);
                if subdivision >= hit.ratchets {
                    self.repeats[voice] = None;
                } else if subdivision > self.last_subdivision[voice] {
                    self.last_subdivision[voice] = subdivision;
                    if !state.channels[voice].mute {
                        *event = Some(hit);
                    }
                }
            }
        }
        events
    }

    pub fn set_sweep(&mut self, sweep: Option<music::morph::Sweep>, state: &Performance) {
        self.sweep = sweep.and_then(|spec| morph::SweepPlayer::new(spec, state));
    }
    pub fn sweep_progress(&self) -> Option<(u32, u8)> {
        self.sweep.as_ref().map(|s| s.progress())
    }
    #[cfg(test)]
    fn render_block(&mut self, state: &Performance) {
        self.position = BLOCK;
        self.frame(state);
        self.position = BLOCK;
    }
    fn render_instruments(&mut self, state: &Performance) {
        let mut effective = None;
        let events = self.schedule_with_modulation(state, &mut effective);
        let pulse = self.clock.pulse_position();
        let grid = effective.as_ref().unwrap_or(state);
        let divisions = std::array::from_fn(|index| {
            self.repeats[index].map_or_else(
                || {
                    grid.channels[index]
                        .rate
                        .pulses(index, grid.active_pattern(index).is_some())
                },
                |(_, _, _, duration)| duration,
            )
        });
        if let Some(sweep) = &mut self.sweep {
            sweep.observe_scene(grid);
        }
        self.modulation.latch(&events, pulse, &divisions);
        self.modulation
            .route_into(state, &mut effective, false, Some(&self.ensemble));
        let state = effective.as_ref().unwrap_or(state);
        if let Some(sweep) = &mut self.sweep {
            sweep.observe_routes(state);
        }
        self.routed_scene_progress = state.routed_blend.map_or([0; 4], |blend| {
            let [mutes, solos] = self.modulation.scene_switches();
            [blend.slot, state.scene_position, mutes, solos]
        });
        self.cv_values = std::array::from_fn(|i| {
            (i < state.active_channels()).then_some(state.channels[i].cv_value)
        });
        self.block.fill([0.0; 2]);
        let mut delay_bus = [[0.0; 2]; BLOCK];
        let mut reverb_bus = [[0.0; 2]; BLOCK];
        let active = state.active_channels();
        let solo_active = state.channels[..active].iter().any(|ch| ch.solo);
        let live = std::mem::take(&mut self.live_strikes);
        // Resolve simultaneous strikes before rendering any channel in this block.
        let mut winners = [None; music::modulation::CHOKE_GROUPS as usize + 1];
        for (index, channel) in state.channels[..active].iter().enumerate() {
            if channel.midi_channel == 0
                && channel.choke_group != 0
                && (events[index].is_some() || live[index].is_some())
                && !channel.mute
                && (!solo_active || channel.solo)
                && self
                    .samples
                    .clip(channel.sample_slot)
                    .is_some_and(|clip| !clip.is_empty())
                && let Some(winner) = winners.get_mut(usize::from(channel.choke_group))
            {
                *winner = Some(index);
            }
        }
        self.external_gates = 0;
        self.strikes.fill(None);
        self.rendered_plaits = 0;
        for (index, synth) in self.synths.iter_mut().enumerate() {
            let mut channel = state.channels[index];
            if index < active {
                synth.channel_release = 28;
            } else if synth.channel_release > 0 {
                synth.channel_release -= 1;
                channel.mute = true;
            } else {
                self.external_gate_ends[index] = 0.;
                synth.sampler.leave();
                continue;
            }
            channel.mute |= solo_active && !channel.solo;
            let incoming = live[index]
                .filter(|_| !channel.mute && channel.midi_channel == 0 && index < active);
            let mut hit = incoming.or(events[index]);
            if channel.midi_channel == 0 && channel.sample_slot != 0 && channel.choke_group != 0 {
                let winner = winners
                    .get(usize::from(channel.choke_group))
                    .copied()
                    .flatten();
                if winner.is_some() {
                    self.external_gate_ends[index] = 0.;
                    synth.sampler.choke();
                }
                if winner != Some(index) {
                    hit = None;
                }
            }
            if !state.running || channel.mute {
                self.external_gate_ends[index] = 0.;
            } else if let Some(e) = hit.filter(|_| incoming.is_none()) {
                let duration = e
                    .sounding_pulses(divisions[index])
                    .unwrap_or_else(|| divisions[index] as f64 / (2. * f64::from(e.ratchets)));
                self.external_gate_ends[index] = pulse + duration;
                self.strikes[index] = Some(Strike {
                    note: e.note,
                    velocity: e.velocity,
                    accent: e.accent,
                });
            }
            if self.external_gate_ends[index] > pulse {
                self.external_gates |= 1 << index;
            }
            if channel.midi_channel != 0 {
                synth.primary.silence_until_note();
                synth.second.silence_until_note();
                synth.sampler.leave();
                synth.allocation = Default::default();
                synth.gate_ends = [f64::INFINITY; 2];
                continue;
            }
            let mut signal = [[0.0; 2]; BLOCK];
            if channel.sample_slot == 0 {
                if synth.sampler.leave() {
                    synth.primary.silence_until_note();
                    synth.second.silence_until_note();
                    synth.allocation = Default::default();
                    synth.gate_ends = [f64::INFINITY; 2];
                }
                self.rendered_plaits += synth.render(
                    &mut signal,
                    channel,
                    hit,
                    state.running,
                    incoming.is_some(),
                    (pulse, divisions[index]),
                );
            } else {
                synth.sampler.render(
                    &mut signal,
                    self.samples.clip(channel.sample_slot).unwrap_or_default(),
                    channel,
                    hit,
                    (pulse, divisions[index]),
                    (state.running, incoming.is_some()),
                );
            }
            synth.drive.process(&mut signal, channel.drive);
            for (stage, step) in synth.filters.iter_mut().zip(channel.filters) {
                stage.process(&mut signal, step);
            }
            let targets = [
                f32::from(channel.delay_send) * 0.01,
                f32::from(channel.reverb_send) * 0.01,
            ];
            let amounts = synth.sends.get_or_insert(targets);
            for i in 0..BLOCK {
                amounts[0] += (targets[0] - amounts[0]) * 0.01;
                amounts[1] += (targets[1] - amounts[1]) * 0.01;
                for (side, sample) in signal[i].iter().enumerate() {
                    self.channel_peaks[index] = self.channel_peaks[index].max(sample.abs());
                    self.block[i][side] += sample;
                    delay_bus[i][side] += sample * amounts[0];
                    reverb_bus[i][side] += sample * amounts[1];
                }
            }
        }
        let delay_tempo = match self.timing {
            music::external_clock::Timing::External(pos) => pos.tempo(),
            _ => state.tempo,
        };
        for (i, frame) in self.block.iter_mut().enumerate() {
            *frame = self
                .mixer
                .process(*frame, delay_bus[i], reverb_bus[i], state, delay_tempo);
        }
    }
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    #[test]
    fn routed_ratchets_latch_at_onset_and_keep_other_instruments_on_time() {
        use music::{
            Parameter,
            modulation::{Combine, Route, Wave},
            sequencing::TrackRate,
        };
        let mut s = Performance {
            tempo: 120,
            ..Default::default()
        };
        s.channels[2].rate = TrackRate::Sixteenth;
        s.patterns[2] = Some([48, 52, 0, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        s.expression[2].ratchets.0[..4].copy_from_slice(&[2, 3, 4, 1]);
        let reference = s;
        s.routes[2][0] = Route {
            source: Wave::TouchX,
            target: Parameter::RatchetShift,
            unipolar: true,
            depth: 100,
            combine: Combine::Replace,
            ..Default::default()
        };
        s.touch_xy[0] = 100;
        let mut live = Engine::new(s.seed);
        let mut dry = Engine::new(s.seed);
        let mut notes = Vec::new();
        for frame in (0usize..24000 - BLOCK).step_by(BLOCK) {
            if frame == BLOCK {
                s.touch_xy[0] = 0;
            }
            if frame == 12000 {
                s.touch_xy[0] = 67;
            }
            let events = live.schedule(&s);
            let original = dry.schedule(&reference);
            for i in [0, 1, 3] {
                assert_eq!(events[i], original[i]);
            }
            if let Some(event) = events[2] {
                notes.push((frame, event.note, event.ratchets));
            }
        }
        let expected = [
            (0, 48, 4),
            (1500, 48, 4),
            (3000, 48, 4),
            (4500, 48, 4),
            (6000, 52, 1),
            (18000, 60, 2),
            (21000, 60, 2),
        ];
        assert_eq!(notes.len(), expected.len());
        for ((actual, n, r), (ideal, en, er)) in notes.into_iter().zip(expected) {
            assert!(actual.abs_diff(ideal) <= BLOCK);
            assert_eq!((n, r), (en, er));
        }
        assert_eq!(s.expression[2].ratchets, reference.expression[2].ratchets);
    }

    #[test]
    fn cv_output_combines_routes_without_changing_the_authored_value() {
        use music::{
            Parameter::CvValue,
            modulation::{Combine, Route, Wave},
        };
        let voice = 2;
        let mut state = Performance::default();
        state.channels[voice].cv_value = 17;
        state.touch_xy = [35, 50];
        let first = Route {
            source: Wave::TouchX,
            target: CvValue,
            depth: 100,
            unipolar: true,
            combine: Combine::Replace,
            ..Default::default()
        };
        state.routes[voice] = [
            first,
            Route {
                source: Wave::TouchY,
                depth: 25,
                combine: Combine::Add,
                ..first
            },
        ];
        let mut engine = Engine::new(state.seed);
        for (running, channels, slots, expected) in [
            (true, 4, [true, true], Some(-5)),
            (false, 4, [false, true], Some(42)),
            (false, 4, [false, false], Some(17)),
            (true, 2, [true, true], None),
            (true, 4, [true, false], Some(-30)),
        ] {
            state.running = running;
            state.channel_count = channels;
            for (r, enabled) in state.routes[voice].iter_mut().zip(slots) {
                r.enabled = enabled;
            }
            engine.render_block(&state);
            assert_eq!(engine.cv_value(voice), expected);
            assert_eq!(engine.cv_value(0), Some(0));
            assert_eq!(state.channels[voice].cv_value, 17);
        }
    }

    #[test]
    fn clock_pulse_routes_use_the_incoming_pulse_before_note_lookup() {
        use music::{
            Parameter,
            modulation::{Combine, Route, Wave},
            sequencing::TrackRate,
        };
        let mut state = Performance::default();
        state.patterns[2] = Some(
            [
                48, 52, 55, 60, 64, 67, 72, 76, 48, 52, 55, 60, 64, 67, 72, 76,
            ]
            .into(),
        );
        state.channels[2].rate = TrackRate::Sixteenth;
        state.routes[2][0] = Route {
            source: Wave::ClockPulse,
            target: Parameter::Rotation,
            combine: Combine::Replace,
            unipolar: true,
            depth: 100,
            clock_rate: TrackRate::Sixteenth,
            ..Default::default()
        };
        let mut engine = Engine::new(state.seed);
        let mut transitions = 0;
        for _ in 0..1200 {
            let mut effective = None;
            engine.schedule_with_modulation(&state, &mut effective);
            if let Some(pulse) = engine.scheduled_pulse {
                let expected = if pulse % 24 < 6 { 31 } else { 0 };
                assert_eq!(
                    effective.as_ref().unwrap_or(&state).channels[2].rotation,
                    expected,
                    "pulse {pulse}"
                );
                transitions += usize::from(pulse % 24 == 6);
            }
        }
        assert!(transitions >= 2);
    }

    #[test]
    fn grid_routes_change_scheduled_strikes_like_live_parameter_edits() {
        use music::{
            Parameter::{
                AccentDepth, EuclideanHits, Length, PhaseOffset, RegisterTap, Rotation, TrackRate,
                TriggerChance,
            },
            modulation::{Combine, Route, Wave},
            pattern::PatternSource,
        };
        let voice = 2;
        for (target, percent) in [
            (Length, 3),
            (TrackRate, 75),
            (PhaseOffset, 4),
            (Rotation, 10),
            (EuclideanHits, 3),
            (RegisterTap, 100),
            (AccentDepth, 70),
            (TriggerChance, 50),
        ] {
            let mut routed = Performance {
                tempo: 240,
                ..Default::default()
            };
            routed.lengths[voice] = 16;
            routed.channels[voice].rate = music::sequencing::TrackRate::Sixteenth;
            routed.channels[voice].euclidean_hits = Some(9);
            routed.channels[voice].pattern_source = PatternSource::AnalogRegister;
            let mut manual = routed;
            let original = routed;
            let mut engines = [0; 3].map(|_| Engine::new(routed.seed));
            let mut changed = false;
            let mut strikes = 0;
            for block in 0..6000 {
                if block == 500 {
                    routed.routes[voice][0] = Route {
                        source: Wave::TouchX,
                        target,
                        depth: 100,
                        unipolar: true,
                        combine: Combine::Replace,
                        ..Default::default()
                    };
                    routed.touch_xy[0] = percent;
                    let desc = target.descriptor();
                    let value = desc.min
                        + ((i32::from(desc.max - desc.min) * i32::from(percent) + 50) / 100) as i16;
                    target.set(&mut manual, voice, value);
                }
                let actual = engines[0].schedule(&routed);
                assert_eq!(
                    actual,
                    engines[1].schedule(&manual),
                    "{target:?} at block {block}"
                );
                let baseline = engines[2].schedule(&original);
                changed |= actual[voice] != baseline[voice];
                strikes += usize::from(actual[voice].is_some() && block >= 500);
            }
            assert!(changed && strikes > 0, "{target:?}: {strikes} strikes");
            assert_eq!(target.value(&routed, voice), target.value(&original, voice));
        }
    }

    #[test]
    fn playback_resume_preserves_ratchets_modulation_and_swung_clock() {
        use music::{Parameter, modulation::Wave, pattern::PatternSource};
        let mut state = Performance {
            channel_count: 8,
            tempo: 157,
            swing: 71,
            ..Default::default()
        };
        state.channels[5].pattern_source = PatternSource::AnalogRegister;
        state.patterns[2] = Some([48, 55, 67, 60, 0, 57, 0, 64, 62, 69, 0, 0, 55, 0, 0, 0].into());
        state.expression[2].ratchets.0[..16].fill(4);
        state.channels[2].accent_depth = 39;
        state.channels[2].pattern_source = PatternSource::ArpPendulum;
        let route = &mut state.routes[2][0];
        route.target = Parameter::Pitch;
        route.source = Wave::AttackDecay;
        route.depth = 33;
        route.slew_ms = 50;
        let mut live = Engine::new(state.seed);
        for block in 0..2787 {
            live.render_block(&state);
            if block > 500 && live.repeats[2].is_some() && live.last_subdivision[2] == 1 {
                break;
            }
        }
        let saved = live.playback_checkpoint();
        assert!(saved.repeats[2].is_some());
        let mut resumed = Engine::new(17);
        resumed.resume_playback(&saved, state.restart).unwrap();
        let start = live.transport_step();
        for block in 0..2400 {
            if block == 100 {
                state.running = false;
            }
            if block == 135 {
                state.running = true;
                state.tempo = 128;
            }
            live.render_block(&state);
            resumed.render_block(&state);
            assert_eq!(
                live.playback_checkpoint(),
                resumed.playback_checkpoint(),
                "block {block}"
            );
        }
        assert!(live.transport_step() > start);
        let mut corrupt = saved;
        corrupt.repeats[2].as_mut().unwrap().2 = 0;
        let before = resumed.playback_checkpoint();
        assert!(resumed.resume_playback(&corrupt, state.restart).is_err());
        assert_eq!(resumed.playback_checkpoint(), before);
    }

    #[test]
    fn voice_priority_and_matching_pitch_select_the_intended_plaits_instance() {
        use music::modulation::VoiceSteal::*;
        for (policy, expected) in [
            (Oldest, [0, 1, 0, 1]),
            (Lowest, [0, 1, 1, 1]),
            (Highest, [0, 1, 0, 0]),
        ] {
            let mut allocation = VoiceAllocation::default();
            assert_eq!(
                [60, 36, 48, 42].map(|note| allocation.trigger(note, false, policy)),
                expected
            );
        }
        let mut allocation = VoiceAllocation::default();
        assert_eq!(
            [36, 36, 60, 60, 48].map(|note| allocation.trigger(note, true, Oldest)),
            [0, 0, 1, 1, 0]
        );
        let mut allocation = VoiceAllocation::default();
        assert_eq!(
            [36, 36, 48].map(|note| allocation.trigger(note, false, Highest)),
            [0, 1, 0]
        );
    }

    #[test]
    fn external_gate_holds_across_a_rest_and_releases_on_pause_or_mute() {
        for interrupt in [0, 1, 2] {
            let mut engine = Engine::new(3576);
            let mut state = Performance {
                tempo: 120,
                channel_count: 1,
                ..Default::default()
            };
            let mut pattern = [0; 16];
            pattern[0] = 48;
            state.patterns[0] = Some(pattern.into());
            state.channels[0].rate = music::sequencing::TrackRate::Sixteenth;
            state.expression[0].duration.0[0] = 2;
            state.expression[0].gates.0[0] = 75;
            let mut released = None;
            for frame in 0usize..10_000 {
                if frame == 6_000 {
                    state.running = interrupt != 1;
                    state.channels[0].mute = interrupt == 2;
                }
                engine.frame(&state);
                if frame == 0 {
                    assert_eq!(engine.external_gates(), 1);
                } else if engine.external_gates() == 0 {
                    released.get_or_insert(frame);
                } else {
                    assert!(released.is_none());
                }
            }
            let expected: usize = if interrupt == 0 { 9_000 } else { 6_000 };
            assert!(released.unwrap().abs_diff(expected) <= BLOCK);
        }
    }

    #[test]
    fn simultaneous_sample_chokes_prefer_the_last_audible_channel() {
        let bank = std::sync::Arc::new(SampleBank::default());
        bank.insert(1, vec![[0.4, -0.3]; 1024]);
        for (group, mute, solo, slot, expected) in [
            (1, false, false, 1, [false, true]),
            (1, true, false, 1, [true, false]),
            (1, false, true, 1, [true, false]),
            (1, false, false, 2, [true, false]),
            (2, false, false, 1, [true, true]),
            (0, false, false, 1, [true, true]),
        ] {
            let mut engine = Engine::with_samples(3576, bank.clone());
            let mut state = Performance {
                channel_count: 2,
                ..Default::default()
            };
            for i in 0..2 {
                state.channels[i].sample_slot = 1;
                state.channels[i].choke_group = 1;
                state.channels[i].rate = music::sequencing::TrackRate::Sixteenth;
                state.patterns[i] = Some([60; 16].into());
            }
            state.channels[0].solo = solo;
            state.channels[1].mute = mute;
            state.channels[1].sample_slot = slot;
            state.channels[1].choke_group = group;
            for _ in 0..480 {
                engine.frame(&state);
            }
            assert_eq!(
                [0, 1].map(|i| engine.external_gates() & (1 << i) != 0),
                expected
            );
            let peaks = engine.take_channel_peaks();
            assert_eq!([peaks[0] > 0.0, peaks[1] > 0.0], expected);
            assert_eq!(
                engine.voice_activity(),
                (0, expected.into_iter().map(u8::from).sum())
            );
        }
    }

    #[test]
    fn plaits_render_count_includes_release_and_skips_instances_waiting_for_notes() {
        let mut engine = Engine::new(3576);
        let mut state = Performance {
            channel_count: 1,
            running: false,
            ..Default::default()
        };
        state.channels[0].dual_voice = true;
        engine.render_block(&state);
        assert_eq!(engine.voice_activity(), (2, 0));
        state.channels[0].dual_voice = false;
        engine.render_block(&state);
        assert_eq!(engine.voice_activity(), (2, 0));
        for _ in 0..28 {
            engine.render_block(&state);
        }
        assert_eq!(engine.voice_activity(), (1, 0));
        state.channels[0].sample_slot = 1;
        engine.render_block(&state);
        state.channels[0].sample_slot = 0;
        engine.render_block(&state);
        assert_eq!(engine.voice_activity(), (0, 0));
    }

    #[test]
    fn channel_peaks_follow_solo_and_clear_on_read() {
        let mut engine = Engine::new(3576);
        let mut state = Performance::default();
        state.channels[0].solo = true;
        for _ in 0..SAMPLE_RATE {
            engine.frame(&state);
        }
        let peaks = engine.take_channel_peaks();
        assert!(peaks[0] > 0.001);
        assert_eq!(peaks[1..], [0.0; VOICES - 1]);
        assert_eq!(engine.take_channel_peaks(), [0.0; VOICES]);
    }

    #[test]
    fn multibar_recall_counts_transport_boundaries_through_pause_and_tempo_edits() {
        use music::{
            scene::{RecallCountdown, RecallTime},
            sequencing::{BeatUnit, Meter},
        };
        let mut state = Performance {
            tempo: 120,
            meter: Meter {
                beats: 1,
                unit: BeatUnit::Quarter,
            },
            ..Performance::default()
        };
        let mut engine = Engine::new(state.seed);
        let mut countdown = RecallCountdown::default();
        let mut crossed = Vec::new();
        let mut pause_frames = 0;
        for _ in 0..150000 {
            let boundary = engine.recall_due(&state, RecallTime::Bars, 0);
            engine.frame(&state);
            if boundary {
                let tick = engine.transport_step();
                let ready = countdown.at_boundary(41, 3);
                crossed.push((tick, ready));
                if crossed.len() == 1 {
                    pause_frames = 4096;
                    state.running = false;
                }
                if ready {
                    break;
                }
            } else if pause_frames > 0 {
                pause_frames -= 1;
                if pause_frames == 0 {
                    state.running = true;
                    state.tempo = 80;
                }
            }
        }
        assert_eq!(crossed, [(4, false), (8, false), (12, true)]);
        assert!(!countdown.at_boundary(42, 2));
        assert!(countdown.at_boundary(42, 2));
    }

    #[test]
    fn recall_uses_the_first_block_of_the_selected_beat_or_bar() {
        use music::{
            scene::RecallTime,
            sequencing::{BeatUnit, Meter},
        };
        let mut state = Performance {
            tempo: 120,
            swing: 70,
            meter: Meter {
                beats: 3,
                unit: BeatUnit::Eighth,
            },
            ..Performance::default()
        };
        let mut engine = Engine::new(state.seed);
        let mut beats = Vec::new();
        let mut bars = Vec::new();
        for frame in 0..40000 {
            if engine.recall_due(&state, RecallTime::Beat, 0) {
                beats.push(frame);
            }
            if engine.recall_due(&state, RecallTime::Bar, 0) {
                bars.push(frame);
            }
            engine.frame(&state);
        }
        // The scheduler advances the 24-frame block before rendering its events.
        assert_eq!(beats, [0, 12000 - BLOCK, 24000 - BLOCK, 36000 - BLOCK]);
        assert_eq!(bars, [0, 36000 - BLOCK]);
        state.running = false;
        for _ in 0..500 {
            assert!(!engine.recall_due(&state, RecallTime::Beat, 0));
            engine.frame(&state);
        }
        state.restart += 1;
        state.running = true;
        while engine.position != BLOCK {
            engine.frame(&state);
        }
        assert!(engine.recall_due(&state, RecallTime::Bar, 0));
    }
    #[test]
    fn clock_pulse_tracks_swing_divisions_and_delayed_tracks_through_transport_edits() {
        use music::modulation::{Combine, Route, Wave};
        use music::sequencing::TrackRate;
        let mut state = Performance {
            tempo: 120,
            swing: 75,
            ..Default::default()
        };
        state.offsets[2] = 2;
        state.channels[2].rate = TrackRate::SixteenthTriplet;
        let gate = Route {
            source: Wave::ClockPulse,
            target: music::Parameter::Gain,
            unipolar: true,
            combine: Combine::Replace,
            depth: 100,
            ..Default::default()
        };
        state.routes[2][0] = gate;
        state.routes[1][0] = Route {
            clock_rate: TrackRate::DottedEighth,
            ..gate
        };
        let mut engine = Engine::new(state.seed);
        let mut both_high = false;
        for block in 0..2500 {
            if block == 600 {
                state.tempo = 195;
            }
            state.running = !(800..1000).contains(&block);
            if block == 1500 {
                state.restart += 1;
            }
            if block == 1900 {
                state.channels[2].rate = TrackRate::Quarter;
            }
            let mut effective = None;
            engine.schedule_with_modulation(&state, &mut effective);
            engine
                .modulation
                .route_into(&state, &mut effective, false, Some(&engine.ensemble));
            let channels = &effective.unwrap().channels;
            let p = engine.clock.pulse_position();
            let track_period = if block >= 1900 { 96.0 } else { 16.0 };
            let track_on =
                state.running && p >= 48.0 && (p - 48.0) % track_period < track_period / 4.0;
            let dotted_on = state.running && p % 72.0 < 18.0;
            assert_eq!(channels[2].gain, if track_on { 100 } else { 0 });
            assert_eq!(channels[1].gain, if dotted_on { 100 } else { 0 });
            both_high |= track_on && dotted_on;
        }
        assert!(both_high);
    }

    #[test]
    fn sequence_position_tracks_shifted_rests_and_precedes_pitch_at_ratchet_onsets() {
        use music::modulation::{Combine, Route, Wave};
        let mut state = Performance {
            tempo: 120,
            swing: 64,
            ..Default::default()
        };
        let mut notes = [50; 16];
        notes[1] = 0;
        state.patterns[2] = Some(notes.into());
        state.channels[2].rotation = 1;
        state.offsets[2] = 1;
        state.lengths[2] = 3;
        state.expression[2].timing.0[..3].copy_from_slice(&[12, 9, 16]);
        state.expression[2].ratchets.0[2] = 3;
        let route = Route {
            source: Wave::SequencePosition,
            target: music::Parameter::Pitch,
            depth: 50,
            unipolar: true,
            ..Default::default()
        };
        state.routes[2] = [
            route,
            Route {
                target: music::Parameter::Gain,
                depth: 100,
                combine: Combine::Replace,
                ..route
            },
        ];
        let mut engine = Engine::new(state.seed);
        let mut notes = Vec::new();
        loop {
            let mut effective = None;
            let event = engine.schedule_with_modulation(&state, &mut effective)[2];
            engine
                .modulation
                .route_into(&state, &mut effective, false, Some(&engine.ensemble));
            let pulse = engine.clock.pulse_position().round() as u64;
            let exact = engine.clock.pulse_position();
            let gain = effective.as_ref().unwrap_or(&state).channels[2].gain;
            assert_eq!(
                gain,
                if exact < 21.0 {
                    state.channels[2].gain
                } else if exact < 52.0 {
                    50
                } else if exact < 72.0 {
                    100
                } else if exact < 93.0 {
                    0
                } else {
                    50
                }
            );
            if let Some(e) = event {
                notes.push(e.note);
            }
            if pulse >= 96 {
                break;
            }
        }
        assert_eq!(notes, [74, 74, 74, 50]);
        state.running = false;
        state.lengths[2] = 1;
        let mut effective = None;
        engine.schedule_with_modulation(&state, &mut effective);
        engine
            .modulation
            .route_into(&state, &mut effective, false, Some(&engine.ensemble));
        assert_eq!(effective.unwrap().channels[2].gain, 0);
        state.restart += 1;
        let mut effective = None;
        engine.schedule_with_modulation(&state, &mut effective);
        engine
            .modulation
            .route_into(&state, &mut effective, false, Some(&engine.ensemble));
        assert!(effective.is_none());
    }

    #[test]
    fn track_rates_and_ratchets_share_sample_time_without_moving_other_voices() {
        use music::sequencing::TrackRate;
        // At 120 BPM a quarter is 24,000 samples. Expectations are independent
        // of the scheduler's pulse representation.
        let durations = [
            6000, 24000, 12000, 18000, 8000, 6000, 9000, 4000, 3000, 2000,
        ];
        for (rate, duration) in TrackRate::ALL.into_iter().zip(durations) {
            let mut state = Performance {
                tempo: 120,
                patterns: std::array::from_fn(|i| (i == 2).then(|| [36; 16].into())),
                ..Performance::default()
            };
            let original = state;
            state.channels[2].rate = rate;
            state.offsets[2] = 1;
            state.lengths[2] = 3;
            state.expression[2].ratchets.0[..3].fill(3);
            let mut live = Engine::new(state.seed);
            let mut reference = Engine::new(state.seed);
            let mut notes = Vec::new();
            let mut boundaries = Vec::new();
            let end = 6000 + duration * 3 + BLOCK;
            for frame in (0..end).step_by(BLOCK) {
                if live.recall_due(&state, music::scene::RecallTime::Pattern, 2) {
                    boundaries.push(frame);
                }
                let actual = live.schedule(&state);
                let unchanged = reference.schedule(&original);
                for i in [0, 1, 3] {
                    assert_eq!(actual[i], unchanged[i]);
                }
                if actual[2].is_some() {
                    notes.push(frame);
                }
            }
            let expected: Vec<_> = (0..10)
                .map(|i| {
                    let onset = 6000 + (i * duration).div_ceil(3);
                    (onset - 1) / BLOCK * BLOCK
                })
                .collect();
            assert_eq!(notes, expected, "{rate:?}");
            assert_eq!(boundaries, [expected[9]], "{rate:?}");
        }
    }

    #[test]
    fn independent_ratchets_keep_their_own_clock_accent_and_locks() {
        use music::sequencing::TrackRate;
        let mut s = Performance {
            channel_count: 8,
            tempo: 120,
            ..Default::default()
        };
        for (voice, rate, repeats, level) in [
            (0, TrackRate::Quarter, 4, 55),
            (7, TrackRate::Eighth, 3, 95),
        ] {
            s.channels[voice].rate = rate;
            s.patterns[voice] = Some([48; 16].into());
            let lane = &mut s.expression[voice];
            lane.ratchets.0[0] = repeats;
            lane.accents.0[0] = level;
            lane.velocity.0[0] = 127 - level;
            lane.locks.morph.0[0] = level + 1;
            lane.locks.decay.0[0] = 99;
            lane.chance.0[1] = 0;
        }
        let mut engine = Engine::new(s.seed);
        let mut hits = [Vec::new(), Vec::new()];
        for frame in (0..24000 - BLOCK).step_by(BLOCK) {
            let events = engine.schedule(&s);
            for (slot, voice) in [0, 7].into_iter().enumerate() {
                if let Some(e) = events[voice] {
                    hits[slot].push(frame);
                    assert_eq!(e.accent, s.expression[voice].accents.0[0]);
                    assert_eq!(e.velocity, 127 - e.accent);
                    assert_eq!(
                        e.patch_locks,
                        [None, None, Some(e.accent), Some(98), None, None, None, None]
                    );
                }
            }
        }
        assert_eq!(hits[0], [0, 5976, 11976, 17976]);
        assert_eq!(hits[1], [0, 3984, 7992]);
    }

    #[test]
    fn tight_opposing_offsets_leave_room_for_each_ratchet() {
        use music::sequencing::TrackRate;
        let mut s = Performance {
            channel_count: 8,
            tempo: 120,
            ..Default::default()
        };
        s.channels[7].rate = TrackRate::ThirtySecondTriplet; // eight pulses per step
        s.patterns[7] = Some([60, 62, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        s.expression[7].timing.0[..2].copy_from_slice(&[24, 0]);
        s.expression[7].ratchets.0[0] = 4;
        let mut engine = Engine::new(3576);
        let mut hits = Vec::new();
        for frame in (0usize..3000).step_by(BLOCK) {
            if let Some(e) = engine.schedule(&s)[7] {
                hits.push((frame, e.note));
            }
        }
        let expected = [(500, 60), (750, 60), (1000, 60), (1250, 60), (1500, 62)];
        assert_eq!(hits.len(), expected.len());
        for ((frame, pitch), (ideal, note)) in hits.into_iter().zip(expected) {
            assert!(frame.abs_diff(ideal) <= BLOCK, "{frame} vs {ideal}");
            assert_eq!(pitch, note);
        }
    }

    #[test]
    fn editing_rate_joins_new_grid_without_restarting_transport() {
        use music::sequencing::TrackRate;
        let mut state = Performance {
            tempo: 120,
            patterns: std::array::from_fn(|i| (i == 2).then(|| [36; 16].into())),
            ..Performance::default()
        };
        let original = state;
        let mut live = Engine::new(state.seed);
        let mut reference = Engine::new(state.seed);
        let mut notes = Vec::new();
        for frame in (0..36000).step_by(BLOCK) {
            if frame == 7200 {
                state.channels[2].rate = TrackRate::DottedSixteenth;
            }
            if frame == 24000 {
                state.channels[2].rate = TrackRate::ThirtySecondTriplet;
            }
            let events = live.schedule(&state);
            let baseline = reference.schedule(&original);
            for i in [0, 1, 3] {
                assert_eq!(events[i], baseline[i]);
            }
            assert_eq!(live.transport_step(), reference.transport_step());
            if events[2].is_some() {
                notes.push(frame);
            }
        }
        let expected = [
            0usize, 6000, 9000, 18000, 26000, 28000, 30000, 32000, 34000, 36000,
        ]
        .map(|s| s.saturating_sub(1) / BLOCK * BLOCK);
        assert_eq!(notes, expected);
    }

    #[test]
    fn bass_repeats_subdivide_swung_steps_without_rescheduling_other_tracks() {
        let mut state = Performance {
            tempo: 120,
            swing: 75,
            patterns: std::array::from_fn(|i| (i == 2).then(|| [36; 16].into())),
            ..Performance::default()
        };
        let mut baseline = Engine::new(state.seed);
        let mut engine = Engine::new(state.seed);
        let single = state;
        state.expression[2].ratchets.0[..3].copy_from_slice(&[4, 3, 4]);
        state.expression[2].chance.0[2] = 0;
        let mut onsets = Vec::new();
        for frame in (0..20_976).step_by(BLOCK) {
            let events = engine.schedule(&state);
            let original = baseline.schedule(&single);
            for i in [0, 1, 3] {
                assert_eq!(events[i], original[i]);
            }
            if events[2].is_some() {
                onsets.push(frame);
            }
        }
        let expected = [0usize, 2250, 4500, 6750, 9000, 10000, 11000]
            .map(|frame| frame.saturating_sub(1) / BLOCK * BLOCK);
        assert_eq!(onsets, expected);
    }

    #[test]
    fn restart_returns_to_downbeat_at_next_block_and_pause_holds_position() {
        let mut engine = Engine::new(3576);
        let mut state = Performance::default();
        for _ in 0..SAMPLE_RATE {
            engine.frame(&state);
        }
        let before = engine.transport_step();
        engine.set_seed(u64::MAX);
        assert_eq!(engine.transport_step(), before);
        assert!(before >= 8);
        state.running = false;
        for _ in 0..BLOCK * 8 {
            engine.frame(&state);
        }
        assert_eq!(engine.transport_step(), before);
        state.running = true;
        state.restart += 1;
        for _ in 0..BLOCK {
            engine.frame(&state);
        }
        assert_eq!(engine.transport_step(), 0);
        for _ in 0..SAMPLE_RATE / 2 {
            engine.frame(&state);
        }
        assert_eq!(engine.transport_step(), 4);
    }
}
