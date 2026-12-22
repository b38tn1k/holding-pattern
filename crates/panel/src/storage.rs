//! Application data and portable sound files. Call from the UI or CLI thread.
use music::{Parameter, preset::SoundPreset, project::Project};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const USER_SLOTS: usize = music::parameters::USER_SAMPLE_SLOTS;
pub fn data_dir() -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or_else(|| io::Error::other("missing data directory"))?;
    Ok(base.join("pulse-garden"))
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub fn library_project_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join("projects").join(format!("project-{slot:02}.json"))
}

pub fn preset_path(slot: usize) -> io::Result<PathBuf> {
    if !(1..=USER_SLOTS).contains(&slot) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "sound slot must be 1–16",
        ));
    }
    Ok(data_dir()?
        .join("presets")
        .join(format!("sound-{slot:02}.json")))
}

pub fn pattern_path(slot: usize) -> io::Result<PathBuf> {
    if !(1..=USER_SLOTS).contains(&slot) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "pattern slot must be 1–16",
        ));
    }
    Ok(data_dir()?
        .join("patterns")
        .join(format!("pattern-{slot:02}.json")))
}

pub fn instrument_path(slot: usize) -> io::Result<PathBuf> {
    if !(1..=USER_SLOTS).contains(&slot) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "instrument slot must be 1–16",
        ));
    }
    Ok(data_dir()?
        .join("instruments")
        .join(format!("instrument-{slot:02}.json")))
}

pub fn read_instrument(path: &Path) -> io::Result<music::instrument::Instrument> {
    let instrument: music::instrument::Instrument = serde_json::from_slice(&fs::read(path)?)?;
    instrument.validate()?;
    Ok(instrument)
}

pub fn write_instrument(
    path: &Path,
    instrument: &music::instrument::Instrument,
    replace: bool,
) -> io::Result<()> {
    instrument.validate()?;
    publish_json(path, instrument, replace)
}

pub fn read_pattern(path: &Path) -> io::Result<music::pattern::NamedPattern> {
    parse_pattern(&fs::read(path)?)
}

pub fn parse_pattern(data: &[u8]) -> io::Result<music::pattern::NamedPattern> {
    let pattern: music::pattern::NamedPattern = serde_json::from_slice(data)?;
    pattern.validate()?;
    Ok(pattern)
}

pub fn write_pattern(
    path: &Path,
    pattern: &music::pattern::NamedPattern,
    replace: bool,
) -> io::Result<()> {
    pattern.validate()?;
    publish_json(path, pattern, replace)
}

pub fn read_preset(path: &Path) -> io::Result<SoundPreset> {
    let preset: SoundPreset = serde_json::from_slice(&fs::read(path)?)?;
    if !preset.valid() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid sound preset",
        ));
    }
    Ok(preset)
}

pub fn write_json(path: &Path, value: &impl serde::Serialize) -> io::Result<()> {
    publish_json(path, value, true)
}

pub(crate) fn publish_json(
    path: &Path,
    value: &impl serde::Serialize,
    replace: bool,
) -> io::Result<()> {
    publish_file(path, replace, |file| {
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        Ok(())
    })
}

pub fn publish_file(
    path: &Path,
    replace: bool,
    write: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let (tmp, mut file) = loop {
        let tmp = dir.join(format!(
            ".pulse-{}-{}.tmp",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::File::create_new(&tmp) {
            Ok(file) => break (tmp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        write(&mut file)?;
        file.sync_all()?;
        if replace {
            fs::rename(&tmp, path)?;
        } else {
            // Atomic create-if-absent, even when two panels target the same slot.
            fs::hard_link(&tmp, path)?;
            fs::remove_file(&tmp)?;
        }
        fs::File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn read_project(path: &Path) -> io::Result<Project> {
    decode_project(&fs::read(path)?)
}

pub fn decode_project(bytes: &[u8]) -> io::Result<Project> {
    let mut document: serde_json::Value = serde_json::from_slice(bytes).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid project JSON: {error}"),
        )
    })?;
    let version = document
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "missing or invalid project version",
            )
        })?;
    let current = music::project::PROJECT_VERSION;
    if !(1..=u64::from(current)).contains(&version) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Use v1–{current} project (got v{version})"),
        ));
    }
    if version == 1 {
        let indices: [usize; 2] = serde_json::from_value(document["assignments"].take())?;
        let [Some(a), Some(b)] = indices.map(|i| Parameter::MACRO_TARGETS.get(i)) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid legacy macro assignment",
            ));
        };
        document["assignments"] = serde_json::to_value([a, b])?;
        document["version"] = 2.into();
    }
    if document["version"].as_u64() == Some(2) {
        migrate_four_channels(&mut document)?;
    }
    if document["version"].as_u64() == Some(3) {
        let performance = document
            .get_mut("performance")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "missing project performance")
            })?;
        let mut patterns = vec![serde_json::Value::Null; music::VOICES];
        patterns[2] = performance.remove("bass").unwrap_or_default();
        performance.insert("patterns".into(), patterns.into());
        document["version"] = 4.into();
    }
    if document["version"].as_u64() == Some(4) {
        let data = document
            .get_mut("performance")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "missing project performance")
            })?;
        let mut lanes = vec![serde_json::json!({}); music::VOICES];
        for key in ["accents", "chance", "ratchets", "locks"] {
            if let Some(value) = data.remove(&format!("bass_{key}")) {
                lanes[2][key] = value;
            }
        }
        data.insert("expression".into(), lanes.into());
        document["version"] = 5.into();
    }
    if document["version"].as_u64() == Some(5) {
        let data = document
            .get_mut("performance")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "missing project performance")
            })?;
        if let Some(source) = data.remove("bass_source") {
            let bass = data
                .get_mut("channels")
                .and_then(|v| v.get_mut(2))
                .and_then(|v| v.as_object_mut())
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "missing bass channel")
                })?;
            bass.insert("pattern_source".into(), source);
        }
        document["version"] = 6.into();
    }
    if document["version"].as_u64() == Some(6) {
        if let Some(banks) = document["macros"].as_array()
            && banks
                .iter()
                .filter(|m| !m.is_null())
                .any(|m| m["bindings"].as_array().is_none_or(|b| b.len() != 4))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid legacy macro bank",
            ));
        }
        document["version"] = music::project::PROJECT_VERSION.into();
    }
    let mut project: Project = serde_json::from_value(document)?;
    project.validate()?;
    if let (Some(blend), Some(phrases)) = (
        &mut project.performance.routed_blend,
        &mut project.routed_phrases,
    ) {
        blend.start.schedule_with_phrases(&mut phrases.start);
        blend.target.schedule_with_phrases(&mut phrases.target);
    }
    Ok(project)
}

