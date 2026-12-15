//! UI-thread preset browsing and storage.
use crate::controls::channel_sound_name;
use crate::storage::{self, USER_SLOTS};
use music::{
    generative::Random,
    modulation::Channel,
    preset::{FACTORY, Patch, SoundPreset},
};
use std::io;

pub struct Browser {
    slot: usize,
    draft: String,
    cursor: Option<usize>,
    rng: Random,
    selected: String,
    confirm_replace: bool,
}

impl Browser {
    pub fn new(channel: &Channel) -> Self {
        let mut browser = Self {
            slot: 0,
            draft: channel_sound_name(channel),
            cursor: None,
            rng: Random(3576),
            selected: String::new(),
            confirm_replace: false,
        };
        browser.refresh();
        browser
    }
    fn read(&self) -> io::Result<SoundPreset> {
        if self.slot >= USER_SLOTS {
            let (name, patch) = FACTORY[self.slot - USER_SLOTS];
            return Ok(SoundPreset {
                version: 1,
                name: name.into(),
                patch,
            });
        }
        storage::read_preset(&storage::preset_path(self.slot + 1)?)
    }
    fn refresh(&mut self) {
        self.selected = match self.read() {
            Ok(p) => p.name,
            Err(e) if e.kind() == io::ErrorKind::NotFound => "Empty".into(),
            Err(_) => "Unreadable".into(),
        };
    }

    pub fn field(&self, offset: usize, channel: &Channel) -> (&'static str, String) {
        match offset {
            0 if self.cursor.is_some() => (
                "Edit letter",
                format!("{:02} / 16", self.cursor.unwrap() + 1),
            ),
            0 => (
                if self.confirm_replace {
                    "Replace slot?"
                } else if self.slot < USER_SLOTS {
                    "User slot"
                } else {
                    "Factory"
                },
                format!(
                    "{} {}",
                    if self.slot < USER_SLOTS {
                        self.slot + 1
                    } else {
                        self.slot - USER_SLOTS + 1
                    },
                    self.selected
                ),
            ),
            1 => ("Sound name", self.draft.clone()),
            _ => ("Live sound", channel_sound_name(channel)),
        }
    }

    pub fn button(&mut self, code: i32, channel: &mut Channel) -> io::Result<&'static str> {
        if self.confirm_replace && code == 6 {
            return Ok("OK to replace · Back cancels");
        }
        let replace = std::mem::take(&mut self.confirm_replace) && code == 11;
        if let Some(status) = super::name_editor::edit(&mut self.draft, &mut self.cursor, code) {
            return Ok(status);
        }
        match code {
            0..=3 => {
                let delta = if code == 0 || code == 2 { -1 } else { 1 };
                self.slot = (self.slot as i32 + delta)
                    .rem_euclid((USER_SLOTS + FACTORY.len()) as i32)
                    as usize;
                self.refresh();
                Ok("Select slot · Load or Save")
            }
            6 | 11 if code == 6 || replace => {
                if self.slot >= USER_SLOTS {
                    return Ok("Choose a user slot to save");
                }
                let preset = SoundPreset {
                    version: 1,
                    name: self.draft.trim().into(),
                    patch: Patch::capture(channel),
                };
                if !preset.valid() {
                    return Ok("Enter a sound name");
                }
                let path = storage::preset_path(self.slot + 1)?;
                match storage::publish_json(&path, &preset, replace) {
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                        self.refresh();
                        self.confirm_replace = true;
                        return Ok("OK to replace · Back cancels");
                    }
                    result => result?,
                }
                self.selected = preset.name;
                Ok("Saved sound")
            }
            7 | 11 => {
                let preset = self.read()?;
                preset.patch.apply(channel);
                self.draft = preset.name;
                Ok("Loaded sound")
            }
            8 => {
                self.cursor = Some(0);
                Ok("Left/right letter · Up/down edit")
            }
            9 => {
                let mut patch = Patch::capture(channel);
                patch.vary(&mut self.rng);
                patch.apply(channel);
                Ok("Varied sound")
            }
            _ => Ok(""),
        }
    }
    pub fn editing_name(&self) -> bool {
        self.cursor.is_some()
    }
}
