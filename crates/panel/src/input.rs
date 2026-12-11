use std::{
    io,
    net::{SocketAddr, UdpSocket},
};
pub fn configured_socket(
    name: &str,
    variable: &str,
    file: &str,
) -> crate::Result<Option<UdpSocket>> {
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

#[derive(Clone, Default, serde::Serialize)]
pub struct ReceiverStatus {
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
    let mut bytes = [0; N];
    let mut changed = false;
    for _ in 0..32 {
        match socket.recv(&mut bytes) {
            Ok(n) => match (n < N).then(|| apply(&bytes[..n])).flatten() {
                Some(write) => {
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
