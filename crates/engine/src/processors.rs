//! Compiled per-instrument stereo effects, applied before metering and sends.
use crate::mixer::{ChannelFilter, Drive};
use music::modulation::Channel;

/// One audio callback block at the engine sample rate, in left/right order.
pub type StereoBlock = [[f32; 2]; music::control_clock::BLOCK];

/// Each instrument owns a separate instance of every processor. Allocate DSP
/// state in its factory. Processing must not allocate, block, or perform I/O.
pub trait ChannelProcessor: Send {
    fn process_block(&mut self, audio: &mut StereoBlock, channel: &Channel);
}

/// Called at engine construction, in signal-flow order for each instrument.
pub type ProcessorFactory = fn() -> Box<dyn ChannelProcessor>;

pub const CHANNEL_PROCESSORS: &[ProcessorFactory] = &[
    || Box::new(Drive::default()),
    || Box::new(ChannelFilter::new(false)),
    || Box::new(ChannelFilter::new(true)),
];

impl ChannelProcessor for Drive {
    fn process_block(&mut self, audio: &mut StereoBlock, channel: &Channel) {
        self.process(audio, channel.drive);
    }
}
