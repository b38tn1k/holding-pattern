//! Linux audio adapter and nonblocking UI-to-audio snapshots.
use std::{
    array, io,
    sync::{
        Arc,
        atomic::{
            AtomicBool, AtomicI8, AtomicI16, AtomicU8, AtomicU32, AtomicU64, Ordering::SeqCst,
        },
    },
    time::Instant,
};

use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, StreamError,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use engine::{Engine, SAMPLE_RATE};
use music::{Performance, VOICES, modulation::Channel};

use crate::controls::QueuedScene;

type Clip = Vec<[f32; 2]>;

pub(crate) struct PhraseRequest {
    pub id: u64,
    pub phrases: Arc<music::scene_patterns::ScenePatterns>,
}

struct LivePhrases {
    request: PhraseRequest,
    switch: music::scene_patterns::PatternSwitch,
    switched: u8,
}

impl LivePhrases {
    fn restore_unseen(&self, ack: u8, state: &mut Performance) {
        for voice in 0..VOICES {
            if self.switched & !ack & (1 << voice) != 0 {
                self.request.phrases.apply_track(state, voice);
            }
        }
    }

    fn advance(&mut self, pulse: u64, state: &mut Performance) -> bool {
        let changed = self.switch.advance(&self.request.phrases, pulse, state);
        self.switched |= changed;
        changed != 0
    }
}

#[derive(Clone)]
pub(crate) struct BlendBank {
    pub target_mask: u8,
    pub id: u64,
    pub patterns: Arc<music::scene_patterns::PatternSlots>,
}
#[derive(Default, Clone, Copy)]
pub(crate) struct SceneCursor {
    pub cv_ack: u64,
    pub link_tempo_command: u64,
    pub chain_id: u64,
    pub chain_ack: u64,
    pub blend_id: u64,
    pub blend_ack: u64,
    pub at_target: bool,
}

