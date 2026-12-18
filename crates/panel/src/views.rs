//! Named routes through the same controls as the complete performance list.
use super::{Controls, ROWS, Row};
use music::Parameter::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum View {
    ScalePlay,
    Omnichord,
    Live,
    Instrument,
    Sequence,
    Modulation,
    Mixer,
    Scenes,
    Project,
    #[default]
    All,
}

impl View {
    pub const ALL: [Self; 10] = [
        Self::ScalePlay,
        Self::Omnichord,
        Self::Live,
        Self::Instrument,
        Self::Sequence,
        Self::Modulation,
        Self::Mixer,
        Self::Scenes,
        Self::Project,
        Self::All,
    ];

    pub fn playable(self) -> bool {
        matches!(self, Self::ScalePlay | Self::Omnichord)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::ScalePlay => "Scale play",
            Self::Omnichord => "Omnichord",
            Self::Live => "Live",
            Self::Instrument => "Instrument",
            Self::Sequence => "Sequence",
            Self::Modulation => "Modulation",
            Self::Mixer => "Mixer",
            Self::Scenes => "Scenes",
            Self::Project => "Project / settings",
            Self::All => "All controls",
        }
    }

    fn rows(self) -> &'static [Row] {
        use Row::*;
        match self {
            Self::ScalePlay | Self::Omnichord => &[Param(Tempo)],
            Self::Live => &[
                Param(Tempo),
                Macro(0),
                Macro(1),
                Recall,
                Meters,
                Tap,
                Restart,
                Param(Swing),
                Record,
                Row::MusicalTake,
                ExportTake,
                ExportMaster,
                Row::VoiceActions,
                Row::GeneratorActions,
                Row::ArrangementActions,
                Row::ReferenceScene,
            ],
            Self::Instrument => &[
                Param(Model),
                Param(Harmonics),
                Param(Timbre),
                Param(Morph),
                Param(Fm),
                Param(Decay),
                Param(Lpg),
                Param(Aux),
                Param(Pitch),
                Presets,
                ImportSound,
                ExportSound,
                InstrumentName,
                Param(Polyphony),
                Param(VoiceSteal),
                Param(RetriggerPitch),
                Param(SampleSlot),
                SamplePreview,
                Param(SampleStart),
                Param(SampleEnd),
                Param(SampleMode),
                Param(SampleAttack),
                Param(SampleDecay),
                Param(SampleSustain),
                Param(SampleRelease),
                Param(ChokeGroup),
                InstrumentLibrary,
                Param(Output),
                Param(MidiInputChannel),
                Param(CvValue),
            ],
            Self::Sequence => &[
                InstrumentPattern,
                InstrumentSteps,
                InstrumentRange,
                Param(PatternSource),
                Param(AccentDepth),
                Param(TriggerChance),
                Param(RatchetShift),
                Param(EuclideanHits),
                Param(RegisterTap),
                Param(Length),
                Param(TrackRate),
                Param(PhaseOffset),
                Param(Rotation),
                PatternMorph,
                InstrumentCapture,
                InstrumentLibrary,
                PatternLibrary,
                Param(PitchMode),
                Param(LocalRoot),
                Param(LocalScale),
                Param(MorphPosition),
            ],
            Self::Modulation => &[
                RouteSlot,
                RouteSource,
                RouteTarget,
                RouteDepth,
                RouteBeats,
                RouteEnable,
                RoutePolarity,
                RouteCurve,
                RouteOffset,
                RouteCombine,
                RouteSlew,
                RouteMinimum,
                RouteMaximum,
                ControlRate,
                GestureTake,
                GestureClock,
                GestureFreeze,
                Macro(0),
                Macro(1),
                MapBank,
                MapMode,
                MapPreset,
                MapSlot,
                MapEnable,
                MapVoice,
                MapTarget,
                MapStart,
                MapEnd,
                MapCurve,
                MapName,
            ],
            Self::Mixer => &[
                Meters,
                Param(Gain),
                Param(Pan),
                Param(Solo),
                Param(DelaySend),
                Param(ReverbSend),
                Param(LowPass),
                Param(HighPass),
                Param(Drive),
                Param(Chorus),
                Param(Saturation),
                Param(Master),
                Record,
                Row::MusicalTake,
                ExportTake,
                ExportMaster,
            ],
            Self::Scenes => &[Recall, Capture, SceneTiming, SceneBars, Row::RoutedScene],
            Self::Project => &[
                Factory,
                ChannelCount,
                InstrumentLibrary,
                PatternLibrary,
                AudioBuffer,
                ControlRate,
                MidiMappings,
                OscMappings,
                Seed,
                Param(BeatsPerBar),
                Param(BeatUnit),
                Param(Root),
                Param(Scale),
                ImportFile,
                ImportNormalize,
                RenderTake,
                RenderEffects,
                RenderNote,
                RenderSlot,
                #[cfg(feature = "link")]
                LinkStartup,
                AudioDiagnostics,
                SaveProject,
                ImportProject,
                ExportProject,
            ],
            Self::All => ROWS,
        }
    }
}

