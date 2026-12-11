//! Browser edits use the panel's ensemble-owned macro banks.
use crate::controls::Controls;
use axum::{Json, http::StatusCode};
use music::{
    macros::{Binding, PerformanceMacro, Template},
    modulation::Curve,
};
use serde::Deserialize;

pub(super) async fn options() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "targets": Binding::TARGETS.map(|p| (p,p.descriptor().name)),
        "curves": Curve::ALL.map(|c| (c,c.name())),
        "templates": Template::ALL.map(|t| t.build()),
        "limit": PerformanceMacro::MAX_BINDINGS,
        "voices": music::VOICES
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    project: String,
    bank: usize,
    previous: Option<PerformanceMacro>,
    updated: PerformanceMacro,
    perform: bool,
}

impl Edit {
    pub fn apply(self, controls: &mut Controls) -> Result<(), StatusCode> {
        let i = self
            .bank
            .checked_sub(1)
            .filter(|i| *i < controls.macros.len())
            .ok_or(StatusCode::NOT_FOUND)?;
        if !self.updated.valid() {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        if self.project != controls.project_name || self.previous != controls.macros[i] {
            return Err(StatusCode::CONFLICT);
        }
        let mut bank = self.updated;
        if self.perform {
            bank.adjust(&mut controls.sound, 0);
        }
        controls.replace_macro(i, bank);
        Ok(())
    }
}
