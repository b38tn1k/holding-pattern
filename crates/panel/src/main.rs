use std::{error::Error, hint::black_box, time::Instant};

use engine::{Engine, SAMPLE_RATE};
use music::{
    Performance,
    persistence::{DEFAULT_SEED, parse_seed},
};

#[cfg(any(feature = "desktop", feature = "flipper"))]
mod audio;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod clock_input;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod clock_output;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod controls;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod cv;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod cv_output;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod cv_playback;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod gpio;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod gpio_output;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod input;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod midi_input;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod midi_notes;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod midi_output;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod note_output;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod osc;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod output;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod platform;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod play_pad;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod recording;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod take_capture;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod touchpad;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod ui;
#[cfg(any(feature = "desktop", feature = "flipper"))]
mod web;

#[cfg(all(feature = "link", any(feature = "desktop", feature = "flipper")))]
mod link;

mod performance_take;
mod project_bundle;
mod resample;
mod sample_import;
mod storage;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
struct RenderPlayback<'a> {
    clock: Option<&'a music::playback::PlaybackCheckpoint>,
    scenes: Option<&'a music::scene_patterns::PatternSlots>,
    routed_phrases: Option<&'a music::scene_patterns::RoutedPhrases>,
    sweep: Option<music::morph::Sweep>,
}

impl<'a> RenderPlayback<'a> {
    fn from_project(project: &'a music::project::Project, seed: u64, resume: bool) -> Self {
        let sweep = project.active_morph.as_ref().map(|active| {
            let mut sweep = active.sweep;
            if !resume {
                sweep.resume = None;
                sweep.seed = seed.wrapping_add(sweep.seed.wrapping_sub(project.performance.seed));
            }
            sweep
        });
        Self {
            clock: project.playback.as_ref().filter(|_| resume),
            scenes: Some(&project.scene_patterns),
            routed_phrases: project.routed_phrases.as_ref(),
            sweep,
        }
    }
}

