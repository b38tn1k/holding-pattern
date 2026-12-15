//! Compiled external outputs. Open connections before starting the audio stream.
use std::{
    sync::{Arc, OnceLock},
    thread::JoinHandle,
    time::Instant,
};

/// One rendered audio frame and its location within the CPAL playback buffer.
pub struct OutputFrame<'a> {
    pub number: u64,
    pub buffer_start: Instant,
    pub buffer_offset: u64,
    pub state: &'a music::Performance,
    pub engine: &'a engine::Engine,
}

/// Called on the audio thread. Only bounded, nonblocking work belongs here.
pub trait FrameOutput: Send {
    fn emit_frame(&mut self, frame: &OutputFrame<'_>);
}

pub struct Connection {
    pub sender: Box<dyn FrameOutput>,
    pub worker: Option<JoinHandle<()>>,
}

pub struct OutputProvider {
    pub id: &'static str,
    pub label: &'static str,
    pub open: fn(&Diagnostics) -> crate::Result<Option<Connection>>,
}

pub const OUTPUT_PROVIDERS: &[OutputProvider] = &[
    crate::midi_output::PROVIDER,
    crate::clock_output::PROVIDER,
    crate::note_output::PROVIDER,
    crate::cv_output::PROVIDER,
    crate::gpio_output::PROVIDER,
];

#[derive(Default)]
pub struct Diagnostics {
    pub midi: Arc<crate::midi_output::Diagnostics>,
    pub clock: crate::clock_output::Counters,
    pub gpio: crate::clock_output::Counters,
    pub notes: crate::note_output::Diagnostics,
    pub cv: crate::cv_output::Diagnostics,
    pub providers: OnceLock<Vec<ProviderReport>>,
}

#[derive(Clone, serde::Serialize)]
pub struct ProviderReport {
    pub id: &'static str,
    pub label: &'static str,
    pub active: bool,
    pub setup_error: Option<String>,
}

/// The stream drops its senders and closes their queues before Playback joins the workers.
#[derive(Default)]
pub struct Workers(Vec<JoinHandle<()>>);
impl Drop for Workers {
    fn drop(&mut self) {
        for handle in self.0.drain(..) {
            let _ = handle.join();
        }
    }
}

pub type Outputs = Vec<Box<dyn FrameOutput>>;

pub fn open(providers: &[OutputProvider], diagnostics: &Diagnostics) -> (Outputs, Workers) {
    let mut workers = Workers::default();
    let mut outputs = Vec::new();
    let mut reports = Vec::new();
    for provider in providers {
        let mut report = ProviderReport {
            id: provider.id,
            label: provider.label,
            active: false,
            setup_error: None,
        };
        match (provider.open)(diagnostics) {
            Ok(Some(connection)) => {
                report.active = true;
                outputs.push(connection.sender);
                if let Some(worker) = connection.worker {
                    workers.0.push(worker);
                }
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("{} output: {error}", provider.label);
                report.setup_error = Some(error.to_string());
            }
        }
        reports.push(report);
    }
    let _ = diagnostics.providers.set(reports);
    (outputs, workers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::UdpSocket, time::Duration};

    #[test]
    fn active_output_drains_queued_frames_when_other_providers_are_disabled_or_fail() {
        struct Sample(std::sync::mpsc::SyncSender<(u64, u64)>);
        impl FrameOutput for Sample {
            fn emit_frame(&mut self, frame: &OutputFrame<'_>) {
                self.0
                    .try_send((frame.number, frame.buffer_offset))
                    .unwrap();
            }
        }
        static FRAMES: std::sync::Mutex<Vec<(u64, u64)>> = std::sync::Mutex::new(Vec::new());
        let providers = [
            OutputProvider {
                id: "off",
                label: "Disabled",
                open: |_| Ok(None),
            },
            OutputProvider {
                id: "failed",
                label: "Missing port",
                open: |_| Err("missing port".into()),
            },
            OutputProvider {
                id: "active",
                label: "Capture",
                open: |_| {
                    let (tx, rx) = std::sync::mpsc::sync_channel(3);
                    let worker = std::thread::spawn(move || {
                        let frames: Vec<_> = rx.into_iter().collect();
                        *FRAMES.lock().unwrap() = frames;
                    });
                    Ok(Some(Connection {
                        sender: Box::new(Sample(tx)),
                        worker: Some(worker),
                    }))
                },
            },
        ];
        let diag = Diagnostics::default();
        let (mut outputs, workers) = open(&providers, &diag);
        let reports = diag.providers.get().unwrap();
        assert_eq!(
            reports.iter().map(|r| r.active).collect::<Vec<_>>(),
            [false, false, true]
        );
        assert_eq!(reports[1].setup_error.as_deref(), Some("missing port"));
        assert_eq!(outputs.len(), 1);
        let state = music::Performance::default();
        let engine = engine::Engine::new(state.seed);
        let buffer_start = Instant::now();
        for offset in 0..3 {
            outputs[0].emit_frame(&OutputFrame {
                number: 700 + offset,
                buffer_start,
                buffer_offset: offset,
                state: &state,
                engine: &engine,
            });
        }
        drop(outputs);
        drop(workers);
        assert_eq!(*FRAMES.lock().unwrap(), [(700, 0), (701, 1), (702, 2)]);
    }

    #[test]
    fn udp_worker_finishes_pending_sends_after_the_producer_closes() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let (sender, worker) =
            crate::clock_output::Sender::connect(rx.local_addr().unwrap(), Default::default())
                .unwrap();
        assert!(sender.send([1; 18]));
        assert!(sender.send([0; 18]));
        drop(sender);
        drop(Workers(vec![worker]));
        let mut packet = [0; 18];
        for expected in [1, 0] {
            assert_eq!(rx.recv(&mut packet).unwrap(), 18);
            assert_eq!(packet, [expected; 18]);
        }
    }
}
