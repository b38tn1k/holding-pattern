use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use slint::ComponentHandle;

use crate::{
    Result,
    audio::{self, Parameters},
    controls::Controls,
};

#[path = "bass_file.rs"]
mod bass_file;
#[path = "name_editor.rs"]
pub(crate) mod name_editor;
#[path = "preset_browser.rs"]
pub(crate) mod preset_browser;
#[path = "project_browser.rs"]
pub(crate) mod project_browser;
#[path = "project_file.rs"]
mod project_file;

pub(crate) mod clients;
mod project_transfer;

slint::include_modules!();

fn display_sequence(panel: &Panel, controls: &Controls) {
    let voice = controls.editor_voice;
    let length = usize::from(controls.sound.lengths[voice]);
    let start = controls.step / 16 * 16;
    let end = (start + 16).min(length);
    let written = controls.sound.active_pattern(voice);
    let cycle = controls.last_cycle_notes();
    let pitch_at = |i: usize| match (written, cycle) {
        (Some(pattern), _) => match pattern.0[i] {
            0 => -1,
            n => i32::from(n),
        },
        (None, Some(events)) => events[i].map_or(-1, |e| i32::from(e.note)),
        _ => -2,
    };
    let mut pitches = (0..length).map(pitch_at).filter(|&p| p >= 0);
    let first = pitches.next().unwrap_or(60);
    let (mut low, mut high) = pitches.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
    if low == high {
        low -= 1;
        high += 1;
    }
    let page: Vec<_> = (start..end).map(pitch_at).collect();
    let hits = page.iter().filter(|&&p| p >= 0).count();
    let known = written.is_some() || cycle.is_some();
    panel.set_sequence_source(
        if written.is_some() {
            "Written"
        } else {
            "Last cycle"
        }
        .into(),
    );
    panel.set_sequence_count(
        if known {
            format!("{hits}/{} hits", page.len())
        } else {
            "Waiting".into()
        }
        .into(),
    );
    panel.set_sequence_start(start as i32);
    panel.set_sequence_cursor((controls.step - start) as i32);
    panel.set_sequence_low(low);
    panel.set_sequence_high(high);
    panel.set_sequence_notes(Rc::new(slint::VecModel::from(page)).into());
    if written.is_none() {
        let note = match pitch_at(controls.step) {
            -2 => "—".into(),
            -1 => "Rest".into(),
            p => crate::controls::midi_note_name(p),
        };
        panel.set_field_value(format!("{}/{}   {note}", controls.step + 1, length).into());
    }
}

