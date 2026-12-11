//! The callback publishes timestamped clock edges. A worker owns the UDP socket.
use concurrent_queue::ConcurrentQueue;
use music::note_routing::ClockRoute;
use std::{
    io,
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Duration,
};

#[derive(Default)]
struct Counts {
    sent: AtomicU64,
    dropped: AtomicU64,
    errors: AtomicU64,
    route: std::sync::OnceLock<(SocketAddr, u8, u64)>,
}

#[derive(Default, Clone)]
pub struct Counters(Arc<Counts>);

#[derive(serde::Serialize)]
pub struct Report {
    route: Option<(SocketAddr, u8, u64)>,
    sent: u64,
    dropped: u64,
    errors: u64,
}
impl Counters {
    pub fn report(&self) -> Report {
        Report {
            route: self.0.route.get().copied(),
            sent: self.0.sent.load(Relaxed),
            dropped: self.0.dropped.load(Relaxed),
            errors: self.0.errors.load(Relaxed),
        }
    }
}

struct Config {
    address: SocketAddr,
    port: u8,
    stride: u64,
}
impl Config {
    fn parse(setting: &str) -> crate::Result<Self> {
        let mut fields = setting.split_whitespace();
        let address: SocketAddr = fields.next().ok_or("missing UDP destination")?.parse()?;
        let port: u8 = fields.next().ok_or("missing adapter port")?.parse()?;
        let ppqn: u64 = fields.next().ok_or("missing clock resolution")?.parse()?;
        let quarter = 4 * music::sequencing::PULSES_PER_STEP;
        if address.port() == 0
            || !(1..=8).contains(&port)
            || ppqn == 0
            || !quarter.is_multiple_of(ppqn)
            || fields.next().is_some()
        {
            return Err(
                "expected UDP address, port 1–8 and a positive divisor of 96 pulses per quarter"
                    .into(),
            );
        }
        Ok(Self {
            address,
            port,
            stride: quarter / ppqn,
        })
    }
}
/// A bounded, nonblocking callback-to-UDP handoff shared by simulated outputs.
pub(super) struct Sender {
    queue: Arc<ConcurrentQueue<[u8; 18]>>,
    counters: Counters,
}
impl Sender {
    pub(super) fn connect(address: SocketAddr, counters: Counters) -> io::Result<Self> {
        let socket = UdpSocket::bind(if address.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })?;
        socket.connect(address)?;
        socket.set_nonblocking(true)?;
        let queue = Arc::new(ConcurrentQueue::<[u8; 18]>::bounded(512));
        let sender = Self {
            queue: queue.clone(),
            counters: counters.clone(),
        };
        std::thread::Builder::new()
            .name("cv-output".into())
            .spawn(move || {
                loop {
                    match queue.pop() {
                        Ok(packet) => {
                            if socket.send(&packet).is_ok() {
                                counters.0.sent.fetch_add(1, Relaxed);
                            } else {
                                counters.0.errors.fetch_add(1, Relaxed);
                            }
                        }
                        Err(concurrent_queue::PopError::Closed) => break,
                        Err(concurrent_queue::PopError::Empty) => {
                            std::thread::sleep(Duration::from_millis(1))
                        }
                    }
                }
            })?;
        Ok(sender)
    }
    pub(super) fn send(&self, packet: [u8; 18]) -> bool {
        if self.queue.push(packet).is_err() {
            self.counters.0.dropped.fetch_add(1, Relaxed);
            false
        } else {
            true
        }
    }
}
impl Drop for Sender {
    fn drop(&mut self) {
        self.queue.close();
    }
}

pub(super) fn setting(variable: &str, file: &str) -> crate::Result<Option<String>> {
    match std::env::var(variable) {
        Ok(v) => Ok(Some(v)),
        Err(std::env::VarError::NotPresent) => {
            match std::fs::read_to_string(crate::storage::data_dir()?.join(file)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
        Err(e) => Err(e.into()),
    }
}
pub struct Output {
    sender: Sender,
    config: Config,
}
impl Output {
    pub fn configured(counters: Counters) -> crate::Result<Option<Self>> {
        let Some(setting) = setting("PULSE_GARDEN_CV_CLOCK_OUT", "cv-clock-out.txt")? else {
            return Ok(None);
        };
        let config = Config::parse(&setting)?;
        let sender = Sender::connect(config.address, counters.clone())?;
        let _ = counters.0.route.set((
            config.address,
            config.port,
            4 * music::sequencing::PULSES_PER_STEP / config.stride,
        ));
        Ok(Some(Self { sender, config }))
    }
    pub fn emit(&self, frame: u64, pulse: u64, route: ClockRoute) {
        let (port, stride) = match route {
            ClockRoute::Adapter => (self.config.port, self.config.stride),
            ClockRoute::Off => return,
            ClockRoute::Project { port, ppqn } => (
                port,
                (4 * music::sequencing::PULSES_PER_STEP) / u64::from(ppqn),
            ),
        };
        if pulse.is_multiple_of(stride) {
            let mut packet = [0; 18];
            packet[0] = b'C';
            packet[1] = port;
            packet[2..10].copy_from_slice(&frame.to_be_bytes());
            packet[10..].copy_from_slice(&pulse.to_be_bytes());
            self.sender.send(packet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_ports_divisions_and_queue_overflow() {
        for v in ["0 24", "9 24", "1 0", "1 5", "1 97", "1 24 extra"] {
            assert!(Config::parse(&format!("127.0.0.1:9000 {v}")).is_err());
        }
        let cfg = Config::parse("[::1]:9100 8 24").unwrap();
        let out = Output {
            config: cfg,
            sender: Sender {
                queue: Arc::new(ConcurrentQueue::bounded(1)),
                counters: Default::default(),
            },
        };
        out.emit(0, 0, ClockRoute::Adapter);
        out.emit(96, 1, ClockRoute::Adapter);
        out.emit(384, 4, ClockRoute::Adapter);
        assert_eq!(&out.sender.queue.pop().unwrap()[..2], b"C\x08");
        assert_eq!(out.sender.counters.report().dropped, 1);
        let project = ClockRoute::Project { port: 5, ppqn: 3 };
        out.emit(500, 4, project);
        out.emit(1000, 32, ClockRoute::Off);
        out.emit(2000, 64, project);
        let packet = out.sender.queue.pop().unwrap();
        assert_eq!(&packet[..2], b"C\x05");
        assert_eq!(&packet[2..10], &2000_u64.to_be_bytes());
        assert_eq!(&packet[10..], &64_u64.to_be_bytes());
        assert_eq!(out.sender.counters.report().dropped, 1);
    }
}
