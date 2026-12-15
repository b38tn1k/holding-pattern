//! Midir owns the ALSA connection. The panel drains channel controls and transport commands in receive order.
use concurrent_queue::ConcurrentQueue;
use midir::{MidiInput, MidiInputConnection, ext::VirtualInput};
use music::midi::Message;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering::Relaxed},
};

/// The audio consumer takes one ordered key edge per DSP block so a short
/// key press and release cannot collapse into one state update.
pub struct NoteQueue {
    events: ConcurrentQueue<(u64, music::midi::Note)>,
    generation: AtomicU64,
    accepted: AtomicU64,
    dropped: AtomicU64,
}

impl Default for NoteQueue {
    fn default() -> Self {
        Self {
            events: ConcurrentQueue::bounded(256),
            generation: 0.into(),
            accepted: 0.into(),
            dropped: 0.into(),
        }
    }
}

impl NoteQueue {
    fn push(&self, note: music::midi::Note) {
        let generation = self.generation.load(Relaxed);
        if self.events.push((generation, note)).is_err() {
            // A lost release must not leave a sounding key behind.
            self.generation
                .fetch_add(1, std::sync::atomic::Ordering::Release);
            self.dropped.fetch_add(1, Relaxed);
        } else {
            self.accepted.fetch_add(1, Relaxed);
        }
    }

    pub fn dispatch(
        &self,
        engine: &mut engine::Engine,
        state: &music::Performance,
        generation: &mut u64,
    ) -> (Option<music::midi::Note>, bool) {
        let mut released = false;
        let current = self.generation.load(std::sync::atomic::Ordering::Acquire);
        if *generation != current {
            engine.release_live_notes();
            released = true;
            *generation = current;
        }
        let mut edge = None;
        if let Ok((epoch, note)) = self.events.pop() {
            if epoch != *generation {
                // A producer can change generations after our initial load.
                engine.release_live_notes();
                released = true;
                *generation = self.generation.load(std::sync::atomic::Ordering::Acquire);
            }
            if epoch == *generation {
                edge = Some(note);
            }
        }
        engine.route_live_note(state, edge);
        (edge, released)
    }
}

pub const PROVIDER: crate::input::InputProvider = crate::input::InputProvider {
    id: "midi",
    label: "MIDI",
    kind: crate::input::InputKind::Midi,
    open: |params, has_playback, status| {
        let Some(mut input) = Input::configured(params.live_midi.clone())? else {
            return Ok(None);
        };
        status.midi_port = Some(input.port.clone());
        Ok(Some(Box::new(move |controls, params, status| {
            input.poll(has_playback.then_some(params), controls, status)
        })))
    },
};

pub struct Input {
    notes: Arc<NoteQueue>,
    _connection: MidiInputConnection<()>,
    events: Arc<ConcurrentQueue<(u64, Message)>>,
    dropped: Arc<AtomicU64>,
    pub port: String,
    pending_revision: Option<u64>,
}
impl Input {
    pub fn configured(notes: Arc<NoteQueue>) -> crate::Result<Option<Self>> {
        let Some(setting) = crate::clock_output::setting("PULSE_GARDEN_MIDI_IN", "midi-in.txt")?
        else {
            return Ok(None);
        };
        let name = setting.trim();
        let input = MidiInput::new("Holding Pattern")?;
        let events = Arc::new(ConcurrentQueue::bounded(256));
        let dropped = Arc::new(AtomicU64::new(0));
        let queue = events.clone();
        let overflow = dropped.clone();
        let note_queue = notes.clone();
        let receive = move |time: u64, bytes: &[u8], _: &mut ()| {
            if let Some(note) = music::midi::Note::decode(bytes) {
                note_queue.push(note);
            } else if let Some(event) = Message::decode(bytes)
                && queue.push((time, event)).is_err()
            {
                overflow.fetch_add(1, Relaxed);
            }
        };
        let connection = if name == "virtual" {
            input.create_virtual("Holding Pattern controls", receive, ())?
        } else {
            let ports = input.ports();
            let mut matches = ports
                .iter()
                .filter(|p| input.port_name(p).is_ok_and(|n| n == name));
            let port = matches.next().ok_or("MIDI input port not found")?;
            if matches.next().is_some() {
                return Err("Multiple MIDI inputs have this name".into());
            }
            input.connect(port, "Holding Pattern controls", receive, ())?
        };
        Ok(Some(Self {
            _connection: connection,
            notes,
            pending_revision: None,
            events,
            dropped,
            port: if name == "virtual" {
                "Holding Pattern controls".into()
            } else {
                name.into()
            },
        }))
    }

    pub fn poll(
        &mut self,
        playback: Option<&crate::audio::Parameters>,
        controls: &mut crate::controls::Controls,
        status: &mut crate::input::ReceiverStatus,
    ) -> bool {
        status.note_messages = self.notes.accepted.load(Relaxed);
        status.dropped = self.dropped.load(Relaxed) + self.notes.dropped.load(Relaxed);
        if let (Some(params), Some(revision)) = (playback, self.pending_revision)
            && !params.has_rendered(revision)
        {
            return false;
        }
        self.pending_revision = None;
        let mut changed = false;
        for _ in 0..64 {
            let Ok((time, event)) = self.events.pop() else {
                break;
            };
            status.accepted += 1;
            status.last_midi_us = Some(time);
            let event = match event {
                Message::Transport(command) => {
                    command.apply(&mut controls.sound);
                    status.transport_commands += 1;
                    status.last_transport = Some(command);
                    // The caller publishes this edit before the next UI poll. Wait
                    // for its audio callback before consuming a later transport edge.
                    self.pending_revision = playback.map(|params| params.next_revision());
                    return true;
                }
                Message::Channel(event) => event,
            };
            for i in 0..controls.midi_mappings.len() {
                let m = controls.midi_mappings[i];
                if let Some(value) = m.value(event) {
                    controls.set_parameter(m.parameter, usize::from(m.instrument - 1), value);
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::{Performance, midi::Note, modulation::PlaybackMode};

    #[test]
    fn lost_key_release_silences_old_generation_and_recovers() {
        let queue = NoteQueue::default();
        let mut state = Performance {
            running: false,
            ..Performance::default()
        };
        state.channels[0].sample_slot = 17;
        state.channels[0].sample_region.mode = PlaybackMode::Loop;
        state.channels[0].midi_input = 1;
        let bank = Arc::new(engine::SampleBank::default());
        bank.insert(17, vec![[0.5; 2]; 96]);
        let mut engine = engine::Engine::with_samples(3576, bank);
        let mut generation = 0;
        let key = Note {
            channel: 1,
            key: 60,
            velocity: 100,
        };
        let mut block = || {
            queue.dispatch(&mut engine, &state, &mut generation);
            for _ in 0..music::control_clock::BLOCK {
                engine.frame(&state);
            }
            engine.take_channel_peaks()[0]
        };
        queue.push(key);
        assert!(block() > 0.0);
        for _ in 0..256 {
            queue.push(key);
        }
        queue.push(Note { velocity: 0, ..key });
        assert_eq!(queue.dropped.load(Relaxed), 1);
        for _ in 0..256 {
            assert_eq!(block(), 0.0);
        }
        queue.push(key);
        assert!(block() > 0.0);
    }
}
