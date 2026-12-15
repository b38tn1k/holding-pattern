//! A Link instance is constructed before CPAL starts. Only the callback samples its session.
use music::{
    Performance,
    external_clock::{Position, Timing},
};
use std::{ffi::c_void, ptr::NonNull, sync::atomic::Ordering::Relaxed, time::Duration};

const PREFERENCE: &str = "ableton-link.txt";
pub const VARIABLE: &str = "PULSE_GARDEN_LINK";

pub fn parse_preference(text: &str) -> crate::Result<bool> {
    match text.trim() {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("Ableton Link setting must be on or off".into()),
    }
}

pub fn preference() -> crate::Result<bool> {
    match std::fs::read_to_string(crate::storage::data_dir()?.join(PREFERENCE)) {
        Ok(text) => parse_preference(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub fn save_preference(enabled: bool) -> crate::Result {
    use std::io::Write;
    if enabled {
        check_clock_source()?;
    }
    crate::storage::publish_file(
        &crate::storage::data_dir()?.join(PREFERENCE),
        true,
        |file| file.write_all(if enabled { b"on\n" } else { b"off\n" }),
    )?;
    Ok(())
}

pub fn check_clock_source() -> crate::Result {
    for (env, file) in [
        ("PULSE_GARDEN_CV_CLOCK_IN", "cv-clock-in.txt"),
        ("PULSE_GARDEN_GPIO_CLOCK_IN", "gpio-clock-in.txt"),
        ("PULSE_GARDEN_MIDI_CLOCK_IN", "midi-clock-in.txt"),
    ] {
        if crate::clock_output::setting(env, file)?.is_some() {
            return Err("Select one external clock source (Link, MIDI, CV or GPIO)".into());
        }
    }
    Ok(())
}

#[repr(C)]
struct Sample {
    beat: f64,
    bpm: f64,
    peers: u64,
}

unsafe extern "C" {
    fn hp_link_open(tempo: f64) -> *mut c_void;
    fn hp_link_close(link: *mut c_void);
    fn hp_link_micros(link: *mut c_void) -> i64;
    fn hp_link_sample(
        link: *mut c_void,
        micros: i64,
        quantum: f64,
        tempo: f64,
        start: bool,
    ) -> Sample;
}

pub struct Session {
    link: NonNull<c_void>,
    buffer_us: i64,
    running: bool,
    restart: u32,
    awaiting_start: bool,
    last_command: u64,
    rendered_beat: Option<f64>,
}

// The handle is moved into a single CPAL callback. No concurrent audio-session access.
unsafe impl Send for Session {}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { hp_link_close(self.link.as_ptr()) }
    }
}

impl Session {
    pub fn new(tempo: u8) -> crate::Result<Self> {
        let link = NonNull::new(unsafe { hp_link_open(f64::from(tempo)) })
            .ok_or("Could not initialize Ableton Link")?;
        Ok(Self {
            link,
            buffer_us: 0,
            running: false,
            restart: 0,
            awaiting_start: false,
            last_command: 0,
            rendered_beat: None,
        })
    }

    pub fn begin_buffer(&mut self, latency: Duration) {
        self.buffer_us = unsafe { hp_link_micros(self.link.as_ptr()) } + latency.as_micros() as i64;
    }

    pub fn block(
        &mut self,
        state: &Performance,
        offset: u64,
        command: u64,
        diagnostics: &crate::clock_input::Diagnostics,
    ) -> (Timing, bool) {
        let start = state.running && (!self.running || self.restart != state.restart);
        self.running = state.running;
        self.restart = state.restart;
        self.awaiting_start |= start;
        let requested = if command != self.last_command {
            f64::from(command as u8)
        } else {
            0.
        };
        self.last_command = command;
        let time = self.buffer_us + (offset * 1_000_000 / u64::from(engine::SAMPLE_RATE)) as i64;
        let quantum =
            f64::from(state.meter.beats) * 4.0 / f64::from(state.meter.unit.denominator());
        let sample = unsafe { hp_link_sample(self.link.as_ptr(), time, quantum, requested, start) };
        diagnostics.link_peers.store(sample.peers, Relaxed);
        diagnostics.link_bpm.store(sample.bpm.to_bits(), Relaxed);
        if !self.running || start {
            self.rendered_beat = None;
        }
        if !self.running || sample.beat < 0.0 || !sample.beat.is_finite() {
            return (Timing::Waiting, false);
        }
        let beat = advance_beat(self.rendered_beat, sample.beat, sample.bpm);
        self.rendered_beat = Some(beat);
        match Position::from_quarter_beats(beat, sample.bpm) {
            Some(pos) => (
                Timing::External(pos),
                std::mem::take(&mut self.awaiting_start),
            ),
            None => (Timing::Waiting, false),
        }
    }
}

// Buffer timestamp jitter can put adjacent blocks on opposite sides of a pulse.
// Follow the audio sample rate between observations and correct phase continuously.
fn advance_beat(previous: Option<f64>, target: f64, bpm: f64) -> f64 {
    let Some(previous) = previous else { return 0.0 };
    let step = music::control_clock::BLOCK as f64 * bpm / (60.0 * f64::from(engine::SAMPLE_RATE));
    let error = target - (previous + step);
    // At maximum local swing the short half-step traverses pulses twice as fast.
    // Keep each correction below half a straight pulse so a strike cannot be skipped.
    let max_step = (0.49 / 96.0_f64).max(step);
    previous + (step + error * 0.05).clamp(step * 0.1, max_step)
}

#[cfg(test)]
mod tests {
    use super::advance_beat;

    #[test]
    fn callback_jitter_preserves_pulses_and_recovers_quantum_phase() {
        let step = 132. / 120_000.;
        let mut beat = 0.;
        for block in 1..2000 {
            let target = f64::from(block) * step
                + if (150..250).contains(&block) {
                    0.25
                } else {
                    0.
                };
            let next = advance_beat(Some(beat), target, 132.);
            assert!(next > beat && (next - beat) * 96. < 0.5);
            beat = next;
        }
        assert!((beat - 1999. * step).abs() < 0.00001);
    }
}
