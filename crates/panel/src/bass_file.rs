//! Single-slot bass phrase and model. All storage runs on the UI thread.
use std::{fs, io, path::PathBuf};

pub(super) fn path() -> io::Result<PathBuf> {
    Ok(crate::storage::data_dir()?.join("bass.v1"))
}

pub fn load() -> io::Result<([u8; 16], u8)> {
    let data = fs::read(path()?)?;
    if data.len() != 21
        || &data[..4] != b"PGB1"
        || data[4] >= 24
        || data[5..].iter().any(|n| *n != 0 && !(24..=72).contains(n))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid bass pattern",
        ));
    }
    Ok((data[5..].try_into().unwrap(), data[4]))
}
