//! Edit the active project's provider mappings from the panel.
use super::{Controls, cycle};
use music::{
    Parameter, VOICES,
    control_input::{InputMapping, InputRange, MAX_MAPPINGS},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum MappingPage {
    #[default]
    CvInput,
    MidiInput,
    OscInput,
    NoteOutput,
    CvOutput,
}

#[derive(Default)]
pub(super) struct InputEditor {
    pub open: bool,
    page: MappingPage,
    index: usize,
    field: usize,
    pub fine: bool,
    learning: bool,
}

impl Controls {
    pub(super) fn open_mapping_page(&mut self, page: MappingPage) {
        self.input_editor = InputEditor {
            page,
            open: true,
            ..Default::default()
        };
        self.status.clear();
    }

    pub(crate) fn replace_input_mappings(&mut self, mappings: Vec<InputMapping>) {
        if self.input_editor.page == MappingPage::CvInput {
            self.input_editor.index = self
                .input_editor
                .index
                .min(mappings.len().saturating_sub(1));
            self.input_editor.field = 0;
        }
        self.input_mappings = mappings;
    }

    pub fn mapping_title(&self) -> &'static str {
        match self.input_editor.page {
            MappingPage::NoteOutput | MappingPage::CvOutput => "Output maps",
            MappingPage::MidiInput => "MIDI maps",
            MappingPage::OscInput => "OSC maps",
            MappingPage::CvInput => "Input maps",
        }
    }

    pub fn input_editor_open(&self) -> bool {
        self.input_editor.open
    }

    pub fn fine_mapping_edits(&self) -> bool {
        self.input_editor.fine
    }

    pub(super) fn mapping_button(&mut self, code: i32) {
        self.status.clear();
        match self.input_editor.page {
            MappingPage::MidiInput => return self.midi_mapping_button(code),
            MappingPage::OscInput => return self.osc_mapping_button(code),
            MappingPage::CvOutput => return self.cv_output_button(code),
            MappingPage::NoteOutput => return self.output_mapping_button(code),
            MappingPage::CvInput => {}
        }
        let e = &mut self.input_editor;
        let mappings = &mut self.input_mappings;
        let count = mappings.len();
        match code {
            4 | 5 | 11 => e.open = false,
            6 if count < MAX_MAPPINGS => {
                e.index = if count == 0 { 0 } else { e.index + 1 };
                mappings.insert(
                    e.index,
                    InputMapping {
                        input: 1,
                        channel: (self.voice + 1) as u8,
                        parameter: Parameter::Pan,
                        output: [-100, 100],
                        range: InputRange::Cv {
                            millivolts: [0, 5000],
                        },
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
                let fields = if mappings[e.index].range == InputRange::Gate {
                    7
                } else {
                    9
                };
                e.field = (e.field + if code == 0 { fields - 1 } else { 1 }) % fields;
            }
            2 | 3 if count > 0 => {
                let delta = if code == 2 { -1i16 } else { 1 };
                let m = &mut mappings[e.index];
                match e.field {
                    0 => e.index = (e.index as i16 + delta).rem_euclid(count as i16) as usize,
                    1 => {
                        m.range = match m.range {
                            InputRange::Gate => InputRange::Cv {
                                millivolts: [0, 5000],
                            },
                            InputRange::Cv { .. } => InputRange::Gate,
                        }
                    }
                    2 => m.input = (i16::from(m.input) + delta).clamp(1, 8) as u8,
                    3 => m.channel = (i16::from(m.channel) + delta).clamp(1, VOICES as i16) as u8,
                    4 => {
                        m.parameter = cycle(&Parameter::ALL, m.parameter, delta);
                        let d = m.parameter.descriptor();
                        m.output = [d.min, d.max];
                    }
                    5 | 6 => {
                        let d = m.parameter.descriptor();
                        let v = &mut m.output[e.field - 5];
                        *v = v
                            .saturating_add(delta * if e.fine { 1 } else { d.step.max(1) })
                            .clamp(d.min, d.max);
                    }
                    _ => {
                        if let InputRange::Cv { millivolts } = &mut m.range {
                            let amount = delta * if e.fine { 1 } else { 100 };
                            if e.field == 7 {
                                millivolts[0] =
                                    millivolts[0].saturating_add(amount).min(millivolts[1] - 1);
                            } else {
                                millivolts[1] =
                                    millivolts[1].saturating_add(amount).max(millivolts[0] + 1);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn output_mapping_button(&mut self, code: i32) {
        use music::note_routing::{Route, Routes};
        let e = &mut self.input_editor;
        let mut routes = Vec::from(self.sound.note_routes.unwrap_or_default());
        let count = routes.len();
        use music::note_routing::ClockRoute;
        let project_clock = matches!(self.sound.clock_route, ClockRoute::Project { .. });
        e.index = e.index.min(count.saturating_sub(1));
        match code {
            4 | 5 | 11 => {
                e.open = false;
                return;
            }
            8 => {
                e.fine = !e.fine;
                return;
            }
            0 | 1 => {
                let last = if project_clock { 10 } else { 8 };
                for _ in 0..11 {
                    e.field = if code == 0 {
                        if e.field == 0 { last } else { e.field - 1 }
                    } else {
                        (e.field + 1) % (last + 1)
                    };
                    if e.field <= last && (count > 0 || e.field == 0 || e.field >= 8) {
                        break;
                    }
                }
                return;
            }
            6 if count < 4 => {
                let mut free = (1..=8).filter(|p| {
                    !routes
                        .iter()
                        .any(|r| [r.pitch_port, r.trigger_port, r.gate_port].contains(p))
                });
                let (Some(pitch_port), Some(trigger_port)) = (free.next(), free.next()) else {
                    self.status = "Two free ports needed".into();
                    return;
                };
                routes.push(Route {
                    channel: (self.voice + 1) as u8,
                    pitch_port,
                    trigger_port,
                    gate_port: 0,
                    zero_note: 36,
                    mv_per_octave: 1000,
                });
                e.index = count;
                e.field = 2;
            }
            6 => {
                self.status = "Four output pairs in use".into();
                return;
            }
            7 if count > 0 => {
                routes.remove(e.index);
                e.index = e.index.min(routes.len().saturating_sub(1));
                e.field = 0;
            }
            2 | 3 => {
                let delta = if code == 2 { -1i32 } else { 1 };
                if e.field >= 8 {
                    let route = self.sound.clock_route;
                    self.sound.clock_route = match (e.field, route) {
                        (8, _) => {
                            let mode = match route {
                                ClockRoute::Adapter => 0,
                                ClockRoute::Off => 1,
                                ClockRoute::Project { .. } => 2,
                            };
                            match (mode + delta).rem_euclid(3) {
                                0 => ClockRoute::Adapter,
                                1 => ClockRoute::Off,
                                _ => ClockRoute::Project { port: 1, ppqn: 24 },
                            }
                        }
                        (9, ClockRoute::Project { port, ppqn }) => ClockRoute::Project {
                            port: (i32::from(port) - 1 + delta).rem_euclid(8) as u8 + 1,
                            ppqn,
                        },
                        (10, ClockRoute::Project { port, ppqn }) => ClockRoute::Project {
                            port,
                            ppqn: cycle(&ClockRoute::RESOLUTIONS, ppqn, delta as i16),
                        },
                        _ => {
                            e.field = 8;
                            route
                        }
                    };
                    return;
                }
                if count == 0 || e.field == 0 {
                    self.sound.note_routes = if self.sound.note_routes.is_none() {
                        Some(Routes::default())
                    } else {
                        None
                    };
                    e.field = 0;
                    return;
                }
                match e.field {
                    1 => {
                        e.index = (e.index as i32 + delta).rem_euclid(count as i32) as usize;
                        return;
                    }
                    2 => {
                        routes[e.index].channel =
                            (i32::from(routes[e.index].channel) + delta).clamp(1, 8) as u8
                    }
                    field @ (3 | 4) => {
                        let old = if field == 3 {
                            routes[e.index].pitch_port
                        } else {
                            routes[e.index].trigger_port
                        };
                        let next = (i32::from(old) - 1 + delta).rem_euclid(8) as u8 + 1;
                        for route in &mut routes {
                            for p in [
                                &mut route.pitch_port,
                                &mut route.trigger_port,
                                &mut route.gate_port,
                            ] {
                                if *p == next {
                                    *p = old;
                                } else if *p == old {
                                    *p = next;
                                }
                            }
                        }
                    }
                    7 => {
                        let current = i32::from(routes[e.index].gate_port);
                        for step in 1..=9 {
                            let port = (current + delta * step).rem_euclid(9) as u8;
                            if port == 0
                                || !routes.iter().any(|r| {
                                    [r.pitch_port, r.trigger_port, r.gate_port].contains(&port)
                                })
                            {
                                routes[e.index].gate_port = port;
                                break;
                            }
                        }
                    }
                    5 => {
                        routes[e.index].zero_note =
                            (i32::from(routes[e.index].zero_note) + delta).clamp(0, 127) as u8
                    }
                    _ => {
                        let step = if e.fine { 1 } else { 100 };
                        let v = (i32::from(routes[e.index].mv_per_octave) + delta * step)
                            .clamp(-32768, 32767);
                        routes[e.index].mv_per_octave =
                            if v == 0 { delta as i16 } else { v as i16 };
                    }
                }
            }
            _ => return,
        }
        self.sound.note_routes = Some(
            Routes::try_from(routes).expect("panel maintains distinct ports and bounded values"),
        );
    }
    fn output_mapping_field(&self, offset: usize) -> (&'static str, String) {
        let e = &self.input_editor;
        let bank = self.sound.note_routes.unwrap_or_default();
        let count = bank.iter().count();
        let index = e.index.min(count.saturating_sub(1));
        let source = if self.sound.note_routes.is_none() {
            "Adapter defaults"
        } else {
            "This project"
        };
        if e.field >= 8 {
            use music::note_routing::ClockRoute;
            let mode = match self.sound.clock_route {
                ClockRoute::Adapter => "Adapter defaults",
                ClockRoute::Off => "Off",
                ClockRoute::Project { .. } => "This project",
            };
            if let ClockRoute::Project { port, ppqn } = self.sound.clock_route {
                return match (offset, e.field) {
                    (0, 9) => ("Clock port", port.to_string()),
                    (0, 10) => ("Pulses / quarter", ppqn.to_string()),
                    (0, _) => ("Clock source", mode.into()),
                    (1, _) => ("Clock port", port.to_string()),
                    _ => ("Resolution", format!("{ppqn} PPQN")),
                };
            }
            return if offset == 0 {
                ("Clock source", mode.into())
            } else if offset == 1 {
                ("Clock output", mode.into())
            } else {
                ("Change source", "Left / right".into())
            };
        }
        let Some(r) = bank.iter().nth(index) else {
            return match offset {
                0 => ("Routing source", source.into()),
                1 => ("Output pairs", "View to add".into()),
                _ => ("Capacity", "4 pairs".into()),
            };
        };
        if offset == 1 {
            return (
                "Output pair",
                format!("{} / {} · Ch {}", index + 1, count, r.channel),
            );
        }
        if offset == 2 {
            return (
                "Pitch / trigger",
                format!("{} / {}", r.pitch_port, r.trigger_port),
            );
        }
        match e.field {
            0 => ("Routing source", source.into()),
            1 => ("Pair", format!("{} / {}", index + 1, count)),
            2 => ("Instrument", r.channel.to_string()),
            3 => ("Pitch port", r.pitch_port.to_string()),
            4 => ("Trigger port", r.trigger_port.to_string()),
            7 => (
                "Gate port",
                if r.gate_port == 0 {
                    "Off".into()
                } else {
                    r.gate_port.to_string()
                },
            ),
            5 => ("Zero-volt note", r.zero_note.to_string()),
            _ => ("mV per octave", r.mv_per_octave.to_string()),
        }
    }

    pub(super) fn mapping_field(&self, offset: usize) -> (&'static str, String) {
        match self.input_editor.page {
            MappingPage::MidiInput => return self.midi_mapping_field(offset),
            MappingPage::OscInput => return self.osc_mapping_field(offset),
            MappingPage::CvOutput => return self.cv_output_field(offset),
            MappingPage::NoteOutput => return self.output_mapping_field(offset),
            MappingPage::CvInput => {}
        }
        let e = &self.input_editor;
        let Some(m) = self.input_mappings.get(e.index) else {
            return match offset {
                0 => ("Mappings", "Empty".into()),
                1 => ("Add CV input", "View".into()),
                _ => ("Capacity", MAX_MAPPINGS.to_string()),
            };
        };
        let position = format!("{}/{}", e.index + 1, self.input_mappings.len());
        let kind = match m.range {
            InputRange::Gate => "Gate",
            _ => "CV",
        };
        if offset == 1 {
            return ("Mapping", format!("{position} · {kind} {}", m.input));
        }
        if offset == 2 {
            return (
                "Destination",
                format!("{} · {}", m.channel, m.parameter.descriptor().name),
            );
        }
        match e.field {
            0 => ("Mapping slot", position),
            1 => ("Input type", kind.into()),
            2 => ("Input number", m.input.to_string()),
            3 => ("Instrument", m.channel.to_string()),
            4 => ("Parameter", m.parameter.descriptor().name.into()),
            5 => ("Low output", m.output[0].to_string()),
            6 => ("High output", m.output[1].to_string()),
            _ => {
                let InputRange::Cv { millivolts } = m.range else {
                    unreachable!()
                };
                (
                    if e.field == 7 {
                        "Low input"
                    } else {
                        "High input"
                    },
                    format!("{} mV", millivolts[e.field - 7]),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{ROWS, Row};

    #[test]
    fn editing_the_project_clock_with_no_note_pairs() {
        use music::note_routing::ClockRoute;
        let mut c = Controls {
            row: ROWS.iter().position(|r| *r == Row::ControlRate).unwrap(),
            ..Default::default()
        };
        c.button(11);
        c.button(0);
        assert_eq!(c.mapping_field(0).0, "Clock source");
        c.button(2);
        c.button(1);
        c.button(3);
        c.button(1);
        c.button(2);
        assert_eq!(
            c.sound.clock_route,
            ClockRoute::Project { port: 2, ppqn: 16 }
        );
        c.button(0);
        c.button(0);
        c.button(2);
        assert_eq!(c.sound.clock_route, ClockRoute::Off);
        c.button(2);
        assert_eq!(c.sound.clock_route, ClockRoute::Adapter);
        assert_eq!(c.sound.note_routes, None);
    }
    #[test]
    fn continuous_output_editor_swaps_occupied_ports_and_handles_live_replacement() {
        let mut c = Controls {
            row: ROWS.iter().position(|r| *r == Row::ControlRate).unwrap(),
            ..Default::default()
        };
        for key in [7, 6, 6, 2] {
            c.button(key);
        }
        let routes = c.sound.cv_routes.unwrap();
        assert_eq!(routes.iter().map(|r| r.port).collect::<Vec<_>>(), [2, 1]);
        for key in [1, 3, 1, 2] {
            c.button(key);
        }
        let routes = c.sound.cv_routes.unwrap();
        let last = routes.iter().last().unwrap();
        assert_eq!(last.channel, 2);
        assert_eq!(
            last.source,
            music::cv_routing::Source::Parameter(Parameter::Gain)
        );
        c.sound.cv_routes = Some(Default::default());
        c.button(3);
        assert!(c.sound.cv_routes.is_none());
        assert_eq!(c.field(0).1, "Adapter defaults");
    }

    #[test]
    fn panel_output_pairs_save_separate_ports_and_calibration() {
        let mut c = Controls {
            row: ROWS.iter().position(|r| *r == Row::ControlRate).unwrap(),
            ..Default::default()
        };
        c.button(11);
        assert!(c.input_editor.open);
        assert_eq!(c.mapping_title(), "Output maps");
        c.button(6);
        c.button(1);
        c.button(3);
        c.button(1);
        c.button(1);
        c.button(3);
        c.button(1);
        c.button(8);
        c.button(2);
        let r = *c.sound.note_routes.unwrap().iter().next().unwrap();
        assert_eq!(
            (r.pitch_port, r.trigger_port, r.zero_note, r.mv_per_octave),
            (2, 1, 37, 999)
        );
        c.button(7);
        assert_eq!(c.sound.note_routes, Some(Default::default()));
        c.button(2);
        assert_eq!(c.sound.note_routes, None);
        c.button(11);
        assert!(!c.input_editor.open);
    }

    #[test]
    fn external_mapping_replacement_keeps_the_open_panel_cursor_valid() {
        let mut c = Controls::default();
        c.mapping_button(6);
        c.mapping_button(6);
        c.input_editor.field = 8;
        let gate = InputMapping {
            range: InputRange::Gate,
            ..c.input_mappings[0]
        };
        c.replace_input_mappings(vec![gate]);
        assert_eq!(c.mapping_field(0), ("Mapping slot", "1/1".into()));
        c.mapping_button(7);
        assert_eq!(c.mapping_field(0), ("Mappings", "Empty".into()));
    }

    #[test]
    fn add_edit_and_remove_mappings_with_only_panel_controls() {
        let mut c = Controls {
            row: ROWS.iter().position(|r| *r == Row::ControlRate).unwrap(),
            ..Default::default()
        };
        c.button(8);
        assert!(c.input_editor_open());
        c.button(6);
        for button in [1, 3, 1, 3, 1, 3, 1, 3] {
            c.button(button);
        }
        let m = c.input_mappings[0];
        assert_eq!((m.input, m.channel, m.parameter), (2, 2, Parameter::Master));
        assert_eq!(m.output[0], Parameter::Master.descriptor().step);
        c.button(1);
        c.button(1);
        for _ in 0..60 {
            c.button(3);
        }
        assert_eq!(
            c.input_mappings[0].range,
            InputRange::Cv {
                millivolts: [4999, 5000]
            }
        );
        c.button(1);
        c.button(2);
        assert!(c.input_mappings[0].valid());
        c.button(6);
        c.button(3);
        assert_eq!(c.input_mappings[1].range, InputRange::Gate);
        for _ in 0..7 {
            c.button(1);
        }
        assert_eq!(c.field(0).0, "Input type");
        c.button(7);
        assert_eq!(c.input_mappings.len(), 1);
        c.button(7);
        assert_eq!(c.field(0).1, "Empty");
        for _ in 0..65 {
            c.button(6);
        }
        assert_eq!(c.input_mappings.len(), MAX_MAPPINGS);
        c.button(11);
        assert!(!c.input_editor_open());
    }
}

#[path = "cv_editor.rs"]
mod cv_editor;

#[path = "midi_editor.rs"]
mod midi_editor;

#[path = "osc_editor.rs"]
mod osc_editor;