pub(crate) struct ChainRequest {
    pub id: u64,
    pub plan: music::scene_chain::ChainPlan,
    pub seed: u64,
    pub patterns: Arc<music::scene_patterns::PatternSlots>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct PatternProgress {
    pub sequence: u64,
    pub changed: [u64; VOICES],
    pub slots: [usize; VOICES],
}

impl PatternProgress {
    fn switched(&mut self, mask: u8, slot: usize) {
        if mask == 0 {
            return;
        }
        self.sequence += 1;
        for i in 0..VOICES {
            if mask & (1 << i) != 0 {
                self.slots[i] = slot;
                self.changed[i] = self.sequence;
            }
        }
    }
    pub fn apply_since(
        &self,
        ack: u64,
        slots: &music::scene_patterns::PatternSlots,
        state: &mut Performance,
    ) {
        for i in 0..VOICES {
            if self.changed[i] > ack
                && let Some(scene) = &slots[self.slots[i]]
            {
                scene.apply_track(state, i);
            }
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct ChainUpdate {
    pub id: u64,
    pub mix: music::scene::MixerScene,
    pub step: usize,
    pub finished: bool,
    pub fade_percent: Option<u8>,
    pub patterns: PatternProgress,
}

struct LiveChain {
    id: u64,
    player: music::scene_chain::ChainPlayer,
    current: Option<music::scene::MixerScene>,
    patterns: Arc<music::scene_patterns::PatternSlots>,
    progress: PatternProgress,
}

pub struct Parameters {
    pub cv_input: crate::cv_playback::Exchange,
    link_tempo_command: AtomicU64,
    pub takes: Arc<crate::take_capture::Capture>,
    clock_route: std::sync::atomic::AtomicU16,
    gpio_outputs: AtomicU64,
    note_routes: [AtomicU64; 4],
    project_note_routes: AtomicBool,
    pub routed_scene_progress: AtomicU32,
    blend_slot: AtomicU8,
    blend_words: [[AtomicU64; music::scene::SCENE_WORDS]; 2],
    scene_position: AtomicU8,
    cv_routes: [[AtomicU64; 2]; 8],
    project_cv_routes: AtomicBool,
    pub resume: concurrent_queue::ConcurrentQueue<(u32, music::playback::PlaybackCheckpoint)>,
    playback: concurrent_queue::ConcurrentQueue<(u32, music::playback::PlaybackCheckpoint)>,
    phrase_request: concurrent_queue::ConcurrentQueue<PhraseRequest>,
    phrase_progress: concurrent_queue::ConcurrentQueue<(u64, u8)>,
    held_phrases: std::sync::Mutex<Vec<Arc<music::scene_patterns::ScenePatterns>>>,
    pub chain_request: concurrent_queue::ConcurrentQueue<ChainRequest>,
    pub chain_progress: concurrent_queue::ConcurrentQueue<ChainUpdate>,
    chain_id: AtomicU64,
    chain_ack: AtomicU64,
    blend_id: AtomicU64,
    blend_ack: AtomicU64,
    blend_target: AtomicBool,
    blend_request: concurrent_queue::ConcurrentQueue<BlendBank>,
    blend_progress: concurrent_queue::ConcurrentQueue<(u64, PatternProgress)>,
    held_patterns: std::sync::Mutex<Vec<Arc<music::scene_patterns::PatternSlots>>>,
    pub sweep_request: concurrent_queue::ConcurrentQueue<Option<music::morph::Sweep>>,
    pub sweep_progress: AtomicU64,
    samples: Arc<engine::SampleBank>,
    sample_envelopes: [AtomicU32; VOICES],
    morph_positions: [AtomicU8; VOICES],
    cv_values: [AtomicI8; VOICES],
    ratchet_shifts: [AtomicI8; VOICES],
    midi_channels: [AtomicU8; VOICES],
    midi_inputs: [AtomicU8; VOICES],
    pub pad: crate::play_pad::Bus,
    pub live_midi: Arc<crate::midi_input::NoteQueue>,
    choke_groups: [AtomicU8; VOICES],
    sample_slots: [AtomicU32; VOICES],
    preview_request: concurrent_queue::ConcurrentQueue<Clip>,
    preview_retired: concurrent_queue::ConcurrentQueue<Clip>,
    pub cycle_number: [AtomicU64; VOICES],
    pub completed_cycles: concurrent_queue::ConcurrentQueue<music::cycle_capture::InstrumentCycle>,
    scene_words: [AtomicU64; music::scene::SCENE_WORDS],
    scene_id: AtomicU64,
    scene_clock: AtomicU64,
    pub recalled: AtomicU64,
    pub fade_progress: concurrent_queue::ConcurrentQueue<(u64, u8, music::scene::MixerScene)>,
    expression: [[[AtomicU64; music::pattern::MAX_STEPS / 8];
        8 + music::pattern::LockTarget::ALL.len()]; VOICES],
    patterns: [[AtomicU64; music::pattern::MAX_STEPS / 8]; VOICES],
    rate: [std::sync::atomic::AtomicU8; VOICES],
    generator_role: [std::sync::atomic::AtomicU8; VOICES],
    chord_voice: [std::sync::atomic::AtomicU8; VOICES],
    register_tap: [std::sync::atomic::AtomicU8; VOICES],
    accent_depth: [std::sync::atomic::AtomicU8; VOICES],
    trigger_chance: [std::sync::atomic::AtomicU8; VOICES],
    pattern_source: [std::sync::atomic::AtomicU8; VOICES],
    drive: [std::sync::atomic::AtomicU8; VOICES],
    shaping: [AtomicU64; VOICES],
    pub overload: AtomicBool,
    pub meter_peaks: [AtomicU32; VOICES + 2],
    pub route_offsets: [[AtomicI16; 2]; VOICES],
    pub display_steps: [AtomicU8; VOICES],
    pub jam_step: AtomicU8,
    pub sounding_slots: AtomicU64,
    pub stopped_loops: AtomicU8,
    jam_requested: AtomicU8,
    jam_slots: AtomicU64,
    jam_axes: AtomicU64,
    jam_grids: AtomicU64,
    jam_restarts: AtomicU64,
    jam_lengths: AtomicU64,
    jam_counts: AtomicU64,
    jam_strokes: [[AtomicU64; 64]; VOICES],
    jam_motion: [[AtomicU64; 12]; VOICES],
    pub bar_beat: AtomicU64,
    pub gesture_tick: AtomicU64,
    pub free_gesture_tick: AtomicU64,
    gesture: [AtomicU64; 3],
    xy_points: [AtomicU64; 4],
    xy_playing: AtomicBool,
    touch_xy: std::sync::atomic::AtomicU16,
    button_inputs: AtomicU32,
    macro_targets: [AtomicU32; VOICES],
    macro_inputs: std::sync::atomic::AtomicU16,
    progression: AtomicU64,
    harmony: [AtomicU64; 1 + VOICES],
    routes: [[[AtomicU64; music::modulation::Route::WORDS]; 2]; VOICES],
    cv_mv: [std::sync::atomic::AtomicI16; 8],
    gate_levels: AtomicU8,
    effects: AtomicU64,
    seed: AtomicU64,
    restart: AtomicU64,
    revision: AtomicU64,
    rendered_revision: AtomicU64,
    words: [AtomicU64; 1 + VOICES * 2],
}

impl Parameters {
    pub fn new(state: Performance) -> Self {
        let parameters = Self {
            cv_input: Default::default(),
            link_tempo_command: 0.into(),
            takes: Default::default(),
            note_routes: Default::default(),
            project_note_routes: false.into(),
            routed_scene_progress: 0.into(),
            blend_slot: 0.into(),
            blend_words: array::from_fn(|_| array::from_fn(|_| 0.into())),
            scene_position: 0.into(),
            cv_routes: Default::default(),
            project_cv_routes: false.into(),
            clock_route: 0.into(),
            gpio_outputs: state.gpio_outputs.pack().into(),
            resume: concurrent_queue::ConcurrentQueue::bounded(1),
            playback: concurrent_queue::ConcurrentQueue::bounded(1),
            phrase_request: concurrent_queue::ConcurrentQueue::bounded(1),
            phrase_progress: concurrent_queue::ConcurrentQueue::bounded(1),
            held_phrases: Default::default(),
            chain_request: concurrent_queue::ConcurrentQueue::bounded(1),
            chain_progress: concurrent_queue::ConcurrentQueue::bounded(1),
            chain_id: 0.into(),
            chain_ack: 0.into(),
            blend_id: 0.into(),
            blend_ack: 0.into(),
            blend_target: false.into(),
            blend_request: concurrent_queue::ConcurrentQueue::bounded(1),
            blend_progress: concurrent_queue::ConcurrentQueue::bounded(1),
            held_patterns: Default::default(),
            sweep_request: concurrent_queue::ConcurrentQueue::bounded(1),
            sweep_progress: 0.into(),
            fade_progress: concurrent_queue::ConcurrentQueue::bounded(1),
            samples: Default::default(),
            sample_slots: Default::default(),
            morph_positions: Default::default(),
            cv_values: Default::default(),
            ratchet_shifts: Default::default(),
            midi_channels: Default::default(),
            midi_inputs: Default::default(),
            pad: Default::default(),
            live_midi: Default::default(),
            choke_groups: Default::default(),
            sample_envelopes: Default::default(),
            preview_request: concurrent_queue::ConcurrentQueue::bounded(1),
            preview_retired: concurrent_queue::ConcurrentQueue::bounded(2),
            cycle_number: Default::default(),
            completed_cycles: concurrent_queue::ConcurrentQueue::bounded(8 * VOICES),
            scene_words: array::from_fn(|_| 0.into()),
            scene_id: 0.into(),
            scene_clock: 0.into(),
            recalled: 0.into(),
            rate: array::from_fn(|_| 0.into()),
            generator_role: array::from_fn(|_| 0.into()),
            chord_voice: array::from_fn(|_| 0.into()),
            register_tap: array::from_fn(|_| 1.into()),
            accent_depth: array::from_fn(|_| 0.into()),
            trigger_chance: array::from_fn(|_| 100.into()),
            pattern_source: array::from_fn(|_| 0.into()),
            drive: array::from_fn(|_| 0.into()),
            shaping: array::from_fn(|_| AtomicU64::new(0)),
            expression: array::from_fn(|_| {
                array::from_fn(|_| array::from_fn(|_| AtomicU64::new(0)))
            }),
            patterns: array::from_fn(|_| array::from_fn(|_| AtomicU64::new(0))),
            overload: false.into(),
            meter_peaks: array::from_fn(|_| 0.into()),
            route_offsets: array::from_fn(|_| array::from_fn(|_| i16::MIN.into())),
            display_steps: array::from_fn(|_| u8::MAX.into()),
            jam_step: 0.into(),
            sounding_slots: 0.into(),
            stopped_loops: 0.into(),
            jam_requested: 0.into(),
            jam_slots: 0.into(),
            jam_axes: 0.into(),
            jam_grids: 0.into(),
            jam_restarts: 0.into(),
            jam_lengths: 0.into(),
            jam_counts: 0.into(),
            jam_strokes: array::from_fn(|_| array::from_fn(|_| 0.into())),
            jam_motion: array::from_fn(|_| array::from_fn(|_| 0.into())),
            bar_beat: AtomicU64::new(0),
            gesture_tick: 0.into(),
            free_gesture_tick: 0.into(),
            gesture: array::from_fn(|_| 0.into()),
            macro_inputs: 0.into(),
            macro_targets: Default::default(),
            button_inputs: 0.into(),
            xy_points: Default::default(),
            xy_playing: Default::default(),
            touch_xy: u16::from_le_bytes(state.touch_xy).into(),
            progression: AtomicU64::new(music::harmony::Progression::default().pack()),
            harmony: array::from_fn(|_| AtomicU64::new(0)),
            cv_mv: state.cv_millivolts.map(Into::into),
            gate_levels: state.gate_levels.into(),
            routes: Default::default(),
            effects: 0.into(),
            seed: AtomicU64::new(state.seed),
            restart: AtomicU64::new(0),
            revision: AtomicU64::new(0),
            rendered_revision: AtomicU64::new(0),
            words: array::from_fn(|_| AtomicU64::new(0)),
        };
        parameters.publish(state, None, Default::default());
        parameters
    }

    pub(crate) fn observe_phrases(&self, controls: &mut crate::controls::Controls) -> bool {
        let blend = self
            .blend_progress
            .pop()
            .is_ok_and(|(id, p)| controls.receive_blend_phrases(id, p));
        let recall = self
            .phrase_progress
            .pop()
            .is_ok_and(|(id, m)| controls.receive_phrases(id, m));
        if blend || recall {
            self.publish(
                controls.audio_state(),
                controls.queued_scene,
                controls.scene_cursor(),
            );
            return true;
        }
        false
    }

    pub(crate) fn stage_phrases(&self, request: PhraseRequest) {
        let mut held = self.held_phrases.lock().expect("UI recall phrases");
        held.retain(|p| Arc::strong_count(p) > 1 && !Arc::ptr_eq(p, &request.phrases));
        held.push(request.phrases.clone());
        let _ = self.phrase_request.force_push(request);
    }

    pub(crate) fn stage_blend(&self, request: BlendBank) {
        self.hold_bank(&request.patterns);
        let _ = self.blend_request.force_push(request);
    }

    pub(crate) fn stage_chain(&self, request: ChainRequest) -> crate::Result {
        crate::sample_import::prepare_slots(&self.samples, request.plan.sample_slots(), None)?;
        self.hold_bank(&request.patterns);
        let _ = self.chain_request.force_push(request);
        Ok(())
    }

    fn hold_bank(&self, bank: &Arc<music::scene_patterns::PatternSlots>) {
        // The UI holds a final reference to each published bank; replacing a
        // staged or active chain cannot free heap storage on the audio thread.
        let mut held = self.held_patterns.lock().expect("UI pattern bank");
        held.retain(|bank| Arc::strong_count(bank) > 1);
        held.push(bank.clone());
    }

    pub fn sample_bank(&self) -> Arc<engine::SampleBank> {
        self.samples.clone()
    }

    pub fn preview(&self, clip: Clip) {
        // Both discarded and retired buffers are released on the UI thread.
        while self.preview_retired.pop().is_ok() {}
        let _ = self.preview_request.force_push(clip);
    }

    fn update_preview(&self, current: &mut Clip, position: &mut usize) {
        if !self.preview_retired.is_full()
            && let Ok(next) = self.preview_request.pop()
        {
            let previous = std::mem::replace(current, next);
            // Only this callback produces retired clips.
            self.preview_retired.push(previous).expect("space checked");
            *position = 0;
        }
    }

    pub fn next_revision(&self) -> u64 {
        self.revision.load(SeqCst).wrapping_add(2)
    }

    pub fn has_rendered(&self, revision: u64) -> bool {
        self.rendered_revision.load(SeqCst).wrapping_sub(revision) < (1 << 63)
    }

    /// Called by the single UI writer.
    pub fn publish(
        &self,
        state: Performance,
        queued: Option<QueuedScene>,
        cursor: SceneCursor,
    ) -> Option<String> {
        let error = crate::sample_import::prepare(&self.samples, &state)
            .and_then(|_| {
                crate::sample_import::prepare_slots(
                    &self.samples,
                    queued.iter().flat_map(|q| q.scene.sample_slots()),
                    None,
                )
            })
            .err()
            .map(|e| e.to_string());
        self.revision.fetch_add(1, SeqCst);
        self.jam_requested.store(state.jam.stopped, SeqCst);
        self.jam_slots
            .store(u64::from_le_bytes(state.jam.slots), SeqCst);
        self.jam_grids
            .store(u64::from_le_bytes(state.jam.grids.map(|g| g as u8)), SeqCst);
        self.jam_restarts
            .store(u64::from_le_bytes(state.jam.restarts), SeqCst);
        self.jam_axes.store(
            u64::from_le_bytes(state.jam.motion.map(|m| {
                m.map_or(0, |m| {
                    (m.axis as u8 + 1) | (m.secondary.map_or(0, |s| s as u8 + 1) << 4)
                })
            })),
            SeqCst,
        );
        self.jam_lengths.store(
            u64::from_le_bytes(state.jam.motion.map(|m| m.map_or(0, |m| m.length))),
            SeqCst,
        );
        self.jam_counts.store(
            u64::from_le_bytes(state.jam.motion.map(|m| m.map_or(0, |m| m.strokes.count))),
            SeqCst,
        );
        for (words, m) in self.jam_strokes.iter().zip(&state.jam.motion) {
            if let Some(m) = m {
                for (w, pair) in words.iter().zip(m.strokes.edges().chunks(2)) {
                    w.store(
                        u64::from(pair[0]) | (u64::from(*pair.get(1).unwrap_or(&0)) << 32),
                        SeqCst,
                    );
                }
            }
        }
        for (words, motion) in self.jam_motion.iter().zip(&state.jam.motion) {
            if let Some(m) = motion {
                for (word, bytes) in words.iter().zip(m.points.as_flattened().chunks_exact(8)) {
                    word.store(u64::from_le_bytes(bytes.try_into().unwrap()), SeqCst);
                }
            }
        }
        self.scene_position.store(state.scene_position, SeqCst);
        self.blend_slot
            .store(state.routed_blend.map_or(0, |b| b.slot), SeqCst);
        if let Some(b) = state.routed_blend {
            for (dest, scene) in self.blend_words.iter().zip([b.start, b.target]) {
                for (word, value) in dest.iter().zip(scene.pack()) {
                    word.store(value, SeqCst);
                }
            }
        }
        self.gpio_outputs.store(state.gpio_outputs.pack(), SeqCst);
        self.clock_route.store(state.clock_route.pack(), SeqCst);
        self.project_note_routes
            .store(state.note_routes.is_some(), SeqCst);
        for (slot, word) in self
            .note_routes
            .iter()
            .zip(state.note_routes.unwrap_or_default().pack())
        {
            slot.store(word, SeqCst);
        }
        self.project_cv_routes
            .store(state.cv_routes.is_some(), SeqCst);
        for (slots, words) in self
            .cv_routes
            .iter()
            .zip(state.cv_routes.unwrap_or_default().pack())
        {
            for (slot, word) in slots.iter().zip(words) {
                slot.store(word, SeqCst);
            }
        }
        self.chain_id.store(cursor.chain_id, SeqCst);
        self.blend_id.store(cursor.blend_id, SeqCst);
        self.blend_ack.store(cursor.blend_ack, SeqCst);
        self.blend_target.store(cursor.at_target, SeqCst);
        self.cv_input.published.store(cursor.cv_ack, SeqCst);
        if cursor.link_tempo_command != 0 {
            self.link_tempo_command
                .store(cursor.link_tempo_command, SeqCst);
        }
        self.chain_ack.store(cursor.chain_ack, SeqCst);
        self.scene_id.store(queued.map_or(0, |q| q.id), SeqCst);
        if let Some(q) = queued {
            self.scene_clock.store(
                u64::from_le_bytes([
                    q.timing as u8,
                    q.voice as u8,
                    q.boundaries,
                    u8::from(q.phrase_ack.is_some()),
                    q.phrase_ack.unwrap_or(0),
                    u8::from(q.mix_ack),
                    0,
                    0,
                ]),
                SeqCst,
            );
            for (slot, word) in self.scene_words.iter().zip(q.scene.pack()) {
                slot.store(word, SeqCst);
            }
        }
        self.store_xy_loop(&state.xy_loop);
        self.set_touch_xy(state.touch_xy);
        for (word, mask) in self.macro_targets.iter().zip(state.macro_targets.words()) {
            word.store(mask, SeqCst);
        }
        self.macro_inputs
            .store(u16::from_le_bytes(state.macro_inputs), SeqCst);
        self.progression.store(state.progression.pack(), SeqCst);
        self.harmony[0].store(
            u64::from_le_bytes([
                state.key.root,
                state.key.scale as u8,
                state.key_boundary as u8,
                state.key.custom.bits().to_le_bytes()[0],
                state.key.custom.bits().to_le_bytes()[1],
                state.removed_voices,
                state.channel_count,
                state.generator_mask,
            ]),
            SeqCst,
        );
        self.effects.store(
            u64::from_le_bytes([
                state.delay_loop.feedback,
                state.delay_loop.crossfeed,
                state.delay_loop.low_pass,
                state.delay_loop.time as u8,
                state.delay_loop.free_time,
                state.chorus,
                state.saturation,
                state.control_rate as u8,
            ]),
            SeqCst,
        );
        for (slots, routes) in self.routes.iter().zip(state.routes) {
            for (words, route) in slots.iter().zip(routes) {
                for (word, value) in words.iter().zip(route.pack()) {
                    word.store(value, SeqCst);
                }
            }
        }
        for (word, points) in self
            .gesture
            .iter()
            .zip(state.gesture.points.chunks_exact(8))
        {
            word.store(u64::from_le_bytes(points.try_into().unwrap()), SeqCst);
        }
        self.gesture[2].store(
            u64::from(state.gesture.live.unwrap_or(255))
                | ((state.gesture.reverse as u64) << 8)
                | ((state.gesture.free as u64) << 9)
                | (u64::from(state.gesture.frozen_tick.unwrap_or(255)) << 16),
            SeqCst,
        );
        self.seed.store(state.seed, SeqCst);
        self.restart.store(state.restart.into(), SeqCst);
        let mut authored = 0u8;
        for (voice, pattern) in state.patterns.iter().enumerate() {
            if let Some(notes) = pattern {
                authored |= 1 << voice;
                for (slot, chunk) in self.patterns[voice].iter().zip(notes.0.chunks_exact(8)) {
                    slot.store(u64::from_le_bytes(chunk.try_into().unwrap()), SeqCst);
                }
            }
        }
        for (words, lanes) in self.expression.iter().zip(&state.expression) {
            let values = [
                &lanes.accents.0,
                &lanes.chance.0,
                &lanes.ratchets.0,
                &lanes.gates.0,
                &lanes.duration.0,
                &lanes.timing.0,
                &lanes.velocity.0,
                &lanes.glide_ms.0,
            ];
            for (slots, lane) in words
                .iter()
                .zip(values.into_iter().chain(lanes.locks.lanes()))
            {
                for (slot, chunk) in slots.iter().zip(lane.chunks_exact(8)) {
                    slot.store(u64::from_le_bytes(chunk.try_into().unwrap()), SeqCst);
                }
            }
        }
        self.words[0].store(
            u64::from_le_bytes([
                state.tempo,
                state.master,
                state.delay,
                state.reverb,
                u8::from(state.running),
                authored,
                state.swing,
                state.meter.beats << 2 | state.meter.unit as u8,
            ]),
            SeqCst,
        );
        for (i, ch) in state.channels.into_iter().enumerate() {
            self.words[1 + i * 2].store(
                u64::from_le_bytes([
                    ch.engine,
                    ch.gain,
                    ch.pan as u8,
                    ch.harmonics,
                    ch.timbre,
                    ch.morph,
                    ch.transpose as u8,
                    ch.rotation,
                ]),
                SeqCst,
            );
            self.harmony[i + 1].store(
                u64::from_le_bytes([
                    ch.key.root,
                    ch.key.scale as u8,
                    ch.pitch_mode as u8,
                    ch.key.custom.bits().to_le_bytes()[0],
                    ch.key.custom.bits().to_le_bytes()[1],
                    ch.octaves.low as u8,
                    ch.octaves.high as u8,
                    u8::from(ch.voice_leading),
                ]),
                SeqCst,
            );
            self.generator_role[i].store(ch.generator_role.map_or(0, |v| v + 1), SeqCst);
            self.rate[i].store(ch.rate as u8, SeqCst);
            self.chord_voice[i].store(ch.chord_voice as u8, SeqCst);
            self.register_tap[i].store(ch.register_tap, SeqCst);
            self.accent_depth[i].store(ch.accent_depth, SeqCst);
            self.trigger_chance[i].store(ch.trigger_chance, SeqCst);
            self.pattern_source[i].store(ch.pattern_source as u8, SeqCst);
            self.sample_envelopes[i].store(u32::from_le_bytes(ch.sample_envelope), SeqCst);
            self.morph_positions[i].store(ch.morph_position, SeqCst);
            self.cv_values[i].store(ch.cv_value, SeqCst);
            self.ratchet_shifts[i].store(ch.ratchet_shift, SeqCst);
            self.midi_inputs[i].store(ch.midi_input, SeqCst);
            self.midi_channels[i].store(ch.midi_channel, SeqCst);
            self.choke_groups[i].store(ch.choke_group, SeqCst);
            self.sample_slots[i].store(
                u32::from_le_bytes([
                    ch.sample_slot,
                    ch.sample_region.start,
                    ch.sample_region.end,
                    ch.sample_region.mode as u8,
                ]),
                SeqCst,
            );
            self.drive[i].store(ch.drive, SeqCst);
            let shape = ch.shaping;
            self.shaping[i].store(
                u64::from_le_bytes([
                    shape.decay,
                    shape.lpg,
                    shape.fm as u8,
                    shape.aux,
                    ch.delay_send,
                    ch.reverb_send,
                    state.lengths[i],
                    state.offsets[i],
                ]),
                SeqCst,
            );
            let flags = ((ch.voice_steal as u64) << 60)
                | (u64::from(ch.retrigger_pitch) << 62)
                | (u64::from(ch.filters[0]) << 44)
                | (u64::from(ch.filters[1]) << 52)
                | (u64::from(ch.euclidean_hits.map_or(0, |n| n + 1)) << 36)
                | (u64::from(ch.mutations) << 4)
                | (u64::from(ch.solo) << 3)
                | (u64::from(ch.dual_voice) << 2)
                | u64::from(ch.mute)
                | (u64::from(ch.freeze) << 1);
            self.words[2 + i * 2].store(flags, SeqCst);
        }
        self.revision.fetch_add(1, SeqCst);
        error
    }

    fn store_xy_loop(&self, path: &music::gesture::XyLoop) {
        for (word, chunk) in self
            .xy_points
            .iter()
            .zip(path.points.as_flattened().chunks_exact(8))
        {
            word.store(u64::from_le_bytes(chunk.try_into().unwrap()), SeqCst);
        }
        self.xy_playing.store(path.playing, SeqCst);
    }

    pub(crate) fn observe_gesture_clock(&self, controls: &mut crate::controls::Controls) {
        let clock = if controls.sound.gesture.free {
            &self.free_gesture_tick
        } else {
            &self.gesture_tick
        };
        controls.gesture_tick = clock.load(std::sync::atomic::Ordering::Relaxed);
    }

    pub(crate) fn observe_playback(&self, controls: &mut crate::controls::Controls) {
        if let Ok((restart, saved)) = self.playback.pop()
            && restart == controls.sound.restart
            && saved.generators.seed() == controls.sound.seed
        {
            controls.playback = Some((restart, saved));
        }
    }

    pub fn publish_xy_edit(&self, state: &Performance) {
        self.revision.fetch_add(1, SeqCst);
        self.set_touch_xy(state.touch_xy);
        self.store_xy_loop(&state.xy_loop);
        self.revision.fetch_add(1, SeqCst);
    }

    pub fn set_input_level(&self, port: usize, level: music::control_input::InputValue) {
        use music::control_input::InputValue;
        match level {
            InputValue::Millivolts(mv) => self.cv_mv[port].store(mv, SeqCst),
            InputValue::Gate(high) => {
                let bit = 1u8 << port;
                if high {
                    self.gate_levels.fetch_or(bit, SeqCst);
                } else {
                    self.gate_levels.fetch_and(!bit, SeqCst);
                }
            }
        }
    }

    pub fn set_touch_xy(&self, position: [u8; 2]) {
        self.touch_xy.store(u16::from_le_bytes(position), SeqCst);
    }

    /// Update one input source and report whether that source already held the button.
    pub fn button_input(&self, code: i32, down: bool, pointer: bool) -> bool {
        if !(0..12).contains(&code) || code == 10 {
            return false;
        }
        let mask = 1u32 << (code + if pointer { 16 } else { 0 });
        let previous = if down {
            self.button_inputs.fetch_or(mask, SeqCst)
        } else {
            self.button_inputs.fetch_and(!mask, SeqCst)
        };
        previous & mask != 0
    }

    pub fn release_buttons(&self) {
        self.button_inputs.store(0, SeqCst);
    }

    pub(crate) fn held_buttons(&self) -> u16 {
        let held = self.button_inputs.load(SeqCst);
        (held | held >> 16) as u16
    }

    /// During a concurrent write, the callback keeps its previous complete state.
    fn read(
        &self,
        revision: &mut u64,
        state: &mut Performance,
        pending: &mut Option<QueuedScene>,
        cursor: &mut SceneCursor,
        launches: &mut crate::play_pad::Launches,
    ) {
        state.held_buttons = self.held_buttons();
        state.cv_millivolts = array::from_fn(|i| self.cv_mv[i].load(SeqCst));
        state.gate_levels = self.gate_levels.load(SeqCst);
        let start = self.revision.load(SeqCst);
        if start & 1 != 0 {
            return;
        }
        let touch_xy = self.touch_xy.load(SeqCst).to_le_bytes();
        if start == *revision {
            if start == self.revision.load(SeqCst) {
                state.touch_xy = touch_xy;
            }
            return;
        }
        let [
            tempo,
            master,
            delay,
            reverb,
            running,
            authored,
            swing,
            packed_meter,
        ] = self.words[0].load(SeqCst).to_le_bytes();
        use music::harmony::{Boundary, Key, PitchMode, Scale};
        let [
            root,
            scale,
            boundary,
            low,
            high,
            removed_voices,
            channel_count,
            generator_mask,
        ] = self.harmony[0].load(SeqCst).to_le_bytes();
        let macro_targets = music::scene_macros::MacroTargets::try_from(array::from_fn(|i| {
            self.macro_targets[i].load(SeqCst)
        }))
        .expect("validated macro destinations");
        let macro_inputs = self.macro_inputs.load(SeqCst).to_le_bytes();
        let progression = music::harmony::Progression::unpack(self.progression.load(SeqCst));
        let mut lengths = [0; VOICES];
        let mut offsets = [0; VOICES];
        let channels = array::from_fn(|i| {
            let [
                engine,
                gain,
                pan,
                harmonics,
                timbre,
                morph,
                transpose,
                rotation,
            ] = self.words[1 + i * 2].load(SeqCst).to_le_bytes();
            let flags = self.words[2 + i * 2].load(SeqCst);
            let [decay, lpg, fm, aux, delay_send, reverb_send, length, offset] =
                self.shaping[i].load(SeqCst).to_le_bytes();
            lengths[i] = length;
            offsets[i] = offset;
            let [
                root,
                scale,
                mode,
                low,
                high,
                octave_low,
                octave_high,
                leading,
            ] = self.harmony[i + 1].load(SeqCst).to_le_bytes();
            let [sample_slot, start, end, playback] =
                self.sample_slots[i].load(SeqCst).to_le_bytes();
            Channel {
                chord_voice: music::harmony::ChordVoice::ALL
                    [self.chord_voice[i].load(SeqCst) as usize],
                register_tap: self.register_tap[i].load(SeqCst),
                accent_depth: self.accent_depth[i].load(SeqCst),
                trigger_chance: self.trigger_chance[i].load(SeqCst),
                generator_role: self.generator_role[i].load(SeqCst).checked_sub(1),
                pattern_source: music::pattern::PatternSource::ALL
                    [self.pattern_source[i].load(SeqCst) as usize],
                rate: music::sequencing::TrackRate::ALL[self.rate[i].load(SeqCst) as usize],
                sample_slot,
                sample_envelope: self.sample_envelopes[i].load(SeqCst).to_le_bytes(),
                morph_position: self.morph_positions[i].load(SeqCst),
                cv_value: self.cv_values[i].load(SeqCst),
                ratchet_shift: self.ratchet_shifts[i].load(SeqCst),
                midi_input: self.midi_inputs[i].load(SeqCst),
                midi_channel: self.midi_channels[i].load(SeqCst),
                choke_group: self.choke_groups[i].load(SeqCst),
                sample_region: music::modulation::SampleRegion {
                    start,
                    end,
                    mode: music::modulation::PlaybackMode::ALL[playback as usize],
                },
                drive: self.drive[i].load(SeqCst),
                filters: [(flags >> 44) as u8, (flags >> 52) as u8],
                euclidean_hits: ((flags >> 36) as u8).checked_sub(1),
                octaves: music::harmony::OctaveRange {
                    low: octave_low as i8,
                    high: octave_high as i8,
                },
                voice_leading: leading != 0,
                key: Key {
                    root,
                    scale: Scale::ALL[scale as usize],
                    custom: music::harmony::PitchClasses::try_from(u16::from_le_bytes([low, high]))
                        .unwrap_or_default(),
                },
                pitch_mode: PitchMode::ALL[mode as usize],
                delay_send,
                reverb_send,
                shaping: music::preset::Shaping {
                    decay,
                    lpg,
                    fm: fm as i8,
                    aux,
                },
                engine,
                gain,
                pan: pan as i8,
                harmonics,
                timbre,
                morph,
                transpose: transpose as i8,
                rotation,
                mute: flags & 1 != 0,
                freeze: flags & 2 != 0,
                mutations: (flags >> 4) as u32,
                solo: flags & 8 != 0,
                dual_voice: flags & 4 != 0,
                voice_steal: music::modulation::VoiceSteal::ALL[((flags >> 60) & 3) as usize],
                retrigger_pitch: flags & (1 << 62) != 0,
            }
        });
        let patterns = array::from_fn(|voice| {
            (authored & (1 << voice) != 0).then(|| {
                let mut notes = music::pattern::Pattern::default();
                for (chunk, slot) in notes.0.chunks_exact_mut(8).zip(&self.patterns[voice]) {
                    chunk.copy_from_slice(&slot.load(SeqCst).to_le_bytes());
                }
                notes
            })
        });
        let expression = array::from_fn(|voice| {
            let mut lanes = music::pattern::StepExpression::default();
            let values = [
                &mut lanes.accents.0,
                &mut lanes.chance.0,
                &mut lanes.ratchets.0,
                &mut lanes.gates.0,
                &mut lanes.duration.0,
                &mut lanes.timing.0,
                &mut lanes.velocity.0,
                &mut lanes.glide_ms.0,
            ];
            for (slots, lane) in self.expression[voice]
                .iter()
                .zip(values.into_iter().chain(lanes.locks.lanes_mut()))
            {
                for (chunk, slot) in lane.chunks_exact_mut(8).zip(slots) {
                    chunk.copy_from_slice(&slot.load(SeqCst).to_le_bytes());
                }
            }
            lanes
        });
        let [
            feedback,
            crossfeed,
            low_pass,
            time,
            free_time,
            chorus,
            saturation,
            control_rate,
        ] = self.effects.load(SeqCst).to_le_bytes();
        let routes = array::from_fn(|i| {
            array::from_fn(|j| {
                music::modulation::Route::unpack(array::from_fn(|k| {
                    self.routes[i][j][k].load(SeqCst)
                }))
            })
        });
        let mut xy_loop = music::gesture::XyLoop {
            playing: self.xy_playing.load(SeqCst),
            ..Default::default()
        };
        for (chunk, word) in xy_loop
            .points
            .as_flattened_mut()
            .chunks_exact_mut(8)
            .zip(&self.xy_points)
        {
            chunk.copy_from_slice(&word.load(SeqCst).to_le_bytes());
        }
        let mut gesture = music::gesture::Gesture::default();
        for (points, word) in gesture.points.chunks_exact_mut(8).zip(&self.gesture) {
            points.copy_from_slice(&word.load(SeqCst).to_le_bytes());
        }
        let flags = self.gesture[2].load(SeqCst);
        gesture.reverse = flags & 256 != 0;
        gesture.free = flags & 512 != 0;
        let frozen_tick = (flags >> 16) as u8;
        gesture.frozen_tick = (frozen_tick < 128).then_some(frozen_tick);
        gesture.live = (flags as u8 != 255).then_some(flags as u8);
        let lengths_motion = self.jam_lengths.load(SeqCst).to_le_bytes();
        let counts = self.jam_counts.load(SeqCst).to_le_bytes();
        let axes = self.jam_axes.load(SeqCst).to_le_bytes();
        let jam = music::jam::Playback {
            stopped: self.jam_requested.load(SeqCst),
            grids: self
                .jam_grids
                .load(SeqCst)
                .to_le_bytes()
                .map(|i| music::jam::LaunchGrid::ALL[i as usize]),
            restarts: self.jam_restarts.load(SeqCst).to_le_bytes(),
            slots: self.jam_slots.load(SeqCst).to_le_bytes(),
            motion: array::from_fn(|v| {
                let i = (axes[v] & 15).checked_sub(1)?;
                let mut m = music::jam::Motion {
                    axis: music::jam::Axis::ALL[usize::from(i)],
                    secondary: (axes[v] >> 4)
                        .checked_sub(1)
                        .map(|j| music::jam::Axis::ALL[usize::from(j)]),
                    length: lengths_motion[v],
                    ..Default::default()
                };
                for (bytes, word) in m
                    .points
                    .as_flattened_mut()
                    .chunks_exact_mut(8)
                    .zip(&self.jam_motion[v])
                {
                    bytes.copy_from_slice(&word.load(SeqCst).to_le_bytes());
                }
                m.strokes.count = counts[v];
                for (w, pair) in self.jam_strokes[v]
                    .iter()
                    .zip(m.strokes.words.as_flattened_mut()[..usize::from(counts[v])].chunks_mut(2))
                {
                    let x = w.load(SeqCst);
                    pair[0] = x as u32;
                    if pair.len() == 2 {
                        pair[1] = (x >> 32) as u32;
                    }
                }
                Some(m)
            }),
        };
        let seed = self.seed.load(SeqCst);
        let restart = self.restart.load(SeqCst) as u32;
        let scene_position = self.scene_position.load(SeqCst);
        let blend_slot = self.blend_slot.load(SeqCst);
        let blend_words = (blend_slot != 0).then(|| {
            array::from_fn::<_, 2, _>(|i| array::from_fn(|j| self.blend_words[i][j].load(SeqCst)))
        });
        let gpio_outputs = music::gpio::Outputs::unpack(self.gpio_outputs.load(SeqCst));
        let clock_route = music::note_routing::ClockRoute::unpack(self.clock_route.load(SeqCst));
        let note_words = self
            .project_note_routes
            .load(SeqCst)
            .then(|| array::from_fn(|i| self.note_routes[i].load(SeqCst)));
        let cv_words = self
            .project_cv_routes
            .load(SeqCst)
            .then(|| array::from_fn(|i| array::from_fn(|j| self.cv_routes[i][j].load(SeqCst))));
        let new_cursor = SceneCursor {
            link_tempo_command: self.link_tempo_command.load(SeqCst),
            cv_ack: self.cv_input.published.load(SeqCst),
            chain_id: self.chain_id.load(SeqCst),
            chain_ack: self.chain_ack.load(SeqCst),
            blend_id: self.blend_id.load(SeqCst),
            blend_ack: self.blend_ack.load(SeqCst),
            at_target: self.blend_target.load(SeqCst),
        };
        let id = self.scene_id.load(SeqCst);
        let [timing, voice, boundaries, phrases, ack, mix_ack, ..] =
            self.scene_clock.load(SeqCst).to_le_bytes();
        let queued = (id != 0).then(|| QueuedScene {
            id,
            timing: music::scene::RecallTime::ALL[timing as usize],
            voice: usize::from(voice),
            boundaries,
            phrase_ack: (phrases != 0).then_some(ack),
            mix_ack: mix_ack != 0,
            scene: music::scene::MixerScene::unpack(std::array::from_fn(|i| {
                self.scene_words[i].load(SeqCst)
            })),
        });
        if start == self.revision.load(SeqCst) {
            *cursor = new_cursor;
            *pending = queued;
            let mut next = Performance {
                jam,
                scene_position,
                routed_blend: blend_words.map(|[a, b]| music::scene::RoutedBlend {
                    start: music::scene::MixerScene::unpack(a),
                    target: music::scene::MixerScene::unpack(b),
                    slot: blend_slot,
                }),
                clock_route,
                gpio_outputs,
                cv_routes: cv_words.map(music::cv_routing::Routes::unpack),
                note_routes: note_words.map(music::note_routing::Routes::unpack),
                channel_count,
                gesture,
                routes,
                control_rate: music::modulation::ControlRate::ALL[control_rate as usize],
                seed,
                key: Key {
                    root,
                    scale: Scale::ALL[scale as usize],
                    custom: music::harmony::PitchClasses::try_from(u16::from_le_bytes([low, high]))
                        .unwrap_or_default(),
                },
                held_buttons: state.held_buttons,
                cv_millivolts: state.cv_millivolts,
                gate_levels: state.gate_levels,
                touch_xy,
                xy_loop,
                macro_inputs,
                macro_targets,
                progression,
                key_boundary: Boundary::ALL[boundary as usize],
                restart,
                expression,
                lengths,
                offsets,
                swing,
                meter: music::sequencing::Meter {
                    beats: packed_meter >> 2,
                    unit: music::sequencing::BeatUnit::ALL[(packed_meter & 3) as usize],
                },
                delay_loop: music::modulation::DelayLoop {
                    feedback,
                    crossfeed,
                    low_pass,
                    time: music::modulation::DelayTime::ALL[time as usize],
                    free_time,
                },
                chorus,
                saturation,
                tempo,
                master,
                delay,
                reverb,
                running: running != 0,
                patterns,
                removed_voices,
                generator_mask,
                channels,
            };
            let reset = *revision == 0 || state.restart != next.restart;
            launches.receive(state, &mut next, reset);
            *state = next;
            *revision = start;
        }
    }
}

/// Machine-local output preference. Loaded when a new CPAL stream opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OutputBuffer {
    #[default]
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "128")]
    Small,
    #[serde(rename = "256")]
    Medium,
}

impl OutputBuffer {
    pub fn frames(self) -> Option<u32> {
        match self {
            Self::Default => None,
            Self::Small => Some(128),
            Self::Medium => Some(256),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Small => "128",
            Self::Medium => "256",
        }
    }
    pub fn adjusted(self, delta: i16) -> Self {
        let choices = [Self::Default, Self::Small, Self::Medium];
        choices[(self as i16 + delta).rem_euclid(choices.len() as i16) as usize]
    }
    pub fn load() -> io::Result<Self> {
        let path = crate::storage::data_dir()?.join("output-buffer.json");
        match std::fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::Default),
            Err(e) => Err(e),
        }
    }
    pub fn save(self) -> io::Result<()> {
        crate::storage::write_json(
            &crate::storage::data_dir()?.join("output-buffer.json"),
            &self,
        )
    }
}

