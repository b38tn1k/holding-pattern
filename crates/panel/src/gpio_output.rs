//! Frame-stamped GPIO levels for the software adapter.
use crate::{
    clock_output::{self, Sender},
    output::{Connection, FrameOutput, OutputFrame, OutputProvider},
};
use music::gpio::{Outputs, Source};

pub const PROVIDER: OutputProvider = OutputProvider {
    id: "gpio",
    label: "Simulated GPIO",
    open: |d| {
        let Some(setting) = clock_output::setting("PULSE_GARDEN_GPIO_OUT", "gpio-out.txt")? else {
            return Ok(None);
        };
        let address: std::net::SocketAddr = setting.trim().parse()?;
        if address.port() == 0 {
            return Err("expected a nonzero GPIO destination port".into());
        }
        let (sender, worker) = Sender::connect(address, d.gpio.clone())?;
        Ok(Some(Connection {
            sender: Box::new(Output {
                sender,
                levels: Levels::default(),
                sent: 0,
                last_frame: 0,
            }),
            worker: Some(worker),
        }))
    },
};

#[derive(Default)]
struct Levels {
    routes: Outputs,
    pulse_end: [u64; 8],
}

impl Levels {
    fn sample(
        &mut self,
        routes: Outputs,
        frame: u64,
        running: bool,
        gates: u8,
        strikes: u8,
        pulse: Option<u64>,
    ) -> u8 {
        let mut levels = 0;
        for (i, source) in routes.0.into_iter().enumerate() {
            if self.routes.0[i] != source {
                self.pulse_end[i] = 0;
            }
            let fire = match source {
                Source::Trigger(ch) => strikes & (1 << (ch - 1)) != 0,
                Source::Clock(ppqn) => pulse.is_some_and(|p| {
                    p.is_multiple_of(4 * music::sequencing::PULSES_PER_STEP / u64::from(ppqn))
                }),
                _ => false,
            };
            if fire {
                self.pulse_end[i] = frame.saturating_add(u64::from(engine::SAMPLE_RATE) / 1000);
            }
            let high = match source {
                Source::Off => false,
                Source::Transport => running,
                Source::Gate(ch) => gates & (1 << (ch - 1)) != 0,
                Source::Trigger(_) | Source::Clock(_) => frame < self.pulse_end[i],
            };
            if high {
                levels |= 1 << i;
            }
        }
        self.routes = routes;
        levels
    }
}
struct Output {
    sender: Sender,
    levels: Levels,
    sent: u8,
    last_frame: u64,
}
impl Output {
    fn send_levels(&mut self, frame: u64, levels: u8) {
        let mut changed = self.sent ^ levels;
        while changed != 0 {
            let bit = changed.trailing_zeros() as u8;
            let mask = 1 << bit;
            if self.sender.send(clock_output::gate_packet(
                bit + 1,
                frame,
                levels & mask != 0,
            )) {
                self.sent ^= mask;
            }
            changed ^= mask;
        }
    }
}
impl FrameOutput for Output {
    fn emit_frame(&mut self, frame: &OutputFrame<'_>) {
        let strikes = frame.engine.frame_strikes().map_or(0, |hits| {
            hits.iter()
                .enumerate()
                .fold(0, |mask, (i, s)| mask | (u8::from(s.is_some()) << i))
        });
        let levels = self.levels.sample(
            frame.state.gpio_outputs,
            frame.number,
            frame.state.running,
            frame.engine.external_gates(),
            strikes,
            frame.engine.frame_pulse(),
        );
        self.send_levels(frame.number, levels);
        self.last_frame = frame.number;
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        self.sender
            .finish_gates(self.last_frame.saturating_add(1), self.sent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulses_expire_at_one_millisecond_and_rerouted_lines_release() {
        use Source::*;
        let mut routes = Outputs([
            Gate(8),
            Trigger(2),
            Clock(24),
            Transport,
            Off,
            Off,
            Off,
            Off,
        ]);
        assert_eq!(Outputs::unpack(routes.pack()), routes);
        let mut levels = Levels::default();
        assert_eq!(levels.sample(routes, 100, true, 128, 2, Some(4)), 15);
        assert_eq!(levels.sample(routes, 147, false, 0, 0, None), 6);
        assert_eq!(levels.sample(routes, 148, false, 0, 0, None), 0);
        assert_eq!(levels.sample(routes, 200, true, 0, 2, Some(5)), 10);
        routes.0[1] = Trigger(3);
        assert_eq!(levels.sample(routes, 201, true, 0, 0, None), 8);
        for source in [Gate(0), Trigger(9), Clock(0), Clock(5)] {
            routes.0[0] = source;
            assert!(!routes.valid());
        }
    }
}
