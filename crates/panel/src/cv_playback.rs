//! The panel owns packet buffers until the audio thread returns them for recycling.
use concurrent_queue::ConcurrentQueue;
use music::{
    Parameter, Performance,
    control_input::InputValue,
    input_timeline::{CAPACITY, InputTimeline},
};
use std::{
    collections::VecDeque,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::SeqCst},
    },
};

use crate::{audio::Parameters, controls::Controls};

pub const OUTSTANDING: usize = CAPACITY + 32;

#[derive(Debug)]
pub(crate) struct Level {
    sender: SocketAddr,
    frame: Option<u64>,
    port: u8,
    signal: InputValue,
    edits: Vec<(Parameter, usize, i16)>,
}

impl Level {
    pub fn new(
        sender: SocketAddr,
        port: u8,
        signal: InputValue,
        frame: Option<u64>,
        controls: &Controls,
    ) -> Self {
        let edits = controls
            .input_mappings
            .iter()
            .filter_map(|m| {
                Some((
                    m.parameter,
                    usize::from(m.channel - 1),
                    m.value(port, signal)?,
                ))
            })
            .collect();
        Self {
            sender,
            frame,
            port,
            signal,
            edits,
        }
    }

    pub fn panel(&self, controls: &mut Controls) {
        for &(parameter, channel, value) in &self.edits {
            controls.set_parameter(parameter, channel, value);
        }
    }

    fn playback(&self, state: &mut Performance) {
        for &(parameter, channel, value) in &self.edits {
            parameter.set(state, channel, value);
        }
    }
}

pub(crate) struct Exchange {
    pub incoming: ConcurrentQueue<Arc<Level>>,
    pub applied: ConcurrentQueue<(u64, Arc<Level>)>,
    pub retired: ConcurrentQueue<Arc<Level>>,
    pub published: AtomicU64,
    pub dropped: AtomicU64,
}

impl Default for Exchange {
    fn default() -> Self {
        Self {
            incoming: ConcurrentQueue::bounded(OUTSTANDING),
            applied: ConcurrentQueue::bounded(OUTSTANDING),
            retired: ConcurrentQueue::bounded(OUTSTANDING),
            published: 0.into(),
            dropped: 0.into(),
        }
    }
}

pub(crate) struct Playback {
    timeline: InputTimeline<SocketAddr, Arc<Level>>,
    unseen: VecDeque<(u64, Arc<Level>)>,
    serial: u64,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            timeline: Default::default(),
            unseen: VecDeque::with_capacity(OUTSTANDING),
            serial: 0,
        }
    }
}

impl Playback {
    pub fn snapshot(&mut self, exchange: &Exchange, state: &mut Performance, ack: u64) {
        while self.unseen.front().is_some_and(|(id, _)| *id <= ack) {
            let (_, event) = self.unseen.pop_front().unwrap();
            // The panel admits at most OUTSTANDING events across all queues, including returns.
            exchange
                .retired
                .push(event)
                .expect("CV event retirement capacity");
        }
        for (_, level) in &self.unseen {
            level.playback(state);
        }
    }

    pub fn block(&mut self, parameters: &Parameters, state: &mut Performance, now: u64) {
        let exchange = &parameters.cv_input;
        for _ in 0..32 {
            let Ok(level) = exchange.incoming.pop() else {
                break;
            };
            let result = match level.frame {
                Some(frame) => self
                    .timeline
                    .schedule(level.sender, frame, now, level, |old| {
                        exchange
                            .retired
                            .push(old)
                            .expect("CV event retirement capacity");
                    }),
                None => self.timeline.immediate(now, level),
            };
            if let Err(level) = result {
                exchange.dropped.fetch_add(1, SeqCst);
                exchange
                    .retired
                    .push(level)
                    .expect("CV event retirement capacity");
            }
        }
        while let Some(level) = self.timeline.pop_due(now) {
            let port = usize::from(level.port - 1);
            parameters.set_input_level(port, level.signal);
            match level.signal {
                InputValue::Millivolts(mv) => state.cv_millivolts[port] = mv,
                InputValue::Gate(high) => {
                    let mask = 1 << port;
                    state.gate_levels = (state.gate_levels & !mask) | (u8::from(high) << port);
                }
            }
            if level.edits.is_empty() {
                exchange
                    .retired
                    .push(level)
                    .expect("CV event retirement capacity");
                continue;
            }
            level.playback(state);
            self.serial += 1;
            exchange
                .applied
                .push((self.serial, level.clone()))
                .expect("CV acknowledgement capacity");
            self.unseen.push_back((self.serial, level));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpublished_levels_survive_a_snapshot_until_the_panel_acknowledges_them() {
        let mut playback = Playback::default();
        let mut state = Performance::default();
        let params = Parameters::new(state);
        let exchange = &params.cv_input;
        let sender = "127.0.0.1:10000".parse().unwrap();
        for (frame, pan) in [(2000, -20), (2048, 45)] {
            exchange
                .incoming
                .push(Arc::new(Level {
                    sender,
                    frame: Some(frame),
                    port: 2,
                    signal: InputValue::Millivolts(pan * 10),
                    edits: vec![(Parameter::Pan, 1, pan)],
                }))
                .unwrap();
        }
        playback.block(&params, &mut state, 0);
        assert_eq!(Parameter::Pan.value(&state, 1), -20);
        assert_eq!(state.cv_millivolts[1], -200);
        playback.block(&params, &mut state, 24);
        assert_eq!(exchange.applied.len(), 1);
        playback.block(&params, &mut state, 48);
        let mut stale = Performance::default();
        playback.snapshot(exchange, &mut stale, 1);
        assert_eq!(Parameter::Pan.value(&stale, 1), 45);
        assert_eq!(exchange.retired.len(), 1);
        Parameter::Pan.set(&mut stale, 1, 75);
        playback.snapshot(exchange, &mut stale, 2);
        assert_eq!(Parameter::Pan.value(&stale, 1), 75);
        assert_eq!(exchange.retired.len(), 2);
    }
}