pub const SAVED: &str = "project.json";
pub const AUTOSAVE: &str = "autosave.json";

// Legacy projects have exactly four entries in each channel array. Keep all
// original values, including hidden pattern steps and independently stored scenes.
fn migrate_four_channels(document: &mut serde_json::Value) -> io::Result<()> {
    use serde_json::{Value, json};
    fn extend(owner: &mut Value, key: &str, defaults: &Value) -> io::Result<()> {
        if let Some(value) = owner.get_mut(key) {
            let old = value
                .as_array_mut()
                .filter(|v| v.len() == usize::from(music::DEFAULT_CHANNELS))
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("invalid legacy {key} array"),
                    )
                })?;
            old.extend_from_slice(
                &defaults.as_array().expect("serialized channel array")[old.len()..],
            );
        }
        Ok(())
    }
    let performance = music::Performance::default();
    let defaults = serde_json::to_value(performance)?;
    let data = document
        .get_mut("performance")
        .filter(|v| v.is_object())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing legacy performance"))?;
    for field in ["channels", "lengths", "offsets", "routes"] {
        extend(data, field, &defaults[field])?;
    }
    data["channel_count"] = json!(music::DEFAULT_CHANNELS);
    extend(
        document,
        "channel_names",
        &serde_json::to_value(music::project::default_channel_names())?,
    )?;
    let scene_defaults = serde_json::to_value(music::scene::MixerScene::capture(&performance))?;
    if let Some(scenes) = document
        .get_mut("mixer_scenes")
        .and_then(Value::as_array_mut)
    {
        for scene in scenes.iter_mut().filter(|s| !s.is_null()) {
            for key in [
                "drive",
                "filters",
                "gains",
                "delay_sends",
                "reverb_sends",
                "pans",
                "mutes",
                "solos",
            ] {
                extend(scene, key, &scene_defaults[key])?;
            }
        }
    }
    document["version"] = json!(3);
    Ok(())
}

pub fn restore_project(dir: &Path) -> io::Result<(Project, &'static str)> {
    let failed = match read_project(&dir.join(AUTOSAVE)) {
        Ok(project) => return Ok((project, "Recovered autosave")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            eprintln!("Reading autosave: {error}");
            Some(error)
        }
    };
    let status = if failed.is_some() {
        "Autosave failed · loaded save"
    } else {
        "Loaded project"
    };
    read_project(&dir.join(SAVED))
        .map(|p| (p, status))
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                failed.unwrap_or(e)
            } else {
                e
            }
        })
}

pub fn write_project(path: &Path, project: &Project) -> io::Result<()> {
    project.validate()?;
    write_json(path, project)
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub fn write_project_copy(path: &Path, project: &Project, replace: bool) -> io::Result<()> {
    project.validate()?;
    publish_json(path, project, replace)
}

fn lock_project_dir(dir: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(dir)?;
    let directory = fs::File::open(dir)?;
    directory.lock()?;
    Ok(directory)
}

#[cfg(any(feature = "desktop", feature = "flipper"))]
pub fn autosave_project(dir: &Path, project: &Project) -> io::Result<()> {
    let _directory = lock_project_dir(dir)?;
    write_project(&dir.join(AUTOSAVE), project)
}

pub fn commit_project(dir: &Path, project: &Project) -> io::Result<()> {
    let directory = lock_project_dir(dir)?;
    let draft = dir.join(AUTOSAVE);
    write_project(&draft, project)?;
    // A crash before promotion leaves a complete, recoverable draft.
    std::fs::rename(draft, dir.join(SAVED))?;
    directory.sync_all()
}
