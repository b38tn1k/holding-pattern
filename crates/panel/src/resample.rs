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

fn apply_settings(state: &mut Performance, voice: usize, settings: Settings) {
    if settings.take != Take::Loop {
        for (i, ch) in state.channels.iter_mut().enumerate() {
            ch.solo = i == voice;
            if i != voice {
                ch.sample_slot = 0;
            }
        }
        state.channels[voice].mute = false;
        state.offsets[voice] = 0;
        if settings.take == Take::Note {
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
        }
    }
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
}

fn configure(state: &mut Performance, voice: usize, settings: Settings) -> Result<u64> {
    if voice >= state.active_channels() {
        return Err("select an active instrument".into());
    }
    if settings.take == Take::Note && !(24..=127).contains(&settings.note) {
        return Err("note must be 24–127".into());
    }
    state.running = true;
    if settings.take != Take::Loop || !settings.effects {
        if let Some(mut blend) = state.routed_blend.take() {
            // The audio clock reapplies these endpoints while rendering.
            for scene in [&mut blend.start, &mut blend.target] {
                let mut endpoint = *state;
                scene.recall(&mut endpoint);
                apply_settings(&mut endpoint, voice, settings);
                *scene = scene.capture_applied(&endpoint, None);
            }
            state.routed_blend = Some(blend);
        }
        apply_settings(state, voice, settings);
    }
    let pulses = match settings.take {
        Take::Note => 96,
        Take::Phrase => {
            state.channels[voice]
                .rate
                .pulses(voice, state.active_pattern(voice).is_some())
                * u64::from(state.lengths[voice])
        }
        Take::Loop => state.meter.steps_per_bar() * 24,
    };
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
    check_render_output(&result)?;
    input?;
    Ok(())
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub(crate) fn check_render_output(result: &std::process::Output) -> Result {
    if !result.status.success() {
        let message = String::from_utf8_lossy(&result.stderr);
        return Err(message
            .trim()
            .strip_prefix("Holding Pattern: ")
            .unwrap_or(message.trim())
            .to_owned()
            .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routed_mix_respects_phrase_isolation_and_dry_effects_at_both_endpoints() {
        use music::scene::{MixerScene, RoutedBlend};
        let mut sound = Performance::default();
        sound.channels[0].solo = true;
        sound.channels[2].mute = true;
        sound.channels[2].drive = 55;
        let start = MixerScene::capture(&sound);
        sound.channels[2].gain = 28;
        sound.delay = 75;
        let target = MixerScene::capture(&sound);
        let original = RoutedBlend {
            start,
            target,
            slot: 1,
        };
        sound.routed_blend = Some(original);
        let mut wet_loop = sound;
        configure(
            &mut wet_loop,
            2,
            Settings {
                take: Take::Loop,
                effects: true,
                note: 60,
            },
        )
        .unwrap();
        assert_eq!(wet_loop.routed_blend, Some(original));

        configure(
            &mut sound,
            2,
            Settings {
                take: Take::Phrase,
                effects: false,
                note: 60,
            },
        )
        .unwrap();
        let blend = sound.routed_blend.unwrap();
        for at in [0, 50, 100] {
            let mut effective = sound;
            blend.apply(&mut effective, at, true, &mut None);
            assert!(!effective.channels[2].mute);
            assert!(effective.channels[2].solo);
            assert!(!effective.channels[0].solo);
            assert_eq!(effective.channels[2].drive, 0);
            assert_eq!(effective.delay, 0);
            if at == 100 {
                assert_eq!(effective.channels[2].gain, 28);
            }
        }
    }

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
