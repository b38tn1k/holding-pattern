//! WAV transfer runs on blocking workers, outside the panel and audio callbacks.
use super::Server;
use crate::{sample_import, storage};
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde::Serialize;
use std::{
    fs,
    io::{self, Cursor},
};

type Error = (StatusCode, String);

fn failure(status: StatusCode, message: impl ToString) -> Error {
    (status, message.to_string())
}
fn io_error(error: io::Error) -> Error {
    let status = match error.kind() {
        io::ErrorKind::AlreadyExists => StatusCode::CONFLICT,
        io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    failure(status, error)
}

#[derive(Serialize)]
pub(super) struct Slot {
    number: usize,
    label: String,
    factory: bool,
    occupied: bool,
}

pub(super) async fn slots() -> Result<Json<Vec<Slot>>, Error> {
    tokio::task::spawn_blocking(|| {
        (1..=usize::from(music::modulation::SAMPLE_SLOTS))
            .map(|number| {
                let factory = sample_import::factory_sample(number).is_some();
                let occupied = factory
                    || sample_import::slot_path(number)
                        .map_err(io_error)?
                        .try_exists()
                        .map_err(io_error)?;
                Ok(Slot {
                    number,
                    label: sample_import::slot_label(number),
                    factory,
                    occupied,
                })
            })
            .collect::<Result<Vec<_>, Error>>()
            .map(Json)
    })
    .await
    .map_err(|e| failure(StatusCode::INTERNAL_SERVER_ERROR, e))?
}

pub(super) async fn wav(Path(slot): Path<usize>) -> Result<impl IntoResponse, Error> {
    let bytes = tokio::task::spawn_blocking(move || {
        if let Some(factory) = sample_import::factory_sample(slot) {
            let mut out = Cursor::new(Vec::new());
            let mut encode = || -> Result<(), hound::Error> {
                let mut writer = hound::WavWriter::new(&mut out, sample_import::asset_spec())?;
                for frame in factory.frames() {
                    for value in frame {
                        writer.write_sample(value)?;
                    }
                }
                writer.finalize()
            };
            encode().map_err(|e| failure(StatusCode::INTERNAL_SERVER_ERROR, e))?;
            Ok(out.into_inner())
        } else {
            let path = sample_import::slot_path(slot)
                .map_err(|_| failure(StatusCode::NOT_FOUND, "Unknown slot"))?;
            fs::read(path).map_err(io_error)
        }
    })
    .await
    .map_err(|e| failure(StatusCode::INTERNAL_SERVER_ERROR, e))??;
    Ok(([(header::CONTENT_TYPE, "audio/wav")], bytes))
}

pub(super) async fn upload(
    State(server): State<Server>,
    Path((slot, normalize)): Path<(usize, bool)>,
    body: Body,
) -> Result<Json<usize>, Error> {
    if !(1..=storage::USER_SLOTS).contains(&slot) {
        return Err(failure(StatusCode::BAD_REQUEST, "Choose a user slot"));
    }
    let permit = server
        .sample_upload
        .try_acquire_owned()
        .map_err(|_| failure(StatusCode::CONFLICT, "Another sample import is running"))?;
    let destination = sample_import::slot_path(slot).map_err(io_error)?;
    if destination.try_exists().map_err(io_error)? {
        return Err(failure(StatusCode::CONFLICT, "Slot already occupied"));
    }
    // Covers 60 seconds of 192 kHz stereo float32 with room for RIFF metadata.
    let bytes = to_bytes(body, 96 * 1024 * 1024).await.map_err(|_| {
        failure(
            StatusCode::PAYLOAD_TOO_LARGE,
            "WAV exceeds the 96 MiB upload limit or could not be read",
        )
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let reader = hound::WavReader::new(Cursor::new(bytes))
            .map_err(|e| failure(StatusCode::UNPROCESSABLE_ENTITY, e))?;
        sample_import::import_reader(reader, &destination, normalize, false)
            .map(Json)
            .map_err(|e| match e.downcast::<io::Error>() {
                Ok(error) => io_error(*error),
                Err(e) => failure(StatusCode::UNPROCESSABLE_ENTITY, e),
            })
    })
    .await
    .map_err(|e| failure(StatusCode::INTERNAL_SERVER_ERROR, e))?
}
