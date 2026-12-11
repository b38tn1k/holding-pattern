//! A portable channel definition. Shared transport, macro controls and effects live in the ensemble.
use crate::{
    Performance, VOICES,
    macros::PerformanceMacro,
    modulation::{Channel, Route},
    pattern::{Pattern, StepExpression},
};
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub version: u8,
    pub name: String,
    pub origin: usize,
    #[serde(default, skip_serializing_if = "no_mappings")]
    pub mappings: [Option<PerformanceMacro>; 2],
    pub channel: Channel,
    pub routes: [Route; 2],
    pub pattern: Option<Pattern>,
    pub expression: StepExpression,
    pub use_generator: bool,
    pub length: u8,
    pub phase_offset: u8,
}

fn no_mappings(mappings: &[Option<PerformanceMacro>; 2]) -> bool {
    mappings.iter().all(Option::is_none)
}

impl Instrument {
    pub fn capture(
        s: &Performance,
        macros: &[Option<PerformanceMacro>; 2],
        voice: usize,
        name: String,
    ) -> Self {
        Self {
            version: 2,
            mappings: std::array::from_fn(|i| {
                let mut local = macros[i].clone()?;
                local.bindings.retain(|b| b.belongs_to(voice));
                (!local.bindings.is_empty()).then_some(local)
            }),
            name,
            origin: voice,
            channel: s.channels[voice],
            routes: s.routes[voice],
            pattern: s.patterns[voice],
            expression: s.expression[voice],
            use_generator: s.generator_mask & (1 << voice) != 0,
            length: s.lengths[voice],
            phase_offset: s.offsets[voice],
        }
    }