#[derive(Default)]
pub struct Stats {
    requested: OutputBuffer,
    min_frames: AtomicU64,
    max_frames: AtomicU64,
    peak: [std::sync::atomic::AtomicU32; 2],
    calls: AtomicU64,
    frames: AtomicU64,
    total_ns: AtomicU64,
    max_ns: AtomicU64,
    late: AtomicU64,
    underruns: AtomicU64,
    errors: AtomicU64,
    engine_activity: AtomicU32,
    outputs: crate::output::Diagnostics,
    clock_input: Arc<crate::clock_input::Diagnostics>,
}

#[derive(serde::Serialize)]
pub struct StreamReport {
    output_providers: Vec<crate::output::ProviderReport>,
    clock_output: crate::clock_output::Report,
    gpio_output: crate::clock_output::Report,
    clock_input: crate::clock_input::Report,
    cv_output: crate::cv_output::Report,
    note_output: crate::note_output::Report,
    midi_output: crate::midi_output::Report,
    plaits_voices: u8,
    sample_voices: u8,
    active_routes: u8,
    rate_hz: u32,
    requested_frames: OutputBuffer,
    observed_frames: [u64; 2],
    peak: [f32; 2],
    callbacks: u64,
    frames: u64,
    mean_us: f64,
    max_us: f64,
    render_budget_pct: f64,
    over_budget: u64,
    underruns: u64,
    errors: u64,
}

