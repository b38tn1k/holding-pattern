use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

use engine::{Engine, SAMPLE_RATE};
use music::Performance;

thread_local! {
    static TRACK: Cell<bool> = const { Cell::new(false) };
    static OPERATIONS: Cell<usize> = const { Cell::new(0) };
}

struct TrackedAllocator;

fn record() {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        OPERATIONS.with(|count| count.set(count.get() + 1));
    }
}

unsafe impl GlobalAlloc for TrackedAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: TrackedAllocator = TrackedAllocator;

#[test]
fn compiled_processors_run_in_order_with_private_state_before_channel_metering() {
    use engine::processors::{ChannelProcessor, StereoBlock};
    use music::modulation::Channel;

    struct Counter(u8);
    impl ChannelProcessor for Counter {
        fn process_block(&mut self, audio: &mut StereoBlock, channel: &Channel) {
            self.0 += 1;
            audio.fill([f32::from(self.0 + channel.drive) / 128.0; 2]);
        }
    }
    struct Double;
    impl ChannelProcessor for Double {
        fn process_block(&mut self, audio: &mut StereoBlock, _: &Channel) {
            for frame in audio {
                frame[0] *= 2.0;
            }
        }
    }
    let mut state = Performance {
        channel_count: 2,
        ..Default::default()
    };
    state.channels[0].drive = 0;
    state.channels[1].drive = 8;
    let mut engine = Engine::with_channel_processors(
        state.seed,
        Default::default(),
        &[|| Box::new(Counter(0)), || Box::new(Double)],
    );
    OPERATIONS.set(0);
    TRACK.set(true);
    for block in 1_u8..=3 {
        for _ in 0..music::control_clock::BLOCK {
            engine.frame(&state);
        }
        let peaks = engine.take_channel_peaks();
        assert_eq!(peaks[0], f32::from(block) / 64.0);
        assert_eq!(peaks[1], f32::from(block + 8) / 64.0);
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn compiled_instrument_engines_receive_live_events_and_switch_without_allocating() {
    use engine::{
        instruments::{InstrumentBlock, InstrumentEngine, InstrumentFactories},
        processors::StereoBlock,
    };

    #[derive(Default)]
    struct KeyVoice(Option<u8>);
    impl InstrumentEngine for KeyVoice {
        fn render(&mut self, audio: &mut StereoBlock, input: &InstrumentBlock<'_>) -> u8 {
            if let Some(event) = input.event {
                assert!(input.live_hit);
                self.0 = Some(event.note as u8);
            }
            audio.fill([f32::from(self.0.unwrap_or_default()) / 128.0; 2]);
            u8::from(self.0.is_some())
        }
        fn release_live(&mut self, key: Option<u8>) {
            if key.is_none() || self.0 == key {
                self.0 = None;
            }
        }
        fn deactivate(&mut self) {
            self.0 = None;
        }
    }

    struct Sample;
    impl InstrumentEngine for Sample {
        fn render(&mut self, audio: &mut StereoBlock, input: &InstrumentBlock<'_>) -> u8 {
            audio.fill(input.clip[0]);
            1
        }
        fn deactivate(&mut self) {}
    }
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(1, vec![[0.25, -0.5]]);
    let mut state = Performance {
        channel_count: 2,
        running: false,
        ..Default::default()
    };
    let mut engine = Engine::with_instrument_engines(
        state.seed,
        bank,
        InstrumentFactories {
            synthesis: || Box::<KeyVoice>::default(),
            sample: || Box::new(Sample),
        },
        &[],
    );
    fn block(engine: &mut Engine, state: &Performance) -> [f32; 2] {
        for _ in 0..music::control_clock::BLOCK {
            engine.frame(state);
        }
        engine.take_channel_peaks()[..2].try_into().unwrap()
    }
    OPERATIONS.set(0);
    TRACK.set(true);
    engine.live_note(0, 64, 90);
    engine.live_note(1, 96, 90);
    assert_eq!(block(&mut engine, &state), [0.5, 0.75]);
    assert_eq!(engine.voice_activity().0, 2);
    state.channels[0].sample_slot = 1;
    engine.live_note(1, 96, 0);
    assert_eq!(block(&mut engine, &state), [0.5, 0.0]);
    state.channels[0].sample_slot = 0;
    assert_eq!(block(&mut engine, &state), [0.0, 0.0]);
    assert_eq!(engine.voice_activity().0, 0);
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn rendering_and_model_switches_allocate_nothing() {
    let mut engine = Engine::new(3576);
    let mut state = Performance {
        tempo: 200,
        ..Performance::default()
    };
    state.expression[2].ratchets.0[..16].fill(4);
    state.expression[2].gates.0.fill(5);
    state.expression[7].gates.0.fill(80);
    state.expression[7].duration.0.fill(3);
    state.expression[7].velocity.0.fill(73);
    TRACK.set(true);
    let mut peak = 0.0_f32;
    let mut stereo = false;
    for first_model in (0..24).step_by(4) {
        state.channel_count = if first_model < 8 { 4 } else { 8 };
        state.routes[2][0].source = music::modulation::Wave::Sine;
        state.routes[2][1].source = music::modulation::Wave::Triangle;
        state.routes[2][0].target = music::Parameter::Model;
        state.routes[2][0].unipolar = true;
        state.routes[2][0].combine = music::modulation::Combine::Replace;
        state.routes[2][0].depth = 100;
        state.routes[2][1].target = [
            music::Parameter::Timbre,
            music::Parameter::Decay,
            music::Parameter::Lpg,
            music::Parameter::Fm,
            music::Parameter::Aux,
            music::Parameter::Morph,
        ][usize::from(first_model / 4)];
        state.control_rate = music::modulation::ControlRate::ALL[first_model as usize / 4 % 4];
        state.chorus = 5 * first_model;
        state.saturation = 4 * first_model;
        state.delay_loop.time = music::modulation::DelayTime::ALL[first_model as usize % 7];
        state.delay_loop.low_pass = first_model * 5;
        state.delay_loop.feedback = first_model * 4;
        state.delay_loop.crossfeed = first_model * 5;
        state.expression[7].ratchets.0[..16].fill(3);
        state.expression[7].locks.morph.0[0] = 56;
        for (step, locked) in state.expression[7].locks.model.0[..16]
            .iter_mut()
            .enumerate()
        {
            *locked = (first_model + step as u8) % 24 + 1;
        }
        state.patterns[7] = Some([67; 16].into());
        state.generator_mask = if first_model % 8 == 0 { 128 } else { 0 };
        state.patterns[2] = (first_model % 8 == 0).then(|| [36; 16].into());
        engine.set_seed(3576 + u64::from(first_model));
        for (offset, channel) in state.channels.iter_mut().enumerate() {
            channel.drive = first_model * 5;
            channel.filters = [first_model * 4, first_model * 2];
            channel.engine = (first_model + offset as u8) % 24;
            channel.mutations += 1;
            channel.dual_voice = first_model != 4;
            channel.retrigger_pitch = offset % 2 == 0;
            channel.voice_steal =
                music::modulation::VoiceSteal::ALL[(first_model as usize + offset) % 3];
        }
        for _ in 0..SAMPLE_RATE {
            let [left, right] = engine.frame(&state);
            assert!(left.is_finite() && right.is_finite());
            peak = peak.max(left.abs()).max(right.abs());
            stereo |= (left - right).abs() > 1e-4;
        }
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(stereo && peak > 0.01 && peak < 1.0);
}

#[test]
fn switching_sample_sources_and_overlapping_voices_allocate_nothing() {
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    let mut engine = Engine::with_samples(3576, bank);
    let mut state = Performance::default();
    OPERATIONS.set(0);
    TRACK.set(true);
    for slot in [17, 0, 17] {
        for (index, channel) in state.channels.iter_mut().enumerate() {
            channel.sample_region = music::modulation::SampleRegion {
                start: 39,
                end: 40,
                mode: music::modulation::PlaybackMode::ReverseLoop,
            };
            channel.sample_envelope = [2, 5, 75, 8];
            channel.choke_group = u8::from(index % 2 == 0);
            channel.sample_slot = slot;
            channel.dual_voice = true;
        }
        for _ in 0..24000 {
            engine.frame(&state);
        }
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn timed_morph_audio_matches_independent_block_edits_without_allocations() {
    verify_morph_audio(
        music::morph::SweepTime::Seconds(1),
        |_, _| {},
        |frame| (frame * 100 / SAMPLE_RATE).min(100) as u8,
    );
}

#[test]
fn repeating_morph_audio_matches_the_triangle_across_four_cycles_without_allocations() {
    verify_morph_audio(
        music::morph::SweepTime::LfoBeats(1),
        |_, _| {},
        |frame| {
            let period = SAMPLE_RATE / 2; // One quarter at 120 BPM.
            let phase = frame % period;
            ((phase.min(period - phase) * 200 + period / 2) / period) as u8
        },
    );
}

#[test]
fn routed_morph_matches_external_voltage_through_live_edits_without_allocations() {
    use music::modulation::{Combine, Route, Wave};
    let levels = [0, 1250, 4000, 5000, 2500, 0];
    verify_morph_audio(
        music::morph::SweepTime::Routed,
        |state, frame| {
            state.routes[2][0] = Route {
                source: Wave::CvInput,
                target: music::Parameter::MorphPosition,
                depth: 100,
                unipolar: true,
                combine: Combine::Replace,
                ..Default::default()
            };
            state.cv_millivolts[0] = levels[(frame / 6000) as usize % levels.len()];
        },
        |frame| (levels[(frame.saturating_sub(24) / 6000) as usize % levels.len()] / 50) as u8,
    );
}

#[test]
fn scene_controlled_morph_renders_the_recalled_blend_without_allocations() {
    use music::scene::{MixScope, MixerScene};
    let mut sound = Performance::default();
    sound.channels[2].morph_position = 10;
    let a = MixerScene::capture_scoped(&sound, MixScope::Morph);
    sound.channels[2].morph_position = 90;
    let b = MixerScene::unpack(MixerScene::capture_scoped(&sound, MixScope::Morph).pack());
    let progress = |frame: u32| {
        let leg = frame / SAMPLE_RATE;
        let at = (frame % SAMPLE_RATE) * 100 / SAMPLE_RATE;
        if leg == 0 { at } else { 100 - at }
    };
    verify_morph_audio(
        music::morph::SweepTime::Scenes,
        |state, frame| {
            b.blend_from(&a, progress(frame) as u8, state);
        },
        |frame| (10 + (80 * progress(frame) + 50) / 100) as u8,
    );
}

#[test]
fn scene_controlled_phrase_follows_routed_scene_edits() {
    use music::scene::{MixScope, MixerScene, RoutedBlend};
    let mut state = Performance::default();
    let start = MixerScene::capture_scoped(&state, MixScope::Morph);
    state.channels[2].morph_position = 100;
    let target = MixerScene::capture_scoped(&state, MixScope::Morph);
    let position = |frame: u32| [0, 45, 100, 25][(frame / 6000 % 4) as usize];
    verify_morph_audio(
        music::morph::SweepTime::Scenes,
        |state, frame| {
            state.routed_blend = Some(RoutedBlend {
                start,
                target,
                slot: 1,
            });
            state.scene_position = position(frame);
        },
        |frame| position(frame.saturating_sub(24)),
    );
}

fn verify_morph_audio(
    time: music::morph::SweepTime,
    edit: impl Fn(&mut Performance, u32),
    amount_at: impl Fn(u32) -> u8,
) {
    use music::morph::{Context, Strategy, Sweep};
    use music::pattern::InstrumentPhrase;
    let mut base = Performance {
        tempo: 120,
        delay: 0,
        reverb: 0,
        ..Default::default()
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    for channel in &mut base.channels {
        channel.sample_slot = 17;
    }
    base.channels[2].solo = true;
    let mut a = InstrumentPhrase::capture(&base, 2);
    a.notes = Some([36; 16].into());
    let mut b = a;
    b.notes = Some([84; 16].into());
    b.length = 9;
    let spec = Sweep {
        resume: None,
        id: 7,
        voice: 2,
        a,
        b,
        from: 0,
        to: 100,
        time,
        strategy: Strategy::Composite,
        seed: 9,
    };
    let mut live = Engine::with_samples(9, bank.clone());
    let mut reference = Engine::with_samples(9, bank);
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    let mut manual = base;
    TRACK.set(true);
    live.set_sweep(Some(spec), &base);
    for frame in 0..SAMPLE_RATE * 2 {
        if frame.is_multiple_of(24) {
            edit(&mut base, frame);
            let amount = amount_at(frame);
            music::morph::preview(
                &a,
                &b,
                amount,
                9,
                spec.strategy,
                Context::for_track(&base, 2),
            )
            .unwrap()
            .apply(&mut manual, 2);
        }
        let actual = live.frame(&base);
        peak = peak.max(actual[0].abs());
        assert_eq!(actual, reference.frame(&manual), "frame {frame}");
    }
    assert!(peak > 0.01);
    live.set_sweep(None, &base);
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn timed_scene_follows_tempo_pause_and_downbeat_without_allocations() {
    use music::{
        scene::{MixerScene, SceneFade},
        sequencing::{BeatUnit, Meter},
    };
    let mut live = Performance {
        tempo: 120,
        meter: Meter {
            beats: 3,
            unit: BeatUnit::Eighth,
        },
        ..Default::default()
    };
    live.channels[0].gain = 100;
    live.reverb = 0;
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    for channel in &mut live.channels {
        channel.sample_slot = 17;
    }
    let mut manual = live;
    let mut end = live;
    end.channels[0].gain = 0;
    end.channels[0].mute = true;
    end.reverb = 100;
    let target = MixerScene::capture(&end);
    let mut engine = Engine::with_samples(3576, bank.clone());
    let mut reference = Engine::with_samples(3576, bank);
    let mut fade = SceneFade::start(1, 0, 1, target.scope, &live);
    let mut ended = None;
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    TRACK.set(true);
    for sample in 0..72_000 {
        live.tempo = if sample < 12_000 { 120 } else { 60 };
        live.running = !(12_000..18_000).contains(&sample);
        manual.tempo = live.tempo;
        manual.running = live.running;
        if let Some(pulse) = engine.upcoming_pulse(&live) {
            fade.advance(pulse, &target, &mut live);
            let percent = (pulse * 100 / 144).min(100) as u8;
            manual.channels[0].gain = 100 - percent;
            manual.channels[0].mute = percent == 100;
            manual.reverb = percent;
            assert_eq!(fade.percent, percent);
            if percent == 100 && ended.is_none() {
                ended = Some(sample);
            }
        }
        let frame = engine.frame(&live);
        peak = peak.max(frame[0].abs());
        assert_eq!(frame, reference.frame(&manual), "sample {sample}");
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(peak > 0.01);
    assert_eq!(ended, Some(65_976));
}

#[test]
fn transport_scene_preserves_the_triggering_pulse_and_drives_the_routed_clock() {
    use music::scene::{MixScope, MixerScene, RoutedBlend};
    let mut live = Performance {
        tempo: 197,
        swing: 71,
        ..Default::default()
    };
    let end = Performance {
        tempo: 53,
        swing: 51,
        ..live
    };
    let start = MixerScene::capture_scoped(&live, MixScope::Transport);
    let target = MixerScene::capture_scoped(&end, MixScope::Transport);
    let mut engine = Engine::new(live.seed);
    let mut reference = Engine::new(live.seed);
    let mut manual = live;
    let mut last = None;
    OPERATIONS.set(0);
    TRACK.set(true);
    for _ in 0..120_000 {
        let expected_pulse = reference.upcoming_pulse(&manual);
        let pulse = engine.scene_pulse(&live);
        assert_eq!(pulse, expected_pulse);
        if pulse == Some(97) {
            target.recall(&mut live);
        }
        if pulse == Some(194) {
            live.routed_blend = Some(RoutedBlend {
                start,
                target,
                slot: 1,
            });
            live.scene_position = 50;
        }
        engine.frame(&live);
        reference.frame(&manual);
        assert_eq!(engine.frame_pulse(), reference.frame_pulse());
        if let Some(pulse) = pulse {
            last = Some(pulse);
            if pulse == 97 {
                manual.tempo = end.tempo;
                manual.swing = end.swing;
            }
            if pulse == 194 {
                manual.tempo = 125;
                manual.swing = 61;
            }
        }
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(last.unwrap() > 300);
}

#[test]
fn scene_chain_matches_explicit_mix_commands_during_render() {
    use music::{
        scene::MixerScene,
        scene_chain::{ChainPlan, ChainPlayer, ChainStep},
        sequencing::{BeatUnit, Meter},
    };
    let mut live = Performance {
        tempo: 120,
        meter: Meter {
            beats: 3,
            unit: BeatUnit::Eighth,
        },
        channel_count: 1,
        reverb: 0,
        ..Default::default()
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    live.channels[0].sample_slot = 17;
    live.channels[0].gain = 100;
    let build = MixerScene::capture(&live);
    let mut end = live;
    end.reverb = 100;
    end.channels[0].gain = 0;
    end.channels[0].mute = true;
    let plan = ChainPlan::prepare(
        &[
            ChainStep::default(),
            ChainStep {
                slot: 2,
                fade_bars: 1,
                ..Default::default()
            },
        ],
        [Some(build), Some(MixerScene::capture(&end)), None, None],
    )
    .unwrap();
    let mut chain = ChainPlayer::new(plan, 3576);
    let mut reference = Engine::with_samples(3576, bank.clone());
    let mut engine = Engine::with_samples(3576, bank);
    let mut manual = live;
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    TRACK.set(true);
    for _ in 0..110_000 {
        if let Some(pulse) = engine.upcoming_pulse(&live) {
            chain.advance(pulse, &mut live);
            let percent = (100 * pulse.saturating_sub(144).min(144) / 144) as u8;
            manual.reverb = percent;
            manual.channels[0].gain = 100 - percent;
            manual.channels[0].mute = percent == 100;
        }
        let frame = engine.frame(&live);
        peak = peak.max(frame[0].abs());
        assert_eq!(frame, reference.frame(&manual));
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(chain.finished() && peak > 0.01);
}

#[test]
fn external_clock_timestamps_follow_swing_pause_and_restart() {
    let mut engine = Engine::new(3576);
    let mut state = Performance {
        tempo: 120,
        swing: 75,
        ..Default::default()
    };
    let mut pulses = Vec::new();
    for frame in 0..24024 {
        engine.frame(&state);
        if let Some(pulse) = engine.frame_pulse() {
            pulses.push((frame, pulse));
        }
    }
    assert_eq!(
        pulses.iter().map(|p| p.1).collect::<Vec<_>>(),
        (0..=96).collect::<Vec<_>>()
    );
    for (target, expected) in [(24, 9000_i32), (48, 12000), (72, 21000), (96, 24000)] {
        assert!((pulses[target].0 - expected).abs() <= music::control_clock::BLOCK as i32);
    }
    state.running = false;
    for _ in 0..4800 {
        engine.frame(&state);
        assert_eq!(engine.frame_pulse(), None);
    }
    state.running = true;
    state.tempo = 160;
    let mut resumed = Vec::new();
    for frame in 0..19000 {
        engine.frame(&state);
        if let Some(p) = engine.frame_pulse() {
            resumed.push((frame, p));
        }
    }
    assert_eq!(resumed[0].1, 97);
    let next = resumed.iter().find(|(_, p)| *p == 192).unwrap().0;
    assert!((next - 18000_i32).abs() <= 2 * music::control_clock::BLOCK as i32);
    state.restart += 1;
    let first = (0..=music::control_clock::BLOCK).find_map(|_| {
        engine.frame(&state);
        engine.frame_pulse()
    });
    assert_eq!(first, Some(0));
}

#[test]
fn note_outputs_follow_rendered_ratchets_solo_mute_and_pause() {
    let mut s = Performance {
        tempo: 120,
        ..Default::default()
    };
    s.channels[2].solo = true;
    s.channels[2].rate = music::sequencing::TrackRate::Quarter;
    s.patterns[2] = Some([48; 16].into());
    s.expression[2].velocity.0[0] = 87;
    s.expression[2].accents.0[..2].copy_from_slice(&[73, 95]);
    s.expression[2].ratchets.0[0] = 4;
    let mut e = Engine::new(s.seed);
    let mut hits = Vec::new();
    for frame in 0..24000 {
        e.frame(&s);
        if let Some(notes) = e.frame_strikes() {
            for (i, n) in notes.iter().enumerate() {
                if let Some(n) = n {
                    assert_eq!(i, 2);
                    hits.push((frame, n.note, n.velocity, n.accent));
                }
            }
        }
    }
    assert_eq!(
        hits,
        [
            (0, 48, 87, 73),
            (5976, 48, 87, 73),
            (11976, 48, 87, 73),
            (17976, 48, 87, 73),
            (23976, 48, 128, 95)
        ]
    );
    for running in [true, false] {
        s.running = running;
        s.channels[2].mute = running;
        s.restart += 1;
        for _ in 0..2400 {
            e.frame(&s);
            assert!(
                !e.frame_strikes()
                    .is_some_and(|n| n.iter().any(Option::is_some))
            );
        }
    }
}

#[test]
fn external_clock_drives_notes_and_quantized_recalls_through_a_source_stall() {
    use music::external_clock::{Edge, Follower, Timing};
    use music::sequencing::TrackRate;
    let mut state = Performance {
        tempo: 60,
        channel_count: 1,
        ..Default::default()
    };
    state.channels[0].rate = TrackRate::Sixteenth;
    state.patterns[0] = Some([48; 16].into());
    let mut engine = Engine::new(state.seed);
    let mut follower = Follower::default();
    assert!(follower.offer(Edge { frame: 0, pulse: 0 }));
    assert!(follower.offer(Edge {
        frame: 24_000,
        pulse: 96
    }));
    let mut notes = Vec::new();
    let mut beats = Vec::new();
    for frame in 0..55_000 {
        if engine.at_block_start() {
            if frame == 36_000 {
                assert!(follower.offer(Edge {
                    frame: 48_000,
                    pulse: 192
                }));
            }
            engine.set_clock_timing(follower.block().map_or(Timing::Waiting, Timing::External));
            if engine.recall_due(&state, music::scene::RecallTime::Beat, 0) {
                beats.push(frame);
            }
        }
        engine.frame(&state);
        if engine
            .frame_strikes()
            .is_some_and(|notes| notes[0].is_some())
        {
            notes.push(frame);
        }
    }
    assert_eq!(notes, [0, 6000, 12000, 18000, 24000, 42000, 48000, 54000]);
    assert_eq!(beats, [0, 24000]);
}

#[test]
fn shared_effect_routes_match_ordered_live_edits_without_allocations() {
    use music::{
        Parameter::{
            Chorus, Delay, DelayCrossfeed, DelayFeedback, DelayFreeTime, DelayLowPass, DelayTime,
            Master, Reverb, Saturation,
        },
        modulation::{Combine, Route, Wave},
    };
    let mut routed = Performance {
        channel_count: 8,
        ..Default::default()
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    for channel in &mut routed.channels {
        channel.sample_slot = 17;
    }
    let mut direct = routed;
    let targets = [
        Master,
        Delay,
        Reverb,
        Chorus,
        Saturation,
        DelayFeedback,
        DelayCrossfeed,
        DelayLowPass,
        DelayTime,
        DelayFreeTime,
    ];
    for (slot, target) in targets.into_iter().enumerate() {
        routed.routes[slot / 2][slot % 2] = Route {
            target,
            source: Wave::TouchX,
            unipolar: true,
            depth: 100,
            combine: Combine::Replace,
            ..Default::default()
        };
    }
    // Later instruments add to and then multiply the wet return from instrument one.
    routed.routes[5][0] = Route {
        target: Delay,
        source: Wave::TouchY,
        unipolar: true,
        depth: 50,
        ..Default::default()
    };
    routed.routes[6][0] = Route {
        combine: Combine::Multiply,
        depth: -100,
        ..routed.routes[5][0]
    };
    let mut a = Engine::with_samples(routed.seed, bank.clone());
    let mut b = Engine::with_samples(routed.seed, bank);
    let mut audible = false;
    OPERATIONS.set(0);
    TRACK.set(true);
    for (x, y) in [(25, 0), (65, 50), (100, 100), (12, 75), (0, 0)] {
        routed.touch_xy = [x, y];
        for target in targets {
            let desc = target.descriptor();
            let val =
                desc.min + ((i32::from(desc.max - desc.min) * i32::from(x) + 50) / 100) as i16;
            target.set(&mut direct, 0, val);
        }
        let wet = (i16::from(x) + (i16::from(y) + 1) / 2).min(100);
        direct.delay = (wet - (wet * i16::from(y) + 50) / 100) as u8;
        for _ in 0..12000 {
            let actual = a.frame(&routed);
            assert_eq!(actual, b.frame(&direct), "touch ({x}, {y})");
            audible |= actual[0].abs() > 0.01;
        }
    }
    TRACK.set(false);
    assert!(audible);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn routed_scene_matches_manual_mix_through_live_edits_without_allocations() {
    use music::{
        Parameter,
        modulation::{Combine, Route, Wave},
        scene::{MixScope, MixerScene, RoutedBlend},
    };

    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    let mut routed = Performance::default();
    for channel in &mut routed.channels {
        channel.sample_slot = 17;
    }
    let mut direct = routed;
    let scope = MixScope::LevelsEffects;
    let start = MixerScene::capture_scoped(&direct, scope);
    direct.master = 37;
    direct.channels[0].gain = 50;
    direct.channels[0].pan = -80;
    direct.chorus = 70;
    let target = MixerScene::capture_scoped(&direct, scope);
    direct = routed;
    routed.routed_blend = Some(RoutedBlend {
        start,
        target,
        slot: 2,
    });
    routed.routes[0][0] = Route {
        source: Wave::TouchX,
        target: Parameter::ScenePosition,
        depth: 100,
        unipolar: true,
        combine: Combine::Replace,
        ..Default::default()
    };
    let mut a = Engine::with_samples(routed.seed, bank.clone());
    let mut b = Engine::with_samples(direct.seed, bank);
    let mut audible = false;
    OPERATIONS.set(0);
    TRACK.set(true);
    for position in [0, 25, 60, 100, 35] {
        routed.touch_xy[0] = position;
        target.blend_from(&start, position, &mut direct);
        for _ in 0..12000 {
            let actual = a.frame(&routed);
            assert_eq!(actual, b.frame(&direct), "position {position}");
            audible |= actual[0].abs() > 0.01;
        }
        assert_eq!(a.routed_scene_progress, [2, position, 0, 0]);
    }
    TRACK.set(false);
    assert!(audible);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn live_midi_layers_held_notes_and_releases_by_pitch_while_transport_is_stopped() {
    use music::{midi::Note, modulation::PlaybackMode};
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, vec![[0.4; 2]; 960]);
    let mut engine = Engine::with_samples(3576, bank);
    let mut state = Performance {
        running: false,
        ..Performance::default()
    };
    for ch in &mut state.channels[..2] {
        ch.sample_slot = 17;
        ch.sample_region.mode = PlaybackMode::Loop;
        ch.dual_voice = true;
        ch.midi_input = 16;
    }
    let play = |engine: &mut Engine, state: &Performance, key, velocity, channel| {
        engine.route_live_note(
            state,
            Some(Note {
                channel,
                key,
                velocity,
            }),
        );
        for _ in 0..2400 {
            engine.frame(state);
        }
        engine.take_channel_peaks()
    };
    OPERATIONS.set(0);
    TRACK.set(true);
    assert_eq!(play(&mut engine, &state, 60, 127, 1), [0.; 8]);
    let quiet = play(&mut engine, &state, 60, 32, 16);
    assert!(quiet[0] > 0.0 && quiet[1] > 0.0);
    let loud = play(&mut engine, &state, 72, 127, 16);
    assert!(loud[0] > quiet[0] * 3.0);
    let held = play(&mut engine, &state, 72, 0, 16);
    assert!((held[0] - quiet[0]).abs() < 0.0001);
    state.channels[0].midi_input = 9;
    let rerouted = play(&mut engine, &state, 72, 0, 16);
    assert_eq!(rerouted[0], 0.);
    assert!(rerouted[1] > 0.);
    assert_eq!(play(&mut engine, &state, 60, 0, 16), [0.; 8]);
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn routed_scene_drives_keyboard_input_midi_output_and_cv_from_the_same_block() {
    use music::{
        Parameter,
        midi::Note,
        modulation::{Combine, PlaybackMode, Route, Wave},
        scene::{MixScope, MixerScene, RoutedBlend},
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, vec![[0.4; 2]; 960]);
    let mut state = Performance {
        running: false,
        ..Default::default()
    };
    state.channels[0].sample_slot = 17;
    state.channels[0].sample_region.mode = PlaybackMode::Loop;
    state.channels[0].midi_input = 1;
    state.channels[0].cv_value = -80;
    state.channels[1].midi_channel = 4;
    let start = MixerScene::capture_scoped(&state, MixScope::Routing);
    let mut end = state;
    end.channels[0].midi_input = 7;
    end.channels[0].cv_value = 60;
    end.channels[1].midi_channel = 13;
    state.routed_blend = Some(RoutedBlend {
        slot: 1,
        start,
        target: MixerScene::capture_scoped(&end, MixScope::Routing),
    });
    state.routes[0][0] = Route {
        source: Wave::TouchX,
        target: Parameter::ScenePosition,
        unipolar: true,
        depth: 100,
        combine: Combine::Replace,
        ..Default::default()
    };
    let mut engine = Engine::with_samples(state.seed, bank);
    let mut observe = |x, channel| {
        state.touch_xy[0] = x;
        if let Some(channel) = channel {
            engine.route_live_note(
                &state,
                Some(Note {
                    channel,
                    key: 62,
                    velocity: 100,
                }),
            );
        }
        for _ in 0..2400 {
            engine.frame(&state);
        }
        (
            engine.midi_outputs()[1],
            engine.cv_value(0),
            engine.take_channel_peaks()[0],
        )
    };
    OPERATIONS.set(0);
    TRACK.set(true);
    assert_eq!(observe(0, None), (4, Some(-80), 0.));
    assert_eq!(observe(50, None), (4, Some(-10), 0.));
    assert_eq!(observe(100, None), (13, Some(60), 0.));
    assert_eq!(observe(100, Some(1)).2, 0.);
    assert!(observe(100, Some(7)).2 > 0.);
    observe(0, None);
    assert_eq!(observe(0, None), (4, Some(-80), 0.));
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn live_plaits_attack_and_release_follow_the_key_while_the_clock_is_stopped() {
    use music::midi::Note;
    let mut state = Performance {
        running: false,
        ..Performance::default()
    };
    state.channels[0].midi_input = 12;
    let mut engine = Engine::new(state.seed);
    let key = Note {
        channel: 12,
        key: 52,
        velocity: 102,
    };
    let mut render = |note| {
        engine.route_live_note(&state, note);
        for _ in 0..12000 {
            engine.frame(&state);
        }
        engine.take_channel_peaks()
    };
    OPERATIONS.set(0);
    TRACK.set(true);
    assert_eq!(render(None), [0.0; 8]);
    let sounding = render(Some(key));
    assert!(sounding[0] > 0.01);
    assert_eq!(sounding[1..], [0.0; 7]);
    render(Some(Note { velocity: 0, ..key }));
    assert!(render(None)[0] < 0.00001);
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
}

#[test]
fn keyboard_edits_leave_the_running_kick_on_its_original_grid() {
    use music::midi::Note;
    let state = {
        let mut s = Performance::default();
        s.channels[2].midi_input = 9;
        s
    };
    let mut live = Engine::new(state.seed);
    let mut reference = Engine::new(state.seed);
    let mut kicks = 0;
    for frame in 0..SAMPLE_RATE {
        if frame % 2400 == 0 {
            live.route_live_note(
                &state,
                Some(Note {
                    channel: 9,
                    key: 52,
                    velocity: if frame % 4800 == 0 { 100 } else { 0 },
                }),
            );
        }
        live.frame(&state);
        reference.frame(&state);
        if let Some(events) = live.frame_strikes() {
            assert_eq!(events[0], reference.frame_strikes().unwrap()[0]);
            kicks += usize::from(events[0].is_some());
        }
    }
    assert!(kicks >= 2);
}

#[test]
fn routed_modulation_scene_changes_the_audible_pan_without_allocations() {
    use music::{
        Parameter,
        modulation::{Combine, Route, Wave},
        scene::{MixScope, MixerScene, RoutedBlend},
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    let mut live = Performance {
        channel_count: 1,
        reverb: 0,
        delay: 0,
        ..Default::default()
    };
    live.channels[0].sample_slot = 17;
    live.channels[0].gain = 100;
    live.routes[0] = [Route::default(); 2];
    let mut manual = live;
    let start = MixerScene::capture_scoped(&live, MixScope::Modulation);
    let pan = Route {
        source: Wave::TouchY,
        target: Parameter::Pan,
        unipolar: true,
        depth: 100,
        combine: Combine::Replace,
        ..Default::default()
    };
    live.routes[0][1] = pan;
    let target = MixerScene::capture_scoped(&live, MixScope::Modulation);
    live.routes[0][1] = Route::default();
    live.routes[0][0] = Route {
        source: Wave::TouchX,
        target: Parameter::ScenePosition,
        ..pan
    };
    live.routed_blend = Some(RoutedBlend {
        start,
        target,
        slot: 1,
    });
    let mut scene = Engine::with_samples(live.seed, bank.clone());
    let mut reference = Engine::with_samples(live.seed, bank);
    let mut enabled = false;
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    TRACK.set(true);
    for (x, y) in [(0, 40), (100, 15), (100, 81), (0, 60)] {
        live.touch_xy = [x, y];
        manual.touch_xy = live.touch_xy;
        for _ in 0..250 {
            manual.routes[0][1] = if enabled { pan } else { Route::default() };
            for _ in 0..music::control_clock::BLOCK {
                let frame = scene.frame(&live);
                assert_eq!(frame, reference.frame(&manual));
                peak = peak.max(frame[0].abs()).max(frame[1].abs());
            }
            enabled = x == 100;
        }
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(peak > 0.01);
}

#[test]
fn routed_macro_scene_reaches_mapped_sound_and_macro_sources_without_allocations() {
    use music::{
        Parameter,
        modulation::{Combine, Route, Wave},
        scene::{MixScope, MixerScene, RoutedBlend},
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    let mut live = Performance {
        channel_count: 1,
        reverb: 0,
        delay: 0,
        ..Default::default()
    }
    .with_macro_controls(&[None, None], [Parameter::Gain, Parameter::Timbre], 0);
    live.channels[0].sample_slot = 17;
    live.routes[0] = [
        Route {
            source: Wave::MacroA,
            target: Parameter::Pan,
            unipolar: true,
            combine: Combine::Replace,
            depth: 100,
            ..Default::default()
        },
        Route::default(),
    ];
    live.channels[0].gain = 20;
    live.macro_inputs = [10, 0];
    let mut manual = live;
    let start = MixerScene::capture_scoped(&live, MixScope::Macros);
    live.channels[0].gain = 100;
    live.macro_inputs[0] = 90;
    let end = MixerScene::capture_scoped(&live, MixScope::Macros);
    live = manual;
    live.routed_blend = Some(RoutedBlend {
        start,
        target: end,
        slot: 1,
    });
    let mut scene = Engine::with_samples(live.seed, bank.clone());
    let mut reference = Engine::with_samples(live.seed, bank);
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    TRACK.set(true);
    for at in [0, 25, 50, 100, 75, 0] {
        live.scene_position = at;
        manual.channels[0].gain = 20 + (u16::from(at) * 4 / 5) as u8;
        manual.macro_inputs[0] = 10 + (u16::from(at) * 4 / 5) as u8;
        for _ in 0..4800 {
            let frame = scene.frame(&live);
            assert_eq!(frame, reference.frame(&manual));
            peak = peak.max(frame[0].abs()).max(frame[1].abs());
        }
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(peak > 0.01);
}

#[test]
fn written_scene_chain_switches_each_outgoing_cycle_before_audio_dispatch() {
    use music::{
        pattern::Pattern,
        scene::MixerScene,
        scene_chain::{ChainPlan, ChainPlayer, ChainStep},
        scene_patterns::ScenePatterns,
        sequencing::TrackRate,
    };
    let mut live = Performance {
        channel_count: 2,
        tempo: 180,
        reverb: 0,
        delay: 0,
        ..Default::default()
    };
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    for (i, rate) in [TrackRate::Sixteenth, TrackRate::EighthTriplet]
        .into_iter()
        .enumerate()
    {
        live.channels[i].sample_slot = 17;
        live.channels[i].rate = rate;
        live.channels[i].gain = 90;
        live.channels[i].mute = false;
        live.lengths[i] = [5, 7][i];
        live.offsets[i] = i as u8;
        live.patterns[i] = Some(Pattern::default());
    }
    let mut target = live;
    for i in 0..2 {
        target.patterns[i]
            .as_mut()
            .unwrap()
            .0
            .fill(36 + i as u8 * 12);
        target.expression[i].velocity.0.fill(88);
        target.expression[i].locks.timbre.0[100] = 49;
    }
    target.generator_mask |= 1;
    target.channels[1].pattern_source = music::pattern::PatternSource::GeneratedPitch;
    let mut slots = [
        None,
        Some(std::sync::Arc::new(ScenePatterns::capture(&target))),
        None,
        None,
    ];
    let mix = MixerScene::capture(&live);
    let combined = music::scene::MixScope::Generators.union(music::scene::MixScope::Phrases);
    let destination = MixerScene::capture_scoped(&target, combined);
    let plan = ChainPlan::prepare_with_patterns(
        &[
            ChainStep::default(),
            ChainStep {
                slot: 2,
                ..Default::default()
            },
        ],
        [Some(mix), Some(destination), None, None],
        &mut slots,
    )
    .unwrap();
    let mut player = ChainPlayer::new(plan, live.seed);
    let mut reference = Engine::with_samples(live.seed, bank.clone());
    let mut engine = Engine::with_samples(live.seed, bank);
    let mut expected = live;
    let mut switches = [None; 2];
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    TRACK.set(true);
    for _ in 0..90_000 {
        if let Some(pulse) = engine.upcoming_pulse(&live) {
            let (_, mask) = player.advance_with_patterns(pulse, &mut live, &slots);
            for (i, due) in [480, 472].into_iter().enumerate() {
                if mask & (1 << i) != 0 {
                    assert!(switches[i].replace(pulse).is_none());
                }
                if pulse == due {
                    expected.generator_mask |= target.generator_mask & (1 << i);
                    expected.channels[i].pattern_source = target.channels[i].pattern_source;
                    expected.patterns[i] = target.patterns[i];
                    expected.expression[i] = target.expression[i];
                }
            }
        }
        assert_eq!(live.generator_mask, expected.generator_mask);
        assert_eq!(
            live.channels[1].pattern_source,
            expected.channels[1].pattern_source
        );
        let actual = engine.frame(&live);
        assert_eq!(actual, reference.frame(&expected));
        peak = peak.max(actual[0].abs()).max(actual[1].abs());
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert_eq!(switches, [Some(480), Some(472)]);
    assert!(peak > 0.01);
    assert_eq!(live, expected);
}

#[test]
fn reversing_a_scene_blend_switches_only_tracks_that_reached_the_other_phrase() {
    use music::{
        scene_patterns::{PhraseBlend, ScenePatterns},
        sequencing::TrackRate,
    };
    let mut live = Performance {
        channel_count: 2,
        tempo: 180,
        ..Default::default()
    };
    for (voice, length) in [2, 7].into_iter().enumerate() {
        live.channels[voice].rate = TrackRate::Sixteenth;
        live.channels[voice].mute = false;
        live.channels[voice].sample_slot = 17;
        live.offsets[voice] = 0;
        live.patterns[voice] = Some([36 + voice as u8; 16].into());
        live.lengths[voice] = length;
    }
    let original = live;
    let mut target = live;
    target.patterns[0] = Some([60; 16].into());
    target.patterns[1] = Some([67; 16].into());
    target.lengths[0] = 3;
    let endpoints = [
        ScenePatterns::capture(&live),
        ScenePatterns::capture(&target),
    ];
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    let mut reference = Engine::with_samples(live.seed, bank.clone());
    let mut engine = Engine::with_samples(live.seed, bank);
    let mut expected = live;
    let mut blend = PhraseBlend::default();
    let mut changes = [0; 2];
    let mut peak = 0.0_f32;
    OPERATIONS.set(0);
    TRACK.set(true);
    for _ in 0..38_000 {
        if let Some(pulse) = engine.upcoming_pulse(&live) {
            let at_target = (1..60).contains(&pulse);
            // This edit to the long track must survive the round trip.
            if pulse == 55 {
                live.patterns[1].as_mut().unwrap().0[0] = 44;
                expected.patterns[1] = live.patterns[1];
            }
            let mask = blend.advance(
                at_target,
                &endpoints[usize::from(at_target)],
                pulse,
                &mut live,
            );
            if mask & 1 != 0 {
                changes[usize::from(at_target)] += 1;
            }
            assert_eq!(mask & 2, 0);
            match pulse {
                48 => {
                    expected.patterns[0] = target.patterns[0];
                    expected.lengths[0] = 3;
                }
                72 => {
                    expected.patterns[0] = original.patterns[0];
                    expected.lengths[0] = 2;
                }
                _ => {}
            }
            assert_eq!(live.patterns, expected.patterns, "phrase at pulse {pulse}");
        }
        let actual = engine.frame(&live);
        assert_eq!(actual, reference.frame(&expected));
        peak = peak.max(actual[0].abs()).max(actual[1].abs());
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert_eq!(changes, [1, 1]);
    assert!(peak > 0.0);
    assert_eq!(live, expected);
}

#[test]
fn removing_a_voice_keeps_its_tail_and_reentry_waits_for_the_downbeat() {
    removal_and_reentry(false);
    removal_and_reentry(true);
}

fn removal_and_reentry(resize: bool) {
    use music::scene::{MixScope, MixerScene};
    let voice = usize::from(resize);
    let mut live = Performance {
        channel_count: 1 + voice as u8,
        tempo: 180,
        ..Default::default()
    };
    if resize {
        live.channels[0].gain = 0;
    }
    live.patterns[voice] = Some([60; 16].into());
    live.channels[voice].sample_slot = 17;
    live.channels[voice].rate = music::sequencing::TrackRate::Sixteenth;
    live.offsets[voice] = 0;
    let original = live.patterns[voice];
    let full = MixerScene::capture_scoped(&live, MixScope::Mutes);
    let mut reduced = live;
    if resize {
        reduced.channel_count = 1;
    } else {
        reduced.removed_voices = 1;
    }
    let small = MixerScene::capture_scoped(&reduced, MixScope::Mutes);
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    bank.insert(17, engine::factory_samples::FactorySample::Kick.frames());
    let mut reference = Engine::with_samples(live.seed, bank.clone());
    let mut engine = Engine::with_samples(live.seed, bank);
    let mut expected = live;
    let mut gap = false;
    let mut tail = 0.0_f32;
    let mut resumed = false;
    let mut saved = None;
    OPERATIONS.set(0);
    TRACK.set(true);
    for _ in 0..80_000 {
        if let Some(pulse) = engine.upcoming_pulse(&live) {
            if pulse == 1 {
                small.recall(&mut live);
                expected.patterns[voice] = Some([0; 16].into());
                gap = true;
            }
            if pulse == 13 {
                full.recall(&mut live);
            }
            if pulse == 20 {
                saved = Some(engine.playback_checkpoint());
            }
            if gap && music::scene::RecallTime::Bar.due_pulse(&live, 0, pulse) {
                expected.patterns[voice] = original;
                gap = false;
                resumed = true;
            }
        }
        let frame = engine.frame(&live);
        assert_eq!(frame, reference.frame(&expected));
        if gap {
            tail = tail.max(frame[0].abs());
        }
    }
    TRACK.set(false);
    assert_eq!(OPERATIONS.get(), 0);
    assert!(resumed && tail > 0.01);
    let saved = saved.unwrap();
    assert_ne!(saved.removed_voices & (1 << voice), 0);
    engine.resume_playback(&saved, live.restart).unwrap();
    for _ in 0..80_000 {
        let due = engine.recall_due(&live, music::scene::RecallTime::Bar, 0);
        engine.frame(&live);
        if due {
            assert!(engine.frame_strikes().unwrap()[voice].is_some());
            return;
        }
        assert!(engine.frame_strikes().is_none_or(|s| s[voice].is_none()));
    }
    panic!("resumed transport never reached a downbeat");
}

#[test]
fn two_bar_loop_rejoins_on_beat_three_and_restarts_on_request() {
    use music::jam::{Axis, Motion};
    let mut state = music::Performance {
        running: true,
        tempo: 240,
        ..Default::default()
    };
    let v = 2;
    let mut motion = Motion {
        axis: Axis::DelaySend,
        length: 32,
        ..Default::default()
    };
    for (pulse, pitch) in [
        (0, 48),
        (12, 0),
        (192, 55),
        (220, 0),
        (384, 60),
        (396, 0),
        (576, 67),
        (610, 0),
    ] {
        assert!(motion.strokes.record(pulse * 256, pitch));
    }
    motion.sample(0, 30);
    motion.finish();
    state.jam.slots[v] = 1;
    state.jam.motion[v] = Some(motion);
    state.lengths[v] = 32;
    let mut engine = engine::Engine::new(state.seed);
    let mut baseline = engine::Engine::new(state.seed);
    let reference = music::Performance {
        jam: Default::default(),
        ..state
    };
    let mut notes = Vec::new();
    for _ in 0..(engine::SAMPLE_RATE * 3) {
        let at = engine.transport_pulse();
        if at == 96 || at == 390 {
            state.jam.stopped |= 1 << v;
        }
        if at == 190 || at == 570 {
            state.jam.stopped &= !(1 << v);
        }
        if at == 655 {
            state.jam.restarts[v] = 1;
        }
        engine.frame(&state);
        baseline.frame(&reference);
        if let Some(strikes) = engine.frame_strikes() {
            assert_eq!(strikes[0], baseline.frame_strikes().unwrap()[0]);
            if let Some(note) = strikes[v] {
                notes.push((engine.transport_pulse(), note.note));
            }
        }
        if at > 700 {
            break;
        }
    }
    assert_eq!(notes, [(0, 48), (192, 55), (384, 60), (576, 67), (672, 48)]);
}
