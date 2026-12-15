//! Route sequenced note onsets to a simulated pitch CV and trigger pair.
use crate::clock_output::{self, Counters, Sender};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::OnceLock};

use music::note_routing::{Route, Routes};
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    address: SocketAddr,
    #[serde(default)]
    routes: Routes,
}
impl Config {
    fn parse(setting: &str) -> crate::Result<Self> {
        let config: Self = serde_json::from_str(setting)?;
        if config.address.port() == 0 {
            return Err("Choose a UDP destination with a nonzero port".into());
        }
        Ok(config)
    }
}
fn packet(route: &Route, frame: u64, strike: engine::Strike) -> [u8; 18] {
    let numerator =
        i32::from(strike.note - i16::from(route.zero_note)) * i32::from(route.mv_per_octave);
    let millivolts = (numerator + 6 * numerator.signum()) / 12;
    let mut packet = [0; 18];
    packet[0] = b'N';
    packet[1] = route.pitch_port;
    packet[2..10].copy_from_slice(&frame.to_be_bytes());
    packet[10..14].copy_from_slice(&millivolts.to_be_bytes());
    packet[14] = route.trigger_port;
    packet[15] = strike.note as u8;
    packet[16] = strike.velocity;
    packet[17] = strike.accent;
    packet
}

#[derive(Default)]
pub struct Diagnostics {
    config: OnceLock<Config>,
    counters: Counters,
}
#[derive(Serialize)]
pub struct Report {
    config: Option<Config>,
    delivery: clock_output::Report,
}
impl Diagnostics {
    pub fn report(&self) -> Report {
        Report {
            config: self.config.get().cloned(),
            delivery: self.counters.report(),
        }
    }
}
pub const PROVIDER: crate::output::OutputProvider = crate::output::OutputProvider {
    id: "cv_notes",
    label: "CV notes and gates",
    open: |d| Output::configured(&d.notes),
};

impl crate::output::FrameOutput for Output {
    fn emit_frame(&mut self, frame: &crate::output::OutputFrame<'_>) {
        if let Some(strikes) = frame.engine.frame_strikes() {
            self.emit(
                frame.number,
                frame.engine.external_gates(),
                strikes,
                frame.state.note_routes.as_ref(),
            );
        }
    }
}

pub struct Output {
    high_ports: u8,
    last_frame: u64,
    routes: Routes,
    sender: Sender,
}
impl Output {
    pub fn configured(
        diagnostics: &Diagnostics,
    ) -> crate::Result<Option<crate::output::Connection>> {
        let Some(text) = clock_output::setting("PULSE_GARDEN_CV_NOTES_OUT", "cv-notes-out.json")?
        else {
            return Ok(None);
        };
        let config = Config::parse(&text)?;
        let (sender, worker) = Sender::connect(config.address, diagnostics.counters.clone())?;
        let _ = diagnostics.config.set(config.clone());
        Ok(Some(crate::output::Connection {
            sender: Box::new(Self {
                high_ports: 0,
                last_frame: 0,
                routes: config.routes,
                sender,
            }),
            worker: Some(worker),
        }))
    }
    pub fn emit(
        &mut self,
        frame: u64,
        gates: u8,
        strikes: &[Option<engine::Strike>; music::VOICES],
        project: Option<&Routes>,
    ) {
        self.last_frame = frame;
        let routes = project.copied().unwrap_or(self.routes);
        let mut levels = 0u8;
        for route in routes.iter() {
            if route.gate_port != 0 && gates & (1 << (route.channel - 1)) != 0 {
                levels |= 1 << (route.gate_port - 1);
            }
        }
        // Release old assignments before their ports carry a new strike or gate.
        self.send_levels(self.high_ports & levels, frame);
        for route in routes.iter() {
            if let Some(hit) = strikes[usize::from(route.channel - 1)] {
                self.sender.send(packet(route, frame, hit));
            }
        }
        self.send_levels(levels, frame);
    }
    fn send_levels(&mut self, levels: u8, frame: u64) {
        let mut changed = self.high_ports ^ levels;
        while changed != 0 {
            let index = changed.trailing_zeros() as u8;
            let mask = 1 << index;
            let packet = crate::clock_output::gate_packet(index + 1, frame, levels & mask != 0);
            if self.sender.send(packet) {
                self.high_ports ^= mask;
            }
            changed ^= mask;
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        self.send_levels(0, self.last_frame.saturating_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calibrated_note_and_trigger_share_one_timestamp() {
        let route = Route {
            channel: 3,
            pitch_port: 2,
            trigger_port: 6,
            gate_port: 0,
            zero_note: 60,
            mv_per_octave: 1000,
        };
        for (note, mv) in [(48, -1000i32), (59, -83), (60, 0), (67, 583), (72, 1000)] {
            let p = packet(
                &route,
                48123,
                engine::Strike {
                    note,
                    velocity: 100,
                    accent: 78,
                },
            );
            assert_eq!(&p[..2], b"N\x02");
            assert_eq!(&p[2..10], &48123u64.to_be_bytes());
            assert_eq!(&p[10..14], &mv.to_be_bytes());
            assert_eq!(p[14..], [6, note as u8, 100, 78]);
        }
        let duplicate = serde_json::json!({"address":"127.0.0.1:8080","routes":[route,route]});
        assert!(Config::parse(&duplicate.to_string()).is_err());
    }
}
