//! Panel-side gestures and audio-clock scheduling for the performance surfaces.
use crate::{
    audio::Parameters,
    controls::{Controls, View},
};
use concurrent_queue::ConcurrentQueue;
use music::{
    chord_pad::{Triad, keybed},
    harmony::{Key, PitchMode, ROOTS, Scale},
};
use std::sync::atomic::{AtomicU64, Ordering};

pub const GRIDS: [(u8, &str); 6] = [
    (24, "1/16"),
    (16, "1/16T"),
    (12, "1/32"),
    (0, "Off"),
    (48, "1/8"),
    (96, "1/4"),
];

#[derive(Default)]
pub struct Surface {
    pub banks: music::jam::Banks,
    pub loops: bool,
    pub scenes: bool,
    pub confirm_scene: bool,
    pub scene_keep: u8,
    pub cursor: u8,
    pub sounding: [u8; music::VOICES],
    pub stopped: u8,
    pub notice: Option<&'static str>,
    pub armed: bool,
    pub motion_only: bool,
    pub confirm_archive: bool,
    pub tracks: [music::chord_pad::Track; music::VOICES],
    pub last_capture: Option<Box<CaptureUndo>>,
    pub history: Vec<Triad>,
    pub explore: bool,
    pub settings: bool,
    pub setting: usize,
    pub grid: usize,
    pub contact: Option<usize>,
    pub capturing: bool,
    pub ptt_held: bool,
    pub center: bool,
    pub octave_anchor: Option<i32>,
    pub suppress_touch: bool,
}

pub struct CaptureUndo {
    pub previous_motion: Option<music::jam::Motion>,
    pub previous_slot: u8,
    pub voice: usize,
    pub before: music::pattern::InstrumentPhrase,
    pub after: music::pattern::InstrumentPhrase,
    pub transpose: i8,
    pub pitch_mode: PitchMode,
}

#[derive(Clone, Copy)]
pub enum Command {
    Note {
        voice: usize,
        pitch: u8,
        grid: u8,
        hits: u8,
    },
    Jam {
        voice: usize,
        pitch: u8,
        grid: u8,
        hits: u8,
    },
    Density(u8),
    Retune(u8),
    Lift,
    Capture(usize, music::jam::Axis, Option<music::jam::Axis>, u8, bool),
    MotionTouch,
    Finish,
}

#[derive(Clone, Copy)]
pub struct Phrase {
    pub voice: usize,
    pub notes: [u8; 128],
    pub motion: music::jam::Motion,
    pub motion_only: bool,
    pub offsets: [i8; 128],
}
impl Default for Phrase {
    fn default() -> Self {
        Self {
            voice: 0,
            notes: [0; 128],
            motion: Default::default(),
            motion_only: false,
            offsets: [0; 128],
        }
    }
}
impl Phrase {
    pub fn apply(self, s: &mut music::Performance) {
        let v = self.voice;
        if self.motion_only {
            let mut m = self.motion;
            if let Some(previous) = s.jam.motion[v] {
                m.strokes = previous.strokes;
            }
            s.jam.motion[v] = Some(m);
            return;
        }
        let mut notes = music::pattern::Pattern::default();
        notes.0.copy_from_slice(&self.notes);
        s.patterns[v] = Some(notes);
        s.generator_mask &= !(1 << v);
        s.lengths[v] = self.motion.length;
        s.offsets[v] = 0;
        let ch = &mut s.channels[v];
        ch.rotation = 0;
        ch.trigger_chance = 100;
        ch.ratchet_shift = 0;
        ch.transpose = 0;
        ch.pattern_source = music::pattern::PatternSource::Written;
        ch.pitch_mode = PitchMode::Bypass;
        ch.rate = music::sequencing::TrackRate::Sixteenth;
        s.jam.motion[v] = Some(self.motion);
        s.expression[v] = Default::default();
        for i in 0..usize::from(self.motion.length) {
            s.expression[v].timing.0[i] = (self.offsets[i] + 12) as u8;
            // Old captures used per-step locks. The motion lane also covers rests and sustained notes.
            if self.notes[i] != 0 {
                s.expression[v].velocity.0[i] = 104;
            }
        }
    }
}

pub struct Bus {
    events: ConcurrentQueue<(u64, Command)>,
    generation: AtomicU64,
    pub phrases: ConcurrentQueue<Phrase>,
    pub empty: std::sync::atomic::AtomicBool,
    pub overflow: std::sync::atomic::AtomicBool,
}
impl Default for Bus {
    fn default() -> Self {
        Self {
            events: ConcurrentQueue::bounded(128),
            generation: 0.into(),
            phrases: ConcurrentQueue::bounded(8),
            overflow: false.into(),
            empty: false.into(),
        }
    }
}
impl Bus {
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::Release);
    }
    pub fn send(&self, cmd: Command) {
        if self
            .events
            .push((self.generation.load(Ordering::Acquire), cmd))
            .is_err()
        {
            self.cancel();
        }
    }
}

