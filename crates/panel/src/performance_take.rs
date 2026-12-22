//! Stream a musical performance take from disk against the same engine as the panel.
use crate::{Result, sample_import, storage};
use engine::{Engine, SAMPLE_RATE, SampleBank};
use music::{Parameter, Performance, control_clock::BLOCK, midi::Note, project::Project};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, BufWriter},
    path::Path,
    sync::Arc,
};

pub const VERSION: u8 = 1;
pub const MAX_FRAMES: u64 = ((u32::MAX as u64 - 44) / 4) / BLOCK as u64 * BLOCK as u64;

/// Project files deliberately omit momentary inputs. They affect rendering in a take.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    pub restart: u32,
    pub gesture_live: Option<u8>,
    pub touch_xy: [u8; 2],
    pub held_buttons: u16,
    pub cv_millivolts: [i16; 8],
    pub gate_levels: u8,
}

impl Inputs {
    #[cfg(any(feature = "desktop", feature = "flipper"))]
    pub fn from_state(s: &Performance) -> Self {
        Self {
            gesture_live: s.gesture.live,
            touch_xy: s.touch_xy,
            restart: s.restart,
            held_buttons: s.held_buttons,
            cv_millivolts: s.cv_millivolts,
            gate_levels: s.gate_levels,
        }
    }
    fn checked(self) -> io::Result<Self> {
        if self.touch_xy.iter().any(|&p| p > 100) || self.gesture_live.is_some_and(|p| p > 100) {
            return Err(invalid("Invalid gesture input in take"));
        }
        Ok(self)
    }
    pub fn apply(self, state: &mut Performance) {
        state.touch_xy = self.touch_xy;
        state.gesture.live = self.gesture_live;
        state.restart = self.restart;
        state.held_buttons = self.held_buttons;
        state.cv_millivolts = self.cv_millivolts;
        state.gate_levels = self.gate_levels;
    }
}

#[derive(Serialize, Deserialize)]
pub struct Header {
    pub pulse_garden_take: u8,
    pub sample_rate: u32,
    pub project: Box<Project>,
    pub inputs: Inputs,
}

