//! Buffer timestamped modular or MIDI clock edges off the audio thread.
use concurrent_queue::ConcurrentQueue;
use midir::{MidiInput, MidiInputConnection, ext::VirtualInput};
use music::external_clock::{Edge, Follower, Timing};
use std::{
    io,
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

#[derive(Default)]
pub struct Diagnostics {
    address: OnceLock<(SocketAddr, u8)>,
    midi_port: OnceLock<String>,
    pub tempo: AtomicU8,
    pub setup_error: OnceLock<String>,
    accepted: AtomicU64,
    rejected: AtomicU64,
    dropped: AtomicU64,
    errors: AtomicU64,
}
#[derive(serde::Serialize)]
pub struct Report {
    address: Option<(SocketAddr, u8)>,
    midi_port: Option<String>,
    tempo: Option<u8>,
    setup_error: Option<String>,
    accepted: u64,
    rejected: u64,
    dropped: u64,
    errors: u64,
}
impl Diagnostics {
    pub fn external_tempo(&self) -> Option<u8> {
        (self.address.get().is_some() || self.midi_port.get().is_some())
            .then(|| self.tempo.load(Relaxed))
    }

    pub fn report(&self) -> Report {
        Report {
            address: self.address.get().copied(),
            midi_port: self.midi_port.get().cloned(),
            tempo: std::num::NonZeroU8::new(self.tempo.load(Relaxed)).map(|v| v.get()),
            setup_error: self.setup_error.get().cloned(),
            accepted: self.accepted.load(Relaxed),
            rejected: self.rejected.load(Relaxed),
            dropped: self.dropped.load(Relaxed),
            errors: self.errors.load(Relaxed),
        }
    }
}
pub struct Input {
    queue: Arc<ConcurrentQueue<Edge>>,
    stopped: Arc<AtomicBool>,
    midi: Option<MidiInputConnection<()>>,
    follower: Follower,
    last: Option<Edge>,
    restart: Option<u32>,
    acquiring: bool,
}
fn decode(buf: &[u8], port: u8) -> Option<Edge> {
    if buf.len() != 18 || buf[..2] != [b'C', port] {
        return None;
    }
    Some(Edge {
        frame: u64::from_be_bytes(buf[2..10].try_into().ok()?),
        pulse: u64::from_be_bytes(buf[10..18].try_into().ok()?),
    })
}
/// Convert MIDI's 24 clocks per quarter into the engine's sample and pulse units.
/// Once a missing clock has held playback, resuming must not replay the idle time.
#[derive(Default)]
struct MidiTicks {
    previous_us: Option<u64>,
    interval_us: Option<u64>,
    elapsed_us: u64,
    last_frame: Option<u64>,
    pulse: u64,
}
impl MidiTicks {
    fn receive(&mut self, micros: u64, bytes: &[u8]) -> Option<Edge> {
        if bytes == [0xfa] {
            self.pulse = 0;
            return None;
        }
        if bytes != [0xf8] {
            return None;
        }
        if let Some(previous) = self.previous_us {
            let interval = micros.checked_sub(previous)?;
            // Even at the panel minimum of 50 BPM, a tick takes only 50 ms.
            self.elapsed_us += if interval > 250_000 {
                self.interval_us.unwrap_or(50_000)
            } else {
                if interval >= 2_000 {
                    self.interval_us = Some(interval);
                }
                interval
            };
        }
        self.previous_us = Some(micros);
        const PULSES_PER_TICK: u64 = 4 * music::sequencing::PULSES_PER_STEP / 24;
        let timestamp = self.elapsed_us / 1000 * 48 + self.elapsed_us % 1000 * 48 / 1000;
        // USB/ALSA can deliver several clocks with a single timestamp. Give
        // each pulse one DSP block, then rejoin the sender's absolute time.
        let frame = self.last_frame.map_or(timestamp, |last| {
            timestamp.max(last + PULSES_PER_TICK * music::control_clock::BLOCK as u64)
        });
        let edge = Edge {
            frame,
            pulse: self.pulse,
        };
        self.last_frame = Some(frame);
        self.pulse = self.pulse.wrapping_add(PULSES_PER_TICK);
        Some(edge)
    }
}
impl Input {
    pub fn configured(diag: Arc<Diagnostics>) -> crate::Result<Option<Self>> {
        let cv = crate::clock_output::setting("PULSE_GARDEN_CV_CLOCK_IN", "cv-clock-in.txt")?;
        let midi = crate::clock_output::setting("PULSE_GARDEN_MIDI_CLOCK_IN", "midi-clock-in.txt")?;
        if cv.is_none() && midi.is_none() {
            return Ok(None);
        }
        let mut input = Self {
            queue: Arc::new(ConcurrentQueue::bounded(512)),
            stopped: Arc::new(AtomicBool::new(false)),
            midi: None,
            follower: Default::default(),
            last: None,
            restart: None,
            acquiring: true,
        };
        if let Some(name) = midi {
            if cv.is_some() {
                return Err("Select one external clock source (MIDI or CV)".into());
            }
            let name = name.trim();
            let receiver = MidiInput::new("Holding Pattern clock input")?;
            let queue = input.queue.clone();
            let status = diag.clone();
            let mut ticks = MidiTicks::default();
            let receive = move |micros: u64, bytes: &[u8], _: &mut ()| {
                if let Some(edge) = ticks.receive(micros, bytes) {
                    status.accepted.fetch_add(1, Relaxed);
                    if queue.force_push(edge).ok().flatten().is_some() {
                        status.dropped.fetch_add(1, Relaxed);
                    }
                }
            };
            input.midi = Some(if name == "virtual" {
                receiver.create_virtual("Holding Pattern clock in", receive, ())?
            } else {
                let ports = receiver.ports();
                let mut matches = ports
                    .iter()
                    .filter(|p| receiver.port_name(p).is_ok_and(|n| n == name));
                let port = matches.next().ok_or("MIDI clock input port not found")?;
                if matches.next().is_some() {
                    return Err("Multiple MIDI clock inputs have this name".into());
                }
                receiver.connect(port, "Holding Pattern clock in", receive, ())?
            });
            let _ = diag.midi_port.set(
                if name == "virtual" {
                    "Holding Pattern clock in"
                } else {
                    name
                }
                .to_owned(),
            );
            return Ok(Some(input));
        }
        let Some(text) = cv else { return Ok(None) };
        let mut fields = text.split_whitespace();
        let address: SocketAddr = fields
            .next()
            .ok_or("missing clock listen address")?
            .parse()?;
        let port: u8 = fields.next().ok_or("missing clock input port")?.parse()?;
        if !(1..=8).contains(&port) || fields.next().is_some() {
            return Err("Choose a UDP listen address and clock port 1–8".into());
        }
        let socket = UdpSocket::bind(address)?;
        socket.set_read_timeout(Some(Duration::from_millis(50)))?;
        let bound = socket.local_addr()?;
        let queue = input.queue.clone();
        let stopped = input.stopped.clone();
        let status = diag.clone();
        std::thread::Builder::new()
            .name("cv-clock-input".into())
            .spawn(move || {
                let mut buf = [0; 19];
                while !stopped.load(Relaxed) {
                    match socket.recv(&mut buf) {
                        Ok(n) => {
                            if let Some(edge) = decode(&buf[..n], port) {
                                status.accepted.fetch_add(1, Relaxed);
                                if queue.force_push(edge).ok().flatten().is_some() {
                                    status.dropped.fetch_add(1, Relaxed);
                                }
                            } else {
                                status.rejected.fetch_add(1, Relaxed);
                            }
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::WouldBlock
                                    | io::ErrorKind::TimedOut
                                    | io::ErrorKind::Interrupted
                            ) => {}
                        Err(_) => {
                            status.errors.fetch_add(1, Relaxed);
                            break;
                        }
                    }
                }
            })?;
        let _ = diag.address.set((bound, port));
        Ok(Some(input))
    }

    pub fn block(&mut self, state: &music::Performance) -> (Timing, bool) {
        if !state.running || self.restart.is_some_and(|prev| prev != state.restart) {
            self.follower = Follower::default();
            self.last = None;
            self.acquiring = true;
            // Discard the existing backlog at stop/restart, bounded even with a busy sender.
            for _ in 0..self.queue.len() {
                let _ = self.queue.pop();
            }
        }
        self.restart = Some(state.restart);
        if !state.running {
            return (Timing::Waiting, false);
        }
        for _ in 0..16 {
            if !self.follower.needs_edge() {
                break;
            }
            let Ok(edge) = self.queue.pop() else {
                break;
            };
            if self.last.is_some_and(|last| {
                (edge.pulse == 0 && last.pulse != 0 && (edge.frame == 0 || edge.frame > last.frame))
                    || (edge.pulse.saturating_sub(last.pulse) > 96
                        || edge.frame.saturating_sub(last.frame) > 2_880_000)
            }) {
                self.follower = Follower::default();
                self.last = None;
                self.acquiring = true;
            }
            if self.follower.offer(edge) {
                self.last = Some(edge);
            }
        }
        match self.follower.block() {
            Some(pos) => {
                let pos = if self.midi.is_some() {
                    pos.with_local_swing()
                } else {
                    pos
                };
                (Timing::External(pos), std::mem::take(&mut self.acquiring))
            }
            None => (Timing::Waiting, false),
        }
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        self.stopped.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coalesced_midi_timestamps_keep_every_tick_and_rejoin_the_sender() {
        let mut ticks = MidiTicks::default();
        for (time, frame, pulse) in [(0, 0, 0), (0, 96, 4), (10, 192, 8), (62_500, 3000, 12)] {
            assert_eq!(ticks.receive(time, &[0xf8]), Some(Edge { frame, pulse }));
        }
    }

    #[test]
    fn midi_clock_converts_ticks_and_resumes_without_replaying_idle_time() {
        let mut ticks = MidiTicks::default();
        assert_eq!(ticks.receive(500, &[0xb0, 1, 2]), None);
        for (time, frame, pulse) in [(1000, 0, 0), (21_834, 1000, 4), (2_000_000, 2000, 8)] {
            assert_eq!(ticks.receive(time, &[0xf8]), Some(Edge { frame, pulse }));
        }
        assert_eq!(ticks.receive(2_000_010, &[0xfa]), None);
        assert_eq!(
            ticks.receive(2_020_834, &[0xf8]),
            Some(Edge {
                frame: 3000,
                pulse: 0
            })
        );
    }
}
