//! Prepare reusable WAV assets on the calling thread.
use crate::{Result, storage};
use engine::SAMPLE_RATE;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::{f64::consts::PI, io, path::Path};

// The slowest 128-step quarter-note phrase lasts 153.6 seconds at 50 BPM.
const MAX_ASSET_SECONDS: u32 = 154;
const MAX_SECONDS: u32 = 60;

pub fn slot_path(slot: usize) -> io::Result<std::path::PathBuf> {
    if !(1..=storage::USER_SLOTS).contains(&slot) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "sample slot must be 1–16",
        ));
    }
    Ok(storage::data_dir()?
        .join("samples")
        .join(format!("sample-{slot:02}.wav")))
}

pub fn factory_sample(slot: usize) -> Option<engine::factory_samples::FactorySample> {
    let index = slot.checked_sub(storage::USER_SLOTS + 1)?;
    engine::factory_samples::FactorySample::ALL
        .get(index)
        .copied()
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub fn slot_label(slot: usize) -> String {
    factory_sample(slot).map_or_else(|| format!("Slot {slot:02}"), |sample| sample.name().into())
}

pub fn read_slot(slot: usize) -> Result<Vec<[f32; 2]>> {
    if let Some(sample) = factory_sample(slot) {
        return Ok(sample.frames());
    }
    read_asset(&slot_path(slot)?)
}

pub fn read_asset(path: &Path) -> Result<Vec<[f32; 2]>> {
    let file = std::fs::File::open(path)?;
    let mut reader = WavReader::new(io::BufReader::new(file))?;
    if reader.spec() != asset_spec()
        || !(1..=MAX_ASSET_SECONDS * SAMPLE_RATE).contains(&reader.duration())
    {
        return Err("invalid sample asset".into());
    }
    let mut frames = Vec::with_capacity(reader.duration() as usize);
    let mut samples = reader.samples::<f32>();
    while let Some(left) = samples.next() {
        let frame = [left?, samples.next().ok_or("missing right channel")??];
        if !frame.iter().all(|x| x.is_finite()) {
            return Err("invalid sample asset".into());
        }
        frames.push(frame.map(|sample| sample.clamp(-1.0, 1.0)));
    }
    Ok(frames)
}

pub fn prepare(bank: &engine::SampleBank, state: &music::Performance) -> Result {
    prepare_from(bank, state, None)
}

pub fn prepare_from(
    bank: &engine::SampleBank,
    state: &music::Performance,
    bundle: Option<&Path>,
) -> Result {
    let active = state.channels[..state.active_channels()]
        .iter()
        .filter(|c| c.midi_channel == 0)
        .map(|c| c.sample_slot);
    let routed = state
        .routed_blend
        .iter()
        .flat_map(|b| b.start.sample_slots().chain(b.target.sample_slots()));
    prepare_slots(bank, active.chain(routed), bundle)
}

pub fn prepare_slots(
    bank: &engine::SampleBank,
    slots: impl Iterator<Item = u8>,
    bundle: Option<&Path>,
) -> Result {
    let mut error = None;
    for slot in slots {
        if slot != 0 && bank.clip(slot).is_none() {
            let clip = match bundle {
                Some(dir) if usize::from(slot) <= storage::USER_SLOTS => {
                    read_asset(&crate::project_bundle::asset(dir, slot))
                }
                _ => read_slot(usize::from(slot)),
            };
            match clip {
                Ok(frames) => bank.insert(slot, frames),
                Err(e) => {
                    error.get_or_insert_with(|| format!("Slot {slot:02}: {e}"));
                }
            }
        }
    }
    error.map_or(Ok(()), |e| Err(e.into()))
}

pub(super) fn asset_spec() -> WavSpec {
    WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    }
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub fn local_wavs() -> io::Result<Vec<std::path::PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![storage::data_dir()?.join("recordings")];
    if let Some(home) = std::env::var_os("HOME") {
        folders.push(std::path::PathBuf::from(home).join("Files"));
    }
    for folder in folders {
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("wav"))
                && entry.file_type()?.is_file()
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

pub fn import(source: &Path, destination: &Path, normalize: bool) -> Result<usize> {
    write_import(source, destination, normalize, true)
}

pub fn write_import(
    source: &Path,
    destination: &Path,
    normalize: bool,
    replace: bool,
) -> Result<usize> {
    import_reader(WavReader::open(source)?, destination, normalize, replace)
}

pub(super) fn import_reader<R: io::Read>(
    mut reader: WavReader<R>,
    destination: &Path,
    normalize: bool,
    replace: bool,
) -> Result<usize> {
    let spec = reader.spec();
    if !(1..=2).contains(&spec.channels)
        || !(8000..=192000).contains(&spec.sample_rate)
        || !(1..=MAX_SECONDS * spec.sample_rate).contains(&reader.duration())
    {
        return Err("expected a nonempty mono or stereo WAV at 8–192 kHz, up to 60 seconds".into());
    }
    let mut frames = Vec::with_capacity(reader.duration() as usize);
    let mut left = 0.0;
    let mut push = |index: usize, sample: f32| -> Result {
        if !sample.is_finite() {
            return Err("non-finite WAV sample".into());
        }
        if spec.channels == 1 {
            frames.push([sample; 2]);
        } else if index.is_multiple_of(2) {
            left = sample;
        } else {
            frames.push([left, sample]);
        }
        Ok(())
    };
    match spec.sample_format {
        SampleFormat::Float => {
            for (i, sample) in reader.samples::<f32>().enumerate() {
                push(i, sample?)?;
            }
        }
        SampleFormat::Int => {
            let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
            for (i, sample) in reader.samples::<i32>().enumerate() {
                push(i, sample? as f32 / scale)?;
            }
        }
    }
    let frames = convert(frames, spec.sample_rate);
    let peak = if normalize {
        frames
            .iter()
            .flatten()
            .fold(0.0_f64, |p, x| p.max(f64::from(*x).abs()))
    } else {
        1.0
    };
    if !peak.is_finite() || frames.iter().flatten().any(|x| !x.is_finite()) {
        return Err("WAV exceeds supported floating-point range".into());
    }
    storage::publish_file(destination, replace, |file| {
        let mut writer =
            WavWriter::new(io::BufWriter::new(file), asset_spec()).map_err(io::Error::other)?;
        for &sample in frames.iter().flatten() {
            let value = if peak > 0.0 {
                f64::from(sample) / peak
            } else {
                0.0
            };
            writer
                .write_sample(value as f32)
                .map_err(io::Error::other)?;
        }
        writer.finalize().map_err(io::Error::other)
    })?;
    Ok(frames.len())
}

// A Hann-windowed sinc with 16 zero crossings on each side. Widen the
// kernel when decimating so its cutoff tracks the output Nyquist limit.
fn convert(input: Vec<[f32; 2]>, rate: u32) -> Vec<[f32; 2]> {
    if rate == SAMPLE_RATE {
        return input;
    }
    let ratio = f64::from(rate) / f64::from(SAMPLE_RATE);
    let cutoff = 1.0 / ratio.max(1.0);
    let radius = (16.0 / cutoff).ceil() as isize;
    let phases = 512;
    let filters: Vec<Vec<f64>> = (0..phases)
        .map(|p| {
            let phase = f64::from(p) / f64::from(phases);
            let mut weights: Vec<_> = (1 - radius..=radius)
                .map(|tap| {
                    let d = (tap as f64 - phase) * cutoff;
                    let sinc = if d == 0.0 {
                        1.0
                    } else {
                        (PI * d).sin() / (PI * d)
                    };
                    sinc * (0.5 + 0.5 * (PI * d / 16.0).cos())
                })
                .collect();
            let sum = weights.iter().sum::<f64>();
            weights.iter_mut().for_each(|w| *w /= sum);
            weights
        })
        .collect();
    let count = ((input.len() as f64 / ratio).round() as usize).max(1);
    (0..count)
        .map(|i| {
            let position = i as u64 * u64::from(rate);
            let center = (position / u64::from(SAMPLE_RATE)) as isize;
            let phase = ((position % u64::from(SAMPLE_RATE)) * phases as u64
                / u64::from(SAMPLE_RATE)) as usize;
            let mut frame = [0.0_f64; 2];
            for (j, weight) in filters[phase].iter().enumerate() {
                let pos =
                    (center + 1 - radius + j as isize).clamp(0, input.len() as isize - 1) as usize;
                for (sum, sample) in frame.iter_mut().zip(input[pos]) {
                    *sum += weight * f64::from(sample);
                }
            }
            frame.map(|s| s as f32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mono_import_normalizes_after_conversion_and_bad_input_preserves_slot() {
        let base = std::env::temp_dir().join(format!("pg-sample-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let source = base.join("input.wav");
        let output = base.join("output.wav");
        let spec = WavSpec {
            channels: 1,
            sample_rate: 24_000,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut writer = WavWriter::create(&source, spec).unwrap();
        for _ in 0..120 {
            writer.write_sample(-4096_i16).unwrap();
        }
        writer.finalize().unwrap();
        assert_eq!(import(&source, &output, true).unwrap(), 240);
        let mut reader = WavReader::open(&output).unwrap();
        assert_eq!(reader.spec(), asset_spec());
        assert!(reader.samples::<f32>().all(|s| s.unwrap() == -1.0));
        let original = std::fs::read(&output).unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&source)
            .unwrap()
            .set_len(72)
            .unwrap();
        assert!(import(&source, &output, true).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), original);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn convert_preserves_dc_stereo_and_rejects_aliases() {
        let converted = convert(vec![[0.375, -0.125]; 441], 44100);
        assert_eq!(converted, vec![[0.375, -0.125]; 480]);
        let high: Vec<_> = (0..960)
            .map(|n| [((n as f64 * PI * 0.75).sin()) as f32; 2])
            .collect();
        let low = convert(high, 96000);
        assert!(low[32..448].iter().flatten().all(|x| x.abs() < 0.001));
    }
}
