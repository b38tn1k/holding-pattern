//! Timestamp musical edits on the audio producer. A worker encodes the take.
use crate::performance_take::{Command, Entry, Header, Inputs, VERSION};
use concurrent_queue::ConcurrentQueue;
use engine::{Engine, SAMPLE_RATE};
use music::{
    Performance, external_clock::Timing, midi::Note, playback::PlaybackCheckpoint, project::Project,
};
use std::{
    io::{self, BufWriter, Write},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

#[derive(Clone, Copy)]
enum Mark {
    Start,
    State(Option<music::scene::MixScope>),
    Resume,
    Clock(Timing),
    SceneClock(music::scene::SceneTransport),
    Note(Note),
    Pad(usize, u8, u8),
    JamTrack(Option<usize>),
    LiveExpression(Option<usize>),
    Release,
}

pub struct Capture {
    enabled: AtomicBool,
    writing: AtomicBool,
    failed: AtomicBool,
    frames: AtomicU64,
    states: ConcurrentQueue<Performance>,
    checkpoints: ConcurrentQueue<PlaybackCheckpoint>,
    marks: ConcurrentQueue<(u64, Mark)>,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            enabled: false.into(),
            writing: false.into(),
            failed: false.into(),
            frames: 0.into(),
            states: ConcurrentQueue::bounded(64),
            checkpoints: ConcurrentQueue::bounded(4),
            marks: ConcurrentQueue::bounded(8192),
        }
    }
}

#[derive(Default)]
pub struct Producer {
    jam_track: Option<usize>,
    live_expression: Option<usize>,
    last: Option<Performance>,
    timing: Option<Timing>,
}

#[derive(Default)]
pub struct BlockEdits {
    pub pad_edges: [Option<(usize, u8, u8)>; 2],
    pub note: Option<Note>,
    pub release: bool,
    pub resume: bool,
    pub scene: Option<music::scene::MixScope>,
}

impl Capture {
    pub fn active(&self) -> bool {
        self.enabled.load(SeqCst)
    }

    pub fn block(
        &self,
        producer: &mut Producer,
        state: &Performance,
        engine: &Engine,
        timing: Timing,
        edits: BlockEdits,
    ) {
        self.writing.store(true, SeqCst);
        if self.active() {
            let frame = self.frames.load(SeqCst);
            let start = frame == 0;
            let mark = |m| self.marks.push((frame, m)).is_ok();
            let state_changed =
                start || edits.scene.is_some() || producer.last.as_ref() != Some(state);
            let mut ok = true;
            if state_changed {
                ok = self.states.push(*state).is_ok();
                if ok && start {
                    ok = self.checkpoints.push(engine.playback_checkpoint()).is_ok();
                }
                ok = ok
                    && mark(if start {
                        Mark::Start
                    } else {
                        Mark::State(edits.scene)
                    });
                producer.last = Some(*state);
            }
            if ok && !start && edits.resume {
                ok = self.checkpoints.push(engine.playback_checkpoint()).is_ok()
                    && mark(Mark::Resume);
            }
            if ok && (start || producer.timing != Some(timing)) {
                ok = mark(Mark::Clock(timing));
                producer.timing = Some(timing);
            }
            if ok && let Some(clock) = engine.pending_scene_clock(state) {
                ok = mark(Mark::SceneClock(clock));
            }
            if (start && engine.jam_track().is_some()) || producer.jam_track != engine.jam_track() {
                ok = ok && mark(Mark::JamTrack(engine.jam_track()));
            }
            producer.jam_track = engine.jam_track();
            if (start && engine.live_expression().is_some())
                || producer.live_expression != engine.live_expression()
            {
                ok = ok && mark(Mark::LiveExpression(engine.live_expression()));
            }
            producer.live_expression = engine.live_expression();
            if ok && edits.release {
                ok = mark(Mark::Release);
            }
            if let Some(note) = edits.note {
                ok = ok && mark(Mark::Note(note));
            }
            for (voice, key, velocity) in edits.pad_edges.into_iter().flatten() {
                ok = ok && mark(Mark::Pad(voice, key, velocity));
            }
            if ok {
                let next = frame + music::control_clock::BLOCK as u64;
                self.frames.store(next, SeqCst);
                if next == crate::performance_take::MAX_FRAMES {
                    self.enabled.store(false, SeqCst);
                }
            } else {
                self.failed.store(true, SeqCst);
                self.enabled.store(false, SeqCst);
            }
        }
        self.writing.store(false, SeqCst);
    }
}