fn display(panel: &Panel, controls: &Controls) {
    panel.set_play_surface(controls.view.playable() && controls.view_cursor.is_none());
    panel.set_play_settings(controls.pad.settings);
    panel.set_scene_page(controls.pad.scenes);
    panel.set_scene_cycle(
        if controls.chain_id() != 0 {
            "End cycle"
        } else {
            "Cycle"
        }
        .into(),
    );
    panel.set_loop_page(controls.pad.loops && !controls.pad.settings);
    panel.set_loop_action(
        if controls.sound.jam.stopped & (1 << controls.voice) != 0 {
            "Start loop"
        } else {
            "Stop loop"
        }
        .into(),
    );
    panel.set_loop_rows(Rc::new(slint::VecModel::from(controls.loop_rows())).into());
    panel.set_play_chord(controls.view == crate::controls::View::Omnichord);
    if controls.view.playable() {
        let first = controls.voice / 4 * 4;
        let tracks = controls.channel_names[first..controls.sound.active_channels().min(first + 4)]
            .iter()
            .map(|s| s.as_str().into())
            .collect::<Vec<slint::SharedString>>();
        panel.set_jam_tracks(Rc::new(slint::VecModel::from(tracks)).into());
        panel.set_jam_selected(if controls.pad.scenes {
            controls.scene_slot as i32
        } else {
            (controls.voice % 4) as i32
        });
        let hits = controls.pad.tracks[controls.voice].hits[0];
        panel.set_jam_hits(
            Rc::new(slint::VecModel::from(
                (0..16)
                    .map(|i| music::generative::euclidean(i, 16, hits, 0))
                    .collect::<Vec<_>>(),
            ))
            .into(),
        );
        panel.set_play_title(controls.play_title().into());
        panel.set_play_notes(
            Rc::new(slint::VecModel::from(
                controls
                    .pad_notes()
                    .into_iter()
                    .map(|n| music::harmony::ROOTS[usize::from(n % 12)].into())
                    .collect::<Vec<slint::SharedString>>(),
            ))
            .into(),
        );
        panel.set_play_slot(controls.pad.contact.map_or(-1, |s| s as i32));
    }
    panel.set_play_info(controls.play_info().into());
    panel.set_play_track(controls.loop_status().into());
    let sound = &controls.sound;
    let channel = sound.channels[controls.voice];
    panel.set_state_label(
        format!(
            "{}  ·  {} BPM",
            if sound.running { "Playing" } else { "Paused" },
            sound.tempo
        )
        .into(),
    );
    panel.set_channel_label(
        format!(
            "{} / {}  {}{}{}{}",
            controls.voice + 1,
            sound.channel_count,
            controls.channel_names[controls.voice],
            if channel.solo { "   Solo" } else { "" },
            if channel.mute { "   Muted" } else { "" },
            if channel.freeze { "   Frozen" } else { "" }
        )
        .into(),
    );
    let chooser = controls.can_choose_view();
    panel.set_live_overview(controls.live_overview());
    panel.set_voice_actions(controls.at_voice_actions());
    panel.set_generator_actions(controls.at_generator_actions());
    panel
        .set_targets_frozen(controls.at_generator_actions() && controls.generator_targets_frozen());
    panel.set_arrangement_actions(controls.at_arrangement_actions());
    if panel.get_selected_voice() != controls.voice as i32 || !panel.get_instrument_monitor() {
        panel.set_displacement_a(i32::from(i16::MIN));
        panel.set_displacement_b(i32::from(i16::MIN));
    }
    panel.set_selected_voice(controls.voice as i32);
    let instrument = chooser && controls.view == crate::controls::View::Instrument;
    panel.set_instrument_monitor(instrument);
    let modulation = controls.gesture_input.is_none()
        && chooser
        && controls.view == crate::controls::View::Modulation;
    panel.set_modulation_monitor(modulation);
    if modulation {
        let slot = controls.route_slot;
        let route = sound.routes[controls.voice][slot];
        panel.set_monitored_route(
            format!(
                "{}   {} → {}",
                ["A", "B"][slot],
                route.source.name(),
                route.target.descriptor().name
            )
            .into(),
        );
        panel.set_monitored_depth(
            if route.enabled {
                format!("{:+}%", route.depth)
            } else {
                "Bypass".into()
            }
            .into(),
        );
        let [a, b] = sound.effective_macro_inputs(&controls.macros);
        panel.set_macro_values(format!("A {a}%    B {b}%").into());
        let gesture = if sound.gesture.live.is_some() {
            "Recording"
        } else if sound.gesture.frozen_tick.is_some() {
            "Held"
        } else if sound.gesture.points.iter().any(|&v| v <= 100) {
            "Loop"
        } else {
            "Empty"
        };
        panel.set_gesture_state(format!("Gesture · {gesture}").into());
    }
    if instrument {
        panel.set_channel_label(
            format!(
                "{} · {}",
                panel.get_channel_label(),
                crate::controls::channel_sound_name(&channel)
            )
            .into(),
        );
        let names = sound.routes[controls.voice].map(|route| {
            if route.enabled && route.source != music::modulation::Wave::Off {
                format!(
                    "{} → {}",
                    route.source.name(),
                    route.target.descriptor().name
                )
            } else {
                "Off".into()
            }
        });
        let [a, b] = names;
        panel.set_route_a(a.into());
        panel.set_route_b(b.into());
        let source = if sound.active_pattern(controls.voice).is_some() {
            "Written"
        } else {
            "Generated"
        };
        panel
            .set_instrument_pattern(format!("{source} · {}", sound.lengths[controls.voice]).into());
    }
    let scenes = chooser && controls.view == crate::controls::View::Scenes;
    panel.set_scene_monitor(scenes);
    panel.set_scene_progress(controls.scene_progress().map_or(-1, i32::from));
    if scenes {
        panel.set_scene_selected(controls.scene_slot as i32);
        let tiles = (0..controls.mixer_scenes.len())
            .map(|i| slint::SharedString::from(controls.scene_slot_state(i)))
            .collect::<Vec<_>>();
        panel.set_scene_slots(Rc::new(slint::VecModel::from(tiles)).into());
        panel.set_live_scene(controls.live_scene().into());
    }
    if controls.live_overview() {
        let mut scene = controls.live_scene();
        if !controls.status.is_empty() {
            scene.push_str("  ·  ");
            scene.push_str(&controls.status);
        }
        panel.set_live_scene(scene.into());
        let muted = sound
            .channels
            .iter()
            .enumerate()
            .fold(0, |mask, (i, channel)| {
                mask | (i32::from(channel.mute) << i)
            });
        panel.set_live_muted(muted);
    }
    panel.set_can_choose_view(chooser);
    panel.set_view_cursor(controls.view_cursor.map_or(-1, |i| i as i32));
    panel.set_view_title(if !chooser {
        "Holding Pattern".into()
    } else if controls.view == crate::controls::View::All {
        "Views ▾".into()
    } else {
        format!("{} ▾", controls.view.name()).into()
    });
    panel.set_mapping_title(controls.mapping_title().into());
    panel.set_mapping_open(controls.input_editor_open());
    panel.set_mapping_fine(controls.fine_mapping_edits());
    panel.set_chain_open(controls.chain_open());
    panel.set_chain_running(controls.chain_id() != 0);
    panel.set_xy_pad(controls.xy_pad);
    panel.set_xy_recording(controls.xy_recording);
    panel.set_xy_playing(sound.xy_loop.playing);
    panel.set_xy_has_loop(!sound.xy_loop.is_empty());
    panel.set_pad_x(i32::from(sound.touch_xy[0]));
    panel.set_pad_y(i32::from(sound.touch_xy[1]));
    panel.set_channel_count(i32::from(sound.channel_count));
    panel.set_meter_bank((controls.voice / 4 * 4) as i32);
    panel.set_meters(controls.at_meters());
    panel.set_preset(controls.presets.is_some());
    let step_edit = controls.step_mod_edit();
    panel.set_step_mod(step_edit.is_some());
    let function_edit =
        step_edit.is_some_and(|(_, route)| route.source == music::modulation::Wave::Function);
    panel.set_function_edit(function_edit);
    if let Some((cursor, route)) = step_edit {
        let steps = &route.steps;
        panel.set_mod_cursor(cursor as i32);
        let levels: Vec<i32> = steps.levels[..usize::from(steps.length)]
            .iter()
            .copied()
            .map(i32::from)
            .collect();
        panel.set_mod_levels(Rc::new(slint::VecModel::from(levels)).into());
    }
    panel.set_custom_scale(controls.scale_degree.is_some());
    panel.set_library(controls.library.is_some());
    if let Some(browser) = &controls.library {
        panel.set_touch_morph(browser.uses_touch_route(sound));
        panel.set_library_title(browser.title().into());
        panel.set_morph_position(browser.morph_position().map_or(-1, i32::from));
    }
    panel.set_naming(
        controls.name_cursor.is_some()
            || controls.presets.as_ref().is_some_and(|p| p.editing_name())
            || controls.library.as_ref().is_some_and(|b| b.editing_name()),
    );
    panel.set_choosing_range(controls.choosing_range);
    panel.set_range_field(controls.range_field);
    panel.set_tools_open(controls.tools_open);
    panel.set_editing(controls.editing);
    let page = if controls.editing_lock() {
        "locks"
    } else if controls.editing_levels {
        "steps"
    } else {
        "pattern"
    };
    panel.set_editor_title(
        format!("{} {page}", controls.channel_names[controls.editor_voice]).into(),
    );
    panel.set_editor_action(
        if controls.editor_tools {
            "Tools"
        } else if sound.active_pattern(controls.editor_voice).is_some() {
            "Generate"
        } else {
            "Written"
        }
        .into(),
    );
    panel.set_editing_lock(controls.editing_lock());
    panel.set_editing_levels(controls.editing && controls.editing_levels);
    panel.set_ok_label(controls.ok_label().into());
    if !controls.status.is_empty() && !controls.live_overview() {
        panel.set_channel_label(controls.status.as_str().into());
    } else if controls.input_editor_open() {
        panel.set_channel_label("▲ ▼ Field   ◀ ▶ Change".into());
    } else if function_edit {
        panel.set_channel_label("◀ ▶ Point    ▲ ▼ Level".into());
    } else if step_edit.is_some() {
        panel.set_channel_label("◀ ▶ Step    ▲ ▼ Level".into());
    } else if controls.scale_degree.is_some() {
        panel.set_channel_label("◀ ▶ Note    ▲ On    ▼ Off".into());
    } else if controls.choosing_range {
        panel.set_channel_label("▲ ▼ Field   ◀ ▶ Change".into());
    } else if controls.tools_open {
        panel.set_channel_label(
            format!("◀ ▶ Rotate   ▲ ▼ {}   OK Reverse", controls.tool_label()).into(),
        );
    } else if controls.editing_lock() {
        panel.set_channel_label("◀ ▶ Step   ▲ ▼ Value   OK Lock/off".into());
    } else if controls.editing && controls.editing_levels {
        panel.set_channel_label(format!("◀ ▶ Step     ▲ ▼ {}", controls.field(1).0).into());
    } else if controls.editing {
        panel.set_channel_label("◀ ▶ Step     ▲ ▼ Pitch".into());
    }
    if controls.gesture_input.is_some() {
        panel.set_view_title("Record edits".into());
        panel.set_channel_label("▲ ▼ Control    ◀ ▶ Value".into());
    }
    panel.set_gesture_step_size(
        controls
            .gesture_input
            .map_or(1, |p| i32::from(p.descriptor().step)),
    );
    panel.set_gesture_recording(sound.gesture.live.is_some());
    panel.set_playing(sound.running);
    panel.set_muted(channel.mute);
    panel.set_frozen(channel.freeze);
    let (name, value) = controls.field(0);
    panel.set_field_name(name.into());
    panel.set_field_value(value.into());
    let (name, value) = controls.field(1);
    panel.set_next_name(name.into());
    panel.set_next_value(value.into());
    let (name, value) = controls.field(2);
    panel.set_third_name(name.into());
    panel.set_third_value(value.into());
    if panel.get_sequence_view() {
        display_sequence(panel, controls);
    }
}