#[derive(Default)]
pub struct Player {
    pub edges: [Option<(usize, u8, u8)>; 2],
    generation: u64,
    selected: Option<(usize, u8, u8, u8)>,
    sounding: Option<(usize, u8)>,
    pending: bool,
    rhythmic: bool,
    motion_touched: bool,
    recording_jam: Option<usize>,
    lifted: bool,
    take: Option<Phrase>,
    finish_pending: bool,
    start_pulse: Option<u64>,
    last_capture_time: u32,
    pulse: u64,
}

impl Player {
    fn release(&mut self, engine: &mut engine::Engine) {
        if let Some((voice, pitch)) = self.sounding.take() {
            self.edges[0] = Some((voice, pitch, 0));
            engine.live_note(voice, pitch, 0);
        }
    }
    pub fn block(&mut self, bus: &Bus, engine: &mut engine::Engine, state: &music::Performance) {
        self.edges = [None; 2];
        let gen_now = bus.generation.load(Ordering::Acquire);
        if self.generation != gen_now {
            self.release(engine);
            *self = Self {
                generation: gen_now,
                edges: self.edges,
                ..Self::default()
            };
        }
        if let Ok((epoch, cmd)) = bus.events.pop()
            && epoch == gen_now
        {
            match cmd {
                Command::Jam {
                    voice,
                    pitch,
                    grid,
                    hits,
                } => {
                    self.selected = Some((voice, pitch, grid, hits));
                    self.rhythmic = state.running && grid > 0;
                    self.pending = !self.rhythmic;
                    self.lifted = false;
                }
                Command::Note {
                    voice,
                    pitch,
                    grid,
                    hits,
                } => {
                    self.selected = Some((voice, pitch, grid, hits));
                    self.rhythmic = false;
                    self.pending = true;
                    self.lifted = false;
                }
                Command::Density(n) => {
                    if let Some(note) = &mut self.selected {
                        note.3 = n;
                    }
                }
                Command::Retune(pitch) => {
                    if let Some(note) = &mut self.selected {
                        note.1 = pitch;
                    }
                }
                Command::Lift => self.lifted = true,
                Command::MotionTouch => self.motion_touched = true,
                Command::Capture(v, axis, secondary, length, motion_only) => {
                    self.motion_touched = false;
                    self.recording_jam = (!motion_only).then_some(v);
                    self.start_pulse = None;
                    self.take = Some(Phrase {
                        voice: v,
                        motion_only,
                        motion: music::jam::Motion {
                            axis,
                            secondary,
                            length,
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                }
                Command::Finish => self.finish_pending = true,
            }
        }
        if self.take.is_none() && self.selected.is_none() && !self.finish_pending {
            engine.set_live_expression(None);
            engine.set_jam_track(None);
            return;
        }
        let pulse = engine.upcoming_pulse(state);
        self.pulse = pulse.unwrap_or_else(|| engine.transport_pulse());
        if state.running
            && let Some(phrase) = &self.take
        {
            let start = *self.start_pulse.get_or_insert(self.pulse);
            if self.pulse.saturating_sub(start) >= phrase.motion.span() {
                self.finish_pending = true;
            }
            self.last_capture_time = (((engine.upcoming_fraction(state) * 256.) as u64)
                % (phrase.motion.span() * 256)) as u32;
        }
        if self.finish_pending && !self.pending {
            self.finish_pending = false;
            self.recording_jam = None;
            if let Some(mut phrase) = self.take.take() {
                if phrase.notes.iter().all(|n| *n == 0)
                    && !(phrase.motion_only && self.motion_touched)
                {
                    bus.empty.store(true, Ordering::Release);
                } else if self.sounding.is_some()
                    && !phrase.motion.strokes.record(self.last_capture_time, 0)
                {
                    bus.overflow.store(true, Ordering::Release);
                } else {
                    phrase.motion.strokes.finish();
                    phrase.motion.finish();
                    let _ = bus.phrases.force_push(phrase);
                }
            }
        }
        engine.set_live_expression(
            self.take
                .as_ref()
                .filter(|p| p.motion_only && self.motion_touched)
                .map(|p| p.voice),
        );
        engine.set_jam_track(
            self.recording_jam
                .or_else(|| self.selected.filter(|_| !self.lifted).map(|s| s.0)),
        );
        if self.selected.is_none() && self.take.is_none() {
            return;
        }
        if let Some(phrase) = &mut self.take
            && pulse.is_some()
        {
            phrase.motion.sample(
                if phrase.motion_only {
                    self.pulse.wrapping_add(phrase.motion.span())
                        - engine
                            .loop_origin(phrase.voice, state.jam.slots[phrase.voice])
                            .min(self.pulse)
                } else {
                    self.pulse
                },
                phrase.motion.axis.get(state.channels[phrase.voice]),
            );
        }
        let Some((voice, pitch, grid, hits)) = self.selected else {
            return;
        };
        if self.lifted && !self.pending {
            if let Some(phrase) = &mut self.take
                && self.sounding.is_some()
                && !phrase.motion.strokes.record(self.last_capture_time, 0)
            {
                self.take = None;
                self.recording_jam = None;
                bus.overflow.store(true, Ordering::Release);
            }
            self.release(engine);
            self.selected = None;
            return;
        }
        let due = self.pending
            && (grid == 0 || !state.running || pulse.is_some_and(|p| p % u64::from(grid) == 0));
        let interval = if self.rhythmic { u64::from(grid) } else { 24 };
        let repeat = hits > 0
            && (self.rhythmic || grid == 0)
            && pulse.is_some_and(|p| {
                p % interval == 0
                    && (p.saturating_sub(interval - 1).div_ceil(24)..=p / 24)
                        .any(|step| music::generative::euclidean(step, 16, hits, 0))
            });
        if due || (!self.pending && repeat) {
            self.release(engine);
            self.edges[1] = Some((voice, pitch, 104));
            engine.live_note(voice, pitch, 104);
            self.sounding = Some((voice, pitch));
            self.pending = false;
            if let Some(phrase) = &mut self.take
                && phrase.voice == voice
            {
                let step = (self.pulse + 12) / 24;
                let i = (step % u64::from(phrase.motion.length)) as usize;
                phrase
                    .motion
                    .sample(self.pulse, phrase.motion.axis.get(state.channels[voice]));
                phrase.notes[i] = pitch;
                phrase.offsets[i] = ((self.pulse % 24) as i8 + 12) % 24 - 12;
                if !phrase.motion.strokes.record(self.last_capture_time, pitch) {
                    self.take = None;
                    self.recording_jam = None;
                    bus.overflow.store(true, Ordering::Release);
                }
            }
        }
    }
}

impl Controls {
    pub fn play_key(&self) -> Key {
        let channel = self.sound.channels[self.voice];
        if channel.pitch_mode == PitchMode::Local {
            channel.key
        } else {
            self.sound.key
        }
    }
    fn play_chord(&self) -> Triad {
        let key = self.play_key();
        self.pad.tracks[self.voice].chord.unwrap_or(Triad {
            root: key.root,
            minor: matches!(
                key.scale,
                Scale::Minor
                    | Scale::MinorPentatonic
                    | Scale::Dorian
                    | Scale::Phrygian
                    | Scale::Locrian
            ),
        })
    }
    pub fn pad_notes(&self) -> Vec<u8> {
        let notes: Vec<u8> = if self.view == View::Omnichord {
            (0..6).map(|i| self.play_chord().string(i)).collect()
        } else {
            keybed(self.play_key())
        };
        let shift = i16::from(self.pad.tracks[self.voice].octave) * 12;
        notes
            .into_iter()
            .map(|n| (i16::from(n) + shift) as u8)
            .collect()
    }
    pub fn play_title(&self) -> String {
        if self.view == View::Jam {
            format!(
                "{} {}",
                ROOTS[self.play_key().root as usize],
                self.play_key().scale.name()
            )
        } else {
            self.play_chord().label()
        }
    }
    pub fn play_touch(&mut self, x: i32, y: i32, p: &Parameters) {
        let chord = self.view == View::Omnichord;
        self.pad.notice = None;
        if self.pad.center {
            self.pad.suppress_touch = true;
            let anchor = self.pad.octave_anchor.get_or_insert(y);
            if (y - *anchor).abs() >= 28 {
                let octave = &mut self.pad.tracks[self.voice].octave;
                *octave = (*octave + (y - *anchor).signum() as i8).clamp(-2, 3);
                *anchor = y;
            }
            return;
        }
        if self.pad.suppress_touch {
            return;
        }
        if self.pad.armed {
            self.sound.running = true;
            self.pad.armed = false;
        }
        let notes = self.pad_notes();
        if notes.is_empty() {
            return;
        }
        let slot = (x.clamp(0, 100) as usize * notes.len() / 101).min(notes.len() - 1);
        let old = self.pad.contact.replace(slot);
        let track = self.pad.tracks[self.voice];
        let value = track.map_y(y);
        track.axis.set(&mut self.sound.channels[self.voice], value);
        if let Some(second) = track.secondary {
            second.set(&mut self.sound.channels[self.voice], value);
        }
        if self.pad.capturing && self.pad.motion_only {
            if old.is_none() {
                p.pad.send(Command::MotionTouch);
            }
            return;
        }
        let send = |i: usize| {
            p.pad.send(Command::Note {
                voice: self.voice,
                pitch: notes[i],
                grid: if chord { 0 } else { GRIDS[self.pad.grid].0 },
                hits: self.pad.tracks[self.voice].hits[usize::from(chord)],
            })
        };
        if !chord {
            if old != Some(slot) {
                let grid = GRIDS[self.pad.grid].0;
                if old.is_some() && grid != 0 && self.sound.running {
                    p.pad.send(Command::Retune(notes[slot]));
                } else {
                    p.pad.send(Command::Jam {
                        voice: self.voice,
                        pitch: notes[slot],
                        grid,
                        hits: self.pad.tracks[self.voice].hits[0],
                    });
                }
            }
            return;
        }
        if old != Some(slot) {
            if let Some(from) = old.filter(|_| chord) {
                if slot > from {
                    for i in from + 1..=slot {
                        send(i);
                    }
                } else {
                    for i in (slot..from).rev() {
                        send(i);
                    }
                }
            } else {
                send(slot);
            }
        }
    }
    pub fn play_info(&self) -> String {
        let chord = self.view == View::Omnichord;
        let n = self.pad.tracks[self.voice].hits[usize::from(chord)];
        if let Some(message) = self.pad.notice {
            return message.into();
        }
        if self.pad.loops && !self.pad.settings {
            return format!("{}   ← → loop   ↑ ↓ track", self.channel_names[self.voice]);
        }
        if self.pad.settings {
            let key = self.play_key();
            return match self.pad.setting {
                13 => format!("Launch grid   {}", self.sound.jam.grids[self.voice].name()),
                17 => format!("Y curve   {}", self.pad.tracks[self.voice].curve.name()),
                15 => format!(
                    "Capture    {}",
                    if self.pad.motion_only {
                        "Y motion only"
                    } else {
                        "Notes + Y"
                    }
                ),
                16 => {
                    if self.pad.confirm_archive {
                        "OK again: discard last slot".into()
                    } else {
                        "OK: discard last unused slot".into()
                    }
                }
                14 => {
                    if self.sound.jam.motion[self.voice].is_some_and(|m| m.strokes.count > 0) {
                        "OK: Restart captured loop".into()
                    } else {
                        "Restart: capture a loop first".into()
                    }
                }
                9 => format!(
                    "Second Y   {}",
                    self.pad.tracks[self.voice]
                        .secondary
                        .map_or("Off", |a| a.name())
                ),
                10 => format!("Y bottom    {}%", self.pad.tracks[self.voice].low),
                11 => format!("Y top    {}%", self.pad.tracks[self.voice].high),
                12 => format!(
                    "Scene capture    {}",
                    if self.pad.scene_keep & (1 << self.voice) == 0 {
                        "Include track"
                    } else {
                        "Keep current"
                    }
                ),
                8 => format!(
                    "Capture length    {} bars",
                    self.pad.tracks[self.voice].bars
                ),
                7 => format!("Y assignment   {}", self.pad.tracks[self.voice].axis.name()),
                0 => format!("Touch quantise   {}", GRIDS[self.pad.grid].1),
                1 => format!("Shuffle   {}%", self.sound.swing),
                2 => format!("Scale   {}", key.scale.name()),
                3 => format!("Root   {}", ROOTS[key.root as usize]),
                6 => format!("Tempo   {} BPM", self.sound.tempo),
                5 => {
                    if self.pad.last_capture.is_some() {
                        "OK: Undo last pad capture".into()
                    } else {
                        "No pad capture to undo".into()
                    }
                }
                _ => format!("Instrument   {}", self.channel_names[self.voice]),
            };
        }
        if self.pad.center {
            return format!("Octave {:+}   ↑↓ slide", self.pad.tracks[self.voice].octave);
        }
        if self.pad.capturing {
            return if self.pad.armed {
                "Armed · touch to start"
            } else {
                "Recording · release PTT to keep"
            }
            .into();
        }
        if !chord {
            return format!(
                "{}   {n}/16   Y {} {}",
                self.play_title(),
                self.pad.tracks[self.voice].axis.name(),
                self.pad.tracks[self.voice]
                    .axis
                    .get(self.sound.channels[self.voice])
            );
        }
        if chord && self.pad.explore {
            let c = self.play_chord();
            format!(
                "← {}    ↑ {}    → {}    ↓ Retrace",
                c.neighbour(2).label(),
                c.neighbour(0).label(),
                c.neighbour(3).label()
            )
        } else {
            format!(
                "←→ {}   ↑↓ {}",
                if chord { "Chord" } else { "Track" },
                if n == 0 {
                    "Manual".into()
                } else {
                    format!("{n}/16")
                }
            )
        }
    }
    pub fn play_button(&mut self, code: i32, p: &Parameters) {
        let chord = self.view == View::Omnichord;
        self.pad.notice = None;
        if code != 11 {
            self.pad.confirm_archive = false;
        }
        if code == 9 && self.pad.armed {
            self.sound.running = true;
            self.pad.armed = false;
            return;
        }
        if self.pad.capturing && !matches!(code, 0..=3 | 11) {
            return;
        }
        if self.pad.scenes && !self.pad.settings {
            self.loop_scene_button(code);
            return;
        }
        if self.pad.loops && !self.pad.settings {
            match code {
                0 | 1 => {
                    let n = self.sound.active_channels();
                    self.voice = (self.voice + if code == 0 { n - 1 } else { 1 }) % n;
                    self.pad.cursor = self.sound.jam.slots[self.voice].max(1);
                }
                2 | 3 => {
                    let n = self.pad.banks[self.voice].len().max(1) as i32;
                    self.pad.cursor = (1
                        + (i32::from(self.pad.cursor.max(1)) - 1 + if code == 2 { -1 } else { 1 })
                            .rem_euclid(n)) as u8;
                }
                11 => self.launch_loop(self.pad.cursor),
                4 | 5 => self.pad.loops = false,
                6 => {
                    self.pad.scenes = true;
                    self.pad.confirm_scene = false;
                }
                8 => {
                    self.pad.settings = true;
                    self.pad.setting = 7;
                }
                9 => self.sound.running = !self.sound.running,
                _ => {}
            }
            return;
        }
        if self.pad.settings && code <= 3 {
            if code < 2 {
                self.pad.setting = (self.pad.setting + if code == 0 { 17 } else { 1 }) % 18;
            } else {
                let d = if code == 2 { -1 } else { 1 };
                let key = if self.sound.channels[self.voice].pitch_mode == PitchMode::Local {
                    &mut self.sound.channels[self.voice].key
                } else {
                    &mut self.sound.key
                };
                match self.pad.setting {
                    0 => {
                        self.pad.grid =
                            (self.pad.grid as i32 + d).rem_euclid(GRIDS.len() as i32) as usize
                    }
                    1 => self.sound.swing = (i32::from(self.sound.swing) + d).clamp(50, 75) as u8,
                    2 => {
                        let i = Scale::ALL.iter().position(|s| s == &key.scale).unwrap_or(0);
                        key.scale =
                            Scale::ALL[(i as i32 + d).rem_euclid(Scale::ALL.len() as i32) as usize];
                    }
                    3 => key.root = (i32::from(key.root) + d).rem_euclid(12) as u8,
                    4 => {
                        self.pad.history.clear();
                        self.voice = (self.voice as i32 + d)
                            .rem_euclid(self.sound.active_channels() as i32)
                            as usize
                    }
                    9 => {
                        let second = &mut self.pad.tracks[self.voice].secondary;
                        let choices = &music::jam::Axis::ALL;
                        let i = (second.map_or(0, |a| a as i32 + 1) + d)
                            .rem_euclid(choices.len() as i32 + 1);
                        *second = i
                            .checked_sub(1)
                            .and_then(|j| choices.get(j as usize))
                            .copied();
                    }
                    10 | 11 => {
                        let t = &mut self.pad.tracks[self.voice];
                        let endpoint = if self.pad.setting == 10 {
                            &mut t.low
                        } else {
                            &mut t.high
                        };
                        *endpoint = (i32::from(*endpoint) + 5 * d).clamp(0, 100) as u8;
                    }
                    17 => {
                        let curve = &mut self.pad.tracks[self.voice].curve;
                        *curve = music::modulation::Curve::ALL
                            [(*curve as i32 + d).rem_euclid(3) as usize];
                    }
                    15 => self.pad.motion_only = !self.pad.motion_only,
                    13 => {
                        let grid = &mut self.sound.jam.grids[self.voice];
                        *grid =
                            music::jam::LaunchGrid::ALL[(*grid as i32 + d).rem_euclid(5) as usize];
                    }
                    12 => self.pad.scene_keep ^= 1 << self.voice,
                    8 => {
                        let bars = &mut self.pad.tracks[self.voice].bars;
                        *bars = if d < 0 {
                            (*bars / 2).max(1)
                        } else {
                            (*bars * 2).min(8)
                        };
                    }
                    7 => {
                        let axis = &mut self.pad.tracks[self.voice].axis;
                        *axis = music::jam::Axis::ALL[(*axis as i32 + d)
                            .rem_euclid(music::jam::Axis::ALL.len() as i32)
                            as usize];
                    }
                    6 => music::Parameter::Tempo.adjust(&mut self.sound, self.voice, d as i16),
                    _ => {}
                }
            }
            return;
        }
        let previous_chord = chord.then(|| self.play_chord());
        match code {
            4 | 6 if self.pad.settings => self.pad.settings = false,
            6 => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.center = false;
                self.pad.loops = true;
                self.pad.cursor = self.sound.jam.slots[self.voice].max(1);
            }
            4 => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.capturing = false;
                self.open_views();
            }
            8 if !self.pad.settings => self.sound.jam.stopped ^= 1 << self.voice,
            8 => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.capturing = false;
                self.pad.settings = !self.pad.settings;
            }
            9 => self.sound.running = !self.sound.running,
            11 if self.pad.settings && self.pad.setting == 16 => {
                let v = self.voice;
                let slot = self.pad.banks[v].len() as u8;
                if slot < 2
                    || self.sound.jam.slots[v] == slot
                    || self.pad.sounding[v] == slot
                    || self
                        .scene_patterns
                        .iter()
                        .flatten()
                        .any(|s| s.uses_loop(v, slot))
                {
                    self.pad.notice = Some("Active or scene slot · kept");
                } else if self.pad.confirm_archive {
                    self.pad.banks[v].pop();
                    self.pad.last_capture = None;
                    self.pad.cursor = self.pad.cursor.min(slot - 1);
                    self.pad.confirm_archive = false;
                    self.pad.notice = Some("Last slot discarded");
                } else {
                    self.pad.confirm_archive = true;
                }
            }
            11 if self.pad.settings && self.pad.setting == 14 => {
                if self.sound.jam.motion[self.voice].is_some_and(|m| m.strokes.count > 0) {
                    self.sound.jam.restarts[self.voice] =
                        self.sound.jam.restarts[self.voice].wrapping_add(1);
                    self.sound.jam.stopped &= !(1 << self.voice);
                    self.pad.settings = false;
                }
            }
            11 if self.pad.settings && self.pad.setting == 5 => {
                if let Some(v) = self.pad.last_capture.take() {
                    self.undo_pad_capture(*v);
                }
            }
            5 if !self.pad.capturing => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.settings = false;
                self.view = if chord { View::Jam } else { View::Omnichord };
            }
            11 if self.pad.settings => self.pad.settings = false,
            11 if chord => self.pad.explore = !self.pad.explore,
            0..=3 if chord && self.pad.explore => {
                if code == 1 {
                    if let Some(last) = self.pad.history.pop() {
                        self.pad.tracks[self.voice].chord = Some(last);
                    }
                } else {
                    if self.pad.history.len() == 64 {
                        self.pad.history.remove(0);
                    }
                    self.pad.history.push(self.play_chord());
                    self.pad.tracks[self.voice].chord =
                        Some(self.play_chord().neighbour(code as u8));
                }
            }
            0 | 1 => {
                let n = &mut self.pad.tracks[self.voice].hits[usize::from(chord)];
                *n = if code == 0 {
                    n.saturating_add(1).min(16)
                } else {
                    n.saturating_sub(1)
                };
                p.pad.send(Command::Density(*n));
            }
            2 | 3 if chord => {
                let bank = [
                    (0, false),
                    (2, true),
                    (4, true),
                    (5, false),
                    (7, false),
                    (9, true),
                ];
                let key = self.play_key().root;
                let index = bank
                    .iter()
                    .position(|(r, m)| {
                        (r + key) % 12 == self.play_chord().root && *m == self.play_chord().minor
                    })
                    .unwrap_or(0);
                let (offset, minor) = bank[(index + if code == 2 { 5 } else { 1 }) % 6];
                self.pad.tracks[self.voice].chord = Some(Triad {
                    root: (key + offset) % 12,
                    minor,
                });
                self.pad.history.clear();
            }
            2 | 3 if !self.pad.capturing => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.history.clear();
                self.voice = (self.voice
                    + if code == 2 {
                        self.sound.active_channels() - 1
                    } else {
                        1
                    })
                    % self.sound.active_channels();
            }
            _ => {}
        }
        if let (Some(previous), Some(slot)) = (previous_chord, self.pad.contact)
            && previous != self.play_chord()
        {
            p.pad.send(Command::Retune(self.pad_notes()[slot]));
        }
    }
}

