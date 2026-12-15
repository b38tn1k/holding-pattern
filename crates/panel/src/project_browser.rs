//! Named, portable project and pattern copies in the application data directory.
use super::{name_editor, project_file};
use crate::{controls::Controls, storage};
use std::{io, path::PathBuf};

use music::pattern::InstrumentPhrase;

pub(super) const SLOTS: usize = 16;

#[derive(Clone, Copy, PartialEq)]
pub enum Library {
    Projects,
    Patterns(usize),
    Instruments(usize),
}

struct Morph {
    voice: usize,
    original: InstrumentPhrase,
    target: Option<InstrumentPhrase>,
    amount: u8,
    strategy: music::morph::Strategy,
    draw: u64,
    sweep: Option<music::morph::Sweep>,
}

pub struct Browser {
    pub(crate) loaded_project: bool,
    morph: Option<Box<Morph>>,
    library: Library,
    slot: usize,
    draft: String,
    cursor: Option<usize>,
    selected: String,
    confirm_replace: bool,
}

fn next_sweep_id() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Browser {
    pub fn active_morph(
        &self,
        playback: Option<&music::playback::PlaybackCheckpoint>,
    ) -> Option<Box<music::project::ActiveMorph>> {
        let morph = self.morph.as_ref()?;
        let mut sweep = morph.sweep?;
        if let Some((id, phase)) = playback.and_then(|saved| saved.sweep)
            && id == sweep.id
        {
            sweep.resume = Some(phase);
        }
        sweep.id = 0;
        Some(Box::new(music::project::ActiveMorph {
            sweep,
            slot: self.slot,
            name: self.selected.clone(),
            draw: morph.draw,
        }))
    }
    pub fn from_active(active: music::project::ActiveMorph) -> Self {
        let mut sweep = active.sweep;
        sweep.id = next_sweep_id();
        let mut browser = Self::new(Library::Patterns(sweep.voice), "");
        browser.slot = active.slot;
        browser.selected = active.name;
        browser.morph = Some(Box::new(Morph {
            voice: sweep.voice,
            original: sweep.a,
            target: Some(sweep.b),
            amount: sweep.resume.map_or(sweep.from, |p| p.position),
            strategy: sweep.strategy,
            draw: active.draw,
            sweep: Some(sweep),
        }));
        browser
    }

    pub fn new(library: Library, name: &str) -> Self {
        let mut browser = Self {
            loaded_project: false,
            morph: None,
            library,
            slot: 0,
            draft: if name.is_empty() {
                match library {
                    Library::Projects => "Ensemble",
                    Library::Patterns(_) => "Bass phrase",
                    Library::Instruments(_) => "Instrument",
                }
                .into()
            } else {
                name.into()
            },
            cursor: None,
            selected: String::new(),
            confirm_replace: false,
        };
        browser.refresh();
        browser
    }
    pub fn morph(controls: &Controls) -> Self {
        let voice = controls.voice;
        let mut browser = Self::new(Library::Patterns(voice), "");
        browser.morph = Some(Box::new(Morph {
            voice,
            original: InstrumentPhrase::capture(&controls.sound, voice),
            target: None,
            amount: 0,
            strategy: Default::default(),
            draw: 0,
            sweep: None,
        }));
        browser.refresh_morph();
        browser
    }
    fn refresh_morph(&mut self) {
        let pattern = if self.slot == SLOTS {
            storage::parse_pattern(include_bytes!(
                "../../../factory/patterns/berlin-answer.json"
            ))
        } else {
            self.path().and_then(|p| storage::read_pattern(&p))
        };
        let m = self.morph.as_mut().unwrap();
        m.amount = 0;
        m.draw = 0;
        m.sweep = None;
        m.target = match pattern {
            Ok(p) => {
                self.selected = p.name.clone();
                let target = p.phrase_for(m.voice);
                if !music::morph::authored_pair(&m.original, &target) {
                    m.strategy = music::morph::Strategy::Generator;
                }
                Some(target)
            }
            Err(e) => {
                self.selected = if e.kind() == io::ErrorKind::NotFound {
                    "Empty"
                } else {
                    "Unreadable"
                }
                .into();
                None
            }
        };
    }
    pub fn restore_preview(&self, state: &mut music::Performance) {
        if let Some(m) = &self.morph {
            m.original.apply(state, m.voice);
        }
    }
    pub fn morph_position(&self) -> Option<u8> {
        let morph = self.morph.as_ref()?;
        morph.target.as_ref().map(|_| morph.amount)
    }

    pub fn sweep(&self) -> Option<&music::morph::Sweep> {
        self.morph.as_ref()?.sweep.as_ref()
    }
    pub fn uses_touch_route(&self, sound: &music::Performance) -> bool {
        self.sweep().is_some_and(|s| {
            s.time == music::morph::SweepTime::Routed
                && sound.routes[s.voice].iter().any(|r| {
                    r.enabled
                        && r.target == music::Parameter::MorphPosition
                        && r.source.touch_axis().is_some()
                })
        })
    }

    pub fn observe_sweep(&mut self, progress: u64) -> bool {
        let Some(m) = self.morph.as_mut() else {
            return false;
        };
        let Some(sweep) = &m.sweep else {
            return false;
        };
        let at = progress as u8;
        if u64::from(sweep.id) != progress >> 8 || at == m.amount {
            return false;
        }
        m.amount = at;
        true
    }
    fn morph_button(&mut self, code: i32, controls: &mut Controls) -> String {
        if matches!(code, 0 | 1)
            && let Some(sweep) = self.sweep()
            && sweep.time == music::morph::SweepTime::Scenes
        {
            if controls.chain_id() != 0 {
                return "Scene chain running".into();
            }
            let n = controls.mixer_scenes.len();
            let dir = if code == 0 { n - 1 } else { 1 };
            if let Some(slot) = (1..=n)
                .map(|i| (controls.scene_slot + i * dir) % n)
                .find(|&i| controls.mixer_scenes[i].is_some())
            {
                controls.scene_slot = slot;
                controls.recall_slot(slot, sweep.voice);
                return controls.status.clone();
            }
            return "No saved scenes".into();
        }
        if matches!(code, 0 | 1) {
            self.restore_preview(&mut controls.sound);
            let targets = SLOTS + 1;
            self.slot = (self.slot + if code == 0 { targets - 1 } else { 1 }) % targets;
            self.refresh_morph();
            return "Choose a target pattern".into();
        }
        let m = self.morph.as_mut().unwrap();
        let Some(target) = m.target.as_ref() else {
            return self.selected.clone();
        };
        let at = match code {
            2 => m.amount.saturating_sub(5),
            3 => (m.amount + 5).min(100),
            6 => 0,
            7 => 100,
            8 => {
                if !music::morph::authored_pair(&m.original, target) {
                    return "Capture both parts for note modes".into();
                }
                m.strategy = m.strategy.next();
                m.amount
            }
            9 | 11 => m.amount,
            _ => return String::new(),
        };
        let chance = m.strategy == music::morph::Strategy::Probabilistic;
        let redraw = chance && code == 11;
        if redraw {
            m.draw = m.draw.wrapping_add(1);
        }
        let seed = if chance {
            controls.sound.seed.wrapping_add(m.draw)
        } else {
            controls.sound.seed
        };
        if matches!(code, 6 | 7) && controls.morph_time != music::morph::SweepTime::Manual {
            if !controls.morph_audio {
                return "Audio unavailable".into();
            }
            m.sweep = Some(music::morph::Sweep {
                resume: None,
                id: next_sweep_id(),
                voice: m.voice,
                a: m.original,
                b: *target,
                strategy: m.strategy,
                seed,
                from: m.amount,
                to: at,
                time: controls.morph_time,
            });
            if controls.morph_time == music::morph::SweepTime::Scenes {
                return "Up/down recalls scenes".into();
            }
            if controls.morph_time == music::morph::SweepTime::Routed {
                return if at == 0 {
                    "Routed B to A".into()
                } else {
                    "Routed A to B".into()
                };
            }
            if matches!(controls.morph_time, music::morph::SweepTime::LfoBeats(_)) {
                return format!("Triangle · {}", controls.morph_time.label());
            }
            return format!("To {at}% in {}", controls.morph_time.label());
        }
        m.sweep = None;
        let Some(phrase) = music::morph::preview(
            &m.original,
            target,
            at,
            seed,
            m.strategy,
            music::morph::Context::for_track(&controls.sound, m.voice),
        ) else {
            return "Capture generated parts first".into();
        };
        m.amount = at;
        if code == 9 || (code == 11 && !redraw) {
            m.original.apply(&mut controls.sound, m.voice);
            controls.load_pattern(m.voice, phrase);
            return "Morph applied · Save to keep".into();
        }
        phrase.apply(&mut controls.sound, m.voice);
        "Left/right adjusts blend".into()
    }
    fn path(&self) -> io::Result<PathBuf> {
        if matches!(self.library, Library::Instruments(_)) {
            return storage::instrument_path(self.slot + 1);
        }
        if matches!(self.library, Library::Patterns(_)) {
            return storage::pattern_path(self.slot + 1);
        }
        Ok(storage::library_project_path(
            &storage::data_dir()?,
            self.slot + 1,
        ))
    }
    fn refresh(&mut self) {
        self.selected = match self.path().and_then(|p| match self.library {
            Library::Projects => storage::read_project(&p).map(|p| p.name),
            Library::Instruments(_) => storage::read_instrument(&p).map(|i| i.name),
            Library::Patterns(_) => storage::read_pattern(&p).map(|p| p.name),
        }) {
            Ok(name) if name.is_empty() => "Untitled".into(),
            Ok(name) => name,
            Err(e) if e.kind() == io::ErrorKind::NotFound => "Empty".into(),
            Err(_) => "Unreadable".into(),
        };
    }
    pub fn title(&self) -> &'static str {
        if self.morph.is_some() {
            return "Pattern morph";
        }
        match self.library {
            Library::Projects => "Projects",
            Library::Instruments(_) => "Instruments",
            Library::Patterns(2) => "Bass patterns",
            Library::Patterns(_) => "Pattern library",
        }
    }
    pub fn editing_name(&self) -> bool {
        self.cursor.is_some()
    }
    pub fn field(&self, offset: usize) -> (&'static str, String) {
        if let Some(m) = &self.morph {
            return match offset {
                0 => (m.strategy.label(), format!("{}%", m.amount)),
                1 if self.slot == SLOTS => ("Factory", self.selected.clone()),
                1 => (
                    "Target slot",
                    format!("{} · {}", self.slot + 1, self.selected),
                ),
                _ if m
                    .sweep
                    .is_some_and(|s| s.time == music::morph::SweepTime::Scenes) =>
                {
                    ("Up/down: Scene", "OK: Save".into())
                }
                _ if m.sweep.is_some() => ("OK", "Save performance".into()),
                _ if m.strategy == music::morph::Strategy::Probabilistic => {
                    ("OK: Redraw", format!("Take {}", m.draw.saturating_add(1)))
                }
                _ => ("Up/down", "Choose slot".into()),
            };
        }
        match (offset, self.cursor) {
            (0, Some(i)) => ("Edit letter", format!("{} / 16", i + 1)),
            (0, None) if self.confirm_replace => (
                "Replace slot?",
                format!("{} · {}", self.slot + 1, self.selected),
            ),
            (0, None) => (
                match self.library {
                    Library::Projects => "Project slot",
                    Library::Instruments(_) => "Instrument slot",
                    Library::Patterns(_) => "Pattern slot",
                },
                format!("{} / {SLOTS}", self.slot + 1),
            ),
            (1, _) => ("Stored", self.selected.clone()),
            _ => ("Copy name", self.draft.clone()),
        }
    }
    pub fn button(&mut self, code: i32, controls: &mut Controls) -> io::Result<String> {
        if self.morph.is_some() {
            return Ok(self.morph_button(code, controls));
        }
        if self.confirm_replace && code == 6 {
            return Ok("OK to replace · Back cancels".into());
        }
        let replace = std::mem::take(&mut self.confirm_replace) && code == 11;
        if let Some(status) = name_editor::edit(&mut self.draft, &mut self.cursor, code) {
            return Ok(status.into());
        }
        match code {
            0..=3 => {
                let delta = if code == 0 || code == 2 { -1 } else { 1 };
                self.slot = (self.slot as i32 + delta).rem_euclid(SLOTS as i32) as usize;
                self.refresh();
                Ok("Choose Load or Save copy".into())
            }
            6 | 11 if code == 6 || replace => {
                let name = self.draft.trim().to_owned();
                if name.is_empty() {
                    return Ok("Enter a name".into());
                }
                let path = self.path()?;
                let saved = match self.library {
                    Library::Projects => {
                        let mut project = project_file::snapshot(controls);
                        project.name.clone_from(&name);
                        storage::write_project_copy(&path, &project, replace)
                    }
                    Library::Instruments(voice) => {
                        let instrument = music::instrument::Instrument::capture(
                            &controls.sound,
                            &controls.macros,
                            voice,
                            name.clone(),
                        );
                        storage::write_instrument(&path, &instrument, replace)
                    }
                    Library::Patterns(voice) => {
                        let pattern = music::pattern::NamedPattern {
                            version: 1,
                            name: name.clone(),
                            origin: voice,
                            phrase: music::pattern::InstrumentPhrase::capture(
                                &controls.sound,
                                voice,
                            ),
                        };
                        storage::write_pattern(&path, &pattern, replace)
                    }
                };
                match saved {
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                        self.refresh();
                        self.confirm_replace = true;
                        return Ok("OK to replace · Back cancels".into());
                    }
                    result => result?,
                }
                if let Library::Patterns(voice) = self.library {
                    controls.pattern_draft[voice].clone_from(&name);
                }
                self.selected = name;
                Ok(format!("Saved copy in slot {}", self.slot + 1))
            }
            9 => {
                *self = match self.library {
                    Library::Projects => return Ok(String::new()),
                    Library::Patterns(v) => {
                        Self::new(Library::Instruments(v), &controls.channel_names[v])
                    }
                    Library::Instruments(v) => {
                        Self::new(Library::Patterns(v), &controls.channel_names[v])
                    }
                };
                Ok("Choose Load or Save copy".into())
            }
            7 | 11 => {
                if let Library::Instruments(voice) = self.library {
                    let instrument = storage::read_instrument(&self.path()?)?;
                    if let Err(e) =
                        instrument.load(&mut controls.sound, &mut controls.macros, voice)
                    {
                        return Ok(e.to_string());
                    }
                    controls.channel_names[voice].clone_from(&instrument.name);
                    return Ok(format!("Loaded {}", instrument.name));
                }
                if let Library::Patterns(voice) = self.library {
                    let pattern = storage::read_pattern(&self.path()?)?;
                    controls.load_pattern(voice, pattern.phrase_for(voice));
                    controls.pattern_draft[voice] = pattern.name;
                    return Ok(format!("Loaded pattern {}", self.slot + 1));
                }
                let mut project = storage::read_project(&self.path()?)?;
                project_file::autosave(&project)?;
                project.performance.restart = controls.sound.restart.wrapping_add(1);
                controls.apply_project(project);
                controls.open_live();
                self.loaded_project = true;
                Ok(format!(
                    "Loaded slot {} · {}",
                    self.slot + 1,
                    controls.project_name
                ))
            }
            8 => {
                self.cursor = Some(0);
                Ok("Left/right letter · Up/down edit".into())
            }
            _ => Ok(String::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_uncommitted_blend_never_replaces_the_recovery_phrase() {
        let mut controls = Controls::default();
        let voice = controls.voice;
        controls.sound.patterns[voice] = Some([48; 16].into());
        let original = project_file::snapshot(&controls);
        let mut browser = Browser::morph(&controls);
        let m = browser.morph.as_mut().unwrap();
        let mut b = m.original;
        b.length = 3;
        b.notes = Some([72; 16].into());
        m.target = Some(b);
        controls.library = Some(browser);
        controls.button(7);
        assert!(InstrumentPhrase::capture(&controls.sound, voice) == b);
        assert!(project_file::snapshot(&controls) == original);
        controls.button(4);
        assert!(controls.sound == original.performance);
        assert!(controls.library.is_none());
    }

    #[test]
    fn creating_the_same_slot_concurrently_preserves_the_first_copy() {
        let dir = std::env::temp_dir().join(format!("pulse-library-{}", std::process::id()));
        let path = dir.join("project-01.json");
        let results = std::thread::scope(|scope| {
            ["First", "Second"]
                .map(|name| {
                    let path = &path;
                    scope.spawn(move || {
                        let mut project = project_file::snapshot(&Controls::default());
                        project.name = name.into();
                        (name, storage::write_project_copy(path, &project, false))
                    })
                })
                .map(|job| job.join().unwrap())
        });
        let saved = storage::read_project(&path).unwrap();
        assert_eq!(results.iter().filter(|(_, r)| r.is_ok()).count(), 1);
        for (name, result) in results {
            if name == saved.name {
                result.unwrap();
            } else {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
            }
        }
        let replacement = project_file::snapshot(&Controls::default());
        storage::write_project_copy(&path, &replacement, true).unwrap();
        assert!(storage::read_project(&path).unwrap() == replacement);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
