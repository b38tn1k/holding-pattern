//! Buffer timestamped modular, digital GPIO or MIDI clock edges off the audio thread.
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
    gpio_ppqn: OnceLock<u8>,
    pub tempo: AtomicU8,
    pub link_peers: AtomicU64,
    pub link_bpm: AtomicU64,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    gpio_ppqn: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_bpm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_peers: Option<u64>,
    tempo: Option<u8>,
    setup_error: Option<String>,
    accepted: u64,
    rejected: u64,
    dropped: u64,
    errors: u64,
}
impl Diagnostics {
    pub fn external_tempo(&self) -> Option<u8> {
        if let Some(bpm) = self.link_tempo() {
            return Some(bpm.round().clamp(1., 255.) as u8);
        }
        (self.address.get().is_some() || self.midi_port.get().is_some())
            .then(|| self.tempo.load(Relaxed))
    }

    pub fn link_tempo(&self) -> Option<f64> {
        let tempo = f64::from_bits(self.link_bpm.load(Relaxed));
        (tempo > 0.).then_some(tempo)
    }

    pub fn report(&self) -> Report {
        Report {
            link_bpm: self.link_tempo(),
            link_peers: self.link_tempo().map(|_| self.link_peers.load(Relaxed)),
            address: self.address.get().copied(),
            midi_port: self.midi_port.get().cloned(),
            gpio_ppqn: self.gpio_ppqn.get().copied(),
            tempo: std::num::NonZeroU8::new(self.tempo.load(Relaxed)).map(|v| v.get()),
            setup_error: self.setup_error.get().cloned(),
            accepted: self.accepted.load(Relaxed),
            rejected: self.rejected.load(Relaxed),
            dropped: self.dropped.load(Relaxed),
            errors: self.errors.load(Relaxed),
        }
    }
}
pub enum Source {
    Edges(Input),
    #[cfg(feature = "link")]
    Link(crate::link::Session),
}

impl Source {
    pub fn configured(diag: Arc<Diagnostics>, _tempo: u8) -> crate::Result<Option<Self>> {
        use crate::clock_output::setting;
        match setting("PULSE_GARDEN_LINK", "ableton-link.txt")?
            .as_deref()
            .map(str::trim)
        {
            None | Some("off") => Input::configured(diag).map(|s| s.map(Self::Edges)),
            Some("on") => {
                #[cfg(feature = "link")]
                {
                    crate::link::check_clock_source()?;
                    Ok(Some(Self::Link(crate::link::Session::new(_tempo)?)))
                }
                #[cfg(not(feature = "link"))]
                Err("This build requires the link feature to enable Ableton Link".into())
            }
            _ => Err("Ableton Link setting must be on or off".into()),
        }
    }

    pub fn begin_buffer(&mut self, _latency: Duration) {
        #[cfg(feature = "link")]
        if let Self::Link(link) = self {
            link.begin_buffer(_latency);
        }
    }