impl StreamReport {
    pub fn panel_diagnostics(&self) -> [String; 3] {
        if self.callbacks == 0 {
            return ["Waiting".into(), "—".into(), "—".into()];
        }
        let [min, max] = self.observed_frames;
        let buffer = if min == max {
            format!("{min} frames")
        } else {
            format!("{min}–{max} frames")
        };
        [
            buffer,
            format!(
                "{:.2} / {:.2} ms",
                self.mean_us / 1000.,
                self.max_us / 1000.
            ),
            format!("{} / {}", self.underruns, self.over_budget),
        ]
    }
}

impl Stats {
    pub fn link_tempo(&self) -> Option<u8> {
        self.clock_input
            .link_tempo()
            .map(|v| v.round().clamp(50., 200.) as u8)
    }

    pub fn external_tempo(&self) -> Option<u8> {
        self.clock_input.external_tempo()
    }

    pub fn report(&self) -> StreamReport {
        let calls = self.calls.load(SeqCst);
        let frames = self.frames.load(SeqCst);
        let ns = self.total_ns.load(SeqCst);
        let min = if calls == 0 {
            0
        } else {
            self.min_frames.load(SeqCst)
        };
        let [plaits_voices, sample_voices, active_routes, _] = self
            .engine_activity
            .load(std::sync::atomic::Ordering::Relaxed)
            .to_le_bytes();
        StreamReport {
            output_providers: self.outputs.providers.get().cloned().unwrap_or_default(),
            clock_output: self.outputs.clock.report(),
            gpio_output: self.outputs.gpio.report(),
            clock_input: self.clock_input.report(),
            cv_output: self.outputs.cv.report(),
            note_output: self.outputs.notes.report(),
            midi_output: self.outputs.midi.report(),
            plaits_voices,
            sample_voices,
            active_routes,
            rate_hz: SAMPLE_RATE,
            requested_frames: self.requested,
            observed_frames: [min, self.max_frames.load(SeqCst)],
            peak: self.peak.each_ref().map(|v| f32::from_bits(v.load(SeqCst))),
            callbacks: calls,
            frames,
            mean_us: ns as f64 / calls.max(1) as f64 / 1000.0,
            max_us: self.max_ns.load(SeqCst) as f64 / 1000.0,
            render_budget_pct: ns as f64 * f64::from(SAMPLE_RATE) / frames.max(1) as f64 / 1e7,
            over_budget: self.late.load(SeqCst),
            underruns: self.underruns.load(SeqCst),
            errors: self.errors.load(SeqCst),
        }
    }