    pub fn validate(&self) -> io::Result<()> {
        if matches!(self.version, 1 | 2)
            && (self.version == 2 || no_mappings(&self.mappings))
            && self.mappings.iter().flatten().all(|m| {
                m.valid()
                    && !m.bindings.is_empty()
                    && m.bindings.iter().all(|b| b.belongs_to(self.origin))
            })
            && self.origin < VOICES
            && self.channel.role(self.origin) < VOICES
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 16
            && !self.name.chars().any(char::is_control)
        {
            let mut state = Performance::default();
            self.apply(&mut state, self.origin);
            if crate::project::validate_channel(&state, self.origin).is_ok() {
                return Ok(());
            }
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid instrument definition",
        ))
    }

    /// Replace only this instrument's targets, preserving the relative order of all other bindings.
    pub fn load(
        &self,
        s: &mut Performance,
        macros: &mut [Option<PerformanceMacro>; 2],
        voice: usize,
    ) -> io::Result<()> {
        if self.version == 2 {
            let mut merged = macros.clone();
            for (bank, incoming) in merged.iter_mut().zip(&self.mappings) {
                let targets = incoming
                    .iter()
                    .flat_map(|m| &m.bindings)
                    .map(|b| crate::macros::Binding { voice, ..*b });
                if let Some(existing) = bank {
                    let mut incoming = targets;
                    let mut bindings: Vec<_> = existing
                        .bindings
                        .iter()
                        .filter_map(|b| {
                            if b.belongs_to(voice) {
                                incoming.next()
                            } else {
                                Some(*b)
                            }
                        })
                        .collect();
                    bindings.extend(incoming);
                    if bindings.len() > PerformanceMacro::MAX_BINDINGS {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Macro bank is full",
                        ));
                    }
                    existing.bindings = bindings;
                } else if let Some(source) = incoming {
                    *bank = Some(PerformanceMacro {
                        bindings: targets.collect(),
                        ..source.clone()
                    });
                }
            }
            *macros = merged;
        }
        self.apply(s, voice);
        Ok(())
    }

    pub fn apply(&self, s: &mut Performance, voice: usize) {
        let mut channel = self.channel;
        if voice != self.origin && channel.rate == crate::sequencing::TrackRate::Auto {
            channel.rate = channel
                .rate
                .resolved(self.origin, self.pattern.is_some() && !self.use_generator);
        }
        let role = channel.role(self.origin);
        channel.generator_role = (role != voice).then_some(role as u8);
        s.channels[voice] = channel;
        s.routes[voice] = self.routes;
        s.patterns[voice] = self.pattern;
        s.expression[voice] = self.expression;
        s.generator_mask =
            (s.generator_mask & !(1 << voice)) | (u8::from(self.use_generator) << voice);
        s.lengths[voice] = self.length;
        s.offsets[voice] = self.phase_offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ensemble, pattern::PatternSource};

    #[test]
    fn macro_transfer_is_scoped_repeatable_and_atomic() {
        use crate::macros::{Binding, Template};
        let mut sound = Performance::default();
        let donor = [
            Some(Template::Intensity.build()),
            Some(Template::Space.build()),
        ];
        let item = Instrument::capture(&sound, &donor, 2, "Bass".into());
        item.validate().unwrap();
        let mut banks = donor.clone();
        item.load(&mut sound, &mut banks, 0).unwrap();
        let first = banks.clone();
        item.load(&mut sound, &mut banks, 0).unwrap();
        assert_eq!(banks, first);
        let a = banks[0].as_mut().unwrap();
        assert_eq!(a.bindings.len(), 4);
        assert_eq!(a.bindings[3], donor[0].as_ref().unwrap().bindings[3]); // shared reverb
        let gain = sound.channels[0].gain;
        a.adjust(&mut sound, 100);
        assert_eq!(sound.channels[0].drive, 75);
        assert_eq!(sound.channels[0].gain, gain);
        assert_eq!(sound.reverb, 8);

        let mut crowded = donor.clone();
        crowded[1].as_mut().unwrap().bindings = vec![
            Binding {
                voice: 5,
                ..donor[1].as_ref().unwrap().bindings[0]
            };
            PerformanceMacro::MAX_BINDINGS
        ];
        let before = crowded.clone();
        let original = sound;
        assert!(item.load(&mut sound, &mut crowded, 7).is_err());
        assert_eq!(before, crowded);
        assert_eq!(sound, original);
        let mut legacy = item.clone();
        legacy.version = 1;
        assert!(legacy.validate().is_err());
        legacy.mappings = [None, None];
        legacy.validate().unwrap();
        legacy.load(&mut sound, &mut crowded, 7).unwrap();
        assert_eq!(before, crowded);
    }

    #[test]
    fn relocating_an_instrument_replays_its_events_and_preserves_the_other_parts() {
        for origin in 0..VOICES {
            let dest = (origin + 3) % VOICES;
            for source in [
                None,
                Some(PatternSource::Written),
                Some(PatternSource::GeneratedPitch),
                Some(PatternSource::GeneratedRhythm),
                Some(PatternSource::Brownian),
                Some(PatternSource::Weighted),
                Some(PatternSource::ArpUp),
                Some(PatternSource::ArpDown),
                Some(PatternSource::ArpPendulum),
                Some(PatternSource::EvolvingOctaves),
                Some(PatternSource::DrumFills),
                Some(PatternSource::SettlingPitch),
                Some(PatternSource::AnalogRegister),
            ] {
                let mut before = Performance {
                    channel_count: 8,
                    ..Performance::default()
                };
                before.channels[origin].accent_depth = 27;
                if let Some(source) = source {
                    before.channels[origin].pattern_source = source;
                    before.patterns[origin] =
                        Some([48, 0, 60, 0, 72, 0, 57, 0, 55, 0, 67, 0, 60, 0, 48, 0].into());
                    before.expression[origin].chance.0[2] = 61;
                }
                let instrument =
                    Instrument::capture(&before, &[None, None], origin, "Live voice".into());
                instrument.validate().unwrap();
                let mut after = before;
                instrument.apply(&mut after, dest);
                let (mut a, mut b) = (Ensemble::new(3576), Ensemble::new(3576));
                let mut hits = 0;
                for pulse in 0..1024 {
                    let expected = a.pulse(pulse, &before);
                    let actual = b.pulse(pulse, &after);
                    assert_eq!(
                        actual[dest], expected[origin],
                        "origin {origin}, pulse {pulse}"
                    );
                    hits += usize::from(actual[dest].is_some());
                    for i in 0..VOICES {
                        if i != dest {
                            assert_eq!(actual[i], expected[i]);
                        }
                    }
                }
                assert!(hits > 0);
            }
        }
    }
}
