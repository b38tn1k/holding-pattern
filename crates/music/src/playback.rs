//! The generator, musical clock, modulation and pending strikes at a block boundary.
use crate::{
    Ensemble, Event, VOICES,
    arrangement::GeneratorCheckpoint,
    control_clock::{ControlClock, SAMPLE_RATE},
    sequencing::{Clock, ClockCheckpoint},
};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlaybackCheckpoint {
    /// Paired with the UI-owned endpoints when the project is saved.
    #[serde(skip)]
    pub sweep: Option<(u32, crate::morph::SweepPhase)>,
    pub generators: GeneratorCheckpoint,
    pub clock: ClockCheckpoint,
    pub modulation: ControlClock,
    /// Strike, starting pulse, repeat window and nominal track division.
    pub repeats: [Option<(Event, u64, u64, u64)>; VOICES],
    /// Includes instruments waiting for the next bar to re-enter.
    #[serde(default)]
    pub removed_voices: u8,
    #[serde(default, skip_serializing_if = "crate::modulation::is_zero")]
    pub stopped_loops: u8,
    #[serde(default)]
    pub origins: [[u64; crate::jam::SLOTS + 1]; VOICES],
    #[serde(default)]
    pub restart_tokens: [u8; VOICES],
    pub last_subdivision: [u8; VOICES],
}

impl PlaybackCheckpoint {
    pub fn restore(&self) -> std::io::Result<(Clock, Ensemble)> {
        let clock = Clock::from_checkpoint(SAMPLE_RATE, &self.clock)?;
        let pulse = clock.current_pulse();
        if !self.modulation.valid()
            || (self.generators.next_pulse() != 0 && self.generators.next_pulse() != pulse + 1)
            || self.repeats.iter().enumerate().any(|(i, r)| {
                r.is_some_and(|(hit, start, window, division)| {
                    !hit.valid()
                        || hit.ratchets < 2
                        || start > pulse
                        || pulse - start > 256
                        || !(1..=96).contains(&window)
                        || !(8..=96).contains(&division)
                        || self.last_subdivision[i] >= hit.ratchets
                })
            })
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Invalid playback checkpoint",
            ));
        }
        Ok((clock, Ensemble::from_checkpoint(&self.generators)?))
    }
}
