//! Compiled instrument engines, instantiated before playback for each channel.
use crate::{processors::StereoBlock, sampler::Sampler, synth::Plaits};
use music::{Event, modulation::Channel};

/// Resolved musical and sample inputs for one block at 48 kHz.
pub struct InstrumentBlock<'a> {
    pub channel: Channel,
    pub event: Option<Event>,
    pub running: bool,
    pub live_hit: bool,
    pub pulse: f64,
    pub step_pulses: u64,
    pub clip: &'a [[f32; 2]],
}

/// One channel's preallocated sound source. All methods run on the audio thread.
pub trait InstrumentEngine: Send {
    /// Add stereo audio to the block and report the number of voices rendered.
    fn render(&mut self, audio: &mut StereoBlock, input: &InstrumentBlock<'_>) -> u8;
    /// Playheads that should keep sounding while the channel retires.
    fn active_voices(&self) -> u8 {
        0
    }
    fn release_live(&mut self, _key: Option<u8>) {}
    fn release_sustained(&mut self) {}
    fn choke(&mut self) {}
    fn deactivate(&mut self);
    fn reset_transport(&mut self) {
        self.deactivate();
    }
}

pub type InstrumentFactory = fn() -> Box<dyn InstrumentEngine>;

/// Slot zero selects synthesis. Positive slots select a sample from the shared bank.
#[derive(Clone, Copy)]
pub struct InstrumentFactories {
    pub synthesis: InstrumentFactory,
    pub sample: InstrumentFactory,
}

pub const INSTRUMENT_ENGINES: InstrumentFactories = InstrumentFactories {
    synthesis: || Box::new(Plaits::new()),
    sample: || Box::new(Sampler::default()),
};
