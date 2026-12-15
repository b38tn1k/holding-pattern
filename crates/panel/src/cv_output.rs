//! Calibrated continuous outputs sampled on the audio clock.
use crate::clock_output::{Counters, Sender};
use music::{
    Performance,
    cv_routing::{Routes, Source},
};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::OnceLock};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    address: SocketAddr,
    #[serde(default)]
    routes: Routes,
}
impl Config {
    fn parse(text: &str) -> crate::Result<Self> {
        let config: Self = serde_json::from_str(text)?;
        if config.address.port() == 0 {
            return Err("Choose a nonzero UDP destination port".into());
        }
        Ok(config)
    }
}

#[derive(Default)]
pub struct Diagnostics {
    config: OnceLock<Config>,
    counters: Counters,
}
#[derive(Serialize)]
pub struct Report {
    config: Option<Config>,
    delivery: crate::clock_output::Report,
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
    id: "cv_continuous",
    label: "Continuous CV",
    open: |d| Output::configured(&d.cv),
};

impl crate::output::FrameOutput for Output {
    fn emit_frame(&mut self, frame: &crate::output::OutputFrame<'_>) {
        self.emit(frame.number, frame.state, frame.engine);
    }
}

pub struct Output {
    driven: u8,
    config: Config,
    sender: Sender,
}
impl Output {
    pub fn configured(
        diagnostics: &Diagnostics,
    ) -> crate::Result<Option<crate::output::Connection>> {
        let Some(text) = crate::clock_output::setting("PULSE_GARDEN_CV_OUT", "cv-out.json")? else {
            return Ok(None);
        };
        let config = Config::parse(&text)?;
        let (sender, worker) = Sender::connect(config.address, diagnostics.counters.clone())?;
        let _ = diagnostics.config.set(config.clone());
        Ok(Some(crate::output::Connection {
            sender: Box::new(Self {
                config,
                sender,
                driven: 0,
            }),
            worker: Some(worker),
        }))
    }

    pub fn emit(&mut self, frame: u64, state: &Performance, engine: &engine::Engine) {
        if !frame.is_multiple_of(u64::from(engine::SAMPLE_RATE) / 100) {
            return;
        }
        let mut active = 0;
        for r in state
            .cv_routes
            .as_ref()
            .unwrap_or(&self.config.routes)
            .iter()
        {
            let mask = 1 << (r.port - 1);
            active |= mask;
            let ch = usize::from(r.channel - 1);
            let value = match r.source {
                Source::Parameter(music::Parameter::CvValue) => engine.cv_value(ch),
                Source::Parameter(p) => Some(p.value(state, ch)),
                Source::Route(slot) => engine.route_offsets(ch)[usize::from(slot - 1)],
            };
            let mv = value.map_or(0, |v| r.voltage(v));
            if self.sender.send(packet(r.port, frame, mv)) {
                self.driven |= mask;
            }
        }
        // Neutralize removed ports once, retrying if the callback queue was full.
        let mut removed = self.driven & !active;
        while removed != 0 {
            let bit = removed.trailing_zeros() as u8;
            let mask = 1 << bit;
            if self.sender.send(packet(bit + 1, frame, 0)) {
                self.driven &= !mask;
            }
            removed &= !mask;
        }
    }
}

fn packet(port: u8, frame: u64, mv: i32) -> [u8; 18] {
    let mut bytes = [0; 18];
    bytes[0] = b'V';
    bytes[1] = port;
    bytes[2..10].copy_from_slice(&frame.to_be_bytes());
    bytes[10..14].copy_from_slice(&mv.to_be_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_voltage_calibration_and_port_validation() {
        let text = r#"{"address":"127.0.0.1:9080","routes":[{"port":2,"channel":8,"source":{"route":2},"range":[-100,100],"millivolts":[5000,-5000]}]}"#;
        let config = Config::parse(text).unwrap();
        assert_eq!(
            [-101, -50, 0, 50, 101].map(|v| config.routes.iter().next().unwrap().voltage(v)),
            [5000, 2500, 0, -2500, -5000]
        );
        assert!(Config::parse(&text.replace("\"route\":2", "\"route\":3")).is_err());
        let route = *config.routes.iter().next().unwrap();
        assert!(Routes::try_from(vec![route, route]).is_err());
        assert_eq!(Routes::unpack(config.routes.pack()), config.routes);
    }
}