pub fn run(duration: Option<u32>, seed: u64, sound: music::Performance) -> Result {
    let mut controls = Controls::with_sound(music::Performance { seed, ..sound });
    if duration.is_none() {
        match project_file::load(&mut controls) {
            Ok(status) => {
                controls.open_live();
                controls.status = status.into();
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!("Project load: {e}");
                controls.status = e.to_string();
            }
        }
    }
    #[cfg(feature = "link")]
    match crate::link::preference() {
        Ok(enabled) => controls.link_startup = enabled,
        Err(e) => controls.status = e.to_string(),
    }
    controls.output_buffer = match audio::OutputBuffer::load() {
        Ok(value) => value,
        Err(e) if duration.is_some() => return Err(e.into()),
        Err(e) => {
            eprintln!("Audio settings: {e}");
            controls.status = "Buffer settings unreadable".into();
            Default::default()
        }
    };
    if duration.is_none() && controls.library.is_none() {
        controls.view = crate::controls::View::Jam;
        controls.voice = 2.min(controls.sound.active_channels() - 1);
    }
    let parameters = Arc::new(Parameters::new(controls.sound));
    if let Some(request) = controls.blend_request.take() {
        parameters.stage_blend(request);
    }
    if let Some(request) = controls.playback {
        let _ = parameters.resume.force_push(request);
    }
    if let Some(error) = parameters.publish(controls.audio_state(), None, controls.scene_cursor()) {
        controls.status = error;
    }
    if let Some(sweep) = controls.library.as_ref().and_then(|b| b.sweep()) {
        let _ = parameters.sweep_request.force_push(Some(*sweep));
    }
    let capture = Arc::new(crate::recording::Capture::default());

    if let Some(seconds) = duration {
        let (_stream, stats) = audio::start(
            controls.sound.seed,
            parameters,
            capture,
            controls.output_buffer,
        )?;
        std::thread::sleep(Duration::from_secs(u64::from(seconds)));
        println!("{}", stats.summary());
        if stats.callbacks() == 0 {
            return Err("audio stream produced no callbacks".into());
        }
        return Ok(());
    }

    let panel = Panel::new()?;
    let playback = match audio::start(
        controls.sound.seed,
        parameters.clone(),
        capture.clone(),
        controls.output_buffer,
    ) {
        Ok(playback) => Some(playback),
        Err(error) => {
            eprintln!("Holding Pattern audio: {error}");
            panel.set_no_audio(true);
            None
        }
    };
    let take = Rc::new(RefCell::new(None::<crate::recording::Take>));
    let musical_take = Rc::new(RefCell::new(None::<crate::take_capture::Take>));
    let checkpoint = Rc::new(RefCell::new(project_file::snapshot(&controls)));
    let controls = Rc::new(RefCell::new(controls));
    let receivers = Rc::new(RefCell::new(Vec::new()));
    let _clients = clients::start(clients::Session {
        panel: panel.as_weak(),
        controls: controls.clone(),
        parameters: parameters.clone(),
        checkpoint: checkpoint.clone(),
        capture: playback.is_some().then_some(capture),
        take: take.clone(),
        musical_take: musical_take.clone(),
        stats: playback.as_ref().map(|(_, stats)| stats.clone()),
        receivers: receivers.clone(),
    });
    let mut input_timers = Vec::new();
    for (index, provider) in crate::input::INPUT_PROVIDERS.iter().enumerate() {
        let mut status = crate::input::ReceiverStatus {
            id: provider.id,
            label: provider.label,
            kind: provider.kind,
            ..Default::default()
        };
        match (provider.open)(&parameters, playback.is_some(), &mut status) {
            Ok(Some(mut poll)) => {
                status.active = true;
                let reports = receivers.clone();
                let weak = panel.as_weak();
                let params = parameters.clone();
                let controls = controls.clone();
                let timer = slint::Timer::default();
                timer.start(
                    slint::TimerMode::Repeated,
                    Duration::from_millis(10),
                    move || {
                        let mut c = controls.borrow_mut();
                        params.observe_gesture_clock(&mut c);
                        if poll(&mut c, &params, &mut reports.borrow_mut()[index]) {
                            clients::publish_edit(&mut c, &params);
                            if let Some(panel) = weak.upgrade() {
                                display(&panel, &c);
                            }
                        }
                    },
                );
                input_timers.push(timer);
            }
            Ok(None) => {}
            Err(error) => {
                status.setup_error = Some(error.to_string());
                eprintln!("{} input: {error}", provider.label);
                controls.borrow_mut().status = format!("{} input unavailable", provider.label);
                display(&panel, &controls.borrow());
            }
        }
        receivers.borrow_mut().push(status);
    }
    let position_timer = slint::Timer::default();
    if let Some((_, stats)) = &playback {
        let stats = stats.clone();
        let weak = panel.as_weak();
        let params = parameters.clone();
        let take = take.clone();
        let musical_take = musical_take.clone();
        let controls = controls.clone();
        let levels = Rc::new(slint::VecModel::from(vec![0.0f32; music::VOICES + 2]));
        panel.set_levels(levels.clone().into());
        let trace = Rc::new(slint::VecModel::from(vec![-101; 32]));
        panel.set_route_trace(trace.clone().into());
        let mut history = [-101; 32];
        let mut trace_route = None;
        let mut overload_until = std::time::Instant::now();
        let mut last_meter = std::time::Instant::now();
        let mut readings = [0.0f32; music::VOICES + 2];
        let mut last_clock = None;
        let mut last_label = String::new();
        let mut diagnostics_update = None;
        let mut storage_update = std::time::Instant::now();
        position_timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(50),
            move || {
                let beat = params.bar_beat.load(std::sync::atomic::Ordering::Relaxed);
                if let Some(panel) = weak.upgrade() {
                    {
                        let mut c = controls.borrow_mut();
                        if c.view.playable() {
                            let slots = params
                                .sounding_slots
                                .load(std::sync::atomic::Ordering::Relaxed)
                                .to_le_bytes();
                            let stopped = params
                                .stopped_loops
                                .load(std::sync::atomic::Ordering::Relaxed);
                            if slots != c.pad.sounding || stopped != c.pad.stopped {
                                c.pad.sounding = slots;
                                c.pad.stopped = stopped;
                                display(&panel, &c);
                            }
                            panel.set_jam_step(i32::from(
                                params.jam_step.load(std::sync::atomic::Ordering::Relaxed),
                            ));
                        }
                        if params
                            .pad
                            .empty
                            .swap(false, std::sync::atomic::Ordering::AcqRel)
                        {
                            c.pad.capturing = false;
                            c.pad.armed = false;
                            c.pad.notice = Some("Empty take · loop kept");
                            display(&panel, &c);
                        }
                        if params
                            .pad
                            .overflow
                            .swap(false, std::sync::atomic::Ordering::AcqRel)
                        {
                            c.pad.notice = Some("Take full · previous loop kept");
                            c.pad.capturing = false;
                            c.pad.armed = false;
                            display(&panel, &c);
                        }
                        while let Ok(phrase) = params.pad.phrases.pop() {
                            c.pad.capturing = false;
                            c.pad.armed = false;
                            c.keep_capture(phrase);
                            clients::publish_edit(&mut c, &params);
                            display(&panel, &c);
                        }
                        if c.observe_routed_scene(
                            params
                                .routed_scene_progress
                                .load(std::sync::atomic::Ordering::Relaxed)
                                .to_le_bytes(),
                        ) {
                            display(&panel, &c);
                        }
                        if c.at_voice_actions() {
                            params.observe_playback(&mut c);
                            panel.set_third_value(c.field(2).1.into());
                        }
                        let clock = stats.external_tempo().map(|bpm| (bpm, c.sound.running));
                        if clock != last_clock {
                            c.link_tempo = stats.link_tempo();
                            let label = match clock {
                                Some((_, false)) => "Paused · Ext".to_owned(),
                                Some((0, true)) => "Waiting for clock".to_owned(),
                                Some((bpm, true)) => format!("Ext {bpm} BPM"),
                                None => String::new(),
                            };
                            panel.set_external_clock_label(label.into());
                            last_clock = clock;
                        }
                        if params.observe_phrases(&mut c)
                            && let Some(panel) = weak.upgrade()
                        {
                            display(&panel, &c);
                        }
                        if let Ok(update) = params.chain_progress.pop()
                            && c.receive_chain(update)
                        {
                            display(&panel, &c);
                        }
                        if let Some(browser) = &mut c.library
                            && browser.observe_sweep(
                                params
                                    .sweep_progress
                                    .load(std::sync::atomic::Ordering::Relaxed),
                            )
                        {
                            display(&panel, &c);
                        }
                        if c.xy_pad && c.sound.xy_loop.playing {
                            let tick = if c.sound.gesture.free {
                                &params.free_gesture_tick
                            } else {
                                &params.gesture_tick
                            };
                            let [x, y] =
                                c.pad_position(tick.load(std::sync::atomic::Ordering::Relaxed));
                            panel.set_pad_x(x.into());
                            panel.set_pad_y(y.into());
                        }
                        while let Ok(cycle) = params.completed_cycles.pop() {
                            let refresh_sequence = panel.get_sequence_view()
                                && c.editor_voice == cycle.voice()
                                && c.sound.active_pattern(c.editor_voice).is_none();
                            if c.receive_cycle(cycle) {
                                params.publish(c.audio_state(), c.queued_scene, c.scene_cursor());
                                display(&panel, &c);
                            } else if refresh_sequence {
                                display_sequence(&panel, &c);
                            }
                        }
                        if panel.get_instrument_monitor() {
                            let [a, b] = &params.route_offsets[c.voice];
                            panel.set_displacement_a(i32::from(
                                a.load(std::sync::atomic::Ordering::Relaxed),
                            ));
                            panel.set_displacement_b(i32::from(
                                b.load(std::sync::atomic::Ordering::Relaxed),
                            ));
                        }
                        if panel.get_modulation_monitor() {
                            let slot = c.route_slot;
                            let route = c.sound.routes[c.voice][slot];
                            let identity =
                                (c.voice, slot, route.source, route.target, route.enabled);
                            if trace_route != Some(identity) {
                                history.fill(-101);
                                trace_route = Some(identity);
                            }
                            let offset = params.route_offsets[c.voice][slot]
                                .load(std::sync::atomic::Ordering::Relaxed);
                            let descriptor = route.target.descriptor();
                            let span = i32::from(descriptor.max - descriptor.min);
                            history.rotate_left(1);
                            *history.last_mut().unwrap() = if offset == i16::MIN
                                || !route.enabled
                                || route.source == music::modulation::Wave::Off
                            {
                                -101
                            } else {
                                (100 * i32::from(offset) / span).clamp(-100, 100)
                            };
                            for (index, &sample) in history.iter().enumerate() {
                                if trace.row_data(index) != Some(sample) {
                                    trace.set_row_data(index, sample);
                                }
                            }
                        } else {
                            trace_route = None;
                        }
                        if panel.get_sequence_view() {
                            panel.set_sequence_playing(i32::from(
                                params.display_steps[c.editor_voice]
                                    .load(std::sync::atomic::Ordering::Relaxed),
                            ));
                        }
                        if let Ok((id, at, mix)) = params.fade_progress.pop()
                            && c.observe_scene_fade(id, at, mix)
                        {
                            display(&panel, &c);
                        }
                        if c.finish_recall(
                            params.recalled.load(std::sync::atomic::Ordering::SeqCst),
                        ) {
                            params.publish(c.audio_state(), None, c.scene_cursor());
                            display(&panel, &c);
                        }
                    }
                    use slint::Model;
                    let now = std::time::Instant::now();
                    if params
                        .overload
                        .swap(false, std::sync::atomic::Ordering::Relaxed)
                    {
                        overload_until = now + Duration::from_secs(1);
                    }
                    panel.set_overload(now < overload_until);
                    let decay = now.duration_since(last_meter).as_secs_f32() * 20.0;
                    last_meter = now;
                    for (i, (value, peak)) in
                        readings.iter_mut().zip(&params.meter_peaks).enumerate()
                    {
                        let amplitude =
                            f32::from_bits(peak.swap(0, std::sync::atomic::Ordering::Relaxed));
                        let db = (20.0 * amplitude.log10()).clamp(-60.0, 0.0);
                        *value = (*value - decay / 60.0).max((db + 60.0) / 60.0);
                        if panel.get_meters()
                            || panel.get_live_overview()
                            || panel.get_instrument_monitor()
                        {
                            levels.set_row_data(i, *value);
                        }
                    }
                    let mut recording = take.borrow_mut();
                    if recording.as_ref().is_some_and(|t| t.ended())
                        && let Some(mut t) = recording.take()
                    {
                        let mut c = controls.borrow_mut();
                        c.status = match t.finish() {
                            Ok(()) => "Saved WAV".into(),
                            Err(e) => format!("Record: {e}"),
                        };
                        display(&panel, &c);
                    }
                    let mut events = musical_take.borrow_mut();
                    if events.as_ref().is_some_and(|t| t.ended())
                        && let Some(mut t) = events.take()
                    {
                        let mut c = controls.borrow_mut();
                        c.musical_recording = false;
                        c.status = match t.finish() {
                            Ok(()) => "Saved performance take".into(),
                            Err(e) => format!("Take: {e}"),
                        };
                        display(&panel, &c);
                    }
                    let label = if let Some(t) = recording.as_ref() {
                        format!("REC {}:{:02}", t.seconds() / 60, t.seconds() % 60)
                    } else if let Some(t) = events.as_ref() {
                        format!("TAKE {}:{:02}", t.seconds() / 60, t.seconds() % 60)
                    } else if beat != 0 {
                        format!("{}.{}", beat >> 8, beat & 255)
                    } else {
                        String::new()
                    };
                    if label != last_label {
                        panel.set_recording(recording.is_some());
                        panel.set_position_label(label.as_str().into());
                        last_label = label;
                    }
                    if panel.get_audio_health() {
                        if diagnostics_update.is_none_or(|t: std::time::Instant| {
                            t.elapsed() >= Duration::from_millis(500)
                        }) {
                            let [buffer, time, misses] = stats.report().panel_diagnostics();
                            panel.set_observed_buffer(buffer.into());
                            panel.set_callback_time(time.into());
                            panel.set_callback_misses(misses.into());
                            diagnostics_update = Some(std::time::Instant::now());
                        }
                    } else {
                        diagnostics_update = None;
                    }
                    if controls.borrow().at_record() {
                        panel.set_ok_label(
                            if recording.is_some() {
                                "OK: Stop"
                            } else {
                                "OK: Record"
                            }
                            .into(),
                        );
                        if storage_update.elapsed() >= Duration::from_millis(500) {
                            if let Ok(dir) = crate::recording::recordings_dir()
                                && let Some(parent) = dir.ancestors().find(|p| p.exists())
                                && let Ok(mib) = crate::recording::available_mib(parent)
                            {
                                panel.set_field_value(format!("{mib} MiB free").into());
                            }
                            storage_update = std::time::Instant::now();
                        }
                    }
                }
            },
        );
    }
    let autosave_timer = slint::Timer::default();
    let weak = panel.as_weak();
    let flush = move || {
        let mut controls = controls.borrow_mut();
        parameters.observe_phrases(&mut controls);
        if controls.finish_recall(
            parameters
                .recalled
                .load(std::sync::atomic::Ordering::SeqCst),
        ) {
            parameters.publish(controls.audio_state(), None, controls.scene_cursor());
            if let Some(panel) = weak.upgrade() {
                display(&panel, &controls);
            }
        }
        parameters.observe_playback(&mut controls);
        let mut project = project_file::snapshot(&controls);
        let latest = std::mem::replace(&mut project.playback, checkpoint.borrow().playback);
        if project != *checkpoint.borrow() {
            project.playback = latest;
            match project_file::autosave(&project) {
                Ok(()) => *checkpoint.borrow_mut() = project,
                Err(e) => {
                    eprintln!("Project autosave: {e}");
                    controls.status = "Autosave failed".into();
                    if let Some(panel) = weak.upgrade() {
                        display(&panel, &controls);
                    }
                }
            }
        }
    };
    autosave_timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(2),
        flush.clone(),
    );
    crate::touchpad::connect(&panel);
    let result = panel.run();
    autosave_timer.stop();
    flush();
    if let Some(mut recording) = take.borrow_mut().take() {
        recording.finish()?;
    }
    if let Some(mut take) = musical_take.borrow_mut().take() {
        take.finish()?;
    }
    result?;
    if let Some((_stream, stats)) = playback {
        eprintln!("{}", stats.summary());
    }
    Ok(())
}

