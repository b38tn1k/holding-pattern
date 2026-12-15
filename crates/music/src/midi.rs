//! Translate MIDI channel controls into native parameter values.
use crate::{Parameter, VOICES};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Cc(u8),
    PitchBend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transport {
    Start,
    Stop,
    Continue,
}

impl Transport {
    pub fn apply(self, state: &mut crate::Performance) {
        if self == Self::Start {
            state.restart = state.restart.wrapping_add(1);
        }
        state.running = self != Self::Stop;
    }
}

/// A channel note edge. Velocity zero represents release, including MIDI's
/// zero-velocity Note On spelling. Channel numbers on the wire start at one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub channel: u8,
    pub key: u8,
    pub velocity: u8,
}

impl Note {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let &[status, key @ 0..=127, velocity @ 0..=127] = bytes else {
            return None;
        };
        Some(Self {
            channel: (status & 15) + 1,
            key,
            velocity: match status & 0xf0 {
                0x80 => 0,
                0x90 => velocity,
                _ => return None,
            },
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    Channel(Event),
    Transport(Transport),
}

impl Message {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0xfa] => Some(Self::Transport(Transport::Start)),
            [0xfb] => Some(Self::Transport(Transport::Continue)),
            [0xfc] => Some(Self::Transport(Transport::Stop)),
            _ => Event::decode(bytes).map(Self::Channel),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub channel: u8,
    pub control: Control,
    pub value: u16,
}
impl Event {
    pub fn decode(message: &[u8]) -> Option<Self> {
        let &[status, lo @ 0..=127, hi @ 0..=127] = message else {
            return None;
        };
        let (control, value) = match status & 0xf0 {
            0xb0 => (Control::Cc(lo), u16::from(hi)),
            0xe0 => (Control::PitchBend, u16::from(lo) | (u16::from(hi) << 7)),
            _ => return None,
        };
        Some(Self {
            channel: (status & 15) + 1,
            control,
            value,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub channel: u8,
    pub control: Control,
    pub instrument: u8,
    pub parameter: Parameter,
    pub output: [i16; 2],
}
impl Mapping {
    pub fn valid(&self) -> bool {
        let d = self.parameter.descriptor();
        (1..=16).contains(&self.channel)
            && (1..=VOICES as u8).contains(&self.instrument)
            && !matches!(self.control,Control::Cc(cc) if cc>127)
            && self.output.iter().all(|v| (d.min..=d.max).contains(v))
    }
    pub fn value(self, event: Event) -> Option<i16> {
        if event.channel != self.channel || event.control != self.control {
            return None;
        }
        let max = match self.control {
            Control::Cc(_) => 127.,
            Control::PitchBend => 16383.,
        };
        let [a, b] = self.output.map(f64::from);
        Some((a + (b - a) * f64::from(event.value) / max).round() as i16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_edges_keep_channel_pitch_and_attack_velocity() {
        for channel in 1..=16 {
            let edge = Note {
                channel,
                key: 0,
                velocity: 127,
            };
            assert_eq!(Note::decode(&[0x90 + channel - 1, 0, 127]), Some(edge));
            for bytes in [[0x80 + channel - 1, 0, 99], [0x90 + channel - 1, 0, 0]] {
                assert_eq!(
                    Note::decode(&bytes),
                    Some(Note {
                        velocity: 0,
                        ..edge
                    })
                );
            }
        }
        for bytes in [
            &[0x90, 128, 12][..],
            &[0x90, 12, 128],
            &[0x90, 12],
            &[0xbc, 12, 64],
        ] {
            assert_eq!(Note::decode(bytes), None);
        }
    }
    #[test]
    fn channel_cc_and_fourteen_bit_bend_map_to_native_units() {
        let mut m = Mapping {
            channel: 16,
            control: Control::Cc(74),
            instrument: 8,
            parameter: Parameter::Pan,
            output: [100, -100],
        };
        assert!(m.valid());
        assert_eq!(
            m.value(Event::decode(&[0xbf, 74, 127]).unwrap()),
            Some(-100)
        );
        assert_eq!(m.value(Event::decode(&[0xbe, 74, 127]).unwrap()), None);
        m.control = Control::PitchBend;
        for (lo, hi, expected) in [(0, 0, 100), (0, 64, 0), (127, 127, -100)] {
            assert_eq!(
                m.value(Event::decode(&[0xef, lo, hi]).unwrap()),
                Some(expected)
            );
        }
        assert!(Event::decode(&[0xef, 0, 128]).is_none());
    }
}
