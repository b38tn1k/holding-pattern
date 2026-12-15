use crate::{audio::Parameters, controls::Controls};
use std::{
    io,
    net::{SocketAddr, UdpSocket},
};

/// Runs on the panel thread. Return true when edits need publishing to the audio engine.
pub type PollInput = Box<dyn FnMut(&mut Controls, &Parameters, &mut ReceiverStatus) -> bool>;
pub type OpenInput = fn(&Parameters, bool, &mut ReceiverStatus) -> crate::Result<Option<PollInput>>;

pub struct InputProvider {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: InputKind,
    pub open: OpenInput,
}

/// Append entries to preserve the receiver order exposed by the web API.
pub const INPUT_PROVIDERS: &[InputProvider] = &[
    crate::osc::INPUT,
    crate::cv::INPUT,
    crate::midi_input::PROVIDER,
    crate::gpio::INPUT,
];

fn configured_socket(name: &str, variable: &str, file: &str) -> crate::Result<Option<UdpSocket>> {
    let address = match std::env::var(variable) {
        Ok(address) => address,
        Err(std::env::VarError::NotPresent) => {
            match std::fs::read_to_string(crate::storage::data_dir()?.join(file)) {
                Ok(address) => address,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e.into()),
            }
        }
        Err(e) => return Err(e.into()),
    };
    let socket = UdpSocket::bind(address.trim().parse::<SocketAddr>()?)?;
    socket.set_nonblocking(true)?;
    eprintln!("{name} input listening on {}", socket.local_addr()?);
    Ok(Some(socket))
}

pub fn open_datagram(
    provider: &InputProvider,
    variable: &str,
    file: &str,
    status: &mut ReceiverStatus,
    mut poll: impl FnMut(&UdpSocket, &mut Controls, &Parameters, &mut ReceiverStatus) -> bool + 'static,
) -> crate::Result<Option<PollInput>> {
    let Some(socket) = configured_socket(provider.label, variable, file)? else {
        return Ok(None);
    };
    status.address = Some(socket.local_addr()?);
    Ok(Some(Box::new(move |controls, params, status| {
        poll(&socket, controls, params, status)
    })))
}

#[derive(Clone, Copy, Default, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    #[default]
    Events,
    Datagram,
    Midi,
}

#[derive(Clone, Default, serde::Serialize)]
pub struct ReceiverStatus {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: InputKind,
    pub active: bool,
    pub address: Option<SocketAddr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi_port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_midi_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_transport: Option<music::midi::Transport>,
    #[serde(skip_serializing_if = "crate::input::is_zero")]
    pub transport_commands: u64,
    #[serde(skip_serializing_if = "crate::input::is_zero")]
    pub scene_commands: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_scene: Option<u8>,
    #[serde(skip_serializing_if = "crate::input::is_zero")]
    pub note_messages: u64,
    pub dropped: u64,
    pub setup_error: Option<String>,
    pub accepted: u64,
    pub rejected: u64,
    pub receive_errors: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_source_frame: Option<u64>,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// An accepted input can update a voltage or gate even without a parameter mapping.
pub fn receive<const N: usize>(
    socket: &UdpSocket,
    status: &mut ReceiverStatus,
    mut apply: impl FnMut(&[u8]) -> Option<bool>,
) -> bool {
    receive_until::<N>(socket, status, |bytes| {
        apply(bytes).map(std::ops::ControlFlow::Continue)
    })
}

/// Stop reading after a command that must be published before the following datagram.
pub fn receive_until<const N: usize>(
    socket: &UdpSocket,
    status: &mut ReceiverStatus,
    mut apply: impl FnMut(&[u8]) -> Option<std::ops::ControlFlow<(), bool>>,
) -> bool {
    receive_from::<N>(socket, status, |_, bytes| apply(bytes))
}

/// Timestamped providers need the sender address to distinguish independent frame clocks.
pub fn receive_from<const N: usize>(
    socket: &UdpSocket,
    status: &mut ReceiverStatus,
    mut apply: impl FnMut(SocketAddr, &[u8]) -> Option<std::ops::ControlFlow<(), bool>>,
) -> bool {
    let mut bytes = [0; N];
    let mut changed = false;
    for _ in 0..32 {
        match socket.recv_from(&mut bytes) {
            Ok((n, sender)) => match (n < N).then(|| apply(sender, &bytes[..n])).flatten() {
                Some(std::ops::ControlFlow::Break(())) => {
                    status.accepted += 1;
                    return true;
                }
                Some(std::ops::ControlFlow::Continue(write)) => {
                    status.accepted += 1;
                    changed |= write;
                }
                None => status.rejected += 1,
            },
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => {
                status.receive_errors += 1;
                break;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datagrams_with_identical_frames_keep_independent_sender_addresses() {
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver.set_nonblocking(true).unwrap();
        let destination = receiver.local_addr().unwrap();
        let a = UdpSocket::bind("127.0.0.1:0").unwrap();
        let b = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut packet = [0u8; 18];
        packet[..2].copy_from_slice(b"G\x01");
        packet[10] = 1;
        a.send_to(&packet, destination).unwrap();
        b.send_to(&packet, destination).unwrap();
        let mut peers = Vec::new();
        let mut report = ReceiverStatus::default();
        receive_from::<19>(&receiver, &mut report, |peer, bytes| {
            assert_eq!(bytes, packet);
            peers.push(peer);
            Some(std::ops::ControlFlow::Continue(false))
        });
        assert_eq!(report.accepted, 2);
        assert!(peers.contains(&a.local_addr().unwrap()));
        assert!(peers.contains(&b.local_addr().unwrap()));
    }

    #[test]
    fn receiver_catalog_preserves_published_positions_and_unique_ids() {
        let ids: Vec<_> = INPUT_PROVIDERS.iter().map(|provider| provider.id).collect();
        assert!(ids.starts_with(&["osc", "cv_gate", "midi"]));
        for (index, provider) in INPUT_PROVIDERS.iter().enumerate() {
            assert!(!provider.id.is_empty() && !provider.label.is_empty());
            assert!(!ids[..index].contains(&provider.id));
        }
    }
}
