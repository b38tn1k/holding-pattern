//! Portable seed storage. File I/O belongs to the application.
pub const DEFAULT_SEED: u64 = 3576;

pub fn parse_seed(value: &str) -> Result<u64, std::num::ParseIntError> {
    value.trim().parse()
}