pub struct Take {
    capture: Arc<Capture>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

fn line(out: &mut impl Write, data: &impl serde::Serialize) -> io::Result<()> {
    serde_json::to_writer(&mut *out, data)?;
    out.write_all(b"\n")
}

impl Take {
    pub fn start(path: PathBuf, capture: Arc<Capture>, project: Project) -> io::Result<Self> {
        if path.exists() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        while capture.marks.pop().is_ok() {}
        while capture.states.pop().is_ok() {}
        while capture.checkpoints.pop().is_ok() {}
        capture.frames.store(0, SeqCst);
        capture.failed.store(false, SeqCst);
        capture.enabled.store(true, SeqCst);
        let shared = capture.clone();
        let worker = thread::spawn(move || {
            let result = crate::storage::publish_file(&path, false, |file| {
                let mut out = BufWriter::new(file);
                let mut initial = Some(Box::new(project));
                let mut last = None;
                loop {
                    let finished = !shared.active() && !shared.writing.load(SeqCst);
                    if let Ok((frame, mark)) = shared.marks.pop() {
                        let cmd = match mark {
                            Mark::Start => {
                                let state = shared.states.pop().map_err(io::Error::other)?;
                                let mut project = initial
                                    .take()
                                    .ok_or_else(|| io::Error::other("Duplicate take header"))?;
                                project.performance = state;
                                // Header creation runs on the writer thread. A just-published capture
                                // can already be audible before the UI's bank snapshot reaches us.
                                for (v, bank) in project.loop_banks.iter_mut().enumerate() {
                                    let slot = usize::from(state.jam.slots[v]);
                                    if slot > bank.len() {
                                        bank.resize(slot, music::jam::Version::capture(&state, v));
                                    }
                                }
                                project.playback =
                                    Some(shared.checkpoints.pop().map_err(io::Error::other)?);
                                project.active_morph = None;
                                project.macros = Default::default();
                                line(
                                    &mut out,
                                    &Header {
                                        pulse_garden_take: VERSION,
                                        sample_rate: SAMPLE_RATE,
                                        project,
                                        inputs: Inputs::from_state(&state),
                                    },
                                )?;
                                last = Some(state);
                                continue;
                            }
                            Mark::State(scope) => {
                                let state = shared.states.pop().map_err(io::Error::other)?;
                                if let Some(scope) = scope {
                                    let mix =
                                        music::scene::MixerScene::capture_scoped(&state, scope);
                                    line(
                                        &mut out,
                                        &Entry {
                                            frame,
                                            command: Command::Scene { mix: Box::new(mix) },
                                        },
                                    )?;
                                    if let Some(before) = last.as_mut() {
                                        mix.recall(before);
                                    }
                                    if last.as_ref() == Some(&state) {
                                        continue;
                                    }
                                }
                                write_changes(&mut out, frame, last.as_ref(), &state)?;
                                last = Some(state);
                                continue;
                            }
                            Mark::Resume => Command::Resume {
                                playback: Box::new(
                                    shared.checkpoints.pop().map_err(io::Error::other)?,
                                ),
                            },
                            Mark::Clock(timing) => Command::Clock { timing },
                            Mark::LiveExpression(v) => Command::LiveExpression {
                                instrument: v.map(|v| v as u8 + 1),
                            },
                            Mark::JamTrack(track) => Command::JamTrack {
                                instrument: track.map(|v| v as u8 + 1),
                            },
                            Mark::Pad(voice, key, velocity) => Command::PadNote {
                                instrument: voice as u8 + 1,
                                key,
                                velocity,
                            },
                            Mark::Note(n) => Command::Note {
                                channel: n.channel,
                                key: n.key,
                                velocity: n.velocity,
                            },
                            Mark::SceneClock(timing) => Command::SceneClock { timing },
                            Mark::Release => Command::ReleaseKeys,
                        };
                        line(
                            &mut out,
                            &Entry {
                                frame,
                                command: cmd,
                            },
                        )?;
                    } else if finished {
                        break;
                    } else {
                        thread::sleep(Duration::from_millis(3));
                    }
                }
                if shared.failed.load(SeqCst) || initial.is_some() {
                    return Err(io::Error::other("Incomplete performance capture"));
                }
                line(
                    &mut out,
                    &Entry {
                        frame: shared.frames.load(SeqCst),
                        command: Command::End,
                    },
                )?;
                out.flush()
            });
            shared.enabled.store(false, SeqCst);
            result
        });
        Ok(Self {
            capture,
            worker: Some(worker),
        })
    }
    pub fn ended(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.is_finished())
    }
    pub fn seconds(&self) -> u64 {
        self.capture.frames.load(SeqCst) / u64::from(SAMPLE_RATE)
    }
    pub fn finish(&mut self) -> io::Result<()> {
        self.capture.enabled.store(false, SeqCst);
        // An I/O failure can end the worker while the callback is still
        // publishing its last block. Drain that producer before rearming.
        while self.capture.writing.load(SeqCst) {
            thread::yield_now();
        }
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| io::Error::other("Performance writer failed"))?
        } else {
            Ok(())
        }
    }
}

