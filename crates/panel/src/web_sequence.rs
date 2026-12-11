//! A step edit addresses one field so concurrent edits to other fields survive.
use music::Performance;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize)]
pub(super) struct Step {
    note: u8,
    accent: u8,
    chance: u8,
    ratchets: u8,
    gate: u8,
    duration: u8,
    velocity: u8,
    timing: i16,
    glide_ms: u8,
}

impl Step {
    pub fn read(state: &Performance, channel: usize, index: usize) -> Self {
        let exp = &state.expression[channel];
        Self {
            note: state.patterns[channel].as_ref().map_or(0, |p| p.0[index]),
            accent: exp.accents.0[index],
            chance: exp.chance.0[index],
            ratchets: exp.ratchets.0[index],
            gate: exp.gates.0[index],
            duration: exp.duration.0[index],
            velocity: exp.velocity.0[index],
            timing: i16::from(exp.timing.pulses(index)),
            glide_ms: exp.glide_ms.0[index],
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Field {
    Note,
    Accent,
    Chance,
    Ratchets,
    Gate,
    Duration,
    Velocity,
    Timing,
    GlideMs,
}

impl Field {
    fn read(self, step: Step) -> i16 {
        match self {
            Self::Note => step.note.into(),
            Self::Accent => step.accent.into(),
            Self::Chance => step.chance.into(),
            Self::Ratchets => step.ratchets.into(),
            Self::Gate => step.gate.into(),
            Self::Duration => step.duration.into(),
            Self::Velocity => step.velocity.into(),
            Self::Timing => step.timing,
            Self::GlideMs => step.glide_ms.into(),
        }
    }
    fn valid(self, value: i16) -> bool {
        match self {
            Self::Note => value == 0 || (24..=127).contains(&value),
            Self::Accent | Self::Chance | Self::Gate => (0..=100).contains(&value),
            Self::Ratchets => (1..=4).contains(&value),
            Self::Duration | Self::Velocity => (0..=128).contains(&value),
            Self::Timing => (-12..=12).contains(&value),
            Self::GlideMs => (0..=250).contains(&value),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StepEdit {
    pub step: usize,
    pub field: Field,
    pub previous: i16,
    pub value: i16,
}

impl StepEdit {
    pub fn apply(
        self,
        state: &mut Performance,
        channel: usize,
    ) -> Result<(), axum::http::StatusCode> {
        use axum::http::StatusCode;
        let i = self
            .step
            .checked_sub(1)
            .filter(|&i| i < usize::from(state.lengths[channel]))
            .ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
        if !self.field.valid(self.value) {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        if state.active_pattern(channel).is_none()
            || self.field.read(Step::read(state, channel, i)) != self.previous
        {
            return Err(StatusCode::CONFLICT);
        }
        let exp = &mut state.expression[channel];
        let value = self.value as u8;
        match self.field {
            Field::Note => state.patterns[channel].as_mut().unwrap().0[i] = value,
            Field::Accent => exp.accents.0[i] = value,
            Field::Chance => exp.chance.0[i] = value,
            Field::Ratchets => exp.ratchets.0[i] = value,
            Field::Gate => exp.gates.0[i] = value,
            Field::Duration => exp.duration.0[i] = value,
            Field::Velocity => exp.velocity.0[i] = value,
            Field::Timing => {
                exp.timing.0[i] = (self.value + i16::from(music::pattern::TIMING_CENTER)) as u8
            }
            Field::GlideMs => exp.glide_ms.0[i] = value,
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RangeEdit {
    start: usize,
    end: usize,
    length: usize,
    tool: music::transform::PhraseAdjustment,
    direction: i8,
}

impl RangeEdit {
    pub fn apply(
        self,
        state: &mut Performance,
        channel: usize,
    ) -> Result<(), axum::http::StatusCode> {
        use axum::http::StatusCode;
        use music::transform::PhraseAdjustment::{DuplicateCut, Stretch};
        if self.length != usize::from(state.lengths[channel])
            || state.active_pattern(channel).is_none()
        {
            return Err(StatusCode::CONFLICT);
        }
        if self.start == 0
            || self.end < self.start
            || self.end > self.length
            || !matches!(self.direction, -1 | 1)
        {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        if self.direction > 0
            && matches!(self.tool, DuplicateCut | Stretch)
            && self.length + self.end - self.start + 1 > music::pattern::MAX_STEPS
        {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        self.tool.adjust(
            state,
            channel,
            self.start - 1..=self.end - 1,
            self.direction,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    #[test]
    fn step_edits_reject_conflicts_and_preserve_hidden_steps_and_expression() {
        let mut state = Performance::default();
        state.patterns[2] = Some(Default::default());
        state.lengths[2] = 128;
        let apply = |s: &mut Performance, field, previous, value| {
            StepEdit {
                step: 128,
                field,
                previous,
                value,
            }
            .apply(s, 2)
        };
        apply(&mut state, Field::Note, 0, 60).unwrap();
        apply(&mut state, Field::Timing, 0, -12).unwrap();
        apply(&mut state, Field::Ratchets, 1, 4).unwrap();
        let original = state;
        assert_eq!(
            apply(&mut state, Field::Note, 0, 62),
            Err(StatusCode::CONFLICT)
        );
        assert_eq!(
            apply(&mut state, Field::Timing, -12, 13),
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        );
        assert_eq!(state, original);
        state.lengths[2] = 4;
        assert_eq!(
            apply(&mut state, Field::Note, 60, 62),
            Err(StatusCode::UNPROCESSABLE_ENTITY)
        );
        state.lengths[2] = 128;
        state.generator_mask |= 1 << 2;
        assert_eq!(
            apply(&mut state, Field::Note, 60, 62),
            Err(StatusCode::CONFLICT)
        );
        state.generator_mask &= !(1 << 2);
        assert_eq!(state, original);
    }
}