/// Keep both versions off the UI clock. The underlying track advances through rests and stops.
#[derive(Default)]
pub struct Launches {
    waiting: [Option<(u8, music::jam::Version)>; music::VOICES],
}
impl Launches {
    pub fn receive(
        &mut self,
        old: &music::Performance,
        next: &mut music::Performance,
        reset: bool,
    ) {
        for (v, pending) in self.waiting.iter_mut().enumerate() {
            let target = next.jam.slots[v];
            if !reset && next.running && target != old.jam.slots[v] {
                *pending = Some((target, music::jam::Version::capture(next, v)));
                music::jam::Version::capture(old, v).apply(next, v);
                next.jam.slots[v] = old.jam.slots[v];
            } else {
                *pending = None;
            }
        }
    }
    pub fn advance(&mut self, engine: &engine::Engine, state: &mut music::Performance) {
        if self.waiting.iter().all(Option::is_none) {
            return;
        }
        let pulse = engine.upcoming_pulse(state);
        for (v, req) in self.waiting.iter_mut().enumerate() {
            if (!state.running
                || state.jam.grids[v].due(
                    pulse,
                    state,
                    v,
                    engine.loop_origin(v, state.jam.slots[v]),
                ))
                && let Some((slot, version)) = req.take()
            {
                version.apply(state, v);
                state.jam.slots[v] = slot;
            }
        }
    }
}