impl Drop for Take {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn write_changes(
    out: &mut impl Write,
    frame: u64,
    previous: Option<&Performance>,
    state: &Performance,
) -> io::Result<()> {
    if let Some(before) = previous {
        let mut candidate = *before;
        let mut edits = Vec::new();
        if candidate.running != state.running || candidate.restart != state.restart {
            candidate.running = state.running;
            candidate.restart = state.restart;
            edits.push(Command::Transport {
                running: state.running,
                restart: state.restart,
            });
        }
        let inputs = Inputs::from_state(state);
        if Inputs::from_state(&candidate) != inputs {
            inputs.apply(&mut candidate);
            edits.push(Command::Inputs { inputs });
        }
        for parameter in music::Parameter::ALL {
            for voice in 0..music::VOICES {
                let value = parameter.value(state, voice);
                if value != parameter.value(&candidate, voice) {
                    parameter.set(&mut candidate, voice, value);
                    edits.push(Command::Parameter {
                        instrument: (voice + 1) as u8,
                        parameter,
                        value,
                    });
                }
            }
        }
        if candidate == *state {
            for command in edits {
                line(out, &Entry { frame, command })?;
            }
            return Ok(());
        }
    }
    line(
        out,
        &Entry {
            frame,
            command: Command::State {
                performance: Box::new(*state),
                inputs: Inputs::from_state(state),
            },
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::{
        control_clock::BLOCK,
        scene::{MixScope, MixerScene},
    };
    #[test]
    fn audio_clock_take_replays_parameter_scene_note_and_pattern_edits_sample_for_sample() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("live.jsonl");
        let wav = dir.path().join("live.wav");
        let mut project: Project =
            crate::storage::decode_project(include_bytes!("../../../factory/ambient.json"))
                .unwrap();
        let mut state = project.performance;
        state.running = false;
        state.delay = 0;
        state.reverb = 0;
        for (i, c) in state.channels.iter_mut().enumerate() {
            c.sample_slot = 17;
            c.midi_input = 1;
            c.mute = i != 0;
            c.solo = false;
        }
        project.performance = state;
        let bank = Arc::new(engine::SampleBank::default());
        crate::sample_import::prepare(&bank, &state).unwrap();
        let mut engine = Engine::with_samples(state.seed, bank);
        let capture = Arc::new(Capture::default());
        let mut recorder = Take::start(path.clone(), capture.clone(), project).unwrap();
        let mut producer = Producer::default();
        let mut expected = Vec::new();
        let mut clock_change = None;
        for block in 0..2000 {
            let mut edits = BlockEdits::default();
            match block {
                20 => {
                    edits.note = Some(Note {
                        channel: 1,
                        key: 53,
                        velocity: 111,
                    })
                }
                100 => edits.pad_edges[1] = Some((2, 64, 104)),
                190 => edits.pad_edges[0] = Some((2, 64, 0)),
                250 => state.master = 46,
                300 => {
                    edits.note = Some(Note {
                        channel: 1,
                        key: 53,
                        velocity: 0,
                    })
                }
                320 => {
                    state.running = true;
                    state.tempo = 143;
                }
                510 => {
                    let mut notes = music::pattern::Pattern::default();
                    notes.0[..4].copy_from_slice(&[48, 0, 67, 60]);
                    state.patterns[0] = Some(notes);
                    state.lengths[0] = 4;
                    state.generator_mask &= !1;
                }
                630 => {
                    let mut target = state;
                    target.channels[0].pan = 50;
                    target.master = 31;
                    MixerScene::capture_scoped(&target, MixScope::Levels).recall(&mut state);
                    edits.scene = Some(MixScope::Levels);
                }
                _ => {}
            }
            if block > 700 && clock_change.is_none() && engine.scene_pulse(&state).is_some() {
                state.tempo = 57;
                state.swing = 73;
                edits.scene = Some(MixScope::Transport);
                clock_change = Some(block);
            }
            for (voice, key, velocity) in edits.pad_edges.into_iter().flatten() {
                engine.live_note(voice, key, velocity);
            }
            engine.route_live_note(&state, edits.note);
            let first = engine.frame_observed(&state, |s, e, t| {
                capture.block(&mut producer, s, e, t, edits)
            });
            expected.extend(first.map(|v| (v * 32767.).round() as i16));
            for _ in 1..BLOCK {
                expected.extend(engine.frame(&state).map(|v| (v * 32767.).round() as i16));
            }
        }
        recorder.finish().unwrap();
        let data = std::fs::read_to_string(&path).unwrap();
        for (block, kind) in [
            (20, "note"),
            (100, "pad_note"),
            (190, "pad_note"),
            (250, "parameter"),
            (320, "transport"),
            (510, "state"),
            (630, "scene"),
            (clock_change.unwrap(), "scene_clock"),
            (2000, "end"),
        ] {
            assert!(data.lines().skip(1).any(|l| {
                let v: serde_json::Value = serde_json::from_str(l).unwrap();
                v["frame"] == block * BLOCK && v["command"] == kind
            }));
        }
        crate::performance_take::render(&path, &wav).unwrap();
        let actual = hound::WavReader::open(&wav)
            .unwrap()
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>();
        assert!(expected.iter().any(|&v| v > 100));
        assert_eq!(actual.len(), expected.len());
        assert!(actual == expected);
        let incomplete = dir.path().join("incomplete.jsonl");
        std::fs::write(
            &incomplete,
            data.lines()
                .take(data.lines().count() - 1)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        let no_wav = dir.path().join("incomplete.wav");
        assert!(crate::performance_take::render(&incomplete, &no_wav).is_err());
        assert!(!no_wav.exists());
        assert!(crate::performance_take::render(&path, &wav).is_err());
    }

    #[test]
    fn starting_a_take_midphrase_restores_the_next_strikes_and_generator_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("midphrase.jsonl");
        let project =
            crate::storage::decode_project(include_bytes!("../../../factory/ambient.json"))
                .unwrap();
        let state = project.performance;
        let mut live = Engine::new(state.seed);
        for _ in 0..BLOCK * 1500 {
            live.frame(&state);
        }
        let start = live.playback_checkpoint();
        assert!(live.transport_step() > 0);
        let capture = Arc::new(Capture::default());
        let mut take = Take::start(path.clone(), capture.clone(), project).unwrap();
        let mut producer = Producer::default();
        let mut events = Vec::new();
        for _ in 0..2000 {
            live.frame_observed(&state, |s, e, t| {
                capture.block(&mut producer, s, e, t, BlockEdits::default())
            });
            events.push(*live.frame_strikes().unwrap());
            for _ in 1..BLOCK {
                live.frame(&state);
            }
        }
        take.finish().unwrap();
        let data = std::fs::read_to_string(path).unwrap();
        let header: Header = serde_json::from_str(data.lines().next().unwrap()).unwrap();
        let recovered = header.project.playback.unwrap();
        assert_eq!(recovered, start);
        let mut replay = Engine::new(state.seed);
        replay.resume_playback(&recovered, state.restart).unwrap();
        assert!(events.iter().flatten().any(Option::is_some));
        for hits in events {
            replay.frame(&state);
            assert_eq!(*replay.frame_strikes().unwrap(), hits);
            for _ in 1..BLOCK {
                replay.frame(&state);
            }
        }
        assert_eq!(live.playback_checkpoint(), replay.playback_checkpoint());
    }
}
