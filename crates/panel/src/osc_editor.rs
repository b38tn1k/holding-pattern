//! Learn a controller address and map its numeric range from the panel.
use super::{Controls, MAX_MAPPINGS, MappingPage, Parameter, VOICES, cycle};
use music::osc::Mapping;

impl Controls {
    pub(crate) fn replace_osc_mappings(&mut self, mappings: Vec<Mapping>) {
        let e = &mut self.input_editor;
        if e.page == MappingPage::OscInput {
            e.index = e.index.min(mappings.len().saturating_sub(1));
            e.field = 0;
            e.learning = false;
        }
        self.osc_mappings = mappings;
    }

    pub(crate) fn learn_osc_address(&mut self, address: &str) -> bool {
        let e = &mut self.input_editor;
        if !e.open || e.page != MappingPage::OscInput || !e.learning {
            return false;
        }
        let m = &mut self.osc_mappings[e.index];
        if !Mapping::valid_address(address) {
            return false;
        }
        address.clone_into(&mut m.address);
        e.learning = false;
        self.status = "Learned OSC address".into();
        true
    }

    pub(super) fn osc_mapping_button(&mut self, code: i32) {
        let e = &mut self.input_editor;
        let mappings = &mut self.osc_mappings;
        let count = mappings.len();
        let was_learning = e.learning;
        e.learning = false;
        match code {
            4 | 5 | 11 => e.open = false,
            6 if count < MAX_MAPPINGS => {
                e.index = (e.index + 1).min(count);
                mappings.insert(
                    e.index,
                    Mapping {
                        address: "/fader/1".into(),
                        input: [0.0, 1.0],
                        instrument: (self.voice + 1) as u8,
                        parameter: Parameter::Pan,
                        output: [-100, 100],
                    },
                );
                e.field = 1;
                e.learning = true;
            }
            6 => self.status = "64 mappings in use".into(),
            7 if count > 0 => {
                mappings.remove(e.index);
                e.index = e.index.min(mappings.len().saturating_sub(1));
                e.field = 0;
            }
            8 => e.fine = !e.fine,
            0 | 1 if count > 0 => e.field = (e.field + if code == 0 { 7 } else { 1 }) % 8,
            2 | 3 if count > 0 => {
                let delta = if code == 2 { -1i16 } else { 1 };
                let m = &mut mappings[e.index];
                match e.field {
                    0 => e.index = (e.index as i16 + delta).rem_euclid(count as i16) as usize,
                    1 => e.learning = !was_learning,
                    2 | 3 => {
                        let i = e.field - 2;
                        let step = if e.fine { 0.01 } else { 1.0 };
                        let value = m.input[i] + f32::from(delta) * step;
                        if value.is_finite()
                            && (if i == 0 {
                                value < m.input[1]
                            } else {
                                value > m.input[0]
                            })
                        {
                            m.input[i] = value;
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

    pub(super) fn osc_mapping_field(&self, offset: usize) -> (&'static str, String) {
        let e = &self.input_editor;
        let Some(m) = self.osc_mappings.get(e.index) else {
            return match offset {
                0 => ("OSC mappings", "Empty".into()),
                1 => ("Add and learn", "View".into()),
                _ => ("Capacity", MAX_MAPPINGS.to_string()),
            };
        };
        match (offset, e.field) {
            (1, _) => ("OSC address", m.address.clone()),
            (2, _) => (
                "Destination",
                format!("{} · {}", m.instrument, m.parameter.descriptor().name),
            ),
            (_, 0) => (
                "Mapping slot",
                format!("{}/{}", e.index + 1, self.osc_mappings.len()),
            ),
            (_, 1) if e.learning => ("Learn address", "Move controller".into()),
            (_, 1) => ("Learn address", "Left/right".into()),
            (_, 2) => ("Low input", m.input[0].to_string()),
            (_, 3) => ("High input", m.input[1].to_string()),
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
    #[test]
    fn learns_once_and_disarms_when_web_updates_or_performer_leaves() {
        let mut c = Controls::default();
        c.open_mapping_page(MappingPage::OscInput);
        c.mapping_button(6);
        assert!(!c.learn_osc_address("/pulse-garden/1/voice.pan"));
        assert!(c.learn_osc_address("/desk/strip-1"));
        assert!(!c.learn_osc_address("/desk/strip-2"));
        c.mapping_button(3);
        c.replace_osc_mappings(vec![]);
        assert!(!c.learn_osc_address("/desk/strip-2"));
        c.mapping_button(6);
        c.mapping_button(0);
        assert!(!c.learn_osc_address("/desk/strip-3"));
        c.mapping_button(1);
        c.mapping_button(3);
        c.mapping_button(4);
        assert!(!c.learn_osc_address("/desk/strip-4"));
    }
}