impl Controls {
    fn save_working_loop(&mut self) {
        let v = self.voice;
        let current = music::jam::Version::capture(&self.sound, v);
        let bank = &mut self.pad.banks[v];
        if bank.is_empty() {
            bank.push(current);
            self.sound.jam.slots[v] = 1;
        } else if let Some(slot) = usize::from(self.sound.jam.slots[v])
            .checked_sub(1)
            .and_then(|i| bank.get_mut(i))
        {
            *slot = current;
        }
    }
    pub fn keep_capture(&mut self, phrase: Phrase) {
        let v = phrase.voice;
        if self.pad.banks[v].len() >= music::jam::SLOTS {
            self.pad.notice = Some("Bank full · current loop kept");
            return;
        }
        let before = music::jam::Version::capture(&self.sound, v);
        let previous_slot = self.sound.jam.slots[v].max(1);
        let bank = &mut self.pad.banks[v];
        if bank.is_empty() {
            bank.push(before);
        } else if let Some(i) = self.sound.jam.slots[v].checked_sub(1) {
            bank[usize::from(i)] = before;
        }
        let _: Result<(), ()> = self.edit_written_step(v, |s| {
            phrase.apply(s);
            Ok(())
        });
        let after = music::jam::Version::capture(&self.sound, v);
        self.pad.banks[v].push(after);
        self.sound.jam.slots[v] = self.pad.banks[v].len() as u8;
        self.sound.jam.stopped &= !(1 << v);
        self.pad.notice = Some("Saved · View for loops");
        self.pad.last_capture = Some(Box::new(CaptureUndo {
            voice: v,
            before: before.phrase,
            after: after.phrase,
            transpose: before.transpose,
            pitch_mode: before.pitch_mode,
            previous_motion: before.motion,
            previous_slot,
        }));
    }
    fn launch_loop(&mut self, slot: u8) {
        let v = self.voice;
        let requested = self.sound.jam.slots[v];
        let sounding = self.pad.sounding[v].max(1);
        self.save_working_loop();
        let slot = if requested == slot && sounding != requested && sounding != 0 {
            sounding
        } else {
            slot.max(1)
        };
        if let Some(version) = self.pad.banks[v].get(usize::from(slot - 1)) {
            version.apply(&mut self.sound, v);
            self.sound.jam.slots[v] = slot;
            self.sound.jam.stopped &= !(1 << v);
        }
    }
    pub fn loop_status(&self) -> String {
        let v = self.voice;
        let id = self.sound.jam.slots[v];
        let bit = 1 << v;
        let state = if self.sound.running && (self.sound.jam.stopped ^ self.pad.stopped) & bit != 0
        {
            if self.sound.jam.stopped & bit != 0 {
                "→stop"
            } else {
                "→start"
            }
        } else if self.sound.running && self.pad.sounding[v].max(1) != id.max(1) {
            "queued"
        } else if self.sound.jam.stopped & (1 << v) != 0 {
            "off"
        } else {
            "on"
        };
        format!("{} {} {}", self.channel_names[v], slot_name(id), state)
    }
    pub fn loop_rows(&self) -> Vec<slint::SharedString> {
        if self.pad.scenes {
            return (0..4)
                .map(|i| {
                    let bars = self
                        .scene_chain
                        .iter()
                        .find(|s| usize::from(s.slot) == i + 1)
                        .map_or(1, |s| s.hold_bars);
                    let state = if self.pad.confirm_scene && i == self.scene_slot {
                        "PTT again to replace"
                    } else if self.queued_slot == Some(i) {
                        "Queued"
                    } else if self.mixer_scenes[i].is_none() {
                        "Empty · PTT saves"
                    } else if self.last_recalled_slot == Some(i) {
                        "Playing"
                    } else {
                        "Ready"
                    };
                    format!("Scene {}     {} bars     {}", i + 1, bars, state).into()
                })
                .collect();
        }
        if !self.pad.loops {
            return Vec::new();
        }
        let start = self.voice / 4 * 4;
        (start..self.sound.active_channels().min(start + 4))
            .map(|v| {
                let active = self.pad.sounding[v];
                let wanted = self.sound.jam.slots[v];
                let n = self.pad.banks[v].len().max(1);
                let cursor = if v == self.voice {
                    self.pad.cursor.max(1)
                } else {
                    wanted.max(1)
                };
                let first = (usize::from(cursor) - 1) / 4 * 4 + 1;
                let slots = (first..=n.min(first + 3))
                    .map(|i| {
                        if i == usize::from(cursor) && v == self.voice {
                            format!("[{}]", slot_name(i as u8))
                        } else {
                            slot_name(i as u8).to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                let state = if self.sound.running
                    && (self.sound.jam.stopped ^ self.pad.stopped) & (1 << v) != 0
                {
                    if self.sound.jam.stopped & (1 << v) != 0 {
                        "→stop".into()
                    } else {
                        "→start".into()
                    }
                } else if self.sound.jam.stopped & (1 << v) != 0 {
                    "off".into()
                } else if active != wanted {
                    format!("→{}", slot_name(wanted))
                } else {
                    format!("▶{}", slot_name(active))
                };
                format!("{}   {}    {}", self.channel_names[v], state, slots).into()
            })
            .collect()
    }
}
fn slot_name(id: u8) -> char {
    char::from(b'A' + id.saturating_sub(1).min(15))
}

impl Controls {
    pub(crate) fn loop_scene_button(&mut self, code: i32) {
        if code != 12 {
            self.pad.confirm_scene = false;
        }
        let slot = self.scene_slot;
        match code {
            4 | 5 => self.pad.scenes = false,
            0 | 1 => self.scene_slot = (slot + if code == 0 { 3 } else { 1 }) % 4,
            2 | 3 if self.chain_id() == 0 => {
                if let Some(step) = self
                    .scene_chain
                    .iter_mut()
                    .find(|s| usize::from(s.slot) == slot + 1)
                {
                    step.hold_bars = (i16::from(step.hold_bars) + if code == 2 { -1 } else { 1 })
                        .clamp(1, 64) as u8;
                }
            }
            11 => {
                self.stop_chain();
                let timing = if self.sound.running {
                    music::scene::RecallTime::Bar
                } else {
                    music::scene::RecallTime::Immediate
                };
                self.recall_slot_at(slot, self.voice, timing);
            }
            12 if self.chain_id() == 0 => {
                if self.mixer_scenes[slot].is_some() && !self.pad.confirm_scene {
                    self.pad.confirm_scene = true;
                    return;
                }
                self.pad.confirm_scene = false;
                self.capture_scene(slot, music::scene::MixScope::Phrases, self.voice);
                self.scene_patterns[slot] = Some(
                    music::scene_patterns::ScenePatterns::performance_scene(
                        &self.sound,
                        self.pad.scene_keep,
                    )
                    .into(),
                );
                if !self
                    .scene_chain
                    .iter()
                    .any(|s| usize::from(s.slot) == slot + 1)
                    && self.scene_chain.len() < music::scene_chain::MAX_STEPS
                {
                    // Extend a repeating chain. Preserve user-authored stops and transitions.
                    if let Some(last) = self.scene_chain.last_mut()
                        && last.follow == music::scene_chain::Follow::Restart
                    {
                        last.follow = music::scene_chain::Follow::Next;
                    }
                    self.scene_chain.push(music::scene_chain::ChainStep {
                        slot: slot as u8 + 1,
                        follow: music::scene_chain::Follow::Restart,
                        ..Default::default()
                    });
                }
            }
            8 => {
                if self.chain_id() != 0 {
                    self.stop_chain();
                } else if let Err(e) = self.start_chain(true) {
                    self.status = e.into();
                }
            }
            9 => self.sound.running = !self.sound.running,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{Engine, SAMPLE_RATE};
    use music::{Performance, control_clock::BLOCK};
    #[test]
    fn short_touch_waits_for_the_swung_grid_then_releases_and_records() {
        let bus = Bus::default();
        let mut player = Player::default();
        let mut engine = Engine::new(3576);
        let state = Performance {
            tempo: 120,
            swing: 60,
            running: true,
            ..Performance::default()
        };
        let mut strikes = Vec::new();
        let mut releases = Vec::new();
        for frame in (0..(SAMPLE_RATE as usize / 4)).step_by(BLOCK) {
            if frame == BLOCK * 8 {
                bus.send(Command::Capture(2, Default::default(), None, 16, false));
                bus.send(Command::Note {
                    voice: 2,
                    pitch: 60,
                    grid: 24,
                    hits: 0,
                });
                bus.send(Command::Lift);
            }
            player.block(&bus, &mut engine, &state);
            for (_, _, velocity) in player.edges.into_iter().flatten() {
                if velocity == 0 {
                    releases.push(frame)
                } else {
                    strikes.push(frame)
                }
            }
            for _ in 0..BLOCK {
                engine.frame(&state);
            }
        }
        assert_eq!(strikes.len(), 1);
        assert!(strikes[0].abs_diff(SAMPLE_RATE as usize * 150 / 1000) <= BLOCK);
        assert_eq!(releases, [strikes[0] + BLOCK]);
        bus.send(Command::Finish);
        player.block(&bus, &mut engine, &state);
        let phrase = bus.phrases.pop().unwrap();
        assert_eq!(phrase.notes[1], 60);
        assert_eq!(phrase.offsets[1], 0);
    }

    #[test]
    fn jam_records_only_euclidean_attacks_with_the_current_pitch_and_timbre() {
        let mut c = Controls::default();
        c.view = View::Jam;
        let v = c.voice;
        c.sound.running = true;
        c.pad.tracks[v].hits[0] = 3;
        c.pad.tracks[v].axis = music::jam::Axis::Timbre;
        let p = Parameters::new(c.sound);
        let mut engine = Engine::new(7);
        let mut player = Player::default();
        p.pad
            .send(Command::Capture(v, Default::default(), None, 16, false));
        c.play_touch(0, 20, &p);
        let mut struck = vec![];
        let mut moved = false;
        while engine.transport_step() < 15 {
            if engine.transport_step() == 8 && !moved {
                c.play_touch(50, 80, &p);
                moved = true;
            }
            player.block(&p.pad, &mut engine, &c.sound);
            if let Some((_, pitch, _)) = player.edges[1] {
                struck.push(pitch);
            }
            for _ in 0..BLOCK {
                engine.frame(&c.sound);
            }
        }
        p.pad.send(Command::Finish);
        player.block(&p.pad, &mut engine, &c.sound);
        let take = p.pad.phrases.pop().unwrap();
        // Capture and touch arrive on consecutive audio blocks, just after step zero.
        assert_eq!(
            struck,
            [c.pad_notes()[0], c.pad_notes()[c.pad.contact.unwrap()]]
        );
        assert_eq!(take.notes.iter().filter(|n| **n > 0).count(), 2);
        assert_eq!(
            (take.motion.value(6 * 24), take.motion.value(11 * 24)),
            (20, 80)
        );
        c.pad.center = true;
        c.play_touch(50, 10, &p);
        c.play_touch(50, 50, &p);
        assert_eq!(c.pad.tracks[v].octave, 1);
        assert!(p.pad.events.is_empty());
    }

    #[test]
    fn strumming_both_directions_emits_every_crossed_string_once() {
        let mut c = Controls::default();
        c.view = View::Omnichord;
        c.pad.tracks[c.voice].chord = Some(Triad::default());
        let p = Parameters::new(c.sound);
        for (x, y) in [(0, 20), (100, 20), (100, 90), (40, 90)] {
            c.play_touch(x, y, &p);
        }
        let mut keys = Vec::new();
        while let Ok((_, Command::Note { pitch, .. })) = p.pad.events.pop() {
            keys.push(pitch);
        }
        assert_eq!(keys, [48, 52, 55, 60, 64, 67, 64, 60, 55]);
        c.play_button(3, &p);
        assert!(matches!(p.pad.events.pop(), Ok((_, Command::Retune(57)))));
        assert!(p.pad.events.is_empty());
    }
}
