//! Portable project, instrument and preset directories carry their referenced user WAVs.
use crate::{Result, sample_import, storage};
use music::project::Project;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

pub(crate) fn slots(project: &Project) -> BTreeSet<u8> {
    project
        .performance
        .channels
        .iter()
        .map(|c| c.sample_slot)
        .chain(project.phrase_references.values().map(|r| r.sample_slot))
        .filter(|&n| (1..=storage::USER_SLOTS as u8).contains(&n))
        .collect()
}

pub fn asset(root: &Path, slot: u8) -> PathBuf {
    root.join("samples").join(format!("sample-{slot:02}.wav"))
}

pub fn read(path: &Path) -> io::Result<Project> {
    if path.is_dir() {
        storage::read_project(&path.join("project.json"))
    } else {
        storage::read_project(path)
    }
}

fn copy(source: &Path, dest: &Path) -> io::Result<()> {
    storage::publish_file(dest, false, |file| {
        io::copy(&mut File::open(source)?, file)?;
        Ok(())
    })
}

pub fn export(project: &Project, local: &Path, destination: &Path) -> Result {
    export_assets(local, destination, slots(project), |stage| {
        storage::write_project(&stage.join("project.json"), project)
    })
}

fn export_assets(
    local: &Path,
    destination: &Path,
    referenced: BTreeSet<u8>,
    write: impl FnOnce(&Path) -> io::Result<()>,
) -> Result {
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let stage = (0u64..)
        .find_map(|i| {
            let p = parent.join(format!(".pg-bundle-{}-{i}", std::process::id()));
            match fs::create_dir(&p) {
                Ok(()) => Some(Ok(p)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e)),
            }
        })
        .unwrap()?;
    let result = (|| -> Result {
        for n in referenced {
            let dest = asset(&stage, n);
            copy(&asset(local, n), &dest)?;
            sample_import::read_asset(&dest)?;
        }
        write(&stage)?;
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            &stage,
            rustix::fs::CWD,
            destination,
            rustix::fs::RenameFlags::NOREPLACE,
        )?;
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

fn identical(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = ([0; 16384], [0; 16384]);
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..n])?;
        if left[..n] != right[..n] {
            return Ok(false);
        }
    }
}

pub fn import(bundle: &Path, local: &Path) -> Result {
    let project = prepare_import(bundle, local)?;
    storage::commit_project(local, &project)?;
    Ok(())
}

pub(crate) fn prepare_import(bundle: &Path, local: &Path) -> Result<Project> {
    let mut project = read(bundle)?;
    let mapping = install_assets(bundle, local, slots(&project))?;
    for slot in project
        .performance
        .channels
        .iter_mut()
        .map(|ch| &mut ch.sample_slot)
        .chain(
            project
                .phrase_references
                .values_mut()
                .map(|r| &mut r.sample_slot),
        )
    {
        if let Some(&mapped) = mapping.get(slot) {
            *slot = mapped;
        }
    }
    Ok(project)
}

fn install_assets(
    bundle: &Path,
    local: &Path,
    referenced: BTreeSet<u8>,
) -> Result<BTreeMap<u8, u8>> {
    if referenced.is_empty() {
        return Ok(BTreeMap::new());
    }
    let samples = local.join("samples");
    fs::create_dir_all(&samples)?;
    let guard = File::open(&samples)?;
    guard.lock()?;
    let mut available = BTreeSet::new();
    let mut occupied = BTreeMap::new();
    for n in 1..=storage::USER_SLOTS as u8 {
        let dest = asset(local, n);
        if dest.try_exists()? {
            occupied.insert(n, dest);
        } else {
            available.insert(n);
        }
    }
    let mut mapping = BTreeMap::new();
    let mut copies = Vec::new();
    for &n in &referenced {
        let source = asset(bundle, n);
        sample_import::read_asset(&source)?;
        let mut found = None;
        for (&other, path) in &occupied {
            if identical(path, &source)? {
                found = Some(other);
                break;
            }
        }
        let target = if let Some(matched) = found {
            matched
        } else {
            let free = if available.contains(&n) {
                n
            } else {
                available
                    .difference(&referenced)
                    .next()
                    .or(available.first())
                    .copied()
                    .ok_or("Sample library full")?
            };
            available.remove(&free);
            copies.push((source.clone(), asset(local, free)));
            occupied.insert(free, source);
            free
        };
        mapping.insert(n, target);
    }
    for (source, dest) in copies {
        copy(&source, &dest)?;
    }
    Ok(mapping)
}

