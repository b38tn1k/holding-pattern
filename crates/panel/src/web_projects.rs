//! Transfer a saved ensemble, including its user WAVs, as a portable tar file.
use super::Server;
use crate::{project_bundle, storage};
use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use futures_util::{StreamExt, stream};
use std::{
    fs::File,
    io::{self, Seek},
    path::{Path as FsPath, PathBuf},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

type Error = (StatusCode, String);
fn internal(e: impl ToString) -> Error {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}
fn invalid(e: impl ToString) -> Error {
    (StatusCode::UNPROCESSABLE_ENTITY, e.to_string())
}
fn path(dir: &FsPath, n: usize) -> Result<PathBuf, Error> {
    match n {
        0 => Ok(dir.join(storage::SAVED)),
        1..=16 => Ok(storage::library_project_path(dir, n)),
        _ => Err((StatusCode::NOT_FOUND, "Unknown project slot".into())),
    }
}

pub(super) async fn download(Path(slot): Path<usize>) -> Result<impl IntoResponse, Error> {
    let file = tokio::task::spawn_blocking(move || {
        let dir = storage::data_dir().map_err(internal)?;
        let source = path(&dir, slot)?;
        let project = storage::read_project(&source).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                (
                    StatusCode::NOT_FOUND,
                    "No saved project in this slot".into(),
                )
            } else {
                invalid(e)
            }
        })?;
        let mut archive = tar::Builder::new(tempfile::tempfile().map_err(internal)?);
        let mut json = serde_json::to_vec(&project).map_err(internal)?;
        json.push(b'\n');
        let mut hdr = tar::Header::new_ustar();
        hdr.set_size(json.len() as u64);
        hdr.set_mode(0o644);
        archive
            .append_data(&mut hdr, "project.json", &json[..])
            .map_err(internal)?;
        for n in project_bundle::slots(&project) {
            archive
                .append_path_with_name(
                    project_bundle::asset(&dir, n),
                    format!("samples/sample-{n:02}.wav"),
                )
                .map_err(internal)?;
        }
        let mut file = archive.into_inner().map_err(internal)?;
        file.rewind().map_err(internal)?;
        Ok::<_, Error>(tokio::fs::File::from_std(file))
    })
    .await
    .map_err(internal)??;
    let chunks = stream::try_unfold(file, |mut file| async move {
        let mut buf = vec![0; 65536];
        let n = file.read(&mut buf).await?;
        buf.truncate(n);
        Ok::<_, io::Error>((n != 0).then(|| (Bytes::from(buf), file)))
    });
    Ok((
        [
            (header::CONTENT_TYPE, "application/x-tar"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=holding-pattern.pgbundle.tar",
            ),
        ],
        Body::from_stream(chunks),
    ))
}

// A native resampled asset may span 154 seconds at 48 kHz, stereo float32.
const MAX_ASSET: u64 = 154 * 48000 * 8 + 4096;
const MAX_PROJECT: u64 = 8 * 1024 * 1024;
fn unpack(file: File, dir: &FsPath) -> Result<(), Error> {
    std::fs::create_dir(dir.join("samples")).map_err(internal)?;
    for entry in tar::Archive::new(file)
        .entries()
        .map_err(invalid)?
        .raw(true)
    {
        let mut entry = entry.map_err(invalid)?;
        let name = entry.path().map_err(invalid)?;
        let name = name.strip_prefix(".").unwrap_or(&name);
        if entry.header().entry_type().is_dir()
            && entry.size() == 0
            && (name.as_os_str().is_empty() || name == FsPath::new("samples"))
        {
            continue;
        }
        let limit = if name == FsPath::new("project.json") {
            MAX_PROJECT
        } else if (1..=storage::USER_SLOTS)
            .any(|n| name == FsPath::new(&format!("samples/sample-{n:02}.wav")))
        {
            MAX_ASSET
        } else {
            return Err(invalid("Unexpected bundle entry"));
        };
        if !entry.header().entry_type().is_file() || entry.size() > limit {
            return Err(invalid("Invalid bundle entry type or size"));
        }
        let mut out = File::create_new(dir.join(name)).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                invalid("Duplicate bundle entry")
            } else {
                internal(e)
            }
        })?;
        let expected = entry.size();
        if io::copy(&mut entry, &mut out).map_err(invalid)? != expected {
            return Err(invalid("Incomplete bundle entry"));
        }
    }
    Ok(())
}

pub(super) async fn upload(
    State(server): State<Server>,
    Path(slot): Path<usize>,
    body: Body,
) -> Result<Json<String>, Error> {
    if slot == 0 {
        return Err(invalid("Choose a library slot for the imported project"));
    }
    let local = storage::data_dir().map_err(internal)?;
    let dest = path(&local, slot)?;
    let occupied = || {
        (
            StatusCode::CONFLICT,
            "Project slot already occupied".to_owned(),
        )
    };
    let permit = server
        .sample_upload
        .try_acquire_owned()
        .map_err(|_| (StatusCode::CONFLICT, "Another import is running".into()))?;
    if dest.try_exists().map_err(internal)? {
        return Err(occupied());
    }
    let mut file = tokio::fs::File::from_std(tempfile::tempfile().map_err(internal)?);
    let mut stream = body.into_data_stream();
    let mut size = 0;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(invalid)?;
        size += chunk.len() as u64;
        if size > MAX_ASSET * storage::USER_SLOTS as u64 + MAX_PROJECT + 65536 {
            return Err((StatusCode::PAYLOAD_TOO_LARGE, "Bundle too large".into()));
        }
        file.write_all(&chunk).await.map_err(internal)?;
    }
    file.flush().await.map_err(internal)?;
    let mut file = file.into_std().await;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        file.rewind().map_err(internal)?;
        let tmp = tempfile::tempdir().map_err(internal)?;
        unpack(file, tmp.path())?;
        let p = project_bundle::prepare_import(tmp.path(), &local).map_err(invalid)?;
        storage::write_project_copy(&dest, &p, false).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                occupied()
            } else {
                internal(e)
            }
        })?;
        Ok(Json(p.name))
    })
    .await
    .map_err(internal)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_directory_tar_and_rejects_duplicate_project_entries() {
        for duplicate in [false, true] {
            let mut tar = tar::Builder::new(tempfile::tempfile().unwrap());
            let mut directory = tar::Header::new_ustar();
            directory.set_entry_type(tar::EntryType::Directory);
            directory.set_mode(0o755);
            directory.set_size(0);
            tar.append_data(&mut directory, "samples", io::empty())
                .unwrap();
            for _ in 0..=usize::from(duplicate) {
                let mut header = tar::Header::new_ustar();
                header.set_size(2);
                header.set_mode(0o644);
                tar.append_data(&mut header, "project.json", &b"{}"[..])
                    .unwrap();
            }
            let mut file = tar.into_inner().unwrap();
            file.rewind().unwrap();
            let dir = tempfile::tempdir().unwrap();
            let result = unpack(file, dir.path());
            if duplicate {
                assert_eq!(result.unwrap_err().0, StatusCode::UNPROCESSABLE_ENTITY);
            } else {
                result.unwrap();
                assert_eq!(
                    std::fs::read(dir.path().join("project.json")).unwrap(),
                    b"{}"
                );
            }
        }
    }
}
