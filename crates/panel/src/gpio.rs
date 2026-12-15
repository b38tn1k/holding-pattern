//! Digital input from the optional GPIO simulator. Line numbers are logical.
use crate::{controls::Controls, input};
use music::control_input::InputValue;
use std::net::UdpSocket;

pub const INPUT: input::InputProvider = input::InputProvider {
    id: "gpio",
    label: "Simulated GPIO",
    kind: input::InputKind::Datagram,
    open: |_, playback, status| {
        let mut receiver = Receiver::default();
        input::open_datagram(
            &INPUT,
            "PULSE_GARDEN_GPIO_LISTEN",
            "gpio-listen.txt",
            status,
            move |socket, controls, params, report| {
                receiver.poll(socket, controls, playback.then_some(params), report)
            },
        )
    },
};

#[derive(Default)]
struct Receiver {
    high: u8,
    pending_revision: Option<u64>,
}

impl Receiver {
    fn poll(
        &mut self,
        socket: &UdpSocket,
        controls: &mut Controls,
        params: Option<&crate::audio::Parameters>,
        status: &mut input::ReceiverStatus,
    ) -> bool {
        if let (Some(p), Some(revision)) = (params, self.pending_revision)
            && !p.has_rendered(revision)
        {
            return false;
        }
        self.pending_revision = None;
        let mut transport = None;
        let mut scene = None;
        let mut last_frame = status.last_source_frame;
        let changed = input::receive_until::<19>(socket, status, |bytes| {
            let (line, InputValue::Gate(high), frame) = crate::cv::decode(bytes)? else {
                return None;
            };
            if frame.is_some() {
                last_frame = frame;
            }
            let mut changed = false;
            for index in 0..controls.gpio_mappings.len() {
                let mapping = controls.gpio_mappings[index];
                if mapping.input == line {
                    controls.set_parameter(
                        mapping.parameter,
                        usize::from(mapping.channel - 1),
                        mapping.output[usize::from(high)],
                    );
                    changed = true;
                }
            }
            let index = usize::from(line - 1);
            let mask = 1 << index;
            if (self.high & mask != 0) != high {
                self.high ^= mask;
                let edges = controls.gpio_transport.0[index];
                transport = if high { edges.rising } else { edges.falling };
                if let Some(command) = transport {
                    command.apply(&mut controls.sound);
                }
                let slots = controls.gpio_scenes.0[index];
                scene = if high { slots.rising } else { slots.falling };
                if let Some(slot) = scene {
                    let needs_audio = controls.scene_timing != music::scene::RecallTime::Immediate
                        || (controls.sound.running
                            && controls.scene_patterns[usize::from(slot - 1)].is_some());
                    if params.is_none()
                        && needs_audio
                        && controls.mixer_scenes[usize::from(slot - 1)].is_some()
                    {
                        controls.status = "Audio unavailable".into();
                    } else {
                        controls.perform_scene_action(slot);
                    }
                }
                if transport.is_some() || scene.is_some() {
                    return Some(std::ops::ControlFlow::Break(()));
                }
            }
            Some(std::ops::ControlFlow::Continue(changed))
        });
        if let Some(command) = transport {
            status.last_transport = Some(command);
            status.transport_commands += 1;
        }
        if let Some(slot) = scene {
            status.scene_commands += 1;
            status.last_scene = Some(slot);
        }
        if transport.is_some() || scene.is_some() {
            self.pending_revision = params.map(|p| p.next_revision());
        }
        status.last_source_frame = last_frame;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::{Parameter, control_input::GpioMapping};

    #[test]
    fn gpio_scene_edges_reuse_the_panel_recall_and_ignore_held_levels() {
        use music::{
            scene::{MixerScene, RecallTime},
            scene_patterns::ScenePatterns,
        };
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        tx.connect(socket.local_addr().unwrap()).unwrap();
        let mut c = Controls::default();
        c.sound.running = false;
        let mut saved = c.sound;
        Parameter::Pan.set(&mut saved, 0, 57);
        saved.patterns[0] = Some([51; 16].into());
        c.mixer_scenes[0] = Some(MixerScene::capture(&saved));
        c.scene_patterns[0] = Some(ScenePatterns::capture(&saved).into());
        c.gpio_scenes.0[0] = music::gpio::SceneEdges {
            rising: Some(1),
            falling: Some(4),
        };
        let mut rx = Receiver::default();
        let mut report = input::ReceiverStatus::default();
        let mut send = |value, c: &mut Controls, report: &mut input::ReceiverStatus| {
            tx.send(&[b'G', 1, 0, value]).unwrap();
            rx.poll(&socket, c, None, report)
        };
        assert!(send(1, &mut c, &mut report));
        assert_eq!(Parameter::Pan.value(&c.sound, 0), 57);
        assert_eq!(c.sound.patterns[0], saved.patterns[0]);
        assert!(!send(1, &mut c, &mut report));
        assert!(send(0, &mut c, &mut report));
        assert_eq!(c.status, "Empty mix slot");
        assert_eq!(c.sound.patterns[0], saved.patterns[0]);
        c.sound.running = true;
        c.scene_timing = RecallTime::Bar;
        assert!(send(1, &mut c, &mut report));
        assert!(c.queued_scene.is_none());
        assert_eq!(c.status, "Audio unavailable");
        assert!(send(0, &mut c, &mut report));
        let params = crate::audio::Parameters::new(c.sound);
        tx.send(&[b'G', 1, 0, 1]).unwrap();
        assert!(rx.poll(&socket, &mut c, Some(&params), &mut report));
        let queued = c.queued_scene.unwrap();
        assert_eq!(queued.timing, RecallTime::Bar);
        assert_eq!(c.take_phrase_request().unwrap().id, queued.id);
        assert_eq!(report.scene_commands, 5);
    }

    #[test]
    fn repeated_levels_do_not_retrigger_and_each_transport_edge_yields_to_playback() {
        use music::midi::Transport::{Continue, Start, Stop};
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        tx.connect(socket.local_addr().unwrap()).unwrap();
        let mut c = Controls::default();
        c.gpio_transport.0[0] = music::gpio::TransportEdges {
            rising: Some(Start),
            falling: Some(Stop),
        };
        c.gpio_transport.0[1].rising = Some(Continue);
        let mut rx = Receiver::default();
        let mut report = input::ReceiverStatus::default();
        let params = crate::audio::Parameters::new(c.sound);
        let restart = c.sound.restart;
        for (line, level) in [(1, 0), (1, 1), (1, 1), (1, 0), (1, 0), (2, 1)] {
            tx.send(&[b'G', line, 0, level]).unwrap();
        }
        assert!(rx.poll(&socket, &mut c, Some(&params), &mut report));
        assert_eq!(report.last_transport, Some(Start));
        assert_eq!(report.accepted, 2);
        assert_eq!(c.sound.restart, restart.wrapping_add(1));
        assert!(!rx.poll(&socket, &mut c, Some(&params), &mut report));
        assert_eq!(report.accepted, 2);
        // With no audio stream, subsequent polls can dispatch immediately.
        assert!(rx.poll(&socket, &mut c, None, &mut report));
        assert_eq!(report.last_transport, Some(Stop));
        assert!(!c.sound.running);
        assert!(rx.poll(&socket, &mut c, None, &mut report));
        assert_eq!(report.last_transport, Some(Continue));
        assert!(c.sound.running);
        assert_eq!(c.sound.restart, restart.wrapping_add(1));
        assert_eq!((report.accepted, report.transport_commands), (6, 3));
    }

    #[test]
    fn digital_levels_fan_out_and_reject_analog_or_truncated_packets() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        tx.connect(socket.local_addr().unwrap()).unwrap();
        let mut c = Controls::default();
        let pan = GpioMapping {
            input: 2,
            channel: 1,
            parameter: Parameter::Pan,
            output: [55, -55],
        };
        c.gpio_mappings = vec![
            pan,
            GpioMapping {
                channel: 2,
                output: [-71, 71],
                ..pan
            },
        ];
        let mut receiver = Receiver::default();
        let mut report = input::ReceiverStatus::default();
        for bad in [
            &b"V\x02\x00\x01"[..],
            b"G\x02",
            b"G\x09\x00\x01",
            b"G\x02\x00\x02",
            &[0; 32],
        ] {
            tx.send(bad).unwrap();
        }
        tx.send(b"G\x01\x00\x01").unwrap();
        assert!(!receiver.poll(&socket, &mut c, None, &mut report));
        let mut event = [0u8; 18];
        event[..2].copy_from_slice(b"G\x02");
        event[2..10].copy_from_slice(&48000u64.to_be_bytes());
        event[10] = 1;
        tx.send(&event).unwrap();
        assert!(receiver.poll(&socket, &mut c, None, &mut report));
        assert_eq!(Parameter::Pan.value(&c.sound, 0), -55);
        assert_eq!(Parameter::Pan.value(&c.sound, 1), 71);
        tx.send(b"G\x02\x00\x00").unwrap();
        assert!(receiver.poll(&socket, &mut c, None, &mut report));
        assert_eq!(Parameter::Pan.value(&c.sound, 0), 55);
        assert_eq!(Parameter::Pan.value(&c.sound, 1), -71);
        assert_eq!(
            (report.accepted, report.rejected, report.last_source_frame),
            (3, 5, Some(48000))
        );
    }
}