#[derive(Default)]
struct FileJob {
    worker: Option<std::thread::JoinHandle<std::result::Result<FileResult, String>>>,
    timer: slint::Timer,
}

enum FileResult {
    Sample(usize),
    Library(String),
}

impl Drop for FileJob {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

const PANEL_CLIENT: clients::InterfaceClient = clients::InterfaceClient {
    label: "Panel",
    attach: attach_panel,
};

fn attach_panel(session: &clients::Session) -> Result<Option<clients::Poll>> {
    let panel = session.panel.upgrade().ok_or("panel window closed")?;
    let controls = session.controls.clone();
    let checkpoint = session.checkpoint.clone();
    let parameters = session.parameters.clone();
    let capture = session.capture.clone();
    let take = session.take.clone();
    let musical_take = session.musical_take.clone();
    let view_names: Vec<slint::SharedString> = crate::controls::View::ALL
        .iter()
        .map(|v| v.name().into())
        .collect();
    panel.set_view_names(Rc::new(slint::VecModel::from(view_names)).into());
    display(&panel, &controls.borrow());
    let weak = panel.as_weak();

    let file_job = Rc::new(RefCell::new(FileJob::default()));
    let live_controls = Rc::downgrade(&controls);
    let inputs = parameters.clone();
    let edge_controls = controls.clone();
    let edge_panel = panel.as_weak();
    panel.on_button_input(move |code, down, pointer| {
        let mut c = edge_controls.borrow_mut();
        if c.view.playable() && c.view_cursor.is_none() {
            if code == 12 {
                if c.pad.ptt_held == down {
                    return true;
                }
                c.pad.ptt_held = down;
            }
            if code == 12 && c.pad.scenes {
                if down {
                    c.loop_scene_button(12);
                    clients::publish_edit(&mut c, &inputs);
                    if let Some(panel) = edge_panel.upgrade() {
                        display(&panel, &c);
                    }
                }
                return true;
            }
            if code == 11 && !pointer && !c.pad.settings && !c.pad.loops {
                if down && !c.pad.center {
                    c.pad.center = true;
                    c.pad.octave_anchor = None;
                    if c.pad.contact.take().is_some() {
                        inputs.pad.send(crate::play_pad::Command::Lift);
                        c.pad.suppress_touch = true;
                        if let Some(panel) = edge_panel.upgrade() {
                            c.pad.octave_anchor = Some(panel.get_pad_y());
                        }
                    }
                } else if !down && c.pad.center {
                    c.pad.center = false;
                    if c.pad.octave_anchor.take().is_none() {
                        c.play_button(11, &inputs);
                    }
                }
                if let Some(panel) = edge_panel.upgrade() {
                    display(&panel, &c);
                }
                return true;
            }
            if code == 12 && !c.pad.settings && !c.pad.loops && c.pad.capturing != down {
                if down && c.pad.banks[c.voice].len() >= music::jam::SLOTS {
                    c.pad.notice = Some("Loop bank full · capture unchanged");
                    if let Some(panel) = edge_panel.upgrade() {
                        display(&panel, &c);
                    }
                    return false;
                }
                c.pad.notice = None;
                c.pad.armed = down && !c.sound.running;
                c.pad.capturing = down;
                inputs.pad.send(if down {
                    crate::play_pad::Command::Capture(
                        c.voice,
                        c.pad.tracks[c.voice].axis,
                        c.pad.tracks[c.voice].secondary,
                        if c.pad.motion_only {
                            c.sound.lengths[c.voice]
                        } else {
                            (c.sound.meter.steps_per_bar() * u64::from(c.pad.tracks[c.voice].bars))
                                .clamp(1, 128) as u8
                        },
                        c.pad.motion_only,
                    )
                } else {
                    crate::play_pad::Command::Finish
                });
                if let Some(panel) = edge_panel.upgrade() {
                    display(&panel, &c);
                }
            }
            return false;
        }
        if code == 12 {
            return false;
        }
        inputs.button_input(code, down, pointer)
    });
    let inputs = parameters.clone();
    let focus = controls.clone();
    panel.on_release_buttons(move || {
        inputs.release_buttons();
        inputs.pad.cancel();
        let mut c = focus.borrow_mut();
        c.pad.capturing = false;
        c.pad.armed = false;
        c.pad.center = false;
        c.pad.ptt_held = false;
        c.pad.suppress_touch = false;
        c.pad.contact = None;
    });
    let lift = controls.clone();
    let bus = parameters.clone();
    let release_panel = panel.as_weak();
    panel.on_lift_pad(move || {
        if let Some(p) = release_panel.upgrade() {
            p.set_play_slot(-1);
        }
        let mut c = lift.borrow_mut();
        c.pad.suppress_touch = false;
        if c.pad.contact.take().is_some() {
            bus.pad.send(crate::play_pad::Command::Lift);
        }
    });
    let nav_bus = parameters.clone();
    let nav_controls = controls.clone();
    let nav_panel = panel.as_weak();
    panel.on_open_views(move || {
        let mut c = nav_controls.borrow_mut();
        nav_bus.pad.cancel();
        c.pad.contact = None;
        c.pad.capturing = false;
        c.pad.settings = false;
        c.pad.armed = false;
        c.pad.loops = false;
        c.pad.scenes = false;
        c.open_views();
        if let Some(panel) = nav_panel.upgrade() {
            display(&panel, &c);
        }
    });
    let nav_controls = controls.clone();
    let nav_panel = panel.as_weak();
    panel.on_choose_view(move |index| {
        let mut c = nav_controls.borrow_mut();
        if let Ok(index) = usize::try_from(index) {
            c.select_view(index);
        }
        if let Some(panel) = nav_panel.upgrade() {
            display(&panel, &c);
        }
    });
    let step_controls = controls.clone();
    let step_panel = panel.as_weak();
    panel.on_select_step(move |index| {
        if let Some(panel) = step_panel.upgrade()
            && panel.get_sequence_view()
        {
            let mut c = step_controls.borrow_mut();
            if (0..i32::from(c.sound.lengths[c.editor_voice])).contains(&index) {
                c.step = index as usize;
                display(&panel, &c);
            }
        }
    });
    let pad_controls = controls.clone();
    let pad_parameters = parameters.clone();
    let pad_panel = panel.as_weak();
    panel.on_move_pad(move |x, y| {
        let mut controls = pad_controls.borrow_mut();
        if controls.view.playable()
            && controls.view_cursor.is_none()
            && !controls.pad.settings
            && !controls.pad.loops
        {
            controls.play_touch(x, y, &pad_parameters);
            clients::publish_edit(&mut controls, &pad_parameters);
            if let Some(panel) = pad_panel.upgrade() {
                panel.set_play_slot(controls.pad.contact.map_or(-1, |s| s as i32));
                panel.set_play_info(controls.play_info().into());
                panel.set_pad_x(x);
                panel.set_pad_y(y);
            }
            return;
        }
        if controls.xy_pad
            || controls
                .library
                .as_ref()
                .is_some_and(|b| b.uses_touch_route(&controls.sound))
        {
            let position = [x, y].map(|v| v.clamp(0, 100) as u8);
            let tick = if controls.sound.gesture.free {
                &pad_parameters.free_gesture_tick
            } else {
                &pad_parameters.gesture_tick
            };
            let update_loop = controls.xy_recording || controls.sound.xy_loop.playing;
            controls.move_pad(position, tick.load(std::sync::atomic::Ordering::Relaxed));
            if update_loop {
                pad_parameters.publish_xy_edit(&controls.sound);
            } else {
                pad_parameters.set_touch_xy(position);
            }
            if let Some(panel) = pad_panel.upgrade() {
                panel.set_xy_playing(controls.sound.xy_loop.playing);
                panel.set_pad_x(i32::from(position[0]));
                panel.set_pad_y(i32::from(position[1]));
            }
        }
    });
    panel.on_dispatch_button(move |code, repeated| {
        if code == 10 {
            let _ = slint::quit_event_loop();
            return;
        }
        let mut controls = controls.borrow_mut();
        parameters.observe_playback(&mut controls);
        controls.observe_routed_scene(
            parameters
                .routed_scene_progress
                .load(std::sync::atomic::Ordering::Relaxed)
                .to_le_bytes(),
        );
        let previous_restart = controls.sound.restart;
        if controls.view_cursor.is_some() {
            controls.view_button(code);
            if let Some(panel) = weak.upgrade() {
                display(&panel, &controls);
            }
            return;
        }
        if controls.view.playable() {
            if code != 12 || controls.pad.scenes {
                controls.play_button(code, &parameters);
            }
            clients::publish_edit(&mut controls, &parameters);
            if let Some(panel) = weak.upgrade() {
                display(&panel, &controls);
            }
            return;
        }
        if code == 12 {
            return;
        }
        parameters.observe_phrases(&mut controls);
        if let Ok(update) = parameters.chain_progress.pop() {
            controls.receive_chain(update);
        }
        controls.morph_audio = capture.is_some();
        let old_sweep = controls
            .library
            .as_ref()
            .and_then(|b| b.sweep())
            .map(|s| s.id);
        if let Some(browser) = &mut controls.library {
            browser.observe_sweep(
                parameters
                    .sweep_progress
                    .load(std::sync::atomic::Ordering::Relaxed),
            );
        }

        while let Ok(cycle) = parameters.completed_cycles.pop() {
            if controls.receive_cycle(cycle) {
                parameters.publish(
                    controls.audio_state(),
                    controls.queued_scene,
                    controls.scene_cursor(),
                );
                if let Some(panel) = weak.upgrade() {
                    display(&panel, &controls);
                }
                return;
            }
        }
        if let Ok((id, at, mix)) = parameters.fade_progress.pop() {
            controls.observe_scene_fade(id, at, mix);
        }
        controls.finish_recall(
            parameters
                .recalled
                .load(std::sync::atomic::Ordering::SeqCst),
        );
        controls.current_cycle = parameters.cycle_number[controls.capture_voice()]
            .load(std::sync::atomic::Ordering::SeqCst);
        if code == 4 && !controls.editing && controls.at_tempo() {
            crate::platform::background();
            return;
        }
        if controls.at_cycle_capture() && code == 11 && capture.is_none() {
            controls.status = "Audio unavailable".into();
        } else if (controls.at_import()
            || controls.at_render()
            || controls.at_project_import()
            || controls.at_project_export()
            || controls.at_sound_import()
            || controls.at_sound_export()
            || controls.at_take_export()
            || controls.at_master_export())
            && code == 11
        {
            let export_take = controls.at_take_export();
            let export_master = controls.at_master_export();
            let import_sound = controls.at_sound_import();
            let export_sound = controls
                .at_sound_export()
                .then_some(controls.sound_export_slot);
            let importing = controls.at_import();
            let import_project = controls.at_project_import();
            let export_project = controls.at_project_export();
            let mut job = file_job.borrow_mut();
            if job.worker.is_some() {
                controls.status = "File transfer active".into();
            } else {
                let project = project_file::snapshot(&controls);
                let voice = controls.voice;
                let settings = controls.render;
                let slot = controls.render_slot;
                let source = controls.import_files.get(controls.import_index).cloned();
                let normalize = controls.import_normalize;
                let bank = parameters.sample_bank();
                let render = move || -> crate::Result<FileResult> {
                    if export_master {
                        return project_transfer::export_master(
                            source.as_deref().ok_or("No finished masters")?,
                        )
                        .map(FileResult::Library);
                    }
                    if export_take {
                        return project_transfer::export_take(
                            source.as_deref().ok_or("No finished takes")?,
                        )
                        .map(FileResult::Library);
                    }
                    if import_sound {
                        return project_transfer::import_sound(
                            source.as_deref().ok_or("No sound bundles")?,
                        )
                        .map(FileResult::Library);
                    }
                    if let Some(slot) = export_sound {
                        return project_transfer::export_sound(slot).map(FileResult::Library);
                    }
                    if import_project {
                        let bundle = source.as_deref().ok_or("No project bundles")?;
                        return project_transfer::import_to_library(bundle)
                            .map(FileResult::Library);
                    }
                    if export_project {
                        return project_transfer::export_to_files(&project)
                            .map(FileResult::Library);
                    }
                    let slot = if slot != 0 {
                        slot
                    } else {
                        let mut free = None;
                        for number in 1..=crate::storage::USER_SLOTS {
                            if bank.clip(number as u8).is_none()
                                && !crate::sample_import::slot_path(number)?.try_exists()?
                            {
                                free = Some(number);
                                break;
                            }
                        }
                        free.ok_or("Sample library full")?
                    };
                    if bank.clip(slot as u8).is_some() {
                        return Err(format!("Slot {slot:02} occupied").into());
                    }
                    if importing {
                        let path = source.ok_or("No WAV files")?;
                        let dest = crate::sample_import::slot_path(slot)?;
                        if dest.try_exists()? {
                            return Err(format!("Slot {slot:02} occupied").into());
                        }
                        crate::sample_import::write_import(&path, &dest, normalize, false)?;
                    } else {
                        crate::resample::render_snapshot(&project, voice, settings, slot)?;
                    }
                    Ok(FileResult::Sample(slot))
                };
                match std::thread::Builder::new()
                    .name("panel-file-transfer".into())
                    .spawn(move || render().map_err(|e| e.to_string()))
                {
                    Err(e) => controls.status = format!("Render: {e}"),
                    Ok(worker) => {
                        job.worker = Some(worker);
                        controls.status = if export_take {
                            "Rendering take"
                        } else if export_master {
                            "Copying master"
                        } else if import_sound {
                            "Importing sound"
                        } else if export_sound.is_some() {
                            "Exporting sound"
                        } else if import_project {
                            "Importing project"
                        } else if export_project {
                            "Exporting project"
                        } else if importing {
                            "Importing WAV"
                        } else {
                            "Rendering sample"
                        }
                        .into();
                        let job_ref = Rc::downgrade(&file_job);
                        let controls_ref = live_controls.clone();
                        let panel_ref = weak.clone();
                        job.timer.start(
                            slint::TimerMode::Repeated,
                            Duration::from_millis(100),
                            move || {
                                let Some(job) = job_ref.upgrade() else { return };
                                let mut job = job.borrow_mut();
                                if !job.worker.as_ref().is_some_and(|w| w.is_finished()) {
                                    return;
                                }
                                job.timer.stop();
                                let result = job
                                    .worker
                                    .take()
                                    .unwrap()
                                    .join()
                                    .unwrap_or_else(|_| Err("File worker failed".into()));
                                if let (Some(c), Some(p)) =
                                    (controls_ref.upgrade(), panel_ref.upgrade())
                                {
                                    let mut c = c.borrow_mut();
                                    c.status = match result {
                                        Ok(FileResult::Library(message)) => message,
                                        Ok(FileResult::Sample(slot)) => {
                                            c.sample_slot = slot;
                                            format!(
                                                "{} slot {slot:02}",
                                                if importing { "Imported" } else { "Rendered" }
                                            )
                                        }
                                        Err(e) => e,
                                    };
                                    display(&p, &c);
                                }
                            },
                        );
                    }
                }
            }
        } else if controls.at_preview() && code == 11 {
            controls.status = if capture.is_none() {
                "Audio unavailable".into()
            } else {
                match crate::sample_import::read_slot(controls.sample_slot) {
                    Ok(clip) => {
                        parameters.preview(clip);
                        format!(
                            "Preview {}",
                            crate::sample_import::slot_label(controls.sample_slot)
                        )
                    }
                    Err(e)
                        if e.downcast_ref::<std::io::Error>()
                            .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
                    {
                        "Empty sample slot".into()
                    }
                    Err(e) => {
                        eprintln!("Sample preview: {e}");
                        "Sample unavailable".into()
                    }
                }
            };
        } else if controls.at_musical_take() && code == 11 {
            let mut current = musical_take.borrow_mut();
            if let Some(mut take) = current.take() {
                controls.musical_recording = false;
                controls.status = match take.finish() {
                    Ok(()) => "Saved performance take".into(),
                    Err(e) => format!("Take: {e}"),
                };
            } else if capture.is_some() {
                let start = || -> crate::Result<crate::take_capture::Take> {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_millis();
                    let path = crate::storage::data_dir()?
                        .join("recordings")
                        .join(format!("performance-{stamp}.jsonl"));
                    Ok(crate::take_capture::Take::start(
                        path,
                        parameters.takes.clone(),
                        project_file::snapshot(&controls),
                    )?)
                };
                match start() {
                    Ok(take) => {
                        *current = Some(take);
                        controls.musical_recording = true;
                        controls.status = "Recording performance".into();
                    }
                    Err(e) => controls.status = format!("Take: {e}"),
                }
            } else {
                controls.status = "Audio unavailable".into();
            }
        } else if controls.at_record() && code == 11 {
            let mut current = take.borrow_mut();
            if let Some(mut recording) = current.take() {
                controls.status = match recording.finish() {
                    Ok(()) => "Saved master WAV".into(),
                    Err(e) => format!("Record: {e}"),
                };
            } else if let Some(capture) = &capture {
                let start = || -> crate::Result<crate::recording::Take> {
                    let folder = crate::recording::recordings_dir()?;
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_millis();
                    Ok(crate::recording::Take::start(
                        folder.join(format!("master-{stamp}.wav")),
                        capture.clone(),
                    )?)
                };
                match start() {
                    Ok(recording) => {
                        *current = Some(recording);
                        controls.status = "Recording master".into();
                    }
                    Err(e) => controls.status = format!("Record: {e}"),
                }
            } else {
                controls.status = "Audio unavailable".into();
            }
        } else if (controls.input_editor_open()
            || (controls.editing && !controls.tools_open && !controls.choosing_range))
            && code == 9
            || (code == 11
                && (controls.at_project_save()
                    || old_sweep.is_some()
                    || controls.sound.routed_blend.is_some()))
        {
            match project_file::save(&controls) {
                Ok(()) => {
                    *checkpoint.borrow_mut() = project_file::snapshot(&controls);
                    controls.status = "Saved project".into();
                }
                Err(e) => {
                    eprintln!("Project save: {e}");
                    controls.status = "Save failed".into();
                }
            }
        } else {
            parameters.observe_gesture_clock(&mut controls);
            let was_importing = controls.at_import();
            let was_master_export = controls.at_master_export();
            let was_take_export = controls.at_take_export();
            let was_sound_import = controls.at_sound_import();
            let was_project_import = controls.at_project_import();
            controls.handle_button(code, repeated);
            let files = if controls.at_take_export() && !was_take_export {
                Some(project_transfer::finished_recordings("jsonl"))
            } else if controls.at_master_export() && !was_master_export {
                Some(project_transfer::finished_recordings("wav"))
            } else if controls.at_project_import() && !was_project_import {
                Some(project_transfer::local_bundles("project.json"))
            } else if controls.at_sound_import() && !was_sound_import {
                Some(project_transfer::local_bundles("sound.json"))
            } else if controls.at_import() && !was_importing {
                Some(crate::sample_import::local_wavs())
            } else {
                None
            };
            if let Some(files) = files {
                match files {
                    Ok(files) => {
                        controls.import_files = files;
                        controls.import_index = 0;
                    }
                    Err(e) => {
                        controls.import_files.clear();
                        controls.status = format!("Files: {e}");
                    }
                }
            }
        }
        if let Some(request) = controls.blend_request.take() {
            parameters.stage_blend(request);
        }
        if let Some(request) = controls.take_phrase_request() {
            parameters.stage_phrases(request);
        }
        if let Some(request) = controls.take_chain_request()
            && let Err(e) = parameters.stage_chain(request)
        {
            controls.stop_chain();
            controls.status = e.to_string();
        }
        if controls.queued_scene.is_some() && capture.is_none() {
            controls.queued_scene = None;
            controls.status = "Audio unavailable".into();
        }
        if previous_restart != controls.sound.restart
            && let Some(request) = controls.playback
            && request.0 == controls.sound.restart
        {
            let _ = parameters.resume.force_push(request);
        }
        if let Some(error) = parameters.publish(
            controls.audio_state(),
            controls.queued_scene,
            controls.scene_cursor(),
        ) {
            controls.status = error;
        }
        let sweep = controls.library.as_ref().and_then(|b| b.sweep());
        if sweep.map(|s| s.id) != old_sweep {
            let _ = parameters.sweep_request.force_push(sweep.copied());
        }
        if let Some(panel) = weak.upgrade() {
            display(&panel, &controls);
        }
    });
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
    use slint::{
        LogicalSize,
        platform::{Key, WindowEvent},
    };

    #[test]
    fn panel_renders_at_flipper_resolution_and_accepts_physical_keys() {
        slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
            renderer_name: Some("software".into()),
            ..Default::default()
        })))
        .unwrap();
        let panel = Panel::new().unwrap();
        let controls = Controls::default();
        let parameters = Arc::new(Parameters::new(controls.sound));
        if let Some(request) = controls.playback {
            let _ = parameters.resume.force_push(request);
        }
        let checkpoint = Rc::new(RefCell::new(project_file::snapshot(&controls)));
        let live = Rc::new(RefCell::new(controls));
        attach_panel(&clients::Session {
            panel: panel.as_weak(),
            controls: live.clone(),
            parameters: parameters.clone(),
            checkpoint,
            capture: None,
            take: Default::default(),
            musical_take: Default::default(),
            stats: None,
            receivers: Default::default(),
        })
        .unwrap();
        panel.window().set_size(LogicalSize::new(256.0, 144.0));
        panel.show().unwrap();

        panel.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::UpArrow.into(),
        });
        panel.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::DownArrow.into(),
        });
        assert_eq!(parameters.held_buttons(), 3);
        panel.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::UpArrow.into(),
        });
        assert_eq!(parameters.held_buttons(), 2);
        panel.invoke_button_input(1, true, true);
        panel.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::DownArrow.into(),
        });
        assert_eq!(parameters.held_buttons(), 2);
        panel.invoke_button_input(1, false, true);
        assert_eq!(parameters.held_buttons(), 0);
        panel
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        panel.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::UpArrow.into(),
        });
        assert_eq!(parameters.held_buttons(), 1);
        panel
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(false));
        assert_eq!(parameters.held_buttons(), 0);
        panel
            .window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        panel.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::DownArrow.into(),
        });
        panel.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::DownArrow.into(),
        });

        let press = |text: slint::SharedString| {
            panel
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            panel
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        };
        // FlipCTL can report a held action as several ordinary KeyPressed events.
        for expected in [false, true] {
            for _ in 0..4 {
                panel
                    .window()
                    .dispatch_event(WindowEvent::KeyPressed { text: "z".into() });
                assert_eq!(panel.get_playing(), expected);
            }
            panel
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text: "z".into() });
        }
        press(Key::RightArrow.into());
        assert_eq!(panel.get_state_label(), "Playing  ·  125 BPM");
        press("x".into());
        press("c".into());
        press("b".into());
        assert_eq!(panel.get_channel_label(), "2 / 4  Hats   Muted   Frozen");
        for _ in 0..6 {
            press(Key::DownArrow.into());
        }
        press(Key::RightArrow.into());
        assert_eq!(panel.get_field_value(), "Analog VCF");
        press("z".into());
        assert!(!panel.get_playing());

        // A longer bar number must move the header left while keeping BPM visible.
        let bpm_pixels = |position: &str| {
            panel.set_position_label(position.into());
            let pixels = panel.window().take_snapshot().unwrap();
            (8..20)
                .flat_map(|y| &pixels.as_slice()[y * 256 + 222..y * 256 + 248])
                .map(|pixel| pixel.r)
                .collect::<Vec<_>>()
        };
        let suffix = bpm_pixels("1.1");
        assert!(suffix.iter().any(|&p| p > 150));
        assert_eq!(suffix, bpm_pixels("123.1"));

        let pixels = panel.window().take_snapshot().unwrap();
        assert_eq!((pixels.width(), pixels.height()), (256, 144));
        assert!(pixels.as_slice().iter().all(|p| p.r == p.g && p.g == p.b));
        assert!(pixels.as_slice().iter().any(|p| p.r == 255));

        // Open the XY pad using only keys, then exercise the actual Slint pointer area.
        for _ in 0..33 {
            press(Key::DownArrow.into());
        }
        for _ in 0..6 {
            press(Key::LeftArrow.into());
        } // Off wraps through external inputs and generator outputs to Touch Y.
        press(Key::Return.into());
        assert!(panel.get_xy_pad());
        let left = slint::platform::PointerEventButton::Left;
        panel.window().dispatch_event(WindowEvent::PointerPressed {
            position: slint::LogicalPosition::new(8., 110.),
            button: left,
        });
        assert_eq!((panel.get_pad_x(), panel.get_pad_y()), (0, 0));
        panel.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(247., 47.),
        });
        panel.window().dispatch_event(WindowEvent::PointerReleased {
            position: slint::LogicalPosition::new(247., 47.),
            button: left,
        });
        assert_eq!((panel.get_pad_x(), panel.get_pad_y()), (100, 100));
        press("x".into());
        press(Key::DownArrow.into());
        assert_eq!((panel.get_pad_x(), panel.get_pad_y()), (50, 45));
        press(Key::Backspace.into());
        assert!(!panel.get_xy_pad());

        let mut c = live.borrow_mut();
        c.open_editor();
        c.sound.lengths[2] = 19;
        c.sound.generator_mask &= !(1 << 2);
        let notes = &mut c.sound.patterns[2].get_or_insert_default().0;
        notes.fill(0);
        notes[0] = 36;
        notes[16..19].copy_from_slice(&[60, 0, 72]);
        let original = c.sound;
        display(&panel, &c);
        drop(c);
        assert_eq!(panel.get_sequence_count(), "1/16 hits");
        let pos = slint::LogicalPosition::new(242., 85.);
        panel.window().dispatch_event(WindowEvent::PointerPressed {
            position: pos,
            button: left,
        });
        panel.window().dispatch_event(WindowEvent::PointerReleased {
            position: pos,
            button: left,
        });
        assert_eq!(panel.get_sequence_cursor(), 15);
        press(Key::RightArrow.into());
        assert_eq!(panel.get_sequence_start(), 16);
        assert_eq!(panel.get_sequence_count(), "2/3 hits");
        assert_eq!(
            (panel.get_sequence_low(), panel.get_sequence_high()),
            (36, 72)
        );
        assert_eq!(live.borrow().sound, original);
        press(Key::RightArrow.into());
        press(Key::UpArrow.into());
        assert_eq!(panel.get_sequence_count(), "3/3 hits");
        press("z".into());
        assert!(!panel.get_sequence_view());
    }
}