#[derive(Serialize, Deserialize)]
pub struct Entry {
    pub frame: u64,
    #[serde(flatten)]
    pub command: Command,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    Parameter {
        instrument: u8,
        parameter: Parameter,
        value: i16,
    },
    State {
        performance: Box<Performance>,
        inputs: Inputs,
    },
    SceneClock {
        timing: music::scene::SceneTransport,
    },
    Scene {
        mix: Box<music::scene::MixerScene>,
    },
    LiveExpression {
        instrument: Option<u8>,
    },
    JamTrack {
        instrument: Option<u8>,
    },
    PadNote {
        instrument: u8,
        key: u8,
        velocity: u8,
    },
    Note {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    Clock {
        timing: music::external_clock::Timing,
    },
    Resume {
        playback: Box<music::playback::PlaybackCheckpoint>,
    },
    Inputs {
        inputs: Inputs,
    },
    Transport {
        running: bool,
        restart: u32,
    },
    ReleaseKeys,
    End,
}

fn invalid(msg: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn read_line(reader: &mut impl BufRead, buffer: &mut String) -> io::Result<bool> {
    use std::io::Read;
    const MAX: u64 = 2 * 1024 * 1024;
    buffer.clear();
    let n = reader.take(MAX + 1).read_line(buffer)?;
    if n as u64 > MAX {
        return Err(invalid("Take entry exceeds size limit"));
    }
    Ok(n > 0)
}

pub fn render(source: &Path, destination: &Path) -> Result {
    let mut reader = BufReader::new(File::open(source)?);
    storage::publish_file(destination, false, |file| {
        render_into(&mut reader, file).map_err(|e| io::Error::other(e.to_string()))
    })?;
    Ok(())
}

fn render_into(reader: &mut impl BufRead, file: &mut File) -> Result {
    let mut line = String::new();
    if !read_line(reader, &mut line)? {
        return Err("Empty performance take".into());
    }
    let header: Header = serde_json::from_str(&line)?;
    if header.pulse_garden_take != VERSION || header.sample_rate != SAMPLE_RATE {
        return Err("Unsupported take version or sample rate".into());
    }
    let mut project = header.project;
    project.validate()?;
    let mut state = project.performance;
    header.inputs.checked()?.apply(&mut state);
    let bank = Arc::new(SampleBank::default());
    sample_import::prepare(&bank, &state)?;
    let mut engine = Engine::with_samples(state.seed, bank.clone());
    if let Some(saved) = project.playback.take() {
        engine.resume_playback(&saved, state.restart)?;
    }
    engine.set_sweep(project.active_morph.take().map(|m| m.sweep), &state);
    let mut wav = hound::WavWriter::new(
        BufWriter::new(file),
        hound::WavSpec {
            channels: 2,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    let mut cursor = 0;
    while read_line(reader, &mut line)? {
        let entry: Entry = serde_json::from_str(&line)?;
        if entry.frame < cursor
            || !entry.frame.is_multiple_of(BLOCK as u64)
            || entry.frame > MAX_FRAMES
        {
            return Err("Invalid take frame position".into());
        }
        while cursor < entry.frame {
            if engine.at_block_start() {
                engine.route_live_note(&state, None);
            }
            for sample in engine.frame(&state) {
                wav.write_sample((sample * 32767.0).round() as i16)?;
            }
            cursor += 1;
        }
        match entry.command {
            Command::Parameter {
                instrument,
                parameter,
                value,
            } => {
                let d = parameter.descriptor();
                if !(1..=music::VOICES as u8).contains(&instrument)
                    || !(d.min..=d.max).contains(&value)
                {
                    return Err("Invalid take parameter edit".into());
                }
                parameter.set(&mut state, usize::from(instrument - 1), value);
                sample_import::prepare(&bank, &state)?;
            }
            Command::State {
                performance,
                inputs,
            } => {
                project.performance = *performance;
                // Takes contain complete audible states, even for clips recorded after the header.
                project.performance.jam.slots = [0; music::VOICES];
                project.validate()?;
                state = *performance;
                inputs.checked()?.apply(&mut state);
                sample_import::prepare(&bank, &state)?;
                engine.set_seed(state.seed);
            }
            Command::SceneClock { timing } => {
                if !timing.valid() {
                    return Err("Invalid scene clock in take".into());
                }
                engine.set_scene_clock(state.restart, timing);
            }
            Command::Scene { mix } => {
                project.mixer_scenes[0] = Some(*mix);
                project.validate()?;
                mix.recall(&mut state);
                sample_import::prepare(&bank, &state)?;
            }
            Command::LiveExpression { instrument } => {
                if instrument.is_some_and(|v| !(1..=music::VOICES as u8).contains(&v)) {
                    return Err("Invalid expression instrument".into());
                }
                engine.set_live_expression(instrument.map(|v| usize::from(v - 1)));
            }
            Command::JamTrack { instrument } => {
                if instrument.is_some_and(|v| !(1..=music::VOICES as u8).contains(&v)) {
                    return Err("Invalid jam instrument".into());
                }
                engine.set_jam_track(instrument.map(|v| usize::from(v - 1)));
            }
            Command::PadNote {
                instrument,
                key,
                velocity,
            } => {
                if !(1..=music::VOICES as u8).contains(&instrument) || key > 127 || velocity > 127 {
                    return Err("Invalid pad note".into());
                }
                engine.live_note(usize::from(instrument - 1), key, velocity);
            }
            Command::Note {
                channel,
                key,
                velocity,
            } => {
                if !(1..=16).contains(&channel) || key > 127 || velocity > 127 {
                    return Err("Invalid take note".into());
                }
                engine.route_live_note(
                    &state,
                    Some(Note {
                        channel,
                        key,
                        velocity,
                    }),
                );
            }
            Command::Clock { timing } => {
                if matches!(timing, music::external_clock::Timing::External(p) if !p.valid()) {
                    return Err("Invalid external clock in take".into());
                }
                engine.set_clock_timing(timing);
            }
            Command::Resume { playback } => {
                if playback.generators.seed() != state.seed {
                    return Err("Take checkpoint seed mismatch".into());
                }
                engine.resume_playback(&playback, state.restart)?;
            }
            Command::Inputs { inputs } => inputs.checked()?.apply(&mut state),
            Command::Transport { running, restart } => {
                state.running = running;
                state.restart = restart;
            }
            Command::ReleaseKeys => engine.release_live_notes(),
            Command::End => {
                if cursor == 0 || read_line(reader, &mut line)? {
                    return Err("Invalid end of take".into());
                }
                wav.finalize()?;
                return Ok(());
            }
        }
    }
    Err("Incomplete performance take".into())
}
