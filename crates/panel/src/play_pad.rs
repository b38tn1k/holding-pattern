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
    pub tracks: [music::chord_pad::Track; music::VOICES],
    pub last_capture: Option<Box<CaptureUndo>>,
    pub history: Vec<Triad>,
    pub explore: bool,
    pub settings: bool,
    pub setting: usize,
    pub grid: usize,
    pub contact: Option<usize>,
    pub capturing: bool,
    pub center: bool,
    pub octave_anchor: Option<i32>,
    pub suppress_touch: bool,
}

pub struct CaptureUndo {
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
    Capture(usize, bool),
    Finish,
}

#[derive(Clone, Copy, Default)]
pub struct Phrase {
    pub voice: usize,
    pub notes: [u8; 16],
    pub timbre: [u8; 16],
    pub offsets: [i8; 16],
}
impl Phrase {
    pub fn apply(self, s: &mut music::Performance) {
        let v = self.voice;
        let mut notes = music::pattern::Pattern::default();
        notes.0[..16].copy_from_slice(&self.notes);
        s.patterns[v] = Some(notes);
        s.generator_mask &= !(1 << v);
        s.lengths[v] = 16;
        s.offsets[v] = 0;
        let ch = &mut s.channels[v];
        ch.rotation = 0;
        ch.trigger_chance = 100;
        ch.ratchet_shift = 0;
        ch.transpose = 0;
        ch.pattern_source = music::pattern::PatternSource::Written;
        ch.pitch_mode = PitchMode::Bypass;
        ch.rate = music::sequencing::TrackRate::Sixteenth;
        s.expression[v] = Default::default();
        for i in 0..16 {
            s.expression[v].timing.0[i] = (self.offsets[i] + 12) as u8;
            s.expression[v].locks.timbre.0[i] = self.timbre[i];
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
}
impl Default for Bus {
    fn default() -> Self {
        Self {
            events: ConcurrentQueue::bounded(128),
            generation: 0.into(),
            phrases: ConcurrentQueue::bounded(8),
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
    jam: bool,
    recording_jam: Option<usize>,
    lifted: bool,
    take: Option<Phrase>,
    finish_pending: bool,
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
                    self.jam = true;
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
                    self.jam = false;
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
                Command::Capture(v, jam) => {
                    self.recording_jam = jam.then_some(v);
                    self.take = Some(Phrase {
                        voice: v,
                        ..Default::default()
                    })
                }
                Command::Finish => self.finish_pending = true,
            }
        }
        if self.finish_pending && !self.pending {
            self.finish_pending = false;
            self.recording_jam = None;
            if let Some(phrase) = self.take.take()
                && phrase.notes.iter().any(|n| *n != 0)
            {
                let _ = bus.phrases.force_push(phrase);
            }
        }
        engine.set_jam_track(self.recording_jam.or_else(|| {
            self.selected
                .filter(|_| self.jam && !self.lifted)
                .map(|s| s.0)
        }));
        if self.selected.is_none() && self.take.is_none() {
            return;
        }
        let pulse = engine.upcoming_pulse(state);
        self.pulse = pulse.unwrap_or_else(|| engine.transport_pulse());
        let Some((voice, pitch, grid, hits)) = self.selected else {
            return;
        };
        if self.lifted && !self.pending {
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
                let i = (step % 16) as usize;
                phrase.notes[i] = pitch;
                phrase.offsets[i] = ((self.pulse % 24) as i8 + 12) % 24 - 12;
                phrase.timbre[i] = state.channels[voice].timbre + 1;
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
        let notes = self.pad_notes();
        if notes.is_empty() {
            return;
        }
        let slot = (x.clamp(0, 100) as usize * notes.len() / 101).min(notes.len() - 1);
        let old = self.pad.contact.replace(slot);
        self.sound.channels[self.voice].timbre = y.clamp(0, 100) as u8;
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
        if self.pad.settings {
            let key = self.play_key();
            return match self.pad.setting {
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
            return "Recording  ·  release PTT to keep".into();
        }
        if !chord {
            return format!(
                "{}   {n}/16   Y Timbre {}",
                self.play_title(),
                self.sound.channels[self.voice].timbre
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
        if self.pad.settings && code <= 3 {
            if code < 2 {
                self.pad.setting = (self.pad.setting + if code == 0 { 6 } else { 1 }) % 7;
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
                    6 => music::Parameter::Tempo.adjust(&mut self.sound, self.voice, d as i16),
                    _ => {}
                }
            }
            return;
        }
        let previous_chord = chord.then(|| self.play_chord());
        match code {
            4 | 6 if self.pad.settings => self.pad.settings = false,
            4 | 6 => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.capturing = false;
                self.open_views();
            }
            8 => {
                p.pad.cancel();
                self.pad.contact = None;
                self.pad.capturing = false;
                self.pad.settings = !self.pad.settings;
            }
            9 => self.sound.running = !self.sound.running,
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
                bus.send(Command::Capture(2, false));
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
        let p = Parameters::new(c.sound);
        let mut engine = Engine::new(7);
        let mut player = Player::default();
        p.pad.send(Command::Capture(v, true));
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
        assert_eq!((take.timbre[6], take.timbre[11]), (21, 81));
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