pub fn bundle_name(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "pgbundle")
}

pub fn transfer_item<T: serde::Serialize>(
    source: &Path,
    dest: &Path,
    filename: &str,
    read: impl FnOnce(&Path) -> io::Result<T>,
    sample: impl FnOnce(&mut T) -> &mut u8,
    exporting: bool,
) -> Result<T> {
    let bundled_input = !exporting && source.is_dir();
    let mut item = if bundled_input {
        read(&source.join(filename))?
    } else {
        read(source)?
    };
    let slot = sample(&mut item);
    let referenced = if (1..=storage::USER_SLOTS as u8).contains(slot) {
        BTreeSet::from([*slot])
    } else {
        BTreeSet::new()
    };
    if bundled_input {
        let mapping = install_assets(source, &storage::data_dir()?, referenced)?;
        if let Some(mapped) = mapping.get(slot) {
            *slot = *mapped;
        }
    } else if exporting && bundle_name(dest) {
        export_assets(&storage::data_dir()?, dest, referenced, |stage| {
            storage::write_json(&stage.join(filename), &item)
        })?;
        return Ok(item);
    }
    storage::write_json(dest, &item)?;
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampled_project_remaps_inactive_and_shared_slots_without_overwriting() {
        let root = std::env::temp_dir().join(format!("pg-transfer-{}", std::process::id()));
        let sender = root.join("sender");
        let receiver = root.join("receiver");
        let bundle = root.join("ensemble.pgbundle");
        for (dir, level) in [(&sender, 0.25), (&receiver, 0.5)] {
            fs::create_dir_all(dir.join("samples")).unwrap();
            let mut w =
                hound::WavWriter::create(asset(dir, 1), sample_import::asset_spec()).unwrap();
            for _ in 0..2 {
                w.write_sample::<f32>(level).unwrap();
            }
            w.finalize().unwrap();
        }
        let mut project =
            storage::decode_project(include_bytes!("../../../factory/blank.json")).unwrap();
        project.performance.channels[0].sample_slot = 1;
        project.performance.channels[7].sample_slot = 1;
        project.phrase_references.insert(
            1,
            music::project::InstrumentState::capture(&project.performance, 0),
        );
        // This source is reachable only through Revert.
        fs::copy(asset(&sender, 1), asset(&sender, 3)).unwrap();
        project.performance.channels[1].sample_slot = 3;
        project.phrase_references.insert(
            2,
            music::project::InstrumentState::capture(&project.performance, 1),
        );
        project.performance.channels[1].sample_slot = 0;
        export(&project, &sender, &bundle).unwrap();
        assert!(asset(&bundle, 3).exists());
        assert!(export(&project, &sender, &bundle).is_err());
        import(&bundle, &receiver).unwrap();
        import(&bundle, &receiver).unwrap();
        let recalled = storage::read_project(&receiver.join(storage::SAVED)).unwrap();
        assert_eq!(recalled.performance.channels[0].sample_slot, 2);
        assert_eq!(recalled.performance.channels[7].sample_slot, 2);
        assert_eq!(recalled.phrase_references[&1].sample_slot, 2);
        assert_eq!(recalled.phrase_references[&2].sample_slot, 2);
        assert_eq!(
            sample_import::read_asset(&asset(&receiver, 1)).unwrap(),
            [[0.5; 2]]
        );
        assert!(identical(&asset(&receiver, 2), &asset(&sender, 1)).unwrap());
        assert!(!asset(&receiver, 3).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
