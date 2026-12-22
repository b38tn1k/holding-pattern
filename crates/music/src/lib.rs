//! Platform-independent clock, event generation, and performance state.
pub mod arrangement;
pub mod generative;
pub mod modulation;
pub mod persistence;
pub mod sequencing;

pub use arrangement::{DEFAULT_CHANNELS, Ensemble, Event, VOICES};
pub use modulation::{Assignment, Performance, Target};

pub mod parameters;
pub use parameters::Parameter;

pub mod harmony;
pub mod pattern;
pub mod preset;
pub mod project;
pub mod scene;
pub mod scene_chain;
pub mod transform;

pub mod gpio;
pub mod macros;
pub mod midi;
pub mod osc;
pub mod scene_macros;
pub mod scene_patterns;

pub mod gesture;

pub mod cycle_capture;

pub mod instrument;
pub mod morph;

pub mod control_input;
pub mod cv_routing;
pub mod external_clock;
pub mod input_timeline;
pub mod note_routing;

pub mod chord_pad;
pub mod control_clock;
pub mod jam;
pub mod playback;