fn render(
    open: impl FnOnce() -> std::io::Result<std::fs::File>,
    seconds: u32,
    seed: u64,
    state: Performance,
    bundle: Option<&std::path::Path>,
    mut chain: Option<music::scene_chain::ChainPlayer>,
    playback: RenderPlayback,
) -> Result {
    let bank = std::sync::Arc::new(engine::SampleBank::default());
    sample_import::prepare_from(&bank, &state, bundle)?;
    if let Some(player) = &chain {
        sample_import::prepare_slots(&bank, player.sample_slots(), bundle)?;
    }
    let mut engine = Engine::with_samples(seed, bank);
    if let Some(saved) = playback.clock {
        engine.resume_playback(saved, state.restart)?;
    }
    engine.set_sweep(playback.sweep, &state);
    let mut wav = hound::WavWriter::new(
        std::io::BufWriter::new(open()?),
        hound::WavSpec {
            channels: 2,
            sample_rate: SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    let mut state = Performance { seed, ..state };
    let mut blend = music::scene_patterns::PhraseBlend::resume(
        playback.routed_phrases.map_or(0, |p| p.target_mask),
    );
    if chain.is_some() {
        state.running = true;
    }
    for _ in 0..u64::from(seconds) * u64::from(SAMPLE_RATE) {
        if let Some(phrases) = playback.routed_phrases
            && engine.at_block_start()
            && let Some(target) = engine.routed_phrase_target(&state)
            && let Some(pulse) = if state.running {
                engine.scene_pulse(&state)
            } else {
                Some(0)
            }
        {
            blend.advance(
                target,
                if target {
                    &phrases.target
                } else {
                    &phrases.start
                },
                pulse,
                &mut state,
            );
        }
        if let Some(player) = &mut chain
            && let Some(pulse) = engine.scene_pulse(&state)
        {
            if let Some(slots) = playback.scenes {
                player.advance_with_patterns(pulse, &mut state, slots);
            } else {
                player.advance(pulse, &mut state);
            }
        }
        for sample in engine.frame(&state) {
            wav.write_sample((sample * 32767.0).round() as i16)?;
        }
    }
    wav.finalize()?;
    Ok(())
}

fn allocation(voices: usize) -> Performance {
    // Preserve the existing four-instrument workload for four through eight voices.
    let channels = voices
        .div_ceil(2)
        .max(usize::from(music::DEFAULT_CHANNELS))
        .min(voices);
    let mut state = Performance {
        channel_count: channels as u8,
        ..Performance::default()
    };
    for channel in state.channels.iter_mut().take(voices - channels) {
        channel.dual_voice = true;
    }
    state
}

fn benchmark(seconds: u32, seed: u64, voices: usize) {
    let state = allocation(voices);
    let mut engine = Engine::new(seed);
    let samples = u64::from(seconds) * u64::from(SAMPLE_RATE);
    let start = Instant::now();
    for _ in 0..samples {
        black_box(engine.frame(&state));
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "voices={voices} frames={samples} render_seconds={elapsed:.4} realtime_multiple={:.2}",
        f64::from(seconds) / elapsed
    );
}

fn audio_mode(duration: Option<u32>, seed: u64, voices: usize) -> Result {
    #[cfg(any(feature = "desktop", feature = "flipper"))]
    return ui::run(duration, seed, allocation(voices));
    #[cfg(not(any(feature = "desktop", feature = "flipper")))]
    {
        let _ = (duration, seed, voices);
        Err("this build supports only --render and --bench".into())
    }
}

fn run() -> Result {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let duration = |value: &str| -> Result<u32> {
        let seconds: u32 = value.parse()?;
        if (1..=600).contains(&seconds) {
            Ok(seconds)
        } else {
            Err("duration must be 1–600 seconds".into())
        }
    };
    let seed = |value: Option<&String>| -> Result<u64> {
        match value {
            Some(value) => Ok(parse_seed(value)?),
            None => Ok(DEFAULT_SEED),
        }
    };
    match args.as_slice() {
        [] => audio_mode(None, DEFAULT_SEED, usize::from(music::DEFAULT_CHANNELS)),
        #[cfg(any(feature = "desktop", feature = "flipper"))]
        [flag, address, input, value]
            if matches!(
                flag.as_str(),
                "--simulate-cv" | "--simulate-gate" | "--simulate-gpio"
            ) =>
        {
            cv::send(
                address.parse()?,
                input.parse()?,
                value,
                flag != "--simulate-cv",
            )
        }
        [flag, format] if flag == "--list-parameters" && format == "--json" => {
            serde_json::to_writer_pretty(std::io::stdout().lock(), &music::parameters::catalog())?;
            println!();
            Ok(())
        }
        #[cfg(any(feature = "desktop", feature = "flipper"))]
        [flag] if flag == "--list-midi" => {
            let input = midir::MidiInput::new("Holding Pattern port list")?;
            for port in input.ports() {
                println!("Input\t{}", input.port_name(&port)?);
            }
            let output = midir::MidiOutput::new("Holding Pattern port list")?;
            for port in output.ports() {
                println!("Output\t{}", output.port_name(&port)?);
            }
            Ok(())
        }
        [flag] if flag == "--list-parameters" => {
            for parameter in music::Parameter::ALL {
                let id = serde_json::to_value(parameter)?;
                let descriptor = parameter.descriptor();
                println!(
                    "{}\t{}..{}\t{}",
                    id.as_str().unwrap(),
                    descriptor.min,
                    descriptor.max,
                    descriptor.name
                );
            }
            Ok(())
        }
        [flag] if flag == "--help" || flag == "-h" => {
            println!(
                "holding-pattern [--simulate-cv ADDRESS INPUT VOLTS | --simulate-gate ADDRESS INPUT high|low | --simulate-gpio ADDRESS LINE high|low | --list-midi | --list-parameters [--json] | --render FILE SECONDS [SEED] | --render-take TAKE NEW_WAV | --render-project PROJECT NEW_WAV SECONDS [SEED] | --render-chain PROJECT NEW_WAV SECONDS [SEED] | --bench SECONDS [SEED] | --bench-voices SECONDS [SEED] | --record NEW_WAV SECONDS [SEED] | --play SECONDS [SEED] | --play-voices COUNT SECONDS [SEED] | --import-pattern SLOT FILE | --export-pattern SLOT FILE | --import-sound SLOT FILE | --export-sound SLOT FILE | --import-instrument SLOT FILE | --export-instrument SLOT FILE | --render-sample PROJECT CHANNEL SLOT note|phrase|loop dry|wet [MIDI_NOTE] | --import-sample SLOT WAV [--normalize] | --import-project FILE | --export-project FILE]"
            );
            Ok(())
        }
        [flag, path, channel, slot, take, fx, extra @ ..] if flag == "--render-sample" => {
            let take = resample::Take::ALL
                .into_iter()
                .find(|t| t.name().eq_ignore_ascii_case(take))
                .ok_or("expected note, phrase or loop")?;
            let effects = match fx.as_str() {
                "dry" => false,
                "wet" => true,
                _ => return Err("expected dry or wet".into()),
            };
            let note = match extra {
                [] => 60,
                [n] if take == resample::Take::Note => n.parse()?,
                _ => return Err("MIDI note applies only to a note render".into()),
            };
            let voice = channel
                .parse::<usize>()?
                .checked_sub(1)
                .ok_or("channels start at 1")?;
            let project = if path == "-" {
                storage::decode_project(
                    &std::io::read_to_string(std::io::stdin().lock())?.into_bytes(),
                )?
            } else {
                project_bundle::read(path.as_ref())?
            };
            let count = resample::render(
                project.performance.with_macro_controls(
                    &project.macros,
                    project.assignments,
                    voice,
                ),
                voice,
                resample::Settings {
                    take,
                    effects,
                    note,
                },
                slot.parse()?,
                Some(std::path::Path::new(path)).filter(|p| p.is_dir()),
            )?;
            println!("Rendered {count} frames into sample slot {slot}");
            Ok(())
        }
        [flag, slot, path, options @ ..] if flag == "--import-sample" => {
            let normalize = match options {
                [] => false,
                [option] if option == "--normalize" => true,
                _ => return Err("expected --import-sample SLOT WAV [--normalize]".into()),
            };
            let slot: usize = slot.parse()?;
            let destination = sample_import::slot_path(slot)?;
            let frames = sample_import::import(path.as_ref(), &destination, normalize)?;
            println!(
                "Imported {frames} stereo frames at {SAMPLE_RATE} Hz to {}",
                destination.display()
            );
            Ok(())
        }
        [flag, path] if flag == "--import-project" => {
            let path = std::path::Path::new(path);
            let local = storage::data_dir()?;
            if path.is_dir() {
                project_bundle::import(path, &local)?;
            } else {
                storage::commit_project(&local, &storage::read_project(path)?)?;
            }
            println!("Imported project");
            Ok(())
        }
        [flag, path] if flag == "--export-project" => {
            let (project, _) = storage::restore_project(&storage::data_dir()?)?;
            let dest = std::path::Path::new(path);
            if project_bundle::bundle_name(dest) {
                project_bundle::export(&project, &storage::data_dir()?, dest)?;
            } else {
                storage::write_project(dest, &project)?;
            }
            println!("Exported project to {path}");
            Ok(())
        }
        [flag, slot, path] if matches!(flag.as_str(), "--import-pattern" | "--export-pattern") => {
            let slot = storage::pattern_path(slot.parse()?)?;
            let external = std::path::Path::new(path);
            let (source, destination) = if flag == "--import-pattern" {
                (external, slot.as_path())
            } else {
                (slot.as_path(), external)
            };
            let pattern = storage::read_pattern(source)?;
            storage::write_pattern(destination, &pattern, true)?;
            println!("{} saved to {}", pattern.name, destination.display());
            Ok(())
        }
        [flag, slot, path]
            if matches!(flag.as_str(), "--import-instrument" | "--export-instrument") =>
        {
            let slot = storage::instrument_path(slot.parse()?)?;
            let external = std::path::Path::new(path);
            let exporting = flag == "--export-instrument";
            let (source, destination) = if exporting {
                (slot.as_path(), external)
            } else {
                (external, slot.as_path())
            };
            let item = project_bundle::transfer_item(
                source,
                destination,
                "instrument.json",
                storage::read_instrument,
                |item| &mut item.channel.sample_slot,
                exporting,
            )?;
            println!("{} saved to {}", item.name, destination.display());
            Ok(())
        }
        [flag, slot, path] if matches!(flag.as_str(), "--import-sound" | "--export-sound") => {
            let slot = storage::preset_path(slot.parse()?)?;
            let external = std::path::Path::new(path);
            let exporting = flag == "--export-sound";
            let (source, destination) = if exporting {
                (slot.as_path(), external)
            } else {
                (external, slot.as_path())
            };
            let item = project_bundle::transfer_item(
                source,
                destination,
                "sound.json",
                storage::read_preset,
                |item| &mut item.patch.sample_slot,
                exporting,
            )?;
            println!("{} saved to {}", item.name, destination.display());
            Ok(())
        }
        [flag, take, wav] if flag == "--render-take" => {
            performance_take::render(take.as_ref(), wav.as_ref())
        }
        [flag, path, seconds, rest @ ..] if flag == "--render" && rest.len() <= 1 => {
            let seconds = duration(seconds)?;
            let seed = seed(rest.first())?;
            render(
                || std::fs::File::create(path),
                seconds,
                seed,
                Performance::default(),
                None,
                None,
                RenderPlayback::default(),
            )
        }
        [flag, project, path, seconds, rest @ ..]
            if matches!(flag.as_str(), "--render-project" | "--render-chain")
                && rest.len() <= 1 =>
        {
            let source = std::path::Path::new(project);
            let mut project = project_bundle::read(source)?;
            let state =
                project
                    .performance
                    .with_macro_controls(&project.macros, project.assignments, 0);
            let seconds = duration(seconds)?;
            let seed = match rest.first() {
                Some(value) => parse_seed(value)?,
                None => state.seed,
            };
            render(
                || std::fs::File::create_new(path),
                seconds,
                seed,
                state,
                source.is_dir().then_some(source),
                if flag == "--render-chain" {
                    Some(music::scene_chain::ChainPlayer::new(
                        music::scene_chain::ChainPlan::prepare_with_patterns(
                            &project.scene_chain,
                            project.mixer_scenes,
                            &mut project.scene_patterns,
                        )?,
                        seed,
                    ))
                } else {
                    None
                },
                RenderPlayback::from_project(
                    &project,
                    seed,
                    rest.is_empty() && flag == "--render-project",
                ),
            )
        }
        [flag, seconds, rest @ ..] if flag == "--bench" && rest.len() <= 1 => {
            benchmark(
                duration(seconds)?,
                seed(rest.first())?,
                usize::from(music::DEFAULT_CHANNELS),
            );
            Ok(())
        }
        [flag, seconds, rest @ ..] if flag == "--bench-voices" && rest.len() <= 1 => {
            let seconds = duration(seconds)?;
            let seed = seed(rest.first())?;
            for voices in 1..=2 * music::VOICES {
                benchmark(seconds, seed, voices);
            }
            Ok(())
        }
        [flag, count, seconds, rest @ ..] if flag == "--play-voices" && rest.len() <= 1 => {
            let count = count.parse()?;
            if !(1..=2 * music::VOICES).contains(&count) {
                return Err("voice count must be 1–16".into());
            }
            audio_mode(Some(duration(seconds)?), seed(rest.first())?, count)
        }
        #[cfg(any(feature = "desktop", feature = "flipper"))]
        [flag, path, seconds, rest @ ..] if flag == "--record" && rest.len() <= 1 => {
            use std::sync::Arc;
            let time = duration(seconds)?;
            let seed = seed(rest.first())?;
            let capture = Arc::new(recording::Capture::default());
            let state = Performance {
                seed,
                ..Performance::default()
            };
            let parameters = Arc::new(audio::Parameters::new(state));
            let mut take = recording::Take::start(path.into(), capture.clone())?;
            let (_stream, stats) =
                audio::start(seed, parameters, capture, audio::OutputBuffer::load()?)?;
            std::thread::sleep(std::time::Duration::from_secs(time.into()));
            take.finish()?;
            println!("{}", stats.summary());
            Ok(())
        }
        [flag, seconds, rest @ ..] if flag == "--play" && rest.len() <= 1 => audio_mode(
            Some(duration(seconds)?),
            seed(rest.first())?,
            usize::from(music::DEFAULT_CHANNELS),
        ),
        _ => Err("invalid arguments. See --help".into()),
    }
}

fn main() -> std::process::ExitCode {
    if let Err(error) = run() {
        eprintln!("Holding Pattern: {error}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
