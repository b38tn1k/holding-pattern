//! Panel editing of the project's continuous output routes.
use super::Controls;
use music::{
    Parameter, VOICES,
    cv_routing::{Mapping, Routes, Source},
};

impl Controls {
    pub(super) fn cv_output_button(&mut self, code: i32) {
        let e = &mut self.input_editor;
        let mut routes = Vec::from(self.sound.cv_routes.unwrap_or_default());
        let count = routes.len();
        e.index = e.index.min(count.saturating_sub(1));
        if count == 0 {
            e.field = 0;
        }
        match code {
            4 | 5 | 11 => {
                e.open = false;
                return;
            }
            0 | 1 => {
                let fields = if count == 0 { 1 } else { 9 };
                e.field = (e.field + if code == 1 { 1 } else { fields - 1 }) % fields;
                return;
            }
            8 => {
                e.fine = !e.fine;
                return;
            }
            6 => {
                let Some(port) = (1..=8).find(|port| !routes.iter().any(|r| r.port == *port))
                else {
                    self.status = "All CV ports in use".into();
                    return;
                };
                routes.push(Mapping {
                    port,
                    channel: self.voice as u8 + 1,
                    source: Source::Parameter(Parameter::Pan),
                    range: [-100, 100],
                    millivolts: [-5000, 5000],
                });
                e.index = count;
                e.field = 2;
            }
            7 if count > 0 => {
                routes.remove(e.index);
                e.index = e.index.min(routes.len().saturating_sub(1));
                e.field = 0;
            }
            2 | 3 => {
                let dir: i16 = if code == 2 { -1 } else { 1 };
                if e.field == 0 {
                    self.sound.cv_routes =
                        self.sound.cv_routes.is_none().then_some(Routes::default());
                    e.index = 0;
                    return;
                }
                if e.field == 1 {
                    e.index = (e.index as i16 + dir).rem_euclid(count as i16) as usize;
                    return;
                }
                let r = &mut routes[e.index];
                match e.field {
                    2 => {
                        let old = r.port;
                        let new = (i16::from(old) - 1 + dir).rem_euclid(8) as u8 + 1;
                        for item in &mut routes {
                            if item.port == old {
                                item.port = new;
                            } else if item.port == new {
                                item.port = old;
                            }
                        }
                    }
                    3 => {
                        r.channel =
                            (i16::from(r.channel) - 1 + dir).rem_euclid(VOICES as i16) as u8 + 1
                    }
                    4 => {
                        let n = Parameter::ALL.len() as i16;
                        let index = match r.source {
                            Source::Parameter(p) => p as i16,
                            Source::Route(slot) => n + i16::from(slot) - 1,
                        };
                        let next = (index + dir).rem_euclid(n + 2);
                        if next < n {
                            let p = Parameter::ALL[next as usize];
                            r.source = Source::Parameter(p);
                            r.range = [p.descriptor().min, p.descriptor().max];
                        } else {
                            r.source = Source::Route((next - n + 1) as u8);
                            r.range = [-100, 100];
                        }
                    }
                    5 => {
                        r.range[0] = r.range[0]
                            .saturating_add(dir * if e.fine { 1 } else { 10 })
                            .min(r.range[1] - 1)
                    }
                    6 => {
                        r.range[1] = r.range[1]
                            .saturating_add(dir * if e.fine { 1 } else { 10 })
                            .max(r.range[0] + 1)
                    }
                    7 | 8 => {
                        let v = &mut r.millivolts[e.field - 7];
                        *v = v.saturating_add(dir * if e.fine { 1 } else { 100 });
                    }
                    _ => return,
                }
            }
            _ => return,
        }
        self.sound.cv_routes =
            Some(Routes::try_from(routes).expect("panel maintains valid CV assignments"));
    }

    pub(super) fn cv_output_field(&self, offset: usize) -> (&'static str, String) {
        let e = &self.input_editor;
        let bank = self.sound.cv_routes.unwrap_or_default();
        let count = bank.iter().count();
        let index = e.index.min(count.saturating_sub(1));
        let mode = if self.sound.cv_routes.is_some() {
            "This project"
        } else {
            "Adapter defaults"
        };
        let Some(r) = bank.iter().nth(index) else {
            return match offset {
                0 => ("CV routing", mode.into()),
                1 => ("Add output", "View".into()),
                _ => ("Output ports", "0 / 8".into()),
            };
        };
        let source = match r.source {
            Source::Parameter(p) => p.descriptor().name.into(),
            Source::Route(slot) => format!("Mod route {slot}"),
        };
        if offset == 1 {
            return (
                "CV mapping",
                format!("{} / {} · Port {}", index + 1, count, r.port),
            );
        }
        if offset == 2 {
            return ("Source", source);
        }
        match e.field {
            0 => ("CV routing", mode.into()),
            1 => ("Mapping", (index + 1).to_string()),
            2 => ("Output port", r.port.to_string()),
            3 => ("Instrument", r.channel.to_string()),
            4 => ("CV source", source),
            5 => ("Input minimum", r.range[0].to_string()),
            6 => ("Input maximum", r.range[1].to_string()),
            7 => ("Start mV", r.millivolts[0].to_string()),
            _ => ("End mV", r.millivolts[1].to_string()),
        }
    }
}
