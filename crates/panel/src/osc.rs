//! Optional OSC absolute parameter writes, polled on the panel thread.
use crate::controls::Controls;
use music::Parameter;
use rosc::{OscPacket, OscType};
use serde::Deserialize;
use std::net::UdpSocket;

fn numeric_message(bytes: &[u8]) -> Option<(String, f64)> {
    if bytes.first() != Some(&b'/') {
        return None;
    }
    // This endpoint takes a single four-byte numeric argument.
    let end = bytes.iter().position(|&b| b == 0)?;
    let tag = (end + 1).next_multiple_of(4);
    if bytes.len() != tag + 8 || !matches!(&bytes[tag..tag + 4], b",i\0\0" | b",f\0\0") {
        return None;
    }
    let ([], OscPacket::Message(message)) = rosc::decoder::decode_udp(bytes).ok()? else {
        return None;
    };
    let value = match message.args.as_slice() {
        [OscType::Int(n)] => f64::from(*n),
        [OscType::Float(n)] if n.is_finite() => f64::from(*n),
        _ => return None,
    };
    Some((message.addr, value))
}

fn native_parameter(address: &str) -> Option<(Parameter, usize)> {
    let (voice, id) = address.strip_prefix("/pulse-garden/")?.split_once('/')?;
    let voice = voice.parse::<usize>().ok()?.checked_sub(1)?;
    if voice >= music::VOICES {
        return None;
    }
    let id = Parameter::deserialize(
        serde::de::value::StrDeserializer::<serde::de::value::Error>::new(id),
    )
    .ok()?;
    Some((id, voice))
}

pub const INPUT: crate::input::InputProvider = crate::input::InputProvider {
    id: "osc",
    label: "OSC",
    kind: crate::input::InputKind::Datagram,
    open: |_, _, status| {
        crate::input::open_datagram(
            &INPUT,
            "PULSE_GARDEN_OSC_LISTEN",
            "osc-listen.txt",
            status,
            |s, c, _, status| poll(s, c, status),
        )
    },
};

pub fn poll(
    socket: &UdpSocket,
    controls: &mut Controls,
    status: &mut crate::input::ReceiverStatus,
) -> bool {
    crate::input::receive::<257>(socket, status, |bytes| {
        let (address, input) = numeric_message(bytes)?;
        if let Some((id, voice)) = native_parameter(&address) {
            controls.set_parameter(id, voice, input.round() as i16);
            return Some(true);
        }
        let mut matched = controls.learn_osc_address(&address);
        for i in 0..controls.osc_mappings.len() {
            let mapping = &controls.osc_mappings[i];
            if mapping.address == address {
                controls.set_parameter(
                    mapping.parameter,
                    usize::from(mapping.instrument - 1),
                    mapping.value(input),
                );
                matched = true;
            }
        }
        matched.then_some(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosc::OscMessage;

    fn parameter_message(bytes: &[u8]) -> Option<(Parameter, usize, i16)> {
        let (address, input) = numeric_message(bytes)?;
        let (id, voice) = native_parameter(&address)?;
        Some((id, voice, input.round() as i16))
    }

    fn message(address: &str, arg: OscType) -> Vec<u8> {
        rosc::encoder::encode(&OscPacket::Message(OscMessage {
            addr: address.into(),
            args: vec![arg],
        }))
        .unwrap()
    }

    #[test]
    fn each_registry_address_accepts_native_numeric_values() {
        for id in Parameter::ALL {
            let name = serde_json::to_value(id).unwrap();
            let path = format!("/pulse-garden/8/{}", name.as_str().unwrap());
            assert_eq!(
                parameter_message(&message(&path, OscType::Float(-19.7))),
                Some((id, 7, -20))
            );
            assert_eq!(
                parameter_message(&message(&path, OscType::Int(i32::MAX))),
                Some((id, 7, i16::MAX))
            );
        }
        for name in ["0/voice.pan", "9/voice.pan", "1/unknown"] {
            assert!(
                parameter_message(&message(&format!("/pulse-garden/{name}"), OscType::Int(7)))
                    .is_none()
            );
        }
        let path = "/pulse-garden/1/mix.master";
        assert!(parameter_message(&message(path, OscType::Float(f32::NAN))).is_none());
        assert!(parameter_message(&message(path, OscType::String("100".into()))).is_none());
        let mut trailing = message(path, OscType::Int(10));
        trailing.extend([0; 4]);
        assert!(parameter_message(&trailing).is_none());
    }

    #[test]
    fn udp_bursts_are_bounded_and_apply_in_receive_order() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.connect(socket.local_addr().unwrap()).unwrap();
        let mut panel = Controls::default();
        let mut status = crate::input::ReceiverStatus::default();
        let mut expected = panel.sound;
        for value in 0..35 {
            sender
                .send(&message("/pulse-garden/3/voice.pan", OscType::Int(value)))
                .unwrap();
        }
        assert!(poll(&socket, &mut panel, &mut status));
        Parameter::Pan.set(&mut expected, 2, 31);
        assert_eq!(panel.sound, expected);
        assert!(poll(&socket, &mut panel, &mut status));
        Parameter::Pan.set(&mut expected, 2, 34);
        assert_eq!(panel.sound, expected);
        sender.send(b"invalid").unwrap();
        assert!(!poll(&socket, &mut panel, &mut status));
        assert_eq!(
            (status.accepted, status.rejected, status.receive_errors),
            (35, 1, 0)
        );
    }

    #[test]
    fn custom_address_preserves_fractional_input_and_updates_each_assignment() {
        use music::osc::Mapping;
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        sender.connect(socket.local_addr().unwrap()).unwrap();
        let mut panel = Controls::default();
        let pan = Mapping {
            address: "/surface/fader1".into(),
            input: [-0.5, 0.5],
            instrument: 3,
            parameter: Parameter::Pan,
            output: [-100, 100],
        };
        panel.osc_mappings = vec![
            pan.clone(),
            Mapping {
                instrument: 2,
                parameter: Parameter::Gain,
                output: [100, 0],
                ..pan
            },
        ];
        let mut status = crate::input::ReceiverStatus::default();
        for (value, pan, gain) in [(0.25, 50, 25), (-1.0, -100, 100), (3.0, 100, 0)] {
            sender
                .send(&message("/surface/fader1", OscType::Float(value)))
                .unwrap();
            assert!(poll(&socket, &mut panel, &mut status));
            assert_eq!(
                (panel.sound.channels[2].pan, panel.sound.channels[1].gain),
                (pan, gain)
            );
        }
        for (addr, value) in [("/surface/fader2", 0.5), ("/surface/fader1", f32::INFINITY)] {
            sender.send(&message(addr, OscType::Float(value))).unwrap();
        }
        assert!(!poll(&socket, &mut panel, &mut status));
        assert_eq!((status.accepted, status.rejected), (3, 2));
    }
}
