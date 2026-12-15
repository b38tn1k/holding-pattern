//! A software CV/gate adapter. Each datagram is one complete input sample.
use crate::controls::Controls;
use crate::cv_playback::{Level, OUTSTANDING};
use music::control_input::InputValue;
use std::{
    net::{SocketAddr, UdpSocket},
    ops::ControlFlow::Continue,
    sync::{Arc, atomic::Ordering::SeqCst},
};

pub fn send(address: SocketAddr, input: u8, value: &str, gate: bool) -> crate::Result {
    if !(1..=8).contains(&input) {
        return Err("input must be 1–8".into());
    }
    let (kind, mv) = if gate {
        (
            b'G',
            match value {
                "high" => 1,
                "low" => 0,
                _ => return Err("gate must be high or low".into()),
            },
        )
    } else {
        let mv = (value.parse::<f64>()? * 1000.0).round();
        if !(f64::from(i16::MIN)..=f64::from(i16::MAX)).contains(&mv) {
            return Err("voltage must fit in signed 16-bit millivolts".into());
        }
        (b'V', mv as i16)
    };
    let [hi, lo] = mv.to_be_bytes();
    let local = if address.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    UdpSocket::bind(local)?.send_to(&[kind, input, hi, lo], address)?;
    Ok(())
}

/// Compact manual levels and frame-stamped levels from another simulated adapter.
pub(crate) fn decode(bytes: &[u8]) -> Option<(u8, InputValue, Option<u64>)> {
    let port = *bytes.get(1)?;
    if !(1..=8).contains(&port) {
        return None;
    }
    let (level, frame) = match bytes {
        [b'V', _, hi, lo] => (InputValue::Millivolts(i16::from_be_bytes([*hi, *lo])), None),
        [b'G', _, 0, level @ 0..=1] => (InputValue::Gate(*level != 0), None),
        [kind, _, rest @ ..] if rest.len() == 16 => {
            let frame = u64::from_be_bytes(rest[..8].try_into().ok()?);
            let level = match (kind, &rest[8..]) {
                (b'V', [a, b, c, d, 0, 0, 0, 0]) => {
                    InputValue::Millivolts(i32::from_be_bytes([*a, *b, *c, *d]).try_into().ok()?)
                }
                (b'G', [level @ 0..=1, 0, 0, 0, 0, 0, 0, 0]) => InputValue::Gate(*level != 0),
                _ => return None,
            };
            (level, Some(frame))
        }
        _ => return None,
    };
    Some((port, level, frame))
}

pub const INPUT: crate::input::InputProvider = crate::input::InputProvider {
    id: "cv_gate",
    label: "Simulated CV/gate",
    kind: crate::input::InputKind::Datagram,
    open: |_, playback, status| {
        let mut outstanding = 0;
        crate::input::open_datagram(
            &INPUT,
            "PULSE_GARDEN_CV_LISTEN",
            "cv-listen.txt",
            status,
            move |socket, controls, parameters, report| {
                poll(
                    socket,
                    controls,
                    parameters,
                    report,
                    playback,
                    &mut outstanding,
                )
            },
        )
    },
};

fn poll(
    socket: &UdpSocket,
    controls: &mut Controls,
    parameters: &crate::audio::Parameters,
    status: &mut crate::input::ReceiverStatus,
    playback: bool,
    outstanding: &mut usize,
) -> bool {
    let exchange = &parameters.cv_input;
    let mut changed = false;
    while let Ok((serial, level)) = exchange.applied.pop() {
        level.panel(controls);
        controls.cv_ack = serial;
        changed = true;
    }
    while exchange.retired.pop().is_ok() {
        *outstanding -= 1;
    }
    let mut newest = None;
    let mut dropped = exchange.dropped.swap(0, SeqCst);
    changed |= crate::input::receive_from::<19>(socket, status, |sender, bytes| {
        let (port, signal, frame) = decode(bytes)?;
        if frame.is_some() {
            newest = frame;
        }
        if playback && *outstanding >= OUTSTANDING {
            dropped += 1;
            return Some(Continue(false));
        }
        let event = Level::new(sender, port, signal, frame, controls);
        if playback {
            exchange
                .incoming
                .push(Arc::new(event))
                .expect("CV event admission capacity");
            *outstanding += 1;
            Some(Continue(false))
        } else {
            parameters.set_input_level(usize::from(port - 1), signal);
            event.panel(controls);
            Some(Continue(true))
        }
    });
    status.dropped += dropped;
    if newest.is_some() {
        status.last_source_frame = newest;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapter_levels_accept_signed_voltage_and_validate_reserved_bytes() {
        let mut msg = [0; 18];
        msg[0] = b'V';
        msg[1] = 8;
        msg[2..10].copy_from_slice(&1234u64.to_be_bytes());
        msg[10..14].copy_from_slice(&(-2700i32).to_be_bytes());
        assert_eq!(
            decode(&msg),
            Some((8, InputValue::Millivolts(-2700), Some(1234)))
        );
        msg[17] = 1;
        assert_eq!(decode(&msg), None);
        msg[17] = 0;
        msg[10..14].copy_from_slice(&40000i32.to_be_bytes());
        assert_eq!(decode(&msg), None);
        msg[0] = b'G';
        msg[10..14].fill(0);
        msg[10] = 1;
        assert_eq!(decode(&msg), Some((8, InputValue::Gate(true), Some(1234))));
        msg[10] = 2;
        assert_eq!(decode(&msg), None);
        assert_eq!(
            decode(&[b'G', 1, 0, 0]),
            Some((1, InputValue::Gate(false), None))
        );
        assert_eq!(decode(&[b'V', 0, 0, 0]), None);
    }
}
