//! Project mappings for continuous control voltages and gate levels.
use crate::{Parameter, VOICES};
use serde::{Deserialize, Serialize};

pub const MAX_MAPPINGS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputValue {
    Millivolts(i16),
    Gate(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum InputRange {
    Cv { millivolts: [i16; 2] },
    Gate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputMapping {
    pub input: u8,
    pub channel: u8,
    pub parameter: Parameter,
    pub output: [i16; 2],
    #[serde(flatten)]
    pub range: InputRange,
}

impl InputMapping {
    pub fn valid(&self) -> bool {
        let desc = self.parameter.descriptor();
        (1..=8).contains(&self.input)
            && (1..=VOICES as u8).contains(&self.channel)
            && self
                .output
                .iter()
                .all(|v| (desc.min..=desc.max).contains(v))
            && match self.range {
                InputRange::Cv {
                    millivolts: [lo, hi],
                } => lo < hi,
                InputRange::Gate => true,
            }
    }

    pub fn value(self, input: u8, signal: InputValue) -> Option<i16> {
        if input != self.input || !self.valid() {
            return None;
        }
        let [a, b] = self.output;
        match (self.range, signal) {
            (InputRange::Gate, InputValue::Gate(high)) => Some(if high { b } else { a }),
            (
                InputRange::Cv {
                    millivolts: [lo, hi],
                },
                InputValue::Millivolts(mv),
            ) => {
                let fraction =
                    (f64::from(mv.clamp(lo, hi)) - f64::from(lo)) / (f64::from(hi) - f64::from(lo));
                Some((f64::from(a) + fraction * (f64::from(b) - f64::from(a))).round() as i16)
            }
            _ => None,
        }
    }
}

/// Two parameter values selected by a digital level on a logical GPIO line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpioMapping {
    pub input: u8,
    pub channel: u8,
    pub parameter: Parameter,
    pub output: [i16; 2],
}

impl GpioMapping {
    pub fn valid(&self) -> bool {
        InputMapping {
            input: self.input,
            channel: self.channel,
            parameter: self.parameter,
            output: self.output,
            range: InputRange::Gate,
        }
        .valid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calibrated_bipolar_voltage_and_inverted_gate() {
        let mut m = InputMapping {
            input: 2,
            channel: 8,
            parameter: Parameter::Pan,
            output: [100, -100],
            range: InputRange::Cv {
                millivolts: [-4900, 5100],
            },
        };
        for (mv, result) in [
            (-6000, 100),
            (-2400, 50),
            (100, 0),
            (2600, -50),
            (6000, -100),
        ] {
            assert_eq!(m.value(2, InputValue::Millivolts(mv)), Some(result));
        }
        assert_eq!(m.value(1, InputValue::Millivolts(100)), None);
        assert_eq!(m.value(2, InputValue::Gate(true)), None);
        m.range = InputRange::Gate;
        assert_eq!(m.value(2, InputValue::Gate(false)), Some(100));
        assert_eq!(m.value(2, InputValue::Gate(true)), Some(-100));
        m.range = InputRange::Cv {
            millivolts: [100, 100],
        };
        assert!(!m.valid());
    }
}
