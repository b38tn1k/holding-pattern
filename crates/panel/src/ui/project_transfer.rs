//! Panel imports and exports through the user’s Files folder.
use super::project_browser;
use crate::{Result, project_bundle, storage};
use music::project::Project;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn files_dir() -> io::Result<PathBuf> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Files"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Home folder unavailable"))
}

pub fn local_bundles(manifest: &str) -> io::Result<Vec<PathBuf>> {
    let mut bundles = Vec::new();
    let entries = match fs::read_dir(files_dir()?) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(bundles),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if project_bundle::bundle_name(&path)
            && entry.file_type()?.is_dir()
            && path.join(manifest).is_file()
        {
            bundles.push(path);
        }
    }
    bundles.sort();
    Ok(bundles)
}

pub fn export_to_files(project: &Project) -> Result<String> {
    export_named(&project.name, "pgbundle", |dest| {
        project_bundle::export(project, &storage::data_dir()?, dest)
    })
}

fn export_named(
    name: &str,
    extension: &str,
    write: impl FnOnce(&Path) -> Result,
) -> Result<String> {
    let name: String = name
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '-' || ch == ' ' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim();
    let name = if name.is_empty() { "Project" } else { name };
    let files = files_dir()?;
    for number in 1u64.. {
        let stem = if number == 1 {
            name.to_owned()
        } else {
            format!("{name}-{number}")
        };
        let dest = files.join(format!("{stem}.{extension}"));
        if !dest.try_exists()? {
            write(&dest)?;
            return Ok(format!("Exported {stem}"));
        }
    }
    unreachable!()
}

pub fn import_to_library(bundle: &Path) -> Result<String> {
    let local = storage::data_dir()?;
    let mut project = None;
    for slot in 1..=project_browser::SLOTS {
        let dest = storage::library_project_path(&local, slot);
        if !dest.try_exists()? {
            if project.is_none() {
                project = Some(project_bundle::prepare_import(bundle, &local)?);
            }
            match storage::write_project_copy(&dest, project.as_ref().unwrap(), false) {
                Ok(()) => return Ok(format!("My projects · slot {slot:02}")),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }
    Err("Project library full".into())
}

pub fn export_sound(slot: usize) -> Result<String> {
    let source = storage::preset_path(slot)?;
    let preset = storage::read_preset(&source).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            io::Error::new(e.kind(), "Empty sound slot")
        } else {
            e
        }
    })?;
    export_named(&preset.name, "pgbundle", |dest| {
        project_bundle::export_item(&preset, preset.patch.sample_slot, dest, "sound.json")
    })
}

pub fn import_sound(bundle: &Path) -> Result<String> {
    let mut prepared = None;
    for slot in 1..=storage::USER_SLOTS {
        let dest = storage::preset_path(slot)?;
        if dest.try_exists()? {
            continue;
        }
        if prepared.is_none() {
            prepared = Some(project_bundle::read_portable_item(
                bundle,
                "sound.json",
                storage::read_preset,
                |p| &mut p.patch.sample_slot,
            )?);
        }
        match storage::publish_json(&dest, prepared.as_ref().unwrap(), false) {
            Ok(()) => return Ok(format!("Sound presets · slot {slot:02}")),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err("Sound library full".into())
}

pub fn finished_recordings(extension: &str) -> io::Result<Vec<PathBuf>> {
    let mut takes = Vec::new();
    let entries = match fs::read_dir(crate::recording::recordings_dir()?) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(takes),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == extension) && entry.file_type()?.is_file() {
            takes.push(path);
        }
    }
    takes.sort_by(|a, b| b.cmp(a));
    Ok(takes)
}

pub fn export_take(source: &Path) -> Result<String> {
    let name = source
        .file_stem()
        .ok_or("Missing take name")?
        .to_string_lossy();
    export_named(&name, "wav", |dest| {
        // Isolate Plaits' process-wide noise generator from the playing ensemble.
        let result = std::process::Command::new(std::env::current_exe()?)
            .arg("--render-take")
            .arg(source)
            .arg(dest)
            .output()?;
        crate::resample::check_render_output(&result)
    })
}

pub fn export_master(source: &Path) -> Result<String> {
    let name = source
        .file_stem()
        .ok_or("Missing master name")?
        .to_string_lossy();
    export_named(&name, "wav", |dest| {
        storage::publish_file(dest, false, |file| {
            io::copy(&mut fs::File::open(source)?, file)?;
            Ok(())
        })?;
        Ok(())
    })
}
