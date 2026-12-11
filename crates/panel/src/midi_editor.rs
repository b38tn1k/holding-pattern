//! Edit MIDI input assignments while the receiver and transport keep running.
use super::{Controls, MAX_MAPPINGS, Parameter, VOICES, cycle};
use music::midi::{Control, Mapping};

impl Controls {
    pub(crate) fn replace_midi_mappings(&mut self, mappings: Vec<Mapping>) {
        if self.input_editor.page == super::MappingPage::MidiInput {
            self.input_editor.index = self
                .input_editor
                .index
                .min(mappings.len().saturating_sub(1));
            self.input_editor.field = 0;
        }
        self.midi_mappings = mappings;
    }

    pub(super) fn midi_mapping_button(&mut self, code: i32) {
        let e = &mut self.input_editor;
        let mappings = &mut self.midi_mappings;
        let count = mappings.len();
        match code {
            4 | 5 | 11 => e.open = false,
            6 if count < MAX_MAPPINGS => {
                e.index = (e.index + 1).min(count);
                mappings.insert(
                    e.index,
                    Mapping {
                        channel: 1,
                        control: Control::Cc(1),
                        instrument: self.voice as u8 + 1,
                        parameter: Parameter::Pan,
                        output: [-100, 100],
                    },
                );
                e.field = 1;
            }
            6 => self.status = "64 mappings in use".into(),
            7 if count > 0 => {
                mappings.remove(e.index);
                e.index = e.index.min(mappings.len().saturating_sub(1));
                e.field = 0;
            }
            8 => e.fine = !e.fine,
            0 | 1 if count > 0 => {
                let step = if code == 0 { 7 } else { 1 };
                e.field = (e.field + step) % 8;
                if e.field == 3 && mappings[e.index].control == Control::PitchBend {
                    e.field = (e.field + step) % 8;
                }
            }
            2 | 3 if count > 0 => {
                let delta = if code == 2 { -1i16 } else { 1 };
                let m = &mut mappings[e.index];
                match e.field {
                    0 => e.index = (e.index as i16 + delta).rem_euclid(count as i16) as usize,
                    1 => {
                        m.control = match m.control {
                            Control::Cc(_) => Control::PitchBend,
                            Control::PitchBend => Control::Cc(1),
                        }
                    }
                    2 => m.channel = (i16::from(m.channel) + delta).clamp(1, 16) as u8,
                    3 => {
                        if let Control::Cc(n) = &mut m.control {
                            *n = (i16::from(*n) + delta).clamp(0, 127) as u8;
                        }
                    }
                    4 => {
                        m.instrument =
                            (i16::from(m.instrument) + delta).clamp(1, VOICES as i16) as u8
                    }
                    5 => {
                        m.parameter = cycle(&Parameter::ALL, m.parameter, delta);
                        let d = m.parameter.descriptor();
                        m.output = [d.min, d.max];
                    }
                    field => {
                        let d = m.parameter.descriptor();
                        let value = &mut m.output[field - 6];
                        let step = if e.fine { 1 } else { d.step.max(1) };
                        *value = value.saturating_add(step * delta).clamp(d.min, d.max);
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn midi_mapping_field(&self, offset: usize) -> (&'static str, String) {
        let e = &self.input_editor;
        let Some(m) = self.midi_mappings.get(e.index) else {
            return match offset {
                0 => ("MIDI mappings", "Empty".into()),
                1 => ("Add MIDI input", "View".into()),
                _ => ("Capacity", MAX_MAPPINGS.to_string()),
            };
        };
        let source = match m.control {
            Control::Cc(n) => format!("CC{n}"),
            Control::PitchBend => "Bend".into(),
        };
        match (offset, e.field) {
            (1, _) => ("MIDI input", format!("Ch {} · {source}", m.channel)),
            (2, _) => (
                "Destination",
                format!("{} · {}", m.instrument, m.parameter.descriptor().name),
            ),
            (_, 0) => (
                "Mapping slot",
                format!("{}/{}", e.index + 1, self.midi_mappings.len()),
            ),
            (_, 1) => (
                "Message",
                match m.control {
                    Control::Cc(_) => "Control change",
                    Control::PitchBend => "Pitch bend",
                }
                .into(),
            ),
            (_, 2) => ("MIDI channel", m.channel.to_string()),
            (_, 3) => ("Controller", source),
            (_, 4) => ("Instrument", m.instrument.to_string()),
            (_, 5) => ("Parameter", m.parameter.descriptor().name.into()),
            (_, 6) => ("Low output", m.output[0].to_string()),
            _ => ("High output", m.output[1].to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::input_editor::MappingPage;

    #[test]
    fn browser_replacement_keeps_the_midi_panel_cursor_editable() {
        let mut controls = Controls::default();
        controls.open_mapping_page(MappingPage::MidiInput);
        controls.button(6);
        controls.button(6);
        controls.button(1);
        controls.button(1);
        assert_eq!(controls.field(0).0, "Controller");
        let mut bend = controls.midi_mappings[0];
        bend.control = Control::PitchBend;
        controls.replace_midi_mappings(vec![bend]);
        assert_eq!(controls.field(0), ("Mapping slot", "1/1".into()));
        controls.button(1);
        controls.button(1);
        controls.button(1);
        assert_eq!(controls.field(0).0, "Instrument");
        controls.replace_midi_mappings(vec![]);
        controls.button(6);
        assert_eq!(controls.midi_mappings.len(), 1);
    }
}