impl Controls {
    pub(crate) fn can_choose_view(&self) -> bool {
        self.at_live_row()
            && self.gesture_input.is_none()
            && !self.input_editor_open()
            && !self.chain_open()
            && !self.xy_pad
            && self.scene_copy_to.is_none()
            && self.group_editor.is_none()
            && self.scene_blend.is_none()
            && !self.waiting_for_cycle
    }

    pub(crate) fn open_views(&mut self) {
        if self.can_choose_view() {
            self.view_cursor = Some(self.view as usize);
        }
    }

    pub(crate) fn select_view(&mut self, index: usize) {
        if self.view_cursor.is_some()
            && let Some(&view) = View::ALL.get(index)
        {
            self.view = view;
            self.go_to(view.rows()[0]);
            self.view_cursor = None;
            self.status.clear();
        }
    }

    pub(crate) fn view_button(&mut self, code: i32) {
        let Some(index) = self.view_cursor else {
            return;
        };
        match code {
            0 => self.view_cursor = Some((index + View::ALL.len() - 2) % View::ALL.len()),
            1 => self.view_cursor = Some((index + 2) % View::ALL.len()),
            2 | 3 => self.view_cursor = Some(index ^ 1),
            4 | 5 => self.view_cursor = None,
            11 => self.select_view(index),
            _ => {}
        }
    }

    pub(super) fn go_to(&mut self, target: Row) {
        if !self.view.rows().contains(&target) {
            self.view = View::All;
        }
        self.row = ROWS
            .iter()
            .position(|&r| r == target)
            .expect("view row in complete list");
    }

    pub(super) fn relative_row(&self, delta: isize) -> Row {
        let rows = self.view.rows();
        let current = if self.view == View::All {
            self.row
        } else {
            rows.iter()
                .position(|&r| r == ROWS[self.row])
                .expect("current row in view")
        };
        rows[(current as isize + delta).rem_euclid(rows.len() as isize) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_panel_routes_reach_the_named_row() {
        let guide = include_str!("../../../docs/OVERVIEW.md");
        let (native, _) = guide.split_once("## Browser ensemble editor").unwrap();
        let mut controls = Controls::default();
        for text in native.split("**").skip(1).step_by(2) {
            let mut route = text.split(" → ");
            let view_name = route.next().unwrap();
            let Some(row_name) = route.next() else {
                continue;
            };
            let Some(view) = View::ALL.into_iter().find(|v| v.name() == view_name) else {
                continue;
            };
            if row_name == "Ableton Link" && !cfg!(feature = "link") {
                continue;
            }
            controls.open_views();
            controls.select_view(view as usize);
            let found = view.rows().iter().any(|_| {
                let (name, _) = controls.field(0);
                controls.button(1);
                name == row_name
            });
            assert!(found, "Missing panel route in guide: {text}");
        }
    }

    #[test]
    fn all_view_rows_are_reachable_and_navigation_preserves_the_performance() {
        let mut controls = Controls {
            voice: 3,
            ..Default::default()
        };
        let original = controls.sound;
        for view in View::ALL {
            controls.open_views();
            controls.select_view(view as usize);
            for &row in view.rows() {
                assert!(ROWS.contains(&row));
                assert!(ROWS[controls.row] == row);
                for offset in 0..3 {
                    let _ = controls.field(offset);
                }
                controls.button(1);
            }
            assert!(ROWS[controls.row] == view.rows()[0]);
            controls.button(0);
            assert!(ROWS[controls.row] == *view.rows().last().unwrap());
            controls.open_views();
            controls.view_button(1);
            controls.view_button(4);
            assert!(controls.view == view);
            assert!(ROWS[controls.row] == *view.rows().last().unwrap());
        }
        assert_eq!(controls.sound, original);
        assert_eq!(controls.voice, 3);
    }
}
