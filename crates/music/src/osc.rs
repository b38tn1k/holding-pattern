//! Project mappings for literal OSC controller addresses.
use crate::{Parameter, VOICES};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub address: String,
    pub input: [f32; 2],
    pub instrument: u8,
    pub parameter: Parameter,
    pub output: [i16; 2],
}

impl Mapping {
    pub fn valid_address(address: &str) -> bool {
        address.len() <= 240
            && address.strip_prefix('/').is_some_and(|path| {
                path.split('/').all(|part| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_graphic() && !b"#*,?[]{}".contains(&b))
                })
            })
            && !address.starts_with("/pulse-garden/")
    }

    pub fn valid(&self) -> bool {
        let desc = self.parameter.descriptor();
        Self::valid_address(&self.address)
            && self.input.iter().all(|v| v.is_finite())
            && self.input[0] < self.input[1]
            && (1..=VOICES as u8).contains(&self.instrument)
            && self
                .output
                .iter()
                .all(|v| (desc.min..=desc.max).contains(v))
    }

    pub fn value(&self, input: f64) -> i16 {
        let [lo, hi] = self.input.map(f64::from);
        let fraction = ((input - lo) / (hi - lo)).clamp(0.0, 1.0);
        let [start, end] = self.output.map(f64::from);
        (start + fraction * (end - start)).round() as i16
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_literal_addresses_calibration_and_registry_units() {
        let mut mapping = Mapping {
            address: "/desk/strip-1".into(),
            input: [-1.0, 1.0],
            instrument: 8,
            parameter: Parameter::Pan,
            output: [100, -100],
        };
        assert!(mapping.valid());
        for addr in [
            "",
            "/",
            "fader/1",
            "//foo",
            "/knob/",
            "/knob x",
            "/knob*",
            "/pulse-garden/9/foo",
        ] {
            mapping.address = addr.into();
            assert!(!mapping.valid(), "{addr}");
        }
        mapping.address = "/knob".into();
        mapping.input = [1.0, 1.0];
        assert!(!mapping.valid());
        mapping.input = [0.0, f32::INFINITY];
        assert!(!mapping.valid());
        mapping.input = [0.0, 1.0];
        mapping.output[1] = 101;
        assert!(!mapping.valid());
    }
}