    pub fn summary(&self) -> String {
        let r = self.report();
        let [min_frames, max_frames] = r.observed_frames;
        let [left, right] = r.peak;
        format!(
            "requested_frames={} observed_frames={min_frames}..{max_frames} peak_l={left:.4} peak_r={right:.4} callbacks={} frames={} mean_us={:.1} max_us={:.1} render_budget_pct={:.2} over_budget={} underruns={} errors={}",
            r.requested_frames.label(),
            r.callbacks,
            r.frames,
            r.mean_us,
            r.max_us,
            r.render_budget_pct,
            r.over_budget,
            r.underruns,
            r.errors
        )
    }

    pub fn callbacks(&self) -> u64 {
        self.calls.load(SeqCst)
    }
}

/// Field order closes the producer stream before joining its output workers.
pub struct Playback {
    _stream: Stream,
    _workers: crate::output::Workers,
}

pub fn start(
    seed: u64,
    parameters: Arc<Parameters>,
    capture: Arc<crate::recording::Capture>,
    buffer: OutputBuffer,
) -> Result<(Playback, Arc<Stats>), Box<dyn std::error::Error>> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| io::Error::other("no default audio output"))?;
    let config = device
        .supported_output_configs()?
        .filter(|c| {
            c.channels() == 2
                && c.min_sample_rate() <= SAMPLE_RATE
                && c.max_sample_rate() >= SAMPLE_RATE
                && match (buffer.frames(), c.buffer_size()) {
                    (Some(n), cpal::SupportedBufferSize::Range { min, max }) => {
                        (*min..=*max).contains(&n)
                    }
                    _ => true,
                }
        })
        .filter(|c| {
            matches!(
                c.sample_format(),
                SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32 | SampleFormat::U16
            )
        })
        .min_by_key(|c| match c.sample_format() {
            SampleFormat::F32 => 0,
            SampleFormat::I16 => 1,
            _ => 2,
        })
        .ok_or_else(|| {
            io::Error::other(
                "default device has no compatible 48 kHz stereo format and buffer size",
            )
        })?
        .with_sample_rate(SAMPLE_RATE);
    let stats = Arc::new(Stats {
        requested: buffer,
        min_frames: u64::MAX.into(),
        ..Stats::default()
    });
    let format = config.sample_format();
    let mut config = config.config();
    if let Some(frames) = buffer.frames() {
        config.buffer_size = cpal::BufferSize::Fixed(frames);
    }
    let (outputs, workers) = crate::output::open(crate::output::OUTPUT_PROVIDERS, &stats.outputs);
    let stream = match format {
        SampleFormat::F32 => build::<f32>(
            &device,
            &config,
            seed,
            parameters,
            stats.clone(),
            capture,
            outputs,
        )?,
        SampleFormat::I16 => build::<i16>(
            &device,
            &config,
            seed,
            parameters,
            stats.clone(),
            capture,
            outputs,
        )?,
        SampleFormat::I32 => build::<i32>(
            &device,
            &config,
            seed,
            parameters,
            stats.clone(),
            capture,
            outputs,
        )?,
        SampleFormat::U16 => build::<u16>(
            &device,
            &config,
            seed,
            parameters,
            stats.clone(),
            capture,
            outputs,
        )?,
        _ => unreachable!(),
    };
    stream.play()?;
    Ok((
        Playback {
            _stream: stream,
            _workers: workers,
        },
        stats,
    ))
}

