use super::{Transform, reorder_pitches};
use std::ops::RangeInclusive;

/// Move pitches among attacks, keeping rests and step expression in place.
pub(super) fn apply(
    state: &mut crate::Performance,
    voice: usize,
    range: RangeInclusive<usize>,
    direction: i8,
) -> Result<(), super::TransformError> {
    let pattern = state.patterns[voice]
        .as_mut()
        .ok_or(super::TransformError::MissingPhrase)?;
    let order = if direction > 0 {
        Transform::RotateRight
    } else {
        Transform::RotateLeft
    };
    reorder_pitches(&mut pattern.0[range], order);
    Ok(())
}
