//! Ensemble-owned performance controls. Destinations are written together before publication.
use crate::{Parameter, Performance, VOICES, modulation::Curve};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub enabled: bool,
    pub voice: usize,
    pub target: Parameter,
    /// Endpoints are percentages of the registered parameter range, in either order.
    pub start: u8,
    pub end: u8,
    pub curve: Curve,
}

impl Binding {
    pub fn belongs_to(&self, voice: usize) -> bool {
        self.voice == voice
            && !matches!(
                self.target,
                Parameter::DelayFeedback
                    | Parameter::Reverb
                    | Parameter::Chorus
                    | Parameter::Saturation
            )
    }

    pub const TARGETS: [Parameter; 23] = [
        Parameter::Gain,
        Parameter::Drive,
        Parameter::Pan,
        Parameter::Harmonics,
        Parameter::Timbre,
        Parameter::Morph,
        Parameter::Decay,
        Parameter::Lpg,
        Parameter::LowPass,
        Parameter::HighPass,
        Parameter::DelaySend,
        Parameter::ReverbSend,
        Parameter::DelayFeedback,
        Parameter::Reverb,
        Parameter::Chorus,
        Parameter::Saturation,
        Parameter::EuclideanHits,
        Parameter::Fm,
        Parameter::Aux,
        Parameter::Model,
        Parameter::TriggerChance,
        Parameter::CvValue,
        Parameter::RatchetShift,
    ];
    fn new(voice: usize, target: Parameter, start: u8, end: u8, curve: Curve) -> Self {
        Self {
            enabled: true,
            voice,
            target,
            start,
            end,
            curve,
        }
    }
    fn apply(self, state: &mut Performance, value: u8) {
        let desc = self.target.descriptor();
        let weight = self.curve.shape(f64::from(value) / 100.0);
        let percent =
            f64::from(self.start) + weight * (f64::from(self.end) - f64::from(self.start));
        let (min, max) = if self.target == Parameter::EuclideanHits {
            (0, i16::from(state.lengths[self.voice]))
        } else {
            (desc.min, desc.max)
        };
        let native = f64::from(min) + f64::from(max - min) * percent / 100.0;
        self.target.set(state, self.voice, native.round() as i16);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PerformanceMacro {
    pub name: String,
    pub enabled: bool,
    pub value: u8,
    pub bindings: Vec<Binding>,
}

impl PerformanceMacro {
    pub const MAX_BINDINGS: usize = 64;
    pub fn valid(&self) -> bool {
        self.bindings.len() <= Self::MAX_BINDINGS
            && self.value <= 100
            && !self.name.is_empty()
            && self.name.chars().count() <= 16
            && !self.name.chars().any(char::is_control)
            && self.bindings.iter().all(|b| {
                b.voice < VOICES
                    && b.start <= 100
                    && b.end <= 100
                    && Binding::TARGETS.contains(&b.target)
            })
    }
    pub fn adjust(&mut self, state: &mut Performance, delta: i16) {
        if !self.enabled {
            return;
        }
        self.value = i16::from(self.value).saturating_add(delta).clamp(0, 100) as u8;
        for binding in self.bindings.iter().filter(|b| b.enabled) {
            binding.apply(state, self.value);
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Template {
    #[default]
    Intensity,
    Space,
}
impl Template {
    pub const ALL: [Self; 2] = [Self::Intensity, Self::Space];
    pub fn name(self) -> &'static str {
        match self {
            Self::Intensity => "Intensity",
            Self::Space => "Spatial depth",
        }
    }
    pub fn build(self) -> PerformanceMacro {
        use Curve::{Linear, Root, Square};
        use Parameter::*;
        let bind = Binding::new;
        let bindings = match self {
            Self::Intensity => [
                bind(2, Drive, 0, 75, Square),
                bind(1, EuclideanHits, 20, 90, Linear),
                bind(0, Gain, 60, 95, Linear),
                bind(0, Reverb, 35, 8, Root),
            ],
            Self::Space => [
                bind(2, Pan, 50, 18, Linear),
                bind(3, Pan, 50, 82, Linear),
                bind(3, ReverbSend, 15, 95, Root),
                bind(0, DelayFeedback, 15, 60, Square),
            ],
        };
        PerformanceMacro {
            name: self.name().into(),
            value: 0,
            enabled: true,
            bindings: bindings.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intensity_reaches_four_destinations_with_independent_curves_and_amounts() {
        let mut state = Performance::default();
        state.lengths[1] = 10;
        let mut m = Template::Intensity.build();
        m.adjust(&mut state, 50);
        assert_eq!(state.channels[2].drive, 19);
        assert_eq!(state.channels[1].euclidean_hits, Some(6));
        assert_eq!(state.channels[0].gain, 78);
        assert_eq!(state.reverb, 16);
        m.bindings[2].enabled = false;
        m.adjust(&mut state, 100);
        assert_eq!(state.channels[2].drive, 75);
        assert_eq!(state.channels[1].euclidean_hits, Some(9));
        assert_eq!(state.channels[0].gain, 78);
        assert_eq!(state.reverb, 8);
        m.adjust(&mut state, -100);
        assert_eq!(state.channels[2].drive, 0);
        assert_eq!(state.channels[1].euclidean_hits, Some(2));
        assert_eq!(state.reverb, 35);
        let before = state;
        m.enabled = false;
        m.adjust(&mut state, 80);
        assert_eq!(state, before);
    }

    #[test]
    fn plaits_macro_sweeps_patch_ranges_with_signed_fm_and_reversed_model_order() {
        let mut state = Performance::default();
        let original = state;
        let mut bank = PerformanceMacro {
            name: "Patch".into(),
            enabled: true,
            value: 0,
            bindings: [
                Parameter::Decay,
                Parameter::Lpg,
                Parameter::Fm,
                Parameter::Aux,
                Parameter::Model,
            ]
            .map(|target| {
                let (start, end) = if target == Parameter::Model {
                    (100, 0)
                } else {
                    (0, 100)
                };
                Binding::new(2, target, start, end, Curve::Linear)
            })
            .into(),
        };
        assert!(bank.valid());
        for (delta, percent, model, fm) in [(0, 0, 23, -100), (50, 50, 12, 0), (50, 100, 0, 100)] {
            bank.adjust(&mut state, delta);
            let ch = state.channels[2];
            assert_eq!(
                [ch.shaping.decay, ch.shaping.lpg, ch.shaping.aux],
                [percent; 3]
            );
            assert_eq!((ch.engine, ch.shaping.fm), (model, fm));
            assert_eq!(state.channels[1], original.channels[1]);
        }
    }

    #[test]
    fn imported_maps_reject_invalid_addresses_and_ranges() {
        let mut m = Template::Space.build();
        assert!(m.valid());
        m.bindings[3].voice = VOICES;
        assert!(!m.valid());
        m.bindings[3].voice = 0;
        m.bindings[3].end = 101;
        assert!(!m.valid());
        m.bindings[3].end = 70;
        m.bindings[3].target = Parameter::Running;
        assert!(!m.valid());
    }
}