fn advance_fade(
    fade: &mut Option<music::scene::SceneFade>,
    request: QueuedScene,
    pulse: u64,
    state: &mut Performance,
    parameters: &Parameters,
) -> bool {
    let starting = fade.is_none();
    if starting && !request.timing.due_pulse(state, request.voice, pulse) {
        return false;
    }
    let active = fade.get_or_insert_with(|| {
        music::scene::SceneFade::start_for_scene(
            request.id,
            pulse,
            request.boundaries,
            &request.scene,
            state,
        )
    });
    if active.advance(pulse, &request.scene, state) || starting {
        let _ = parameters
            .fade_progress
            .force_push((request.id, active.percent, active.current()));
    }
    active.percent == 100
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    seed: u64,
    parameters: Arc<Parameters>,
    stats: Arc<Stats>,
    capture: Arc<crate::recording::Capture>,
    mut outputs: crate::output::Outputs,
) -> Result<Stream, cpal::BuildStreamError> {
    let mut clock_input = crate::clock_input::Source::configured(
        stats.clock_input.clone(),
        parameters.words[0].load(SeqCst) as u8,
    )
    .unwrap_or_else(|e| {
        let _ = stats.clock_input.setup_error.set(e.to_string());
        eprintln!("External clock input: {e}");
        None
    });
    let mut take_producer = crate::take_capture::Producer::default();
    let mut take_resume = false;
    let mut note_generation = 0;
    let mut launches = crate::play_pad::Launches::default();
    let mut pad_player = crate::play_pad::Player::default();
    let mut frame_number = 0u64;
    let mut cv_playback = crate::cv_playback::Playback::default();
    let mut engine = Engine::with_samples(seed, parameters.samples.clone());
    let mut state = Performance {
        seed,
        ..Performance::default()
    };
    let mut revision = 0;
    let mut queued = None;
    let mut applied = 0;
    let mut fade: Option<music::scene::SceneFade> = None;
    let mut cursor = SceneCursor::default();
    let mut blend_bank = None;
    let mut blend_switch = music::scene_patterns::PhraseBlend::default();
    let mut blend_progress = PatternProgress::default();
    let mut staged_chain = None;
    let mut phrases: Option<LivePhrases> = None;
    let mut resume = None;
    let mut chain: Option<LiveChain> = None;
    let mut countdown = music::scene::RecallCountdown::default();
    let errors = stats.clone();
    let mut preview = Clip::new();
    let mut preview_position = 0;
    device.build_output_stream(
        config,
        move |output: &mut [T], info| {
            let start = Instant::now();
            let first_frame = frame_number;
            let timestamp = info.timestamp();
            let playback = start
                + timestamp
                    .playback
                    .duration_since(&timestamp.callback)
                    .unwrap_or_default();
            if let Some(input) = &mut clock_input {
                input.begin_buffer(playback.duration_since(start));
            }
            parameters.update_preview(&mut preview, &mut preview_position);
            let old_revision = revision;
            parameters.read(
                &mut revision,
                &mut state,
                &mut queued,
                &mut cursor,
                &mut launches,
            );
            if revision != old_revision {
                cv_playback.snapshot(&parameters.cv_input, &mut state, cursor.cv_ack);
            }
            if let Ok(request) = parameters.phrase_request.pop() {
                phrases = Some(LivePhrases {
                    request,
                    switch: music::scene_patterns::PatternSwitch::begin(),
                    switched: 0,
                });
            }
            let SceneCursor {
                chain_id,
                chain_ack,
                ..
            } = cursor;
            if let Ok(bank) = parameters.blend_request.pop() {
                blend_switch = music::scene_patterns::PhraseBlend::resume(bank.target_mask);
                blend_bank = Some(bank);
                blend_progress = Default::default();
            }
            let blend = blend_bank
                .as_ref()
                .filter(|bank| bank.id == cursor.blend_id);
            if old_revision != revision
                && let Some(bank) = blend
            {
                blend_progress.apply_since(cursor.blend_ack, &bank.patterns, &mut state);
            }
            if let Ok(request) = parameters.chain_request.pop() {
                staged_chain = Some(request);
            }
            if staged_chain.as_ref().is_some_and(|r| r.id == chain_id) {
                let request = staged_chain.take().unwrap();
                chain = Some(LiveChain {
                    id: request.id,
                    player: music::scene_chain::ChainPlayer::new(request.plan, request.seed),
                    patterns: request.patterns,
                    progress: Default::default(),
                    current: None,
                });
            }
            if let Some(active) = &chain {
                if active.id != chain_id {
                    chain = None;
                } else if old_revision != revision
                    && let Some(mix) = active.current
                {
                    mix.recall(&mut state);
                    active
                        .progress
                        .apply_since(chain_ack, &active.patterns, &mut state);
                }
            }
            if let Some(active) = &fade {
                if queued.is_none_or(|q| q.id != active.id) || state.restart != active.restart {
                    fade = None;
                } else if old_revision != revision {
                    active.current().recall(&mut state);
                }
            }
            // The UI may publish other edits before it observes the boundary.
            if let Some(q) = queued
                && q.id == applied
            {
                if old_revision != revision && !q.mix_ack {
                    q.scene.recall(&mut state);
                }
                if let Some(ack) = q.phrase_ack {
                    if old_revision != revision
                        && let Some(p) = &phrases
                        && p.request.id == q.id
                    {
                        p.restore_unseen(ack, &mut state);
                    }
                } else {
                    queued = None;
                }
            }
            engine.set_seed(state.seed);
            if let Ok(request) = parameters.resume.pop() {
                resume = Some(request);
            }
            if let Some((restart, saved)) = &resume
                && *restart == state.restart
            {
                if saved.generators.seed() == state.seed {
                    take_resume = engine.resume_playback(saved, *restart).is_ok();
                }
                resume = None;
            }
            if let Ok(request) = parameters.sweep_request.pop() {
                engine.set_sweep(request, &state);
            }
            use crate::recording::PACKET_FRAMES;
            let mut peak = [0.0f32; 2];
            for chunk in output.chunks_mut(PACKET_FRAMES * 2) {
                let recording = capture.begin_packet();
                let mut samples = [0i16; PACKET_FRAMES * 2];
                for (i, frame) in chunk.chunks_exact_mut(2).enumerate() {
                    let mut scene_scope = None;
                    if engine.at_block_start() {
                        cv_playback.block(&parameters, &mut state, frame_number);
                    }
                    if let Some(input) = &mut clock_input
                        && engine.at_block_start()
                    {
                        let (timing, reacquired) = input.block(
                            &state,
                            frame_number - first_frame,
                            cursor.link_tempo_command,
                            &stats.clock_input,
                        );
                        if reacquired {
                            engine.reset_transport();
                            take_resume = true;
                        }
                        let tempo = if let music::external_clock::Timing::External(pos) = timing {
                            pos.tempo()
                        } else {
                            0
                        };
                        stats
                            .clock_input
                            .tempo
                            .store(tempo, std::sync::atomic::Ordering::Relaxed);
                        engine.set_clock_timing(timing);
                    }
                    if engine.at_block_start() {
                        launches.advance(&engine, &mut state);
                    }
                    if let Some(q) = queued
                        && q.id != applied
                        && (q.phrase_ack.is_none()
                            || phrases.as_ref().is_some_and(|p| p.request.id == q.id))
                        && let Some(pulse) = engine.scene_pulse(&state)
                    {
                        let previous_fade = fade.as_ref().map(|f| f.percent);
                        let done = if q.timing == music::scene::RecallTime::Fade {
                            advance_fade(&mut fade, q, pulse, &mut state, &parameters)
                        } else {
                            (q.timing == music::scene::RecallTime::Immediate
                                || q.timing.due_pulse(&state, q.voice, pulse))
                                && countdown.at_boundary(q.id, q.boundaries)
                        };
                        if done || fade.as_ref().map(|f| f.percent) != previous_fade {
                            scene_scope = Some(q.scene.scope);
                        }
                        if done {
                            q.scene.recall(&mut state);
                            applied = q.id;
                            if q.phrase_ack.is_some() {
                                let _ = parameters.phrase_progress.force_push((applied, 0));
                            } else {
                                parameters.recalled.store(applied, SeqCst);
                                queued = None;
                            }
                            fade = None;
                        }
                    }
                    if let Some(q) = queued
                        && q.id == applied
                        && let Some(p) = &mut phrases
                        && p.request.id == applied
                        && p.switch.pending()
                        && engine.at_block_start()
                        && let Some(pulse) = if state.running {
                            engine.scene_pulse(&state)
                        } else {
                            Some(0)
                        }
                        && p.advance(pulse, &mut state)
                    {
                        let _ = parameters.phrase_progress.force_push((applied, p.switched));
                    }
                    if let Some(bank) = blend
                        && engine.at_block_start()
                        && let Some(pulse) = if state.running {
                            engine.scene_pulse(&state)
                        } else {
                            Some(0)
                        }
                        && let Some(at_target) = if state.routed_blend.is_some() {
                            engine.routed_phrase_target(&state)
                        } else {
                            Some(cursor.at_target)
                        }
                    {
                        let side = usize::from(at_target);
                        if let Some(scene) = &bank.patterns[side] {
                            let mask = blend_switch.advance(at_target, scene, pulse, &mut state);
                            if mask != 0 {
                                blend_progress.switched(mask, side);
                                let _ = parameters
                                    .blend_progress
                                    .force_push((bank.id, blend_progress));
                            }
                        }
                    }
                    if let Some(active) = &mut chain
                        && !active.player.finished()
                        && let Some(pulse) = engine.scene_pulse(&state)
                    {
                        let (change, mask) = active.player.advance_with_patterns(
                            pulse,
                            &mut state,
                            &active.patterns,
                        );
                        active.progress.switched(mask, active.player.pattern_slot());
                        let previous = active.current;
                        if let Some(update) = change
                            .or_else(|| previous.filter(|_| active.player.finished() || mask != 0))
                        {
                            let mix = update.capture_applied(&state, previous.as_ref());
                            let scope = mix.scope;
                            active.current = Some(mix);
                            scene_scope = Some(scene_scope.map_or(scope, |old| old.union(scope)));
                            let _ = parameters.chain_progress.force_push(ChainUpdate {
                                id: active.id,
                                mix,
                                patterns: active.progress,
                                step: active.player.step(),
                                finished: active.player.finished(),
                                fade_percent: active.player.fade_percent(),
                            });
                        }
                    }
                    let stereo = if engine.at_block_start() {
                        let input = parameters.live_midi.dispatch(
                            &mut engine,
                            &state,
                            &mut note_generation,
                        );
                        pad_player.block(&parameters.pad, &mut engine, &state);
                        let resume = std::mem::take(&mut take_resume);
                        if parameters.takes.active() {
                            engine.frame_observed(&state, |s, e, t| {
                                parameters.takes.block(
                                    &mut take_producer,
                                    s,
                                    e,
                                    t,
                                    crate::take_capture::BlockEdits {
                                        note: input.0,
                                        pad_edges: pad_player.edges,
                                        release: input.1,
                                        resume,
                                        scene: scene_scope,
                                    },
                                )
                            })
                        } else {
                            engine.frame(&state)
                        }
                    } else {
                        engine.frame(&state)
                    };
                    let output_frame = crate::output::OutputFrame {
                        number: frame_number,
                        buffer_start: playback,
                        buffer_offset: frame_number.wrapping_sub(first_frame),
                        state: &state,
                        engine: &engine,
                    };
                    for output in &mut outputs {
                        output.emit_frame(&output_frame);
                    }
                    frame_number = frame_number.wrapping_add(1);
                    for side in 0..2 {
                        peak[side] = peak[side].max(stereo[side].abs());
                        let monitor = preview
                            .get(preview_position)
                            .map_or(stereo[side], |sample| {
                                (stereo[side] + 0.5 * sample[side]).clamp(-1.0, 1.0)
                            });
                        frame[side] = T::from_sample(monitor);
                        if recording {
                            samples[2 * i + side] = (stereo[side] * 32767.0).round() as i16;
                        }
                    }
                    preview_position += usize::from(preview_position < preview.len());
                }
                for voice in 0..state.active_channels() {
                    if let Some(cycle) = engine.take_cycle(voice) {
                        let _ = parameters.completed_cycles.force_push(cycle);
                    }
                    parameters.cycle_number[voice].store(engine.cycle_number(voice), SeqCst);
                }
                if recording {
                    capture.commit(samples, chunk.len() / 2);
                }
            }
            parameters
                .routed_scene_progress
                .store(u32::from_le_bytes(engine.routed_scene_progress), SeqCst);
            parameters.rendered_revision.store(revision, SeqCst);
            let _ = parameters
                .playback
                .force_push((state.restart, engine.playback_checkpoint()));
            for (meter, level) in parameters
                .meter_peaks
                .iter()
                .zip(engine.take_channel_peaks().into_iter().chain(peak))
            {
                meter.fetch_max(level.to_bits(), std::sync::atomic::Ordering::Relaxed);
            }
            if engine.take_overload() {
                parameters
                    .overload
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            let progress = engine
                .sweep_progress()
                .map_or(0, |(id, at)| (u64::from(id) << 8) | u64::from(at));
            parameters.sweep_progress.store(progress, SeqCst);
            parameters
                .gesture_tick
                .store(engine.gesture_tick(false), SeqCst);
            parameters
                .free_gesture_tick
                .store(engine.gesture_tick(true), SeqCst);
            let mut active_routes = 0;
            for (voice, step) in parameters.display_steps.iter().enumerate() {
                for (sample, offset) in parameters.route_offsets[voice]
                    .iter()
                    .zip(engine.route_offsets(voice))
                {
                    active_routes += u8::from(offset.is_some());
                    sample.store(
                        offset.unwrap_or(i16::MIN),
                        std::sync::atomic::Ordering::Relaxed,
                    );
                }
                let index = if voice < state.active_channels() && state.running {
                    engine.display_step(voice)
                } else {
                    None
                };
                step.store(
                    index.unwrap_or(u8::MAX),
                    std::sync::atomic::Ordering::Relaxed,
                );
            }
            let (plaits, samples) = engine.voice_activity();
            stats.engine_activity.store(
                u32::from_le_bytes([plaits, samples, active_routes, 0]),
                std::sync::atomic::Ordering::Relaxed,
            );
            let (bar, beat) = state.meter.position(engine.transport_step());
            parameters
                .sounding_slots
                .store(u64::from_le_bytes(state.jam.slots), SeqCst);
            parameters.stopped_loops.store(engine.stopped_loops, SeqCst);
            parameters.jam_step.store(
                (engine.transport_step() % 16) as u8,
                std::sync::atomic::Ordering::Relaxed,
            );
            parameters.bar_beat.store(
                (bar << 8) | u64::from(beat),
                std::sync::atomic::Ordering::Relaxed,
            );
            let frames = output.len() as u64 / 2;
            stats.min_frames.fetch_min(frames, SeqCst);
            stats.max_frames.fetch_max(frames, SeqCst);
            for (meter, level) in stats.peak.iter().zip(peak) {
                meter.fetch_max(level.to_bits(), SeqCst);
            }
            let ns = start.elapsed().as_nanos() as u64;
            stats.calls.fetch_add(1, SeqCst);
            stats.total_ns.fetch_add(ns, SeqCst);
            stats.frames.fetch_add(frames, SeqCst);
            stats.max_ns.fetch_max(ns, SeqCst);
            if ns * u64::from(SAMPLE_RATE) > frames * 1_000_000_000 {
                stats.late.fetch_add(1, SeqCst);
            }
        },
        move |error| {
            if matches!(error, StreamError::BufferUnderrun) {
                errors.underruns.fetch_add(1, SeqCst);
            } else {
                errors.errors.fetch_add(1, SeqCst);
            }
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn individual_recall_tracks_outgoing_cycles_and_preserves_acknowledged_edits() {
        let mut c = crate::controls::Controls::default();
        c.sound.running = true;
        c.sound.channel_count = 2;
        for (voice, note) in [36, 48].into_iter().enumerate() {
            c.sound.patterns[voice] = Some([note; 16].into());
            c.sound.channels[voice].rate = music::sequencing::TrackRate::Sixteenth;
        }
        let scene = music::scene::MixerScene::capture(&c.sound);
        let phrases = Arc::new(music::scene_patterns::ScenePatterns::capture(&c.sound));
        c.mixer_scenes[..2].fill(Some(scene));
        c.scene_patterns[..2].fill(Some(phrases));
        c.sound.patterns[..2].fill(None);
        c.sound.lengths[..2].copy_from_slice(&[2, 3]);
        c.recall_slot(0, 0);
        let first = c.take_phrase_request().unwrap();
        c.recall_slot(1, 0);
        let request = c.take_phrase_request().unwrap();
        assert!(!c.receive_phrases(first.id, u8::MAX));
        let id = request.id;
        let mut active = LivePhrases {
            request,
            switch: music::scene_patterns::PatternSwitch::begin(),
            switched: 0,
        };
        let mut sounding = c.sound;
        for pulse in 1..=72 {
            let changed = active.advance(pulse, &mut sounding);
            if changed {
                assert!(c.receive_phrases(id, active.switched));
            }
            if pulse == 48 {
                assert_eq!(active.switched, 0xfd);
                assert_eq!(c.sound.patterns[0].unwrap().0[0], 36);
                c.sound.patterns[0].as_mut().unwrap().0[0] = 39;
                sounding = c.sound;
                active.restore_unseen(c.queued_scene.unwrap().phrase_ack.unwrap(), &mut sounding);
            }
            assert_eq!(sounding.patterns[1].is_some(), pulse == 72);
        }
        assert!(c.queued_scene.is_none());
        assert_eq!(sounding.patterns[0].unwrap().0[0], 39);
        assert_eq!(sounding.patterns[1].unwrap().0[0], 48);
        assert_eq!(sounding.patterns, c.sound.patterns);
    }

    #[test]
    fn audition_uses_the_latest_request_and_returns_old_buffers_to_the_ui() {
        let parameters = Parameters::new(Performance::default());
        let mut current = vec![[0.1; 2]];
        let mut cursor = 1;
        parameters.preview(vec![[0.2; 2]]);
        parameters.preview(vec![[0.3; 2]]);
        parameters.update_preview(&mut current, &mut cursor);
        assert_eq!(current, [[0.3; 2]]);
        assert_eq!(cursor, 0);
        assert_eq!(parameters.preview_retired.pop().unwrap(), [[0.1; 2]]);
        cursor = 1;
        parameters.update_preview(&mut current, &mut cursor);
        assert_eq!(cursor, 1);
    }

    #[test]
    fn snapshot_keeps_per_channel_voice_allocation_and_generator_flags() {
        let mut pattern = music::pattern::Pattern::default();
        pattern.0[127] = 58;
        let mut requested = Performance {
            seed: u64::MAX - 42,
            patterns: array::from_fn(|i| (i == 2 || i == 7).then_some(pattern)),
            generator_mask: 128,
            removed_voices: 5,
            channel_count: 8,
            lengths: [9, 11, 128, 12, 16, 16, 16, 16],
            offsets: [1, 0, 7, 3, 0, 0, 0, 0],
            meter: music::sequencing::Meter {
                beats: 7,
                unit: music::sequencing::BeatUnit::Eighth,
            },
            swing: 62,
            ..Performance::default()
        };
        let start = music::scene::MixerScene::capture(&requested);
        requested.master = 44;
        requested.routed_blend = Some(music::scene::RoutedBlend {
            start,
            target: music::scene::MixerScene::capture(&requested),
            slot: 3,
        });
        requested.scene_position = 28;
        requested.expression[7].ratchets.0[127] = 3;
        requested.expression[2].gates.0[127] = 46;
        requested.expression[7].gates.0[120] = 99;
        requested.expression[7].velocity.0[127] = 61;
        requested.expression[7].glide_ms.0[127] = 125;
        requested.expression[7].duration.0[127] = 128;
        requested.expression[7].timing.0[127] = 0;
        requested.expression[7].locks.morph.0[0] = 12;
        requested.expression[7].locks.fm.0[127] = 201;
        requested.expression[7].locks.model.0[127] = 24;
        requested.expression[2].locks.timbre.0[127] = 83;
        requested.expression[2].ratchets.0[127] = 4;
        requested.expression[2].chance.0[127] = 67;
        requested.expression[2].accents.0[127] = 41;
        requested.key = music::harmony::Key {
            root: 9,
            scale: music::harmony::Scale::Custom,
            custom: music::harmony::PitchClasses::ROOT,
        };
        requested.gesture.record(17, 2, 80);
        requested.gesture.reverse = true;
        requested.gesture.free = true;
        requested.gesture.frozen_tick = Some(105);
        requested.control_rate = music::modulation::ControlRate::Hz250;
        requested.routes[7][0].source = music::modulation::Wave::Chaos;
        requested.routes[7][1].source = music::modulation::Wave::Envelope;
        requested.routes[1][1] = music::modulation::Route {
            generator_voice: Some(7),
            input_port: 6,
            clock_rate: music::sequencing::TrackRate::ThirtySecondTriplet,
            steps: music::modulation::StepMod {
                length: 7,
                levels: array::from_fn(|i| (i * 6) as u8),
            },
            envelope: [0, 255, 93, 140],
            source: music::modulation::Wave::Triangle,
            target: music::Parameter::Drive,
            enabled: false,
            unipolar: true,
            combine: music::modulation::Combine::Multiply,
            curve: music::modulation::Curve::Root,
            offset: -19,
            slew_ms: 250,
            limits: [13, 79],
            depth: -63,
            beats: 4,
        };
        requested.cv_routes=Some(serde_json::from_str(r#"[{"port":8,"channel":7,"source":{"parameter":"voice.pan"},"range":[-100,100],"millivolts":[4999,-970]}]"#).unwrap());
        requested.note_routes=Some(serde_json::from_str(r#"[{"channel":8,"pitch_port":1,"trigger_port":2,"zero_note":33,"mv_per_octave":-1100}]"#).unwrap());
        requested.clock_route = music::note_routing::ClockRoute::Project { port: 8, ppqn: 3 };
        requested.chorus = 48;
        requested.saturation = 29;
        requested.delay_loop = music::modulation::DelayLoop {
            time: music::modulation::DelayTime::Quarter,
            free_time: 185,
            feedback: 61,
            crossfeed: 57,
            low_pass: 71,
        };
        requested.channels[2].pattern_source = music::pattern::PatternSource::GeneratedPitch;
        requested.touch_xy = [5, 96];
        requested.xy_loop.record(14, false, [27, 84]);
        requested.xy_loop.playing = true;
        requested.macro_inputs = [23, 85];
        requested.progression.length = 3;
        requested.progression.bars = 7;
        requested.progression.chords[2] = music::harmony::Chord {
            root: 8,
            quality: music::harmony::ChordQuality::Minor7,
        };
        requested.key_boundary = music::harmony::Boundary::Bar;
        for (i, ch) in requested.channels.iter_mut().enumerate() {
            ch.generator_role = (i % 2 == 0).then_some((7 - i) as u8);
            ch.pattern_source =
                music::pattern::PatternSource::ALL[i % music::pattern::PatternSource::ALL.len()];
            ch.rate = music::sequencing::TrackRate::ALL[i + 2];
            ch.drive = 38 + i as u8;
            ch.shaping.fm = -73 + i as i8;
            ch.shaping.aux = 90;
            ch.delay_send = i as u8;
            ch.reverb_send = 70;
            ch.dual_voice = i % 2 == 0;
            ch.retrigger_pitch = i % 2 != 0;
            ch.voice_steal = music::modulation::VoiceSteal::ALL[i % 3];
            ch.freeze = i != 2;
            ch.mute = i == 0;
            ch.solo = i == 3;
            ch.octaves = music::harmony::OctaveRange {
                low: i as i8 - 1,
                high: i as i8 + 1,
            };
            ch.voice_leading = i == 3;
            ch.filters = [23 + i as u8, 91 - i as u8];
            ch.chord_voice = music::harmony::ChordVoice::ALL[i % 5];
            ch.register_tap = (i * 4) as u8;
            ch.accent_depth = (i * 4) as u8;
            ch.trigger_chance = (i * 4) as u8;
            ch.ratchet_shift = (i % 7) as i8 - 3;
            ch.cv_value = (i as i16 * 25 - 75) as i8;
            ch.euclidean_hits = [None, Some(0), Some(5), Some(128)][i % 4];
            ch.key.root = i as u8;
            ch.key.custom = music::harmony::PitchClasses::try_from(1 << i).unwrap();
            ch.key.scale = music::harmony::Scale::Lydian;
            ch.pitch_mode = music::harmony::PitchMode::ALL[i % 4];
            ch.mutations = u32::MAX - i as u32;
        }
        let params = Parameters::new(requested);
        let mut observed = Performance::default();
        let scene = music::scene::MixerScene::capture(&requested);
        params.publish(
            requested,
            Some(QueuedScene {
                id: 17,
                timing: music::scene::RecallTime::Pattern,
                voice: 3,
                boundaries: 11,
                phrase_ack: Some(0b101),
                mix_ack: true,
                scene,
            }),
            Default::default(),
        );
        let mut pending = None;
        params.read(
            &mut 0,
            &mut observed,
            &mut pending,
            &mut Default::default(),
            &mut Default::default(),
        );
        let q = pending.unwrap();
        assert_eq!(q.id, 17);
        assert_eq!(q.timing, music::scene::RecallTime::Pattern);
        assert_eq!(q.voice, 3);
        assert_eq!(q.boundaries, 11);
        assert_eq!(q.phrase_ack, Some(0b101));
        assert!(q.mix_ack);
        assert_eq!(q.scene, scene);
        assert_eq!(observed, requested);
    }
}