    pub fn block(
        &mut self,
        state: &music::Performance,
        _offset: u64,
        _command: u64,
        _diag: &Diagnostics,
    ) -> (Timing, bool) {
        match self {
            Self::Edges(input) => input.block(state),
            #[cfg(feature = "link")]
            Self::Link(link) => link.block(state, _offset, _command, _diag),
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
/// A digital clock has levels and sender frames, but no absolute song position.
struct GpioTicks {
    stride: u64,
    high: bool,
    last_frame: Option<u64>,
    next_pulse: u64,
}
impl GpioTicks {
    fn new(ppqn: u8) -> crate::Result<Self> {
        if !music::note_routing::ClockRoute::RESOLUTIONS.contains(&ppqn) {
            return Err("GPIO clock resolution must be a positive divisor of 96 PPQN".into());
        }
        Ok(Self {
            stride: 4 * music::sequencing::PULSES_PER_STEP / u64::from(ppqn),
            high: false,
            last_frame: None,
            next_pulse: 0,
        })
    }

    fn receive(&mut self, bytes: &[u8], line: u8) -> Result<Option<Edge>, ()> {
        let Some((port, music::control_input::InputValue::Gate(high), Some(frame))) =
            crate::cv::decode(bytes)
        else {
            return Err(());
        };
        if port != line {
            return Err(());
        }
        if let Some(previous) = self.last_frame {
            if frame == 0 && previous > 0 && high {
                self.high = false;
                self.next_pulse = 0;
            } else if frame < previous || (frame == previous && high != self.high) {
                return Err(());
            }
        }
        self.last_frame = Some(frame);
        let rising = high && !self.high;
        self.high = high;
        Ok(rising.then(|| {
            let pulse = self.next_pulse;
            self.next_pulse = self.next_pulse.wrapping_add(self.stride);
            Edge { frame, pulse }
        }))
    }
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
        let gpio = crate::clock_output::setting("PULSE_GARDEN_GPIO_CLOCK_IN", "gpio-clock-in.txt")?;
        let sources = [&cv, &midi, &gpio].iter().filter(|s| s.is_some()).count();
        if sources > 1 {
            return Err("Select one external clock source (MIDI, CV or GPIO)".into());
        }
        if sources == 0 {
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
        let is_gpio = gpio.is_some();
        let Some(text) = gpio.or(cv) else {
            return Ok(None);
        };
        let mut fields = text.split_whitespace();
        let address: SocketAddr = fields
            .next()
            .ok_or("missing clock listen address")?
            .parse()?;
        let port: u8 = fields.next().ok_or("missing clock input port")?.parse()?;
        let ppqn = if is_gpio {
            Some(
                fields
                    .next()
                    .ok_or("missing GPIO clock resolution")?
                    .parse::<u8>()?,
            )
        } else {
            None
        };
        let mut ticks = ppqn.map(GpioTicks::new).transpose()?;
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
            .name(
                if is_gpio {
                    "gpio-clock-input"
                } else {
                    "cv-clock-input"
                }
                .into(),
            )
            .spawn(move || {
                let mut buf = [0; 19];
                while !stopped.load(Relaxed) {
                    match socket.recv(&mut buf) {
                        Ok(n) => {
                            let decoded = match &mut ticks {
                                Some(ticks) => ticks.receive(&buf[..n], port),
                                None => decode(&buf[..n], port).map(Some).ok_or(()),
                            };
                            match decoded {
                                Ok(Some(edge)) => {
                                    status.accepted.fetch_add(1, Relaxed);
                                    if queue.force_push(edge).ok().flatten().is_some() {
                                        status.dropped.fetch_add(1, Relaxed);
                                    }
                                }
                                Ok(None) => {}
                                Err(()) => {
                                    status.rejected.fetch_add(1, Relaxed);
                                }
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
        if let Some(ppqn) = ppqn {
            let _ = diag.gpio_ppqn.set(ppqn);
        }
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
                (edge.pulse == 0
                    && ((edge.frame == 0 && last != edge)
                        || (last.pulse != 0 && edge.frame > last.frame)))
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
    fn a_sender_restart_replaces_an_unpaired_first_edge() {
        let mut input = Input {
            queue: Arc::new(ConcurrentQueue::bounded(4)),
            stopped: Default::default(),
            midi: None,
            follower: Default::default(),
            last: None,
            restart: None,
            acquiring: true,
        };
        let state = music::Performance::default();
        input
            .queue
            .push(Edge {
                frame: 1_000_000,
                pulse: 0,
            })
            .unwrap();
        assert!(matches!(input.block(&state), (Timing::Waiting, false)));
        input.queue.push(Edge { frame: 0, pulse: 0 }).unwrap();
        input
            .queue
            .push(Edge {
                frame: 6000,
                pulse: 24,
            })
            .unwrap();
        assert!(matches!(input.block(&state), (Timing::External(_), true)));
    }

    #[test]
    fn gpio_clock_counts_only_timestamped_rising_edges_on_the_selected_line() {
        let mut ticks = GpioTicks::new(4).unwrap();
        let receive = |t: &mut GpioTicks, line, frame, high| {
            t.receive(&crate::clock_output::gate_packet(line, frame, high), 3)
        };
        assert_eq!(receive(&mut ticks, 3, 70, false), Ok(None));
        assert_eq!(
            receive(&mut ticks, 3, 100, true),
            Ok(Some(Edge {
                frame: 100,
                pulse: 0
            }))
        );
        assert_eq!(receive(&mut ticks, 3, 100, true), Ok(None));
        assert_eq!(receive(&mut ticks, 3, 115, false), Ok(None));
        assert_eq!(receive(&mut ticks, 3, 105, true), Err(()));
        assert_eq!(receive(&mut ticks, 2, 5000, true), Err(()));
        assert_eq!(
            receive(&mut ticks, 3, 6100, true),
            Ok(Some(Edge {
                frame: 6100,
                pulse: 24
            }))
        );
        assert_eq!(
            receive(&mut ticks, 3, 0, true),
            Ok(Some(Edge { frame: 0, pulse: 0 }))
        );
        assert_eq!(ticks.receive(b"G\x03\x00\x01", 3), Err(()));
        assert!(GpioTicks::new(0).is_err() && GpioTicks::new(5).is_err());
    }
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
