//! Offline rendering of a musical snapshot into the reusable sample library.
use crate::{Result, sample_import, storage};
use engine::{Engine, SAMPLE_RATE, SampleBank};
use music::{Parameter, Performance, pattern::PatternSource, sequencing::TrackRate};
use std::{io, sync::Arc};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Take {
    #[default]
    Note,
    Phrase,
    Loop,
}

impl Take {
    pub const ALL: [Self; 3] = [Self::Note, Self::Phrase, Self::Loop];
    pub fn name(self) -> &'static str {
        match self {
            Self::Note => "Note",
            Self::Phrase => "Phrase",
            Self::Loop => "Loop",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub take: Take,
    pub effects: bool,
    pub note: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            take: Take::Note,
            effects: true,
            note: 60,
        }
    }
}

// Convert the boundary on the swung pulse grid to an exact number of audio
// frames. One eighth note contains 48 pulses regardless of the swing amount.
fn frames_at(pulses: u64, state: &Performance) -> u64 {
    let pair = pulses / 48;
    let rem = pulses % 48;
    let swing = u64::from(state.swing);
    let weighted = pair * 2400 + rem.min(24) * swing + rem.saturating_sub(24) * (100 - swing);
    (weighted * 30 * u64::from(SAMPLE_RATE)).div_ceil(2400 * u64::from(state.tempo))
}

fn configure(state: &mut Performance, voice: usize, settings: Settings) -> Result<u64> {
    if voice >= state.active_channels() {
        return Err("select an active instrument".into());
    }
    state.running = true;
    let pulses = match settings.take {
        Take::Loop => state.meter.steps_per_bar() * 24,
        Take::Phrase | Take::Note => {
            for (i, ch) in state.channels.iter_mut().enumerate() {
                ch.solo = i == voice;
                if i != voice {
                    ch.sample_slot = 0;
                }
            }
            state.channels[voice].mute = false;
            state.offsets[voice] = 0;
            if settings.take == Take::Note {
                if !(24..=127).contains(&settings.note) {
                    return Err("note must be 24–127".into());
                }
                let mut pattern = music::pattern::Pattern::default();
                pattern.0[0] = settings.note;
                state.patterns[voice] = Some(pattern);
                state.generator_mask &= !(1 << voice);
                state.lengths[voice] = 128;
                state.expression[voice] = Default::default();
                state.expression[voice].duration.0[0] = 1;
                let ch = &mut state.channels[voice];
                ch.rotation = 0;
                ch.pattern_source = PatternSource::Written;
                ch.rate = TrackRate::Quarter;
                96
            } else {
                state.channels[voice]
                    .rate
                    .pulses(voice, state.active_pattern(voice).is_some())
                    * u64::from(state.lengths[voice])
            }
        }
    };
    if !settings.effects {
        state.delay = 0;
        state.reverb = 0;
        state.chorus = 0;
        state.saturation = 0;
        for (ch, routes) in state.channels.iter_mut().zip(&mut state.routes) {
            ch.drive = 0;
            ch.filters = [0; 2];
            for route in routes {
                if matches!(
                    route.target,
                    Parameter::Drive
                        | Parameter::LowPass
                        | Parameter::HighPass
                        | Parameter::Delay
                        | Parameter::Reverb
                        | Parameter::Chorus
                        | Parameter::Saturation
                ) {
                    route.enabled = false;
                }
            }
        }
    }
    let tail = if settings.take == Take::Note {
        u64::from(SAMPLE_RATE)
    } else {
        0
    };
    Ok(frames_at(pulses, state) + tail)
}

pub fn render(
    mut state: Performance,
    voice: usize,
    settings: Settings,
    slot: usize,
    bundle: Option<&std::path::Path>,
) -> Result<u64> {
    let destination = sample_import::slot_path(slot)?;
    if destination.try_exists()? {
        return Err(format!("Slot {slot:02} occupied").into());
    }
    let count = configure(&mut state, voice, settings)?;
    let bank = Arc::new(SampleBank::default());
    sample_import::prepare_from(&bank, &state, bundle)?;
    let mut engine = Engine::with_samples(state.seed, bank);
    storage::publish_file(&destination, false, |file| {
        let mut wav = hound::WavWriter::new(io::BufWriter::new(file), sample_import::asset_spec())
            .map_err(io::Error::other)?;
        for _ in 0..count {
            for sample in engine.frame(&state) {
                wav.write_sample(sample).map_err(io::Error::other)?;
            }
        }
        wav.finalize().map_err(io::Error::other)
    })?;
    Ok(count)
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub fn render_snapshot(
    project: &music::project::Project,
    voice: usize,
    settings: Settings,
    slot: usize,
) -> Result {
    use std::process::{Command, Stdio};
    // Plaits has a process-wide noise generator. A separate engine process
    // keeps the live instrument and repeated renders on independent streams.
    let bytes = serde_json::to_vec(project)?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["--render-sample", "-"])
        .arg((voice + 1).to_string())
        .arg(slot.to_string())
        .arg(settings.take.name())
        .arg(if settings.effects { "wet" } else { "dry" });
    if settings.take == Take::Note {
        cmd.arg(settings.note.to_string());
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = std::io::Write::write_all(&mut child.stdin.take().unwrap(), &bytes);
    let result = child.wait_with_output()?;
    if !result.status.success() {
        let message = String::from_utf8_lossy(&result.stderr);
        return Err(message
            .trim()
            .strip_prefix("Holding Pattern: ")
            .unwrap_or(message.trim())
            .to_owned()
            .into());
    }
    input?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn take_lengths_follow_track_divisions_swing_and_meter() {
        let mut state = Performance {
            tempo: 120,
            swing: 75,
            ..Default::default()
        };
        state.channels[0].rate = TrackRate::Sixteenth;
        state.lengths[0] = 3;
        let take = Settings {
            take: Take::Phrase,
            ..Default::default()
        };
        assert_eq!(configure(&mut state, 0, take).unwrap(), 21000);
        state.meter.beats = 3;
        state.meter.unit = music::sequencing::BeatUnit::Eighth;
        assert_eq!(
            configure(
                &mut state,
                0,
                Settings {
                    take: Take::Loop,
                    ..take
                }
            )
            .unwrap(),
            36000
        );
        assert_eq!(
            configure(&mut state, 0, Settings::default()).unwrap(),
            72000
        );
    }
}
