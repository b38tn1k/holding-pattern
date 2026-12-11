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
    let slots = [
        None,
        Some(std::sync::Arc::new(ScenePatterns::capture(&target))),
        None,
        None,
    ];
    let mix = MixerScene::capture(&live);
    let plan = ChainPlan::prepare(
        &[
            ChainStep::default(),
            ChainStep {
                slot: 2,
                ..Default::default()
            },
        ],
        [Some(mix), Some(mix), None, None],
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
                    expected.patterns[i] = target.patterns[i];
                    expected.expression[i] = target.expression[i];
                }
            }
        }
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
