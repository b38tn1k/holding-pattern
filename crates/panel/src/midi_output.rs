//! Schedule MIDI notes and transport against CPAL playback time outside the audio callback.
use concurrent_queue::{ConcurrentQueue, PopError};
use midir::{MidiOutput, ext::VirtualOutput};
use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Diagnostics {
    port: OnceLock<String>,
    error: OnceLock<String>,
    clocks: AtomicU64,
    note_ons: AtomicU64,
    note_offs: AtomicU64,
    dropped: AtomicU64,
    errors: AtomicU64,
}
#[derive(serde::Serialize)]
pub struct Report {
    port: Option<String>,
    setup_error: Option<String>,
    clocks: u64,
    note_ons: u64,
    note_offs: u64,
    dropped: u64,
    errors: u64,
}
impl Diagnostics {
    pub fn report(&self) -> Report {
        Report {
            port: self.port.get().cloned(),
            setup_error: self.error.get().cloned(),
            clocks: self.clocks.load(Relaxed),
            note_ons: self.note_ons.load(Relaxed),
            note_offs: self.note_offs.load(Relaxed),
            dropped: self.dropped.load(Relaxed),
            errors: self.errors.load(Relaxed),
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Messages {
    position: Option<u16>,
    transport: Option<u8>,
    clock: bool,
    notes: Option<crate::midi_notes::Notes>,
}
impl Messages {
    fn empty(self) -> bool {
        self.position.is_none() && self.transport.is_none() && !self.clock && self.notes.is_none()
    }
}
#[derive(Default, Clone, Copy)]
struct Phase {
    last_tick: Option<u64>,
    restart: Option<u32>,
    playing: bool,
}
impl Phase {
    fn update(&mut self, running: bool, restart: u32, tick: Option<u64>) -> Messages {
        let mut msg = Messages::default();
        if self.restart != Some(restart) || tick.zip(self.last_tick).is_some_and(|(a, b)| a < b) {
            self.last_tick = None;
            self.restart = Some(restart);
        }
        if !running {
            if self.playing {
                msg.transport = Some(0xfc);
            }
            self.playing = false;
            return msg;
        }
        let Some(tick) = tick else {
            return msg;
        };
        if self.last_tick.is_none() {
            // Song Position Pointer resolves six clocks. Join a restored song
            // at the next representable sixteenth so the remote phase agrees.
            if !tick.is_multiple_of(6) {
                return msg;
            }
            if tick == 0 {
                msg.transport = Some(0xfa);
            } else {
                msg.position = Some(((tick / 6) & 0x3fff) as u16);
                msg.transport = Some(0xfb);
            }
        } else if !self.playing {
            msg.transport = Some(0xfb);
        }
        msg.clock = self.last_tick != Some(tick);
        self.last_tick = Some(tick);
        self.playing = true;
        msg
    }
}

pub struct Output {
    queue: Arc<ConcurrentQueue<(Instant, Messages)>>,
    diag: Arc<Diagnostics>,
    phase: Phase,
    voices: crate::midi_notes::Voices,
}
pub const PROVIDER: crate::output::OutputProvider = crate::output::OutputProvider {
    id: "midi",
    label: "MIDI",
    open: |d| {
        Output::open(d.midi.clone()).inspect_err(|e| {
            let _ = d.midi.error.set(e.to_string());
        })
    },
};

impl crate::output::FrameOutput for Output {
    fn emit_frame(&mut self, frame: &crate::output::OutputFrame<'_>) {
        self.block(
            frame.state,
            frame.engine,
            frame.buffer_start,
            frame.buffer_offset,
        );
    }
}

impl Output {
    fn open(diag: Arc<Diagnostics>) -> crate::Result<Option<crate::output::Connection>> {
        let Some(setting) = crate::clock_output::setting("PULSE_GARDEN_MIDI_OUT", "midi-out.txt")?
        else {
            return Ok(None);
        };
        let name = setting.trim();
        let output = MidiOutput::new("Holding Pattern clock")?;
        let label = "Holding Pattern clock";
        let mut conn = if name == "virtual" {
            output.create_virtual(label)?
        } else {
            let ports = output.ports();
            let mut matches = ports
                .iter()
                .filter(|p| output.port_name(p).is_ok_and(|n| n == name));
            let port = matches.next().ok_or("MIDI output port not found")?;
            if matches.next().is_some() {
                return Err("Multiple MIDI outputs have this name".into());
            }
            output.connect(port, label)?
        };
        let queue = Arc::new(ConcurrentQueue::<(Instant, Messages)>::bounded(256));
        let pending = queue.clone();
        let stats = diag.clone();
        let handle = thread::Builder::new()
            .name("midi-output".into())
            .spawn(move || {
                let mut playing = false;
                let mut sounding = [[false; 128]; 16];
                loop {
                    let (when, msg) = match pending.pop() {
                        Ok(event) => event,
                        Err(PopError::Closed) => break,
                        Err(PopError::Empty) => {
                            thread::sleep(Duration::from_micros(500));
                            continue;
                        }
                    };
                    if let Some(delay) = when.checked_duration_since(Instant::now()) {
                        thread::sleep(delay);
                    }
                    let mut send = |bytes: &[u8]| {
                        let ok = conn.send(bytes).is_ok();
                        if !ok {
                            stats.errors.fetch_add(1, Relaxed);
                        }
                        ok
                    };
                    if let Some(pos) = msg.position {
                        send(&[0xf2, (pos & 127) as u8, (pos >> 7) as u8]);
                    }
                    if let Some(status) = msg.transport {
                        send(&[status]);
                        playing = status != 0xfc;
                    }
                    if msg.clock && send(&[0xf8]) {
                        stats.clocks.fetch_add(1, Relaxed);
                    }
                    if let Some(notes) = msg.notes {
                        for key in notes.off.into_iter().flatten() {
                            let ch = key.channel - 1;
                            if send(&[0x80 | ch, key.pitch, 0]) {
                                sounding[ch as usize][key.pitch as usize] = false;
                                stats.note_offs.fetch_add(1, Relaxed);
                            }
                        }
                        for (key, velocity) in notes.on.into_iter().flatten() {
                            let ch = key.channel - 1;
                            if send(&[0x90 | ch, key.pitch, velocity]) {
                                sounding[ch as usize][key.pitch as usize] = true;
                                stats.note_ons.fetch_add(1, Relaxed);
                            }
                        }
                    }
                }
                for (ch, keys) in sounding.iter().enumerate() {
                    for (pitch, &active) in keys.iter().enumerate() {
                        if active {
                            if conn.send(&[0x80 | ch as u8, pitch as u8, 0]).is_ok() {
                                stats.note_offs.fetch_add(1, Relaxed);
                            } else {
                                stats.errors.fetch_add(1, Relaxed);
                            }
                        }
                    }
                }
                if playing && conn.send(&[0xfc]).is_err() {
                    stats.errors.fetch_add(1, Relaxed);
                }
            })?;
        let _ = diag
            .port
            .set(if name == "virtual" { label } else { name }.into());
        Ok(Some(crate::output::Connection {
            sender: Box::new(Self {
                queue,
                diag,
                phase: Phase::default(),
                voices: Default::default(),
            }),
            worker: Some(handle),
        }))
    }
    pub fn block(
        &mut self,
        state: &music::Performance,
        engine: &engine::Engine,
        playback: Instant,
        offset: u64,
    ) {
        let Some(strikes) = engine.frame_strikes() else {
            return;
        };
        let mut next = self.phase;
        let mut voices = self.voices;
        let mut batch = next.update(state.running, state.restart, engine.midi_tick());
        batch.notes = voices.update(
            engine.midi_outputs(),
            engine.external_gates(),
            strikes,
            self.phase.restart != Some(state.restart) || batch.transport == Some(0xfa),
        );
        if !batch.empty() {
            let when = playback
                + Duration::from_nanos(offset * 1_000_000_000 / u64::from(engine::SAMPLE_RATE));
            if self.queue.push((when, batch)).is_err() {
                self.diag.dropped.fetch_add(1, Relaxed);
                return;
            }
        }
        self.phase = next;
        self.voices = voices;
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        self.queue.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locate_then_continue_and_restart() {
        let mut phase = Phase::default();
        assert!(phase.update(true, 0, Some(77)).empty());
        let join = phase.update(true, 0, Some(78));
        assert_eq!(
            (join.position, join.transport, join.clock),
            (Some(13), Some(0xfb), true)
        );
        assert!(phase.update(true, 0, Some(78)).empty());
        assert_eq!(phase.update(false, 0, Some(78)).transport, Some(0xfc));
        let resume = phase.update(true, 0, Some(78));
        assert_eq!((resume.transport, resume.clock), (Some(0xfb), false));
        assert!(phase.update(true, 0, Some(79)).clock);
        let reset = phase.update(true, 1, Some(0));
        assert_eq!((reset.transport, reset.clock), (Some(0xfa), true));
    }
}
