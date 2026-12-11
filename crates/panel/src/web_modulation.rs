//! Browser routing uses the same two slots and validation as a saved instrument.
use axum::{Json, http::StatusCode};
use music::{
    Performance,
    modulation::{Combine, Curve, Route, Wave},
    sequencing::TrackRate,
};
use serde::Deserialize;

pub(super) async fn options() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "sources": Wave::ALL.map(|v| (v,v.name())).as_slice(),
        "targets": Route::TARGETS.map(|p| (p,p.descriptor().name)).as_slice(),
        "curves": Curve::ALL.map(|v| (v,v.name())),
        "combinations": Combine::ALL.map(|v| (v,v.name())),
        "rates": TrackRate::ALL.map(|v| (v,v.name())),
        "periods": Route::PERIODS,
        "slew": Route::SLEW_TIMES,
        "voices": music::VOICES,
        "envelope": Route::default().envelope,
        "steps": Route::default().steps
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    slot: usize,
    previous: Route,
    route: Route,
}

impl Edit {
    pub fn apply(self, sound: &mut Performance, channel: usize) -> Result<(), StatusCode> {
        let dest = self
            .slot
            .checked_sub(1)
            .and_then(|s| sound.routes[channel].get_mut(s))
            .ok_or(StatusCode::NOT_FOUND)?;
        if !self.route.valid() {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        if *dest != self.previous {
            return Err(StatusCode::CONFLICT);
        }
        *dest = self.route;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_replacement_validates_before_mutating_and_checks_the_observed_slot() {
        let mut sound = Performance::default();
        let original = sound;
        let previous = sound.routes[7][1];
        let route = Route {
            source: Wave::Steps,
            depth: -73,
            ..previous
        };
        Edit {
            slot: 2,
            previous,
            route,
        }
        .apply(&mut sound, 7)
        .unwrap();
        let mut expected = original;
        expected.routes[7][1] = route;
        for (slot, seen, dest, error) in [
            (2, previous, previous, StatusCode::CONFLICT),
            (
                2,
                route,
                Route {
                    limits: [60, 20],
                    ..route
                },
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (0, route, route, StatusCode::NOT_FOUND),
        ] {
            assert_eq!(
                Edit {
                    slot,
                    previous: seen,
                    route: dest
                }
                .apply(&mut sound, 7),
                Err(error)
            );
            assert_eq!(sound, expected);
        }
    }
}
