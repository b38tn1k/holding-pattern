#[path = "factory.rs"]
mod factory;
#[path = "instrument_history.rs"]
mod instrument_history;
#[path = "tap_tempo.rs"]
mod tap_tempo;
use factory::ENSEMBLES;
use instrument_history::{History, InstrumentState};
use music::macros::{Binding, PerformanceMacro, Template};
use music::pattern::LockTarget;
use music::{Parameter, Performance, VOICES, scene::MixerScene};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Param(Parameter),
    Macro(usize),
    MapBank,
    MapPreset,
    MapMode,
    MapSlot,
    MapEnable,
    MapVoice,
    MapTarget,
    MapStart,
    MapEnd,
    MapCurve,
    MapName,
    InstrumentName,
    ChannelCount,
    InstrumentPattern,
    InstrumentSteps,
    InstrumentLibrary,
    PatternMorph,
    InstrumentRange,
    RoutedScene,
    MusicalTake,

    Assign(usize),
    Presets,
    Capture,
    Recall,
    Factory,
    Tap,
    Restart,
    Seed,
    StepLevels,
    PhraseRange,
    RouteSlot,
    RouteSource,
    RouteTarget,
    RouteDepth,
    RouteBeats,
    ControlRate,
    MidiMappings,
    OscMappings,
    RouteEnable,
    RoutePolarity,
    RouteCurve,
    RouteOffset,
    RouteCombine,
    PatternLibrary,
    BassCapture,
    InstrumentCapture,
    RouteSlew,
    RouteMinimum,
    RouteMaximum,
    GestureTake,
    GestureClock,
    GestureFreeze,
    Record,
    ProgressionLength,
    ChordBars,
    ChordSlot,
    ChordRoot,
    ChordQuality,
    SceneTiming,
    SceneBars,
    AudioBuffer,
    ImportFile,
    ImportNormalize,
    RenderTake,
    RenderEffects,
    RenderNote,
    RenderSlot,
    SamplePreview,
    Meters,
}
use Row::{
    Assign, Capture, Factory, Macro, Param, Presets, Recall, Record, Restart, Seed, StepLevels, Tap,
};
use Row::{AudioBuffer, SceneBars, SceneTiming};

const ROWS: &[Row] = &[
    Param(Parameter::Tempo),
    Tap,
    Restart,
    Param(Parameter::Swing),
    Param(Parameter::BeatsPerBar),
    Param(Parameter::BeatUnit),
    Param(Parameter::Model),
    Param(Parameter::Pitch),
    Param(Parameter::Harmonics),
    Param(Parameter::Timbre),
    Param(Parameter::Morph),
    Param(Parameter::Gain),
    Param(Parameter::Pan),
    Param(Parameter::Master),
    Param(Parameter::Rotation),
    Macro(0),
    Macro(1),
    Assign(0),
    Assign(1),
    Record,
    SceneTiming,
    SceneBars,
    Param(Parameter::EuclideanHits),
    Param(Parameter::BassSource),
    AudioBuffer,
    Param(Parameter::LowPass),
    Param(Parameter::HighPass),
    Row::Meters,
    Param(Parameter::Drive),
    Param(Parameter::TrackRate),
    Row::PhraseRange,
    Param(Parameter::DelayTime),
    Param(Parameter::DelayFreeTime),
    Param(Parameter::DelayFeedback),
    Param(Parameter::DelayCrossfeed),
    Param(Parameter::DelayLowPass),
    Param(Parameter::Chorus),
    Param(Parameter::Saturation),
    Row::RouteSlot,
    Row::RouteSource,
    Row::RouteTarget,
    Row::RouteDepth,
    Row::RouteBeats,
    Row::ControlRate,
    Row::MidiMappings,
    Row::OscMappings,
    Row::RouteEnable,
    Row::RoutePolarity,
    Row::RouteCurve,
    Row::RouteOffset,
    Row::RouteCombine,
    Row::RouteSlew,
    Row::RouteMinimum,
    Row::RouteMaximum,
    Row::GestureTake,
    Row::GestureClock,
    Row::GestureFreeze,
    Row::MusicalTake,
    Param(Parameter::OctaveLow),
    Param(Parameter::OctaveHigh),
    Param(Parameter::VoiceLeading),
    StepLevels,
    Seed,
    Row::ProgressionLength,
    Row::ChordBars,
    Row::ChordSlot,
    Row::ChordRoot,
    Row::ChordQuality,
    Param(Parameter::ChordVoice),
    Param(Parameter::AccentDepth),
    Param(Parameter::TriggerChance),
    Param(Parameter::RatchetShift),
    Row::RoutedScene,
    Param(Parameter::CvValue),
    Param(Parameter::Root),
    Param(Parameter::Scale),
    Param(Parameter::KeyBoundary),
    Param(Parameter::PitchMode),
    Param(Parameter::LocalRoot),
    Param(Parameter::LocalScale),
    Param(Parameter::Length),
    Param(Parameter::PhaseOffset),
    Param(Parameter::DelaySend),
    Param(Parameter::ReverbSend),
    Param(Parameter::Solo),
    Param(Parameter::Fm),
    Param(Parameter::Decay),
    Param(Parameter::Lpg),
    Param(Parameter::Aux),
    Row::PatternMorph,
    Row::InstrumentCapture,
    Row::InstrumentRange,
    Row::InstrumentLibrary,
    Param(Parameter::RegisterTap),
    Param(Parameter::PatternSource),
    Row::InstrumentSteps,
    Row::InstrumentPattern,
    Row::ChannelCount,
    Row::InstrumentName,
    Param(Parameter::Polyphony),
    Param(Parameter::RetriggerPitch),
    Param(Parameter::VoiceSteal),
    Row::MapBank,
    Row::MapPreset,
    Row::MapMode,
    Row::MapSlot,
    Row::MapEnable,
    Row::MapVoice,
    Row::MapTarget,
    Row::MapStart,
    Row::MapEnd,
    Row::MapCurve,
    Row::MapName,
    Row::PatternLibrary,
    Row::BassCapture,
    Row::ImportFile,
    Row::ImportNormalize,
    Row::RenderTake,
    Row::RenderEffects,
    Row::RenderNote,
    Row::RenderSlot,
    Param(Parameter::SampleAttack),
    Param(Parameter::SampleDecay),
    Param(Parameter::SampleSustain),
    Param(Parameter::SampleRelease),
    Param(Parameter::ChokeGroup),
    Param(Parameter::SampleMode),
    Param(Parameter::SampleStart),
    Param(Parameter::SampleEnd),
    Param(Parameter::SampleSlot),
    Param(Parameter::MorphPosition),
    Param(Parameter::Output),
    Param(Parameter::MidiInputChannel),
    Row::SamplePreview,
    Presets,
    Capture,
    Recall,
    Factory,
];
pub(crate) fn channel_sound_name(channel: &music::modulation::Channel) -> String {
    if channel.midi_channel != 0 {
        format!("MIDI {}", channel.midi_channel)
    } else if channel.sample_slot == 0 {
        MODELS[usize::from(channel.engine)].into()
    } else {
        crate::sample_import::slot_label(usize::from(channel.sample_slot))
    }
}

use music::parameters::MODELS;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepField {
    Accent,
    Chance,
    Ratchets,
    Lock(LockTarget),
    Timing,
    Duration,
    Velocity,
    Gate,
    Glide,
}

impl StepField {
    const ALL: [Self; 16] = [
        Self::Accent,
        Self::Chance,
        Self::Ratchets,
        Self::Lock(LockTarget::Harmonics),
        Self::Lock(LockTarget::Timbre),
        Self::Lock(LockTarget::Morph),
        Self::Lock(LockTarget::Decay),
        Self::Lock(LockTarget::Lpg),
        Self::Lock(LockTarget::Aux),
        Self::Lock(LockTarget::Fm),
        Self::Lock(LockTarget::Model),
        Self::Timing,
        Self::Duration,
        Self::Velocity,
        Self::Gate,
        Self::Glide,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Velocity => "Velocity",
            Self::Glide => "Glide",
            Self::Timing => "Timing",
            Self::Duration => "Duration",
            Self::Gate => "Gate",
            Self::Accent => "Accent",
            Self::Chance => "Chance",
            Self::Ratchets => "Ratchets",
            Self::Lock(LockTarget::Harmonics) => "Harmonics lock",
            Self::Lock(LockTarget::Timbre) => "Timbre lock",
            Self::Lock(LockTarget::Morph) => "Morph lock",
            Self::Lock(LockTarget::Decay) => "Decay lock",
            Self::Lock(LockTarget::Lpg) => "LPG lock",
            Self::Lock(LockTarget::Aux) => "Aux lock",
            Self::Lock(LockTarget::Fm) => "FM lock",
            Self::Lock(LockTarget::Model) => "Model lock",
        }
    }
}

#[derive(Clone, Copy)]
pub struct QueuedScene {
    pub id: u64,
    pub timing: music::scene::RecallTime,
    pub boundaries: u8,
    pub voice: usize,
    pub scene: MixerScene,
}

impl QueuedScene {
    fn new(
        scene: MixerScene,
        timing: music::scene::RecallTime,
        boundaries: u8,
        voice: usize,
    ) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            scene,
            timing,
            boundaries,
            voice,
        }
    }
}

#[derive(Clone, Copy)]
struct SceneBlend {
    start: MixerScene,
    target: MixerScene,
    amount: u8,
    switches: Option<[u8; 2]>,
}

#[derive(Clone, Copy, PartialEq)]
enum GestureAction {
    Record,
    Overdub,
    Reverse,
    Clear,
    ClearXy,
    RecordEdits,
    OverdubEdits,
}

impl GestureAction {
    const ALL: [Self; 7] = [
        Self::Record,
        Self::Overdub,
        Self::Reverse,
        Self::Clear,
        Self::ClearXy,
        Self::RecordEdits,
        Self::OverdubEdits,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Record => "Record",
            Self::Overdub => "Overdub",
            Self::Reverse => "Reverse",
            Self::Clear => "Clear",
            Self::ClearXy => "Clear XY",
            Self::RecordEdits => "Record edits",
            Self::OverdubEdits => "Overdub edits",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CaptureSpan {
    Last,
    Current,
    Next,
    Previous,
    Two,
    Four,
}
impl CaptureSpan {
    const ALL: [Self; 6] = [
        Self::Last,
        Self::Current,
        Self::Next,
        Self::Previous,
        Self::Two,
        Self::Four,
    ];
    fn count(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            _ => 1,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Last => "Last complete",
            Self::Current => "Current cycle",
            Self::Next => "Next cycle",
            Self::Previous => "Previous cycle",
            Self::Two => "Last two",
            Self::Four => "Last four",
        }
    }
}

#[path = "chain_editor.rs"]
mod chain_editor;
#[path = "input_editor.rs"]
mod input_editor;
#[path = "views.rs"]
mod views;
pub(crate) use views::View;

pub struct Controls {
    pub(crate) view: View,
    pub(crate) view_cursor: Option<usize>,
    input_editor: input_editor::InputEditor,
    chain_editor: chain_editor::ChainEditor,
    pub(crate) morph_time: music::morph::SweepTime,
    pub(crate) morph_audio: bool,
    pub(crate) render: crate::resample::Settings,
    pub(crate) import_files: Vec<std::path::PathBuf>,
    pub(crate) import_index: usize,
    pub(crate) import_normalize: bool,
    pub(crate) render_slot: usize,
    pub(crate) sample_slot: usize,
    pub(crate) output_buffer: crate::audio::OutputBuffer,
    chord_slot: usize,
    pub(crate) scene_bars: u8,
    pub(crate) scene_timing: music::scene::RecallTime,
    pub(crate) queued_scene: Option<QueuedScene>,
    pub sound: Performance,
    pub voice: usize,
    pub editing: bool,
    pub scale_degree: Option<u8>,
    pub editing_levels: bool,
    step_field: StepField,
    pub tools_open: bool,
    pub choosing_range: bool,
    pub xy_pad: bool,
    pub xy_recording: bool,
    pub musical_recording: bool,
    pub range_field: i32,
    adjustment: music::transform::PhraseAdjustment,
    range_tools: bool,
    phrase_start: usize,
    phrase_end: usize,
    history: History,
    taps: tap_tempo::TapTempo,
    stop_at_start: bool,
    pub step: usize,
    pub editor_voice: usize,
    pub editor_tools: bool,
    pub status: String,
    pub playback: Option<(u32, music::playback::PlaybackCheckpoint)>,
    pub project_name: String,
    pub channel_names: [String; VOICES],
    pub(crate) pattern_draft: [String; VOICES],
    pub library: Option<crate::ui::project_browser::Browser>,
    pub presets: Option<crate::ui::preset_browser::Browser>,
    row: usize,
    recent_cycles: [std::collections::VecDeque<music::cycle_capture::InstrumentCycle>; VOICES],
    waiting_for_cycle: bool,
    pub current_cycle: u64,
    target_cycle: Option<u64>,
    capture_span: CaptureSpan,
    pub(crate) scene_slot: usize,
    last_recalled_slot: Option<usize>,
    queued_slot: Option<usize>,
    fade_percent: Option<(u64, u8)>,
    scene_copy_to: Option<usize>,
    group_editor: Option<GroupEditor>,
    scene_blend: Option<SceneBlend>,
    capture_scope: Option<music::scene::MixScope>,
    pub(crate) route_slot: usize,
    envelope_stage: usize,
    step_mod_cursor: Option<usize>,
    pub(crate) gesture_tick: u64,
    gesture_action: GestureAction,
    pub(crate) gesture_input: Option<Parameter>,
    ensemble: usize,
    pub(crate) midi_mappings: Vec<music::midi::Mapping>,
    pub(crate) osc_mappings: Vec<music::osc::Mapping>,
    pub(crate) input_mappings: Vec<music::control_input::InputMapping>,
    pub(crate) scene_chain: Vec<music::scene_chain::ChainStep>,
    pub(crate) scene_patterns: music::scene_patterns::PatternSlots,
    pub(crate) mixer_scenes: [Option<MixerScene>; 4],
    pub(crate) macros: [Option<PerformanceMacro>; 2],
    map_bank: usize,
    map_slot: usize,
    map_preset: Template,
    pub(crate) name_cursor: Option<usize>,
    name_draft: String,
    pub(crate) assignments: [Parameter; 2],
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            sound: Performance::default(),
            voice: 0,
            editing: false,
            scale_degree: None,
            editing_levels: false,
            step_field: StepField::Accent,
            tools_open: false,
            choosing_range: false,
            xy_pad: false,
            xy_recording: false,
            musical_recording: false,
            range_field: 0,
            adjustment: Default::default(),
            range_tools: false,
            phrase_start: 0,
            phrase_end: 0,
            taps: Default::default(),
            stop_at_start: false,
            history: History::new(2),
            step: 0,
            editor_voice: 2,
            editor_tools: true,
            status: String::new(),
            playback: None,
            project_name: String::new(),
            channel_names: music::project::default_channel_names(),
            pattern_draft: Default::default(),
            library: None,
            presets: None,
            row: 0,
            view: View::All,
            view_cursor: None,
            recent_cycles: std::array::from_fn(|_| std::collections::VecDeque::with_capacity(4)),
            waiting_for_cycle: false,
            current_cycle: 0,
            target_cycle: None,
            capture_span: CaptureSpan::Last,
            input_editor: Default::default(),
            chain_editor: Default::default(),
            scene_slot: 0,
            last_recalled_slot: None,
            queued_slot: None,
            fade_percent: None,
            scene_copy_to: None,
            group_editor: None,
            scene_blend: None,
            capture_scope: None,
            route_slot: 0,
            envelope_stage: 0,
            step_mod_cursor: None,
            morph_time: Default::default(),
            morph_audio: false,
            gesture_tick: 0,
            gesture_action: GestureAction::Record,
            gesture_input: None,
            scene_timing: Default::default(),
            render: Default::default(),
            import_files: Vec::new(),
            import_index: 0,
            import_normalize: false,
            render_slot: 0,
            sample_slot: 1,
            output_buffer: Default::default(),
            chord_slot: 0,
            scene_bars: music::scene::default_recall_bars(),
            queued_scene: None,
            ensemble: 0,
            input_mappings: Vec::new(),
            midi_mappings: Vec::new(),
            osc_mappings: Vec::new(),
            scene_chain: Vec::new(),
            mixer_scenes: [None; 4],
            scene_patterns: Default::default(),
            macros: [None, None],
            map_bank: 0,
            map_slot: 0,
            map_preset: Template::Intensity,
            name_cursor: None,
            name_draft: String::new(),
            assignments: [Parameter::Morph, Parameter::Delay],
        }
    }
}

fn cycle<T: Copy + PartialEq>(choices: &[T], current: T, delta: i16) -> T {
    let i = choices
        .iter()
        .position(|&choice| choice == current)
        .unwrap_or(0);
    choices[(i as i16 + delta).rem_euclid(choices.len() as i16) as usize]
}

fn filter_label(id: Parameter, step: i16) -> String {
    music::modulation::filter_hz(step as u8, id == Parameter::HighPass)
        .map_or_else(|| "Off".into(), |hz| format!("{hz:.0} Hz"))
}

#[derive(Clone, Copy)]
struct GroupEditor {
    index: usize,
    selected: Option<music::scene::MixScope>,
}

impl Controls {
    pub(crate) fn audio_state(&self) -> Performance {
        self.sound
            .with_macro_controls(&self.macros, self.assignments, self.voice)
    }

    fn sync_scene_macros(&mut self, scope: music::scene::MixScope) {
        if scope.includes(music::scene::MixScope::Macros) {
            for (bank, value) in self.macros.iter_mut().zip(self.sound.macro_inputs) {
                if let Some(m) = bank.as_mut().filter(|m| m.enabled) {
                    m.value = value;
                }
            }
        }
    }

    fn apply_scene(&mut self, scene: &MixerScene) {
        scene.recall(&mut self.sound);
        self.sync_scene_macros(scene.scope);
    }

    pub(crate) fn replace_macro(&mut self, index: usize, bank: PerformanceMacro) {
        if self.map_bank == index {
            self.map_slot = self.map_slot.min(bank.bindings.len().saturating_sub(1));
        }
        self.macros[index] = Some(bank);
    }

    pub fn set_parameter(&mut self, id: Parameter, channel: usize, value: i16) {
        self.edit_parameter(id, channel, |s| id.set(s, channel, value));
    }

    fn adjust_parameter(&mut self, id: Parameter, delta: i16) {
        let channel = self.voice;
        self.edit_parameter(id, channel, |s| id.adjust(s, channel, delta));
    }

    fn edit_parameter(
        &mut self,
        id: Parameter,
        channel: usize,
        edit: impl FnOnce(&mut Performance),
    ) {
        let grid = matches!(
            id,
            Parameter::TrackRate | Parameter::PhaseOffset | Parameter::Length | Parameter::Rotation
        );
        let before = grid.then(|| InstrumentState::capture(&self.sound, channel));
        edit(&mut self.sound);
        if self.gesture_input == Some(id) && channel == self.voice {
            let value = id.value(&self.sound, channel);
            let percent = (100.0 * id.descriptor().normalize(value)).round() as u8;
            self.sound.gesture.record(
                self.gesture_tick,
                self.sound.routes[channel][self.route_slot].beats,
                percent,
            );
        }
        if let Some(before) = before {
            self.history.record_for(channel, before, &self.sound);
        }
        if id == Parameter::Length {
            self.clamp_phrase_cursor(channel);
        }
    }

    fn clamp_phrase_cursor(&mut self, channel: usize) {
        if self.editor_voice == channel {
            let last = usize::from(self.sound.lengths[channel]) - 1;
            self.step = self.step.min(last);
            self.phrase_start = self.phrase_start.min(last);
            self.phrase_end = self.phrase_end.min(last);
        }
    }

    pub fn with_sound(sound: Performance) -> Self {
        Self {
            sound,
            ..Self::default()
        }
    }

    pub fn apply_project(&mut self, project: music::project::Project) {
        self.playback = project
            .playback
            .map(|saved| (project.performance.restart, saved));
        self.project_name = project.name;
        self.channel_names = project.channel_names;
        self.sound = project.performance;
        self.gesture_input = None;
        self.library = project.active_morph.map(|active| {
            self.morph_time = active.sweep.time;
            self.voice = active.sweep.voice;
            crate::ui::project_browser::Browser::from_active(*active)
        });
        self.history = History::new(self.editor_voice);
        self.history.references = project.phrase_references;
        self.voice = self.voice.min(self.sound.active_channels() - 1);
        for cycles in &mut self.recent_cycles {
            cycles.clear();
        }
        self.waiting_for_cycle = false;
        self.queued_scene = None;
        self.scene_blend = self.sound.routed_blend.map(|b| {
            self.scene_slot = usize::from(b.slot - 1);
            SceneBlend {
                start: b.start,
                target: b.target,
                amount: self.sound.scene_position,
                switches: None,
            }
        });
        self.group_editor = None;
        self.scene_copy_to = None;
        self.last_recalled_slot = None;
        self.queued_slot = None;
        self.scene_timing = project.scene_timing;
        self.scene_bars = project.scene_bars;
        self.chain_editor = Default::default();
        self.input_editor = Default::default();
        self.midi_mappings = project.midi_mappings;
        self.osc_mappings = project.osc_mappings;
        self.input_mappings = project.input_mappings;
        self.scene_chain = project.scene_chain;
        self.mixer_scenes = project.mixer_scenes;
        self.scene_patterns = project.scene_patterns;
        self.capture_scope = None;
        self.assignments = project.assignments;
        self.macros = project.macros;
        self.map_slot = 0;
        self.step_mod_cursor = None;
        self.name_cursor = None;
    }

    pub(crate) fn phrase_references(&self) -> &std::collections::BTreeMap<u8, InstrumentState> {
        &self.history.references
    }

    pub fn tool_label(&self) -> &'static str {
        self.adjustment.label()
    }

    pub fn editing_lock(&self) -> bool {
        self.editing && self.editing_levels && matches!(self.step_field, StepField::Lock(_))
    }

    pub fn last_cycle_notes(&self) -> Option<&[Option<music::Event>]> {
        self.recent_cycles[self.editor_voice]
            .back()?
            .notes_for_grid(&self.sound)
    }

    pub fn receive_cycle(&mut self, cycle: music::cycle_capture::InstrumentCycle) -> bool {
        let voice = cycle.voice();
        let recent = &mut self.recent_cycles[voice];
        if recent.len() == 4 {
            recent.pop_front();
        }
        recent.push_back(cycle);
        if self.waiting_for_cycle && self.capture_voice() == voice {
            self.capture_cycles();
            return true;
        }
        false
    }

    pub fn capture_voice(&self) -> usize {
        if ROWS[self.row] == Row::BassCapture {
            2
        } else {
            self.voice
        }
    }

    fn capture_cycles(&mut self) {
        let voice = self.capture_voice();
        let recent = &mut self.recent_cycles[voice];
        self.waiting_for_cycle = false;
        if self.sound.active_channels() <= voice {
            self.status = "Enable channel 3 for bass".into();
            return;
        }
        let count = self.capture_span.count();
        if count * usize::from(self.sound.lengths[voice]) > music::pattern::MAX_STEPS {
            self.status = "Capture exceeds 128 steps".into();
            return;
        }
        let end = if let Some(target) = self.target_cycle {
            if let Some(i) = recent.iter().rposition(|c| c.number() == target) {
                i + 1
            } else {
                if recent.back().is_some_and(|c| c.number() > target) {
                    self.status = "Cycle no longer available".into();
                } else {
                    self.status = format!("Waiting for cycle {target}");
                    self.waiting_for_cycle = true;
                }
                return;
            }
        } else {
            recent.len()
        };
        let Some(start) = end.checked_sub(count) else {
            self.status = "Waiting for an instrument cycle".into();
            self.waiting_for_cycle = true;
            return;
        };
        let cycles = &recent.make_contiguous()[start..end];
        let mut captured = self.sound;
        if !music::cycle_capture::InstrumentCycle::apply_series(cycles, &mut captured) {
            self.status = "Waiting for new track grid".into();
            self.waiting_for_cycle = true;
            return;
        }
        let number = cycles[0].number();
        self.open_instrument_editor(voice);
        self.editor_tools = true;
        let before = InstrumentState::capture(&self.sound, self.editor_voice);
        self.sound = captured;
        self.step = 0;
        self.phrase_end = usize::from(self.sound.lengths[voice]) - 1;
        self.history.record(before, &self.sound);
        self.status = if count == 1 {
            format!("Captured cycle {number}")
        } else {
            format!("Captured {count} cycles")
        };
    }

    pub(crate) fn load_pattern(&mut self, voice: usize, phrase: music::pattern::InstrumentPhrase) {
        self.open_instrument_editor(voice);
        self.editor_tools = true;
        let before = InstrumentState::capture(&self.sound, voice);
        phrase.apply(&mut self.sound, voice);
        self.step = 0;
        self.phrase_end = usize::from(self.sound.lengths[voice]) - 1;
        self.history.record(before, &self.sound);
    }

    pub fn open_live(&mut self) {
        self.editing = false;
        self.view_cursor = None;
        if self.library.as_ref().and_then(|b| b.sweep()).is_some() {
            self.view = View::Sequence;
            self.go_to(Row::PatternMorph);
        } else {
            self.view = View::Live;
            self.go_to(Param(Parameter::Tempo));
        }
    }

    pub fn live_overview(&self) -> bool {
        self.view == View::Live && self.row == 0 && self.can_choose_view()
    }

    fn queued_label(&self) -> Option<String> {
        self.queued_scene.map(|q| {
            let source = self
                .queued_slot
                .map_or_else(|| "Blend".into(), |n| (n + 1).to_string());
            let timing = match q.timing {
                music::scene::RecallTime::Fade => self
                    .fade_percent
                    .filter(|(id, _)| *id == q.id)
                    .map_or_else(|| "Next bar".into(), |(_, at)| format!("{at}%")),
                music::scene::RecallTime::Bars => format!("{} bars", q.boundaries),
                music::scene::RecallTime::Pattern => format!("V{} end", q.voice + 1),
                time => time.name().into(),
            };
            format!("{source} · {timing}")
        })
    }

    pub fn scene_slot_state(&self, slot: usize) -> &'static str {
        if self.queued_scene.is_some() && self.queued_slot == Some(slot) {
            "Next"
        } else if self.last_recalled_slot == Some(slot) {
            "Last"
        } else if self.mixer_scenes[slot].is_some() {
            "Saved"
        } else {
            "Empty"
        }
    }

    pub fn observe_routed_scene(&mut self, report: [u8; 4]) -> bool {
        let [slot, amount, mutes, solos] = report;
        if self.sound.routed_blend.is_none_or(|b| b.slot != slot) {
            return false;
        }
        let Some(b) = self.scene_blend.as_mut() else {
            return false;
        };
        let changed = b.amount != amount;
        b.amount = amount;
        b.switches = Some([mutes, solos]);
        changed
    }

    pub fn scene_progress(&self) -> Option<u8> {
        if let Some(blend) = &self.scene_blend {
            return Some(blend.amount);
        }
        let queued = self.queued_scene?;
        self.fade_percent
            .filter(|(id, _)| *id == queued.id)
            .map(|(_, percent)| percent)
    }

    pub fn live_scene(&self) -> String {
        let active = self
            .last_recalled_slot
            .map_or_else(|| "—".into(), |n| (n + 1).to_string());
        if let Some(pending) = self.queued_label() {
            format!("Scene {active}  →  {pending}")
        } else {
            format!("Scene {active}")
        }
    }

    pub fn open_editor(&mut self) {
        self.open_instrument_editor(2);
    }

    pub fn edit_written_step<E>(
        &mut self,
        voice: usize,
        edit: impl FnOnce(&mut Performance) -> Result<(), E>,
    ) -> Result<(), E> {
        let before = InstrumentState::capture(&self.sound, voice);
        edit(&mut self.sound)?;
        self.clamp_phrase_cursor(voice);
        self.history.record_for(voice, before, &self.sound);
        Ok(())
    }

    pub fn select_part_mode(&mut self, voice: usize, written: bool) {
        let before = InstrumentState::capture(&self.sound, voice);
        self.select_written(voice, written);
        self.history.record_for(voice, before, &self.sound);
    }

    fn select_written(&mut self, voice: usize, written: bool) {
        if written {
            self.sound.patterns[voice].get_or_insert_default();
            self.sound.generator_mask &= !(1 << voice);
        } else {
            self.sound.generator_mask |= 1 << voice;
        }
    }

    fn open_instrument_editor(&mut self, voice: usize) {
        self.editor_voice = voice;
        self.editor_tools = voice == 2;
        self.step = self.step.min(usize::from(self.sound.lengths[voice]) - 1);
        self.editing = true;
        self.editing_levels = false;
        self.tools_open = false;
        self.range_tools = false;
        self.choosing_range = false;
        self.range_field = 0;
        self.adjustment = Default::default();
        self.phrase_start = 0;
        self.phrase_end = usize::from(self.sound.lengths[voice]) - 1;
        self.history.begin(&self.sound, self.editor_voice);
    }

    fn choose_range(&mut self, code: i32) {
        let last = usize::from(self.sound.lengths[self.editor_voice]) - 1;
        match code {
            0 => self.range_field = (self.range_field - 1).max(0),
            1 => self.range_field = (self.range_field + 1).min(2),
            2 | 3 if self.range_field == 2 => {
                let choices = music::transform::PhraseAdjustment::ALL;
                let delta = if code == 2 { -1 } else { 1 };
                let index = (self.adjustment as isize + delta).rem_euclid(choices.len() as isize);
                self.adjustment = choices[index as usize];
            }
            2 | 3 | 7 | 8 if self.range_field < 2 => {
                let delta = match code {
                    2 => -1,
                    3 => 1,
                    7 => -16,
                    _ => 16,
                };
                if self.range_field == 1 {
                    self.phrase_end = self
                        .phrase_end
                        .saturating_add_signed(delta)
                        .clamp(self.phrase_start, last);
                } else {
                    self.phrase_start = self
                        .phrase_start
                        .saturating_add_signed(delta)
                        .min(self.phrase_end);
                }
            }
            6 => {
                self.phrase_start = 0;
                self.phrase_end = last;
            }
            4 | 5 => self.choosing_range = false,
            9 | 11 => {
                self.choosing_range = false;
                self.tools_open = true;
            }
            _ => {}
        }
    }

    fn edit_tool(&mut self, code: i32) {
        use music::transform::PhraseAdjustment;
        let previous_length = self.sound.lengths[self.editor_voice];
        self.status.clear();
        match code {
            4 if self.range_tools => {
                self.tools_open = false;
                self.choosing_range = true;
            }
            4 | 5 => self.tools_open = false,
            6 => self.status = self.history.undo(&mut self.sound).into(),
            7 => self.status = self.history.redo(&mut self.sound).into(),
            8 => {
                self.history.revert(&mut self.sound);
                self.status = "Reference restored".into();
            }
            9 => {
                self.history.commit(&self.sound);
                self.status = "Reference committed".into();
            }
            0..=3 | 11 => {
                let before = InstrumentState::capture(&self.sound, self.editor_voice);
                if self.sound.patterns[self.editor_voice].is_none() {
                    self.status = "Enter a phrase first".into();
                    return;
                }
                let range = self.phrase_start..=self.phrase_end;
                if code < 2 {
                    self.adjustment.adjust(
                        &mut self.sound,
                        self.editor_voice,
                        range,
                        if code == 0 { 1 } else { -1 },
                    );
                } else {
                    use music::transform::Transform;
                    let transform = match code {
                        2 => Transform::RotateLeft,
                        3 => Transform::RotateRight,
                        _ => Transform::Reverse,
                    };
                    if code == 11 && self.adjustment == PhraseAdjustment::PitchOrder {
                        let phrase = self.sound.patterns[self.editor_voice].as_mut().unwrap();
                        music::transform::reorder_pitches(&mut phrase.0[range], transform);
                    } else {
                        music::transform::edit_step_lanes(
                            &mut self.sound,
                            self.editor_voice,
                            range,
                            |lane| transform.apply(lane),
                        );
                    }
                }
                let new_length = self.sound.lengths[self.editor_voice];
                if matches!(
                    self.adjustment,
                    PhraseAdjustment::DuplicateCut | PhraseAdjustment::Stretch
                ) && code == 0
                    && new_length == previous_length
                {
                    self.status = "Exceeds 128 steps".into();
                }
                self.history.record(before, &self.sound);
            }
            _ => {}
        }
        let length = self.sound.lengths[self.editor_voice];
        if self.adjustment == PhraseAdjustment::Stretch {
            let delta = isize::from(length) - isize::from(previous_length);
            self.phrase_end = self
                .phrase_end
                .saturating_add_signed(delta)
                .max(self.phrase_start);
        }
        let last = usize::from(length) - 1;
        self.step = self.step.min(last);
        self.phrase_start = self.phrase_start.min(last);
        self.phrase_end = self.phrase_end.min(last);
    }

    fn scale_key(&self) -> music::harmony::Key {
        if ROWS[self.row] == Param(Parameter::LocalScale) {
            self.sound.channels[self.voice].key
        } else {
            self.sound.key
        }
    }

    fn edit_scale(&mut self, code: i32, degree: u8) {
        use music::harmony::PitchClasses;
        let key = if ROWS[self.row] == Param(Parameter::LocalScale) {
            &mut self.sound.channels[self.voice].key
        } else {
            &mut self.sound.key
        };
        self.status.clear();
        match code {
            2 => self.scale_degree = Some((degree + 11) % 12),
            3 => self.scale_degree = Some((degree + 1) % 12),
            4 | 5 => self.scale_degree = None,
            7 => key.custom = PitchClasses::ROOT,
            8 => key.custom = PitchClasses::MINOR,
            0 | 1 | 6 | 11 => {
                let selected = key.custom.contains(degree);
                if ((code != 0 || !selected) && (code != 1 || selected))
                    && !key.custom.toggle(degree)
                {
                    self.status = "Keep at least one note".into();
                }
            }
            _ => {}
        }
    }

    fn selected_binding_disabled(&self) -> bool {
        self.macros[self.map_bank]
            .as_ref()
            .and_then(|m| m.bindings.get(self.map_slot))
            .is_some_and(|b| !b.enabled)
    }

    pub fn step_mod_edit(&self) -> Option<(usize, &music::modulation::Route)> {
        self.step_mod_cursor
            .map(|cursor| (cursor, &self.sound.routes[self.voice][self.route_slot]))
    }

    fn touch_source(&self) -> bool {
        self.sound.routes[self.voice][self.route_slot]
            .source
            .touch_axis()
            .is_some()
    }

    pub fn chain_open(&self) -> bool {
        self.chain_editor.open
    }
    pub fn ok_label(&self) -> &'static str {
        if self.group_editor.is_some() {
            return "OK: Use";
        }
        if self.input_editor.open {
            return "OK: Done";
        }
        if self.chain_open() {
            return if self.chain_id() == 0 {
                "OK: Start"
            } else {
                "OK: Stop"
            };
        }
        if let Some(to) = self.scene_copy_to {
            return if self.mixer_scenes[to].is_some() {
                "OK: Replace"
            } else {
                "OK: Copy"
            };
        }
        if self.sound.routed_blend.is_some() {
            return "OK: Save";
        }
        if self.step_mod_cursor.is_some() || self.scene_blend.is_some() {
            return "OK: Done";
        }
        match ROWS[self.row] {
            Param(Parameter::Scale | Parameter::LocalScale)
                if self.scale_key().scale == music::harmony::Scale::Custom =>
            {
                "OK: Notes"
            }
            Param(Parameter::Length) => "OK: Next 16",
            Row::MidiMappings | Row::OscMappings => "OK: Edit",
            Row::ControlRate => "OK: Outputs",
            Tap => "OK: Tap",
            Restart if self.stop_at_start => "OK: Stop",
            Restart => "OK: Restart",
            Presets | Row::PatternMorph | Row::InstrumentLibrary | Row::PatternLibrary => {
                "OK: Open"
            }
            Factory if self.ensemble == ENSEMBLES.len() => "OK: Open",
            Row::InstrumentCapture | Row::BassCapture if self.waiting_for_cycle => "OK: Cancel",
            Capture if self.mixer_scenes[self.scene_slot].is_some() => "OK: Replace",
            Capture | Row::BassCapture | Row::InstrumentCapture => "OK: Capture",
            Recall if self.selected_fade() => "OK: Hold",
            Recall => "OK: Recall",
            Row::RoutedScene => "OK: Route",
            Factory => "OK: New",
            Row::InstrumentSteps
            | StepLevels
            | Row::PhraseRange
            | Row::InstrumentRange
            | Row::InstrumentPattern
            | Param(
                Parameter::SampleSlot
                | Parameter::SampleAttack
                | Parameter::SampleDecay
                | Parameter::SampleSustain
                | Parameter::SampleRelease
                | Parameter::ChokeGroup
                | Parameter::SampleMode
                | Parameter::SampleStart
                | Parameter::SampleEnd,
            ) => "OK: Edit",
            Macro(_) | Assign(_) => "OK: Map",
            Row::GestureTake if self.sound.gesture.live.is_some() => "OK: Loop",
            Row::GestureTake => "OK: Apply",
            Row::RouteBeats
                if self.sound.routes[self.voice][self.route_slot]
                    .source
                    .is_gate_envelope() =>
            {
                "OK: Stage"
            }
            Row::RouteSource
                if self.sound.routes[self.voice][self.route_slot]
                    .source
                    .uses_points() =>
            {
                if self.sound.routes[self.voice][self.route_slot].source
                    == music::modulation::Wave::Function
                {
                    "OK: Curve"
                } else {
                    "OK: Steps"
                }
            }
            Row::RouteSource if self.touch_source() => "OK: XY pad",
            Row::RouteSlot => "OK: Gesture",
            Row::MapPreset => "OK: Load",
            Row::MapSlot => "OK: Add",
            Row::MapEnable if self.selected_binding_disabled() => "OK: Remove",
            Row::MapName | Row::InstrumentName if self.name_cursor.is_some() => "OK: Done",
            Row::MapName | Row::InstrumentName => "OK: Name",
            Row::MusicalTake if self.musical_recording => "OK: Stop",
            Row::MusicalTake | Record => "OK: Record",
            Row::ImportFile | Row::ImportNormalize => "OK: Import",
            Row::RenderTake | Row::RenderEffects | Row::RenderNote | Row::RenderSlot => {
                "OK: Render"
            }
            Row::SamplePreview => "OK: Preview",
            _ if self.live_overview() && self.sound.active_channels() < 3 => "OK: Edit",
            _ if self.view == View::Instrument => "OK: Steps",
            _ => "OK: Bass",
        }
    }

    pub fn at_meters(&self) -> bool {
        ROWS[self.row] == Row::Meters
            && !self.editing
            && self.library.is_none()
            && self.presets.is_none()
            && self.scale_degree.is_none()
    }

    pub fn at_cycle_capture(&self) -> bool {
        !self.editing
            && self.library.is_none()
            && self.presets.is_none()
            && matches!(ROWS[self.row], Row::BassCapture | Row::InstrumentCapture)
    }

    pub fn at_import(&self) -> bool {
        matches!(ROWS[self.row], Row::ImportFile | Row::ImportNormalize) && self.at_live_row()
    }

    pub fn at_render(&self) -> bool {
        matches!(
            ROWS[self.row],
            Row::RenderTake | Row::RenderEffects | Row::RenderNote | Row::RenderSlot
        ) && self.at_live_row()
    }

    pub fn at_preview(&self) -> bool {
        ROWS[self.row] == Row::SamplePreview && self.at_live_row()
    }

    fn at_live_row(&self) -> bool {
        self.step_mod_cursor.is_none()
            && self.name_cursor.is_none()
            && !self.editing
            && self.library.is_none()
            && self.presets.is_none()
            && self.scale_degree.is_none()
    }

    pub fn at_musical_take(&self) -> bool {
        ROWS[self.row] == Row::MusicalTake && self.at_live_row()
    }

    pub fn at_record(&self) -> bool {
        ROWS[self.row] == Record
            && !self.editing
            && self.library.is_none()
            && self.presets.is_none()
            && self.scale_degree.is_none()
    }

    pub fn observe_scene_fade(&mut self, id: u64, percent: u8, mix: MixerScene) -> bool {
        if self.queued_scene.is_some_and(|q| q.id == id) {
            self.apply_scene(&mix);
            self.fade_percent = Some((id, percent));
            return true;
        }
        false
    }

    pub(crate) fn recall_slot(&mut self, slot: usize, voice: usize) {
        if let Some(scene) = self.mixer_scenes[slot] {
            if self.scene_timing != music::scene::RecallTime::Immediate {
                let boundaries = if matches!(
                    self.scene_timing,
                    music::scene::RecallTime::Bars | music::scene::RecallTime::Fade
                ) {
                    self.scene_bars
                } else {
                    1
                };
                self.queued_slot = Some(slot);
                self.queued_scene = Some(QueuedScene::new(
                    scene,
                    self.scene_timing,
                    boundaries,
                    voice,
                ));
                self.status = if self.scene_timing == music::scene::RecallTime::Pattern {
                    format!("Mix {} · Voice {} end", slot + 1, voice + 1)
                } else if self.scene_timing == music::scene::RecallTime::Bars {
                    format!("Mix {} · {} bars", slot + 1, self.scene_bars)
                } else {
                    format!("Mix {} · {}", slot + 1, self.scene_timing.name())
                };
            } else {
                self.queued_scene = None;
                self.queued_slot = None;
                self.last_recalled_slot = Some(slot);
                self.apply_scene(&scene);
                if !self.sound.running
                    && let Some(phrases) = &self.scene_patterns[slot]
                {
                    for voice in 0..music::VOICES {
                        phrases.apply_track(&mut self.sound, voice);
                    }
                }
                self.status = format!("Recalled mix {}", slot + 1);
            }
        } else {
            self.status = "Empty mix slot".into();
        }
    }

    pub(crate) fn live_blend_active(&self) -> bool {
        self.scene_blend.is_some()
    }

    fn selected_fade(&self) -> bool {
        self.queued_slot == Some(self.scene_slot)
            && self
                .queued_scene
                .is_some_and(|q| q.timing == music::scene::RecallTime::Fade)
    }

    pub fn finish_recall(&mut self, id: u64) -> bool {
        if let Some(request) = self.queued_scene
            && request.id == id
        {
            self.apply_scene(&request.scene);
            self.queued_scene = None;
            if let Some(slot) = self.queued_slot.take() {
                self.last_recalled_slot = Some(slot);
            }
            self.status = "Recalled mixer scene".into();
            true
        } else {
            false
        }
    }

    fn capture_mix_scope(&self) -> music::scene::MixScope {
        self.capture_scope
            .or_else(|| self.mixer_scenes[self.scene_slot].map(|s| s.scope))
            .unwrap_or_default()
    }

    pub fn at_tempo(&self) -> bool {
        self.row == 0 && self.view == View::All && self.can_choose_view()
    }

    fn xy_slot(&self, tick: u64) -> usize {
        let tick = self.sound.gesture.frozen_tick.map_or(tick, u64::from);
        music::gesture::Gesture::slot(tick, self.sound.routes[self.voice][self.route_slot].beats)
    }

    pub fn pad_position(&self, tick: u64) -> [u8; 2] {
        if self.sound.xy_loop.playing {
            self.sound
                .xy_loop
                .position(self.xy_slot(tick), self.sound.gesture.reverse)
        } else {
            self.sound.touch_xy
        }
    }

    pub fn move_pad(&mut self, position: [u8; 2], tick: u64) {
        self.sound.touch_xy = position;
        self.sound.xy_loop.playing = false;
        if self.xy_recording {
            self.sound
                .xy_loop
                .record(self.xy_slot(tick), self.sound.gesture.reverse, position);
        }
    }

    pub fn button(&mut self, code: i32) {
        if self.input_editor.open {
            self.mapping_button(code);
            return;
        }
        if self.chain_editor.open {
            self.chain_button(code);
            return;
        }
        if let Some(editor) = &mut self.group_editor {
            use music::scene::MixScope;
            let groups = MixScope::GROUPS;
            let group = groups[editor.index];
            match code {
                0 => editor.index = (editor.index + groups.len() - 1) % groups.len(),
                1 => editor.index = (editor.index + 1) % groups.len(),
                2 => editor.selected = editor.selected.and_then(|s| s.without(group)),
                3 => editor.selected = Some(editor.selected.map_or(group, |s| s.union(group))),
                4 | 5 => {
                    self.group_editor = None;
                    self.status = "Groups cancelled".into();
                }
                6 => editor.selected = Some(group),
                7 => editor.selected = groups.into_iter().reduce(MixScope::union),
                11 => {
                    if editor.selected.is_some() {
                        self.capture_scope = editor.selected;
                        self.group_editor = None;
                        self.status = "OK captures this scope".into();
                    } else {
                        self.status = "Select at least one group".into();
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(to) = self.scene_copy_to {
            match code {
                0..=3 => {
                    let slots = self.mixer_scenes.len();
                    let step = if matches!(code, 0 | 2) { slots - 1 } else { 1 };
                    let mut next = (to + step) % slots;
                    if next == self.scene_slot {
                        next = (next + step) % slots;
                    }
                    self.scene_copy_to = Some(next);
                }
                4 | 5 => {
                    self.scene_copy_to = None;
                    self.status = "Copy cancelled".into();
                }
                11 => {
                    self.mixer_scenes[to] = self.mixer_scenes[self.scene_slot];
                    self.scene_patterns[to] = self.scene_patterns[self.scene_slot].clone();
                    self.status = format!("Copied mix {} to {}", self.scene_slot + 1, to + 1);
                    self.scene_slot = to;
                    self.capture_scope = None;
                    self.scene_copy_to = None;
                }
                _ => {}
            }
            return;
        }
        if let Some(blend) = &mut self.scene_blend {
            let base = if self.sound.routed_blend.is_some() {
                self.sound.scene_position
            } else {
                blend.amount
            };
            let at = match code {
                2 => base.saturating_sub(5),
                3 => (base + 5).min(100),
                0 | 9 => (base + 20).min(100),
                1 | 8 => base.saturating_sub(20),
                6 => 0,
                7 => 100,
                4 | 5 | 11 => {
                    let scope = blend.target.scope;
                    if let Some(routed) = self.sound.routed_blend.take() {
                        routed.apply(&mut self.sound, blend.amount, false, &mut blend.switches);
                        self.sound.scene_position = blend.amount;
                        self.sync_scene_macros(scope);
                    }
                    self.scene_blend = None;
                    self.status = "Kept current mix".into();
                    return;
                }
                _ => return,
            };
            if self.sound.routed_blend.is_some() {
                self.sound.scene_position = at;
                return;
            }
            if at == blend.amount {
                return;
            }
            blend.amount = at;
            self.queued_slot = None;
            self.queued_scene = blend
                .target
                .blend_from(&blend.start, at, &mut self.sound)
                .map(|m| QueuedScene::new(m, music::scene::RecallTime::Bar, 1, self.voice));
            let scope = blend.target.scope;
            self.sync_scene_macros(scope);
            self.status = if self.queued_scene.is_some() {
                "Mutes on next bar"
            } else {
                "Live scene blend"
            }
            .into();
            return;
        }
        if self.xy_pad {
            let tick = self.gesture_tick;
            let [x, y] = self.pad_position(tick);
            match code {
                0 => self.move_pad([x, y.saturating_add(5).min(100)], tick),
                1 => self.move_pad([x, y.saturating_sub(5)], tick),
                2 => self.move_pad([x.saturating_sub(5), y], tick),
                3 => self.move_pad([x.saturating_add(5).min(100), y], tick),
                6 => self.move_pad([50, 50], tick),
                7 if !self.xy_recording => {
                    self.sound.xy_loop = Default::default();
                    self.xy_recording = true;
                    self.move_pad([x, y], tick);
                }
                8 if !self.xy_recording && !self.sound.xy_loop.is_empty() => {
                    self.xy_recording = true;
                    self.move_pad([x, y], tick);
                }
                9 if !self.xy_recording && !self.sound.xy_loop.is_empty() => {
                    self.sound.touch_xy = [x, y];
                    self.sound.xy_loop.playing = !self.sound.xy_loop.playing;
                }
                4 | 5 | 7..=9 | 11 => {
                    if self.xy_recording {
                        self.sound.xy_loop.playing = true;
                    }
                    self.xy_recording = false;
                    if matches!(code, 4 | 5 | 11) {
                        self.xy_pad = false;
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(cursor) = self.step_mod_cursor {
            let steps = &mut self.sound.routes[self.voice][self.route_slot].steps;
            let length = usize::from(steps.length);
            let level = &mut steps.levels[cursor];
            match code {
                0 | 8 => {
                    *level = level
                        .saturating_add(if code == 0 { 1 } else { 10 })
                        .min(100)
                }
                1 | 7 => *level = level.saturating_sub(if code == 1 { 1 } else { 10 }),
                2 => self.step_mod_cursor = Some((cursor + length - 1) % length),
                3 => self.step_mod_cursor = Some((cursor + 1) % length),
                4 | 5 | 11 => self.step_mod_cursor = None,
                6 | 9 => {
                    steps.length = (i16::from(steps.length) + if code == 6 { -1 } else { 1 })
                        .clamp(1, 16) as u8;
                    self.step_mod_cursor = Some(cursor.min(usize::from(steps.length) - 1));
                }
                _ => {}
            }
            return;
        }
        if let Some(id) = self.gesture_input {
            match code {
                4 | 5 | 11 => {
                    self.gesture_input = None;
                    self.sound.gesture.live = None;
                    self.status = "Looping parameter edits".into();
                }
                0 | 1 => {
                    self.gesture_input =
                        Some(cycle(&Parameter::ALL, id, if code == 0 { -1 } else { 1 }))
                }
                2 | 3 | 6..=9 => {
                    let delta = match code {
                        2 => -1,
                        3 => 1,
                        6 => -20,
                        7 => -5,
                        8 => 5,
                        _ => 20,
                    };
                    self.adjust_parameter(id, delta);
                }
                _ => {}
            }
            return;
        }
        if let Some(value) = self.sound.gesture.live {
            if matches!(code, 4 | 5 | 11) {
                self.sound.gesture.live = None;
                self.status = "Looping gesture".into();
            } else if let Some(delta) = match code {
                0 | 9 => Some(20),
                1 | 6 => Some(-20),
                2 | 7 => Some(-5),
                3 | 8 => Some(5),
                _ => None,
            } {
                let beats = self.sound.routes[self.voice][self.route_slot].beats;
                self.sound.gesture.record(
                    self.gesture_tick,
                    beats,
                    (i16::from(value) + delta).clamp(0, 100) as u8,
                );
            }
            return;
        }
        if let Some(status) =
            crate::ui::name_editor::edit(&mut self.name_draft, &mut self.name_cursor, code)
        {
            self.status = status.into();
            if self.name_cursor.is_none() {
                let name = self.name_draft.trim();
                if name.is_empty() {
                    self.status = "Kept previous name".into();
                } else if ROWS[self.row] == Row::InstrumentName {
                    self.channel_names[self.voice] = name.into();
                } else if let Some(m) = &mut self.macros[self.map_bank] {
                    m.name = name.into();
                }
            }
            return;
        }
        if let Some(degree) = self.scale_degree {
            self.edit_scale(code, degree);
            return;
        }
        if let Some(mut browser) = self.library.take() {
            if !matches!(code, 4 | 5) || browser.editing_name() {
                match browser.button(code, self) {
                    Ok(status) => self.status = status,
                    Err(error) => {
                        eprintln!("Library: {error}");
                        self.status = if error.kind() == std::io::ErrorKind::NotFound {
                            "Empty slot"
                        } else {
                            "Library file error"
                        }
                        .into();
                    }
                }
                if !self.editing && !browser.loaded_project {
                    self.library = Some(browser);
                }
            } else {
                browser.restore_preview(&mut self.sound);
                self.status.clear();
            }
            return;
        }
        if let Some(browser) = &mut self.presets {
            if matches!(code, 4 | 5) && !browser.editing_name() {
                self.presets = None;
                self.status.clear();
            } else {
                self.status = match browser.button(code, &mut self.sound.channels[self.voice]) {
                    Ok(message) => message.into(),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => "Empty sound slot".into(),
                    Err(e) => {
                        eprintln!("Sound preset: {e}");
                        "Preset I/O failed".into()
                    }
                };
            }
            return;
        }
        if self.editing {
            if self.choosing_range {
                self.choose_range(code);
                return;
            }
            if self.tools_open {
                self.edit_tool(code);
                return;
            }
            let voice = self.editor_voice;
            let root = music::arrangement::ROOTS[voice] as u8;
            let before = InstrumentState::capture(&self.sound, voice);
            let length = usize::from(self.sound.lengths[voice]);
            self.status.clear();
            match code {
                0 | 1 | 7 | 8 if self.editing_levels => {
                    let delta = match code {
                        0 => 1,
                        1 => -1,
                        7 => -10,
                        _ => 10,
                    };
                    let (level, min, max) = match self.step_field {
                        StepField::Accent => (
                            &mut self.sound.expression[voice].accents.0[self.step],
                            0,
                            100,
                        ),
                        StepField::Timing => {
                            (&mut self.sound.expression[voice].timing.0[self.step], 0, 24)
                        }
                        StepField::Duration => (
                            &mut self.sound.expression[voice].duration.0[self.step],
                            0,
                            128,
                        ),
                        StepField::Glide => (
                            &mut self.sound.expression[voice].glide_ms.0[self.step],
                            0,
                            250,
                        ),
                        StepField::Velocity => (
                            &mut self.sound.expression[voice].velocity.0[self.step],
                            0,
                            music::pattern::AUTO_VELOCITY.into(),
                        ),
                        StepField::Gate => {
                            (&mut self.sound.expression[voice].gates.0[self.step], 0, 100)
                        }
                        StepField::Chance => (
                            &mut self.sound.expression[voice].chance.0[self.step],
                            0,
                            100,
                        ),
                        StepField::Lock(target) => {
                            let desc = target.parameter().descriptor();
                            let lane = &mut self.sound.expression[voice].locks.lanes_mut()
                                [target as usize][self.step];
                            (lane, 0, desc.max - desc.min + 1)
                        }
                        StepField::Ratchets => (
                            &mut self.sound.expression[voice].ratchets.0[self.step],
                            1,
                            4,
                        ),
                    };
                    let delta = if self.step_field == StepField::Ratchets {
                        i16::signum(delta)
                    } else {
                        delta
                    };
                    *level = (i16::from(*level) + delta).clamp(min, max) as u8;
                    if self.sound.patterns[voice].is_none() {
                        self.status = "Note/rest to enter first note".into();
                    }
                }
                0 | 1 => {
                    self.select_written(voice, true);
                    let note = &mut self.sound.patterns[voice].get_or_insert_default().0[self.step];
                    *note = match (*note, code) {
                        (0, _) => root,
                        (n, 0) => (n + 1).min(127),
                        (n, _) => n.saturating_sub(1).max(24),
                    };
                }
                2 => self.step = (self.step + length - 1) % length,
                3 => self.step = (self.step + 1) % length,
                4 => self.editing = false,
                5 if !self.editor_tools => {
                    self.select_written(voice, self.sound.active_pattern(voice).is_none())
                }
                5 => self.tools_open = true,
                11 if self.editing_lock() => {
                    let StepField::Lock(target) = self.step_field else {
                        unreachable!()
                    };
                    let id = target.parameter();
                    let value = (id.value(&self.sound, voice) - id.descriptor().min + 1) as u8;
                    let encoded = &mut self.sound.expression[voice].locks.lanes_mut()
                        [target as usize][self.step];
                    *encoded = if *encoded == 0 { value } else { 0 };
                }
                6 | 11 => {
                    self.select_written(voice, true);
                    let note = &mut self.sound.patterns[voice].get_or_insert_default().0[self.step];
                    *note = if *note == 0 { root } else { 0 };
                }
                7 | 8 => {
                    let delta = if code == 7 { -1 } else { 1 };
                    let slot = self.sound.channels[voice].sample_slot;
                    if slot == 0 {
                        Parameter::Model.adjust(&mut self.sound, voice, delta);
                    } else {
                        let slot = 1
                            + (i16::from(slot) - 1 + delta)
                                .rem_euclid(i16::from(music::modulation::SAMPLE_SLOTS));
                        Parameter::SampleSlot.set(&mut self.sound, voice, slot);
                    }
                }
                _ => {}
            }
            self.history.record(before, &self.sound);
            return;
        }
        self.status.clear();
        if self.waiting_for_cycle {
            self.waiting_for_cycle = false;
            if code == 11 {
                self.status = "Capture cancelled".into();
                return;
            }
        }
        if ROWS[self.row] == Tap && code == 3 {
            self.open_views();
            return;
        }
        if ROWS[self.row] == Tap && code != 11 {
            self.taps = Default::default();
        }
        match code {
            11 if matches!(
                ROWS[self.row],
                Param(Parameter::Scale | Parameter::LocalScale)
            ) && self.scale_key().scale == music::harmony::Scale::Custom =>
            {
                self.scale_degree = Some(0);
            }
            11 if ROWS[self.row] == Param(Parameter::Length) => {
                let length = self.sound.lengths[self.voice];
                let next = if length >= 128 {
                    16
                } else {
                    (i16::from(length) / 16 + 1) * 16
                };
                self.set_parameter(Parameter::Length, self.voice, next);
            }
            11 if matches!(ROWS[self.row], Macro(_) | Assign(_)) => {
                if let Macro(i) | Assign(i) = ROWS[self.row] {
                    self.map_bank = i;
                }
                self.map_slot = 0;
                self.go_to(Row::MapPreset);
            }
            11 if ROWS[self.row] == Row::RouteBeats
                && self.sound.routes[self.voice][self.route_slot]
                    .source
                    .is_gate_envelope() =>
            {
                self.envelope_stage = (self.envelope_stage + 1) % self.envelope_stages();
            }
            11 if ROWS[self.row] == Row::RouteSource
                && self.sound.routes[self.voice][self.route_slot]
                    .source
                    .uses_points() =>
            {
                self.step_mod_cursor = Some(0);
            }
            11 if ROWS[self.row] == Row::RouteSource && self.touch_source() => self.xy_pad = true,
            11 if ROWS[self.row] == Row::RouteSlot => {
                self.go_to(Row::GestureTake);
            }
            11 if ROWS[self.row] == Row::GestureTake => {
                let gesture = &mut self.sound.gesture;
                match self.gesture_action {
                    GestureAction::Record
                    | GestureAction::Overdub
                    | GestureAction::RecordEdits
                    | GestureAction::OverdubEdits => {
                        let route = &mut self.sound.routes[self.voice][self.route_slot];
                        route.source = music::modulation::Wave::Gesture;
                        route.enabled = true;
                        if matches!(
                            self.gesture_action,
                            GestureAction::Record | GestureAction::RecordEdits
                        ) {
                            *gesture = music::gesture::Gesture {
                                free: gesture.free,
                                ..Default::default()
                            };
                        }
                        gesture.frozen_tick = None;
                        let slot = music::gesture::Gesture::slot(self.gesture_tick, route.beats);
                        let initial = gesture.value(slot);
                        if matches!(
                            self.gesture_action,
                            GestureAction::RecordEdits | GestureAction::OverdubEdits
                        ) {
                            self.gesture_input = Some(route.target);
                            gesture.live = Some(initial);
                            self.status = "Select a control to record".into();
                        } else {
                            gesture.record(self.gesture_tick, route.beats, initial);
                            self.status = "Arrows shape · OK loops".into();
                        }
                    }
                    GestureAction::Reverse => gesture.reverse ^= true,
                    GestureAction::ClearXy => self.sound.xy_loop = Default::default(),
                    GestureAction::Clear => {
                        *gesture = music::gesture::Gesture {
                            free: gesture.free,
                            ..Default::default()
                        }
                    }
                }
            }
            11 if ROWS[self.row] == Row::InstrumentName => {
                self.name_draft.clone_from(&self.channel_names[self.voice]);
                self.name_cursor = Some(0);
                self.status = "Left/right letter · Up/down edit".into();
            }
            11 if ROWS[self.row] == Row::MapName => {
                if let Some(m) = &self.macros[self.map_bank] {
                    self.name_draft.clone_from(&m.name);
                    self.name_cursor = Some(0);
                } else {
                    self.status = "Load a macro preset".into();
                }
            }
            11 if ROWS[self.row] == Row::MapSlot => {
                let bank = self.macros[self.map_bank].get_or_insert_with(|| PerformanceMacro {
                    name: ["Macro A", "Macro B"][self.map_bank].into(),
                    enabled: true,
                    value: 0,
                    bindings: Vec::new(),
                });
                if bank.bindings.len() == PerformanceMacro::MAX_BINDINGS {
                    self.status = "Macro bank is full".into();
                } else {
                    self.map_slot = bank.bindings.len();
                    bank.bindings.push(Binding {
                        enabled: false,
                        voice: self.voice,
                        target: Parameter::Gain,
                        start: 0,
                        end: 100,
                        curve: music::modulation::Curve::Linear,
                    });
                    self.status = "Added disabled binding".into();
                }
            }
            11 if ROWS[self.row] == Row::MapEnable && self.selected_binding_disabled() => {
                if let Some(bank) = &mut self.macros[self.map_bank] {
                    bank.bindings.remove(self.map_slot);
                    self.map_slot = self.map_slot.min(bank.bindings.len().saturating_sub(1));
                }
            }
            11 if ROWS[self.row] == Row::MapPreset => {
                self.macros[self.map_bank] = Some(self.map_preset.build());
                self.map_slot = 0;
            }
            11 if ROWS[self.row] == Tap => {
                if let Some(bpm) = self.taps.tap(std::time::Instant::now()) {
                    Parameter::Tempo.set(&mut self.sound, self.voice, bpm);
                    self.status = format!("Tapped {} BPM", self.sound.tempo);
                } else {
                    self.status = "Tap the next beat".into();
                }
            }
            11 if ROWS[self.row] == Restart => {
                self.sound.restart = self.sound.restart.wrapping_add(1);
                self.sound.running = !self.stop_at_start;
                if self.stop_at_start {
                    self.queued_scene = None;
                    self.status = "Stopped at beat 1".into();
                } else {
                    self.status = "Restarted on beat 1".into();
                }
            }
            11 if ROWS[self.row] == Factory && self.ensemble == ENSEMBLES.len() => {
                self.library = Some(crate::ui::project_browser::Browser::new(
                    crate::ui::project_browser::Library::Projects,
                    &self.project_name,
                ));
            }
            11 if ROWS[self.row] == Row::PatternMorph => {
                self.library = Some(crate::ui::project_browser::Browser::morph(self));
            }
            11 if matches!(ROWS[self.row], Row::PatternLibrary | Row::InstrumentLibrary) => {
                let voice = if ROWS[self.row] == Row::PatternLibrary {
                    2
                } else {
                    self.voice
                };
                let name = if voice != 2 && self.pattern_draft[voice].is_empty() {
                    &self.channel_names[voice]
                } else {
                    &self.pattern_draft[voice]
                };
                self.library = Some(crate::ui::project_browser::Browser::new(
                    crate::ui::project_browser::Library::Patterns(voice),
                    name,
                ));
            }
            11 if self.at_cycle_capture() => {
                self.target_cycle = match self.capture_span {
                    CaptureSpan::Current => Some(self.current_cycle.max(1)),
                    CaptureSpan::Next => Some(self.current_cycle + 1),
                    CaptureSpan::Previous if self.current_cycle < 2 => {
                        self.status = "No previous cycle yet".into();
                        return;
                    }
                    CaptureSpan::Previous => Some(self.current_cycle - 1),
                    _ => None,
                };
                self.capture_cycles();
            }
            11 if ROWS[self.row] == Presets => {
                self.presets = Some(crate::ui::preset_browser::Browser::new(
                    &self.sound.channels[self.voice],
                ));
            }
            9 if ROWS[self.row] == Capture => {
                self.group_editor = Some(GroupEditor {
                    index: 0,
                    selected: Some(self.capture_mix_scope()),
                });
                self.status = "Left off · Right on".into();
            }
            9 if ROWS[self.row] == Recall => {
                if self.mixer_scenes[self.scene_slot].is_some() {
                    let next = (self.scene_slot + 1) % self.mixer_scenes.len();
                    self.scene_copy_to = Some(
                        self.mixer_scenes
                            .iter()
                            .position(Option::is_none)
                            .unwrap_or(next),
                    );
                    self.status = "Choose destination".into();
                } else {
                    self.status = "Empty mix slot".into();
                }
            }
            11 if ROWS[self.row] == Row::RoutedScene && self.chain_id() != 0 => {
                self.status = "Stop scene chain first".into();
            }
            8 | 11
                if (code == 8 && ROWS[self.row] == Recall)
                    || (code == 11 && ROWS[self.row] == Row::RoutedScene) =>
            {
                if let Some(target) = self.mixer_scenes[self.scene_slot] {
                    let start = MixerScene::capture_scoped(&self.audio_state(), target.scope);
                    let routed = ROWS[self.row] == Row::RoutedScene;
                    if routed {
                        self.sound.routed_blend = Some(music::scene::RoutedBlend {
                            start,
                            target,
                            slot: (self.scene_slot + 1) as u8,
                        });
                    }
                    self.scene_blend = Some(SceneBlend {
                        start,
                        switches: None,
                        target,
                        amount: if routed { self.sound.scene_position } else { 0 },
                    });
                    self.queued_scene = None;
                    self.queued_slot = None;
                    self.fade_percent = None;
                    self.status = "Live scene blend".into();
                } else {
                    self.status = "Empty mix slot".into();
                }
            }
            11 if ROWS[self.row] == Row::OscMappings => {
                self.open_mapping_page(input_editor::MappingPage::OscInput);
            }
            11 if ROWS[self.row] == Row::MidiMappings => {
                self.open_mapping_page(input_editor::MappingPage::MidiInput);
            }
            key @ (7 | 8 | 11) if ROWS[self.row] == Row::ControlRate => {
                use input_editor::MappingPage;
                self.open_mapping_page(match key {
                    7 => MappingPage::CvOutput,
                    8 => MappingPage::CvInput,
                    _ => MappingPage::NoteOutput,
                });
            }
            8 if ROWS[self.row] == SceneBars => {
                self.chain_editor.open = true;
            }
            key @ (7 | 8) if ROWS[self.row] == Capture => {
                self.capture_scope = Some(cycle(
                    &music::scene::MixScope::OPTIONS,
                    self.capture_mix_scope(),
                    if key == 7 { -1 } else { 1 },
                ));
            }
            11 if ROWS[self.row] == Capture => {
                let scene =
                    MixerScene::capture_scoped(&self.audio_state(), self.capture_mix_scope());
                self.mixer_scenes[self.scene_slot] = Some(scene);
                self.scene_patterns[self.scene_slot] = None;
                self.capture_scope = None;
                self.status = format!("Captured mix {}", self.scene_slot + 1);
            }
            11 if ROWS[self.row] == Recall && self.selected_fade() => {
                self.queued_scene = None;
                self.queued_slot = None;
                self.status = "Held current mix".into();
            }
            11 if ROWS[self.row] == Recall => {
                self.recall_slot(self.scene_slot, self.voice);
            }
            11 if ROWS[self.row] == Factory => {
                let (name, bytes) = ENSEMBLES[self.ensemble];
                match crate::storage::decode_project(bytes) {
                    Ok(mut project) => {
                        project.performance.restart = self.sound.restart.wrapping_add(1);
                        *self = Self {
                            output_buffer: self.output_buffer,
                            ..Self::default()
                        };
                        self.apply_project(project);
                        self.open_live();
                        self.status = format!("{name} · unsaved");
                    }
                    Err(error) => self.status = format!("Load failed: {error}"),
                }
            }
            11 if matches!(ROWS[self.row], Row::PhraseRange | Row::InstrumentRange) => {
                self.open_instrument_editor(if ROWS[self.row] == Row::PhraseRange {
                    2
                } else {
                    self.voice
                });
                self.range_tools = true;
                self.editor_tools = true;
                self.choosing_range = true;
            }
            11 if matches!(
                ROWS[self.row],
                Row::InstrumentPattern
                    | Param(
                        Parameter::SampleSlot
                            | Parameter::SampleAttack
                            | Parameter::SampleDecay
                            | Parameter::SampleSustain
                            | Parameter::SampleRelease
                            | Parameter::ChokeGroup
                            | Parameter::SampleMode
                            | Parameter::SampleStart
                            | Parameter::SampleEnd
                    )
            ) =>
            {
                self.open_instrument_editor(self.voice);
                self.editor_tools |= ROWS[self.row] != Row::InstrumentPattern;
            }
            11 if matches!(ROWS[self.row], StepLevels | Row::InstrumentSteps) => {
                self.open_instrument_editor(if ROWS[self.row] == StepLevels {
                    2
                } else {
                    self.voice
                });
                self.editing_levels = true;
            }
            11 if self.view == View::Instrument
                || (self.live_overview() && self.sound.active_channels() < 3) =>
            {
                self.open_instrument_editor(self.voice);
            }
            11 => self.open_editor(),
            0 => self.go_to(self.relative_row(-1)),
            1 => self.go_to(self.relative_row(1)),
            2 => self.adjust(-1),
            3 => self.adjust(1),
            4 if self.view != View::All => self.open_views(),
            4 => self.row = 0,
            5 => self.sound.running = !self.sound.running,
            6 => self.voice = (self.voice + 1) % self.sound.active_channels(),
            7 => self.sound.channels[self.voice].mute ^= true,
            8 if !self.sound.channels[self.voice].freeze => {
                let channel = &mut self.sound.channels[self.voice];
                channel.mutations = channel.mutations.wrapping_add(1);
            }
            9 => self.sound.channels[self.voice].freeze ^= true,
            _ => {}
        }
    }

    fn envelope_stages(&self) -> usize {
        if self.sound.routes[self.voice][self.route_slot].source
            == music::modulation::Wave::AttackDecay
        {
            2
        } else {
            4
        }
    }

    fn adjust(&mut self, delta: i16) {
        use music::modulation::{ControlRate, Route, Wave};
        let stage = self.envelope_stage % self.envelope_stages();
        let route = &mut self.sound.routes[self.voice][self.route_slot];
        match ROWS[self.row] {
            Row::BassCapture | Row::InstrumentCapture => {
                self.capture_span = cycle(&CaptureSpan::ALL, self.capture_span, delta)
            }
            Row::RouteMinimum => {
                route.limits[0] =
                    (i16::from(route.limits[0]) + delta).clamp(0, i16::from(route.limits[1])) as u8
            }
            Row::RouteMaximum => {
                route.limits[1] = (i16::from(route.limits[1]) + delta)
                    .clamp(i16::from(route.limits[0]), 100) as u8
            }
            Row::RouteSlew => route.slew_ms = cycle(&Route::SLEW_TIMES, route.slew_ms, delta),
            Row::RouteCombine => {
                route.combine = cycle(&music::modulation::Combine::ALL, route.combine, delta)
            }
            Row::RouteEnable => route.enabled = !route.enabled,
            Row::RoutePolarity => route.unipolar = !route.unipolar,
            Row::RouteCurve => {
                route.curve = cycle(&music::modulation::Curve::ALL, route.curve, delta)
            }
            Row::RouteOffset => {
                route.offset = (i16::from(route.offset) + delta).clamp(-100, 100) as i8
            }
            Row::GestureClock => self.sound.gesture.free ^= true,
            Row::GestureFreeze => {
                let held = &mut self.sound.gesture.frozen_tick;
                *held = held.is_none().then_some((self.gesture_tick % 128) as u8);
            }
            Row::GestureTake => {
                self.gesture_action = cycle(&GestureAction::ALL, self.gesture_action, delta)
            }
            Row::RouteSlot => self.route_slot ^= 1,
            Row::RouteSource => route.source = cycle(&Wave::ALL, route.source, delta),
            Row::RouteTarget => route.target = cycle(&Route::TARGETS, route.target, delta),
            Row::RouteDepth => {
                route.depth = (i16::from(route.depth) + delta).clamp(-100, 100) as i8
            }
            Row::RouteBeats if route.source.external() => {
                route.input_port = (i16::from(route.input_port) + delta).clamp(1, 8) as u8;
            }
            Row::RouteBeats if route.source.uses_generator() => {
                let current = route.generator_voice.map_or(0, |v| i16::from(v) + 1);
                let next = (current + delta).rem_euclid(VOICES as i16 + 1) as u8;
                route.generator_voice = next.checked_sub(1);
            }
            Row::RouteBeats if route.source.is_gate_envelope() => {
                route.envelope[stage] = (i16::from(route.envelope[stage]) + delta)
                    .clamp(0, if stage == 2 { 100 } else { 255 })
                    as u8;
            }
            Row::RouteBeats if route.source == Wave::ClockPulse => {
                route.clock_rate =
                    cycle(&music::sequencing::TrackRate::ALL, route.clock_rate, delta);
            }
            Row::RouteBeats if route.source == Wave::SequencePosition => {
                self.adjust_parameter(Parameter::Length, delta);
            }
            Row::RouteBeats => route.beats = cycle(&Route::PERIODS, route.beats, delta),
            Row::ControlRate => {
                self.sound.control_rate = cycle(&ControlRate::ALL, self.sound.control_rate, delta)
            }
            Param(id) => self.adjust_parameter(id, delta),
            Macro(i) => {
                if let Some(m) = self.macros[i].as_mut().filter(|m| m.enabled) {
                    m.adjust(&mut self.sound, delta);
                } else {
                    let target = self.assignments[i];
                    self.adjust_parameter(target, delta);
                    let desc = target.descriptor();
                    let range = i32::from(desc.max - desc.min);
                    let position = i32::from(target.value(&self.sound, self.voice) - desc.min);
                    self.sound.macro_inputs[i] =
                        ((position * 100 + range / 2) / range).clamp(0, 100) as u8;
                }
            }
            Row::InstrumentPattern => self.select_written(self.voice, delta > 0),
            Row::ChannelCount => {
                self.sound.channel_count =
                    (i16::from(self.sound.channel_count) + delta).clamp(1, VOICES as i16) as u8;
                self.voice = self.voice.min(self.sound.active_channels() - 1);
                if let Some(q) = &mut self.queued_scene {
                    q.voice = q.voice.min(self.sound.active_channels() - 1);
                }
                if self.sound.active_channels() <= 2 {
                    self.waiting_for_cycle = false;
                }
            }
            Row::MapName | Row::InstrumentName => {}
            Row::MapBank => {
                self.map_bank ^= 1;
                self.map_slot = 0;
            }
            Row::MapPreset => self.map_preset = cycle(&Template::ALL, self.map_preset, delta),
            Row::MapSlot => {
                let count = self.macros[self.map_bank]
                    .as_ref()
                    .map_or(4, |m| m.bindings.len().max(1));
                self.map_slot = (self.map_slot as i16 + delta).rem_euclid(count as i16) as usize;
            }
            row @ (Row::MapMode
            | Row::MapEnable
            | Row::MapVoice
            | Row::MapTarget
            | Row::MapStart
            | Row::MapEnd
            | Row::MapCurve) => {
                let Some(m) = &mut self.macros[self.map_bank] else {
                    self.status = "Load a macro preset".into();
                    return;
                };
                if row == Row::MapMode {
                    m.enabled = !m.enabled;
                    return;
                }
                let Some(b) = m.bindings.get_mut(self.map_slot) else {
                    self.status = "Load a macro preset".into();
                    return;
                };
                match row {
                    Row::MapEnable => b.enabled = !b.enabled,
                    Row::MapVoice => {
                        b.voice = (b.voice as i16 + delta)
                            .rem_euclid(self.sound.active_channels() as i16)
                            as usize
                    }
                    Row::MapTarget => b.target = cycle(&Binding::TARGETS, b.target, delta),
                    Row::MapStart => b.start = (i16::from(b.start) + delta).clamp(0, 100) as u8,
                    Row::MapEnd => b.end = (i16::from(b.end) + delta).clamp(0, 100) as u8,
                    Row::MapCurve => {
                        b.curve = cycle(&music::modulation::Curve::ALL, b.curve, delta)
                    }
                    _ => unreachable!(),
                }
            }
            Assign(i) => {
                let slot = &mut self.assignments[i];
                let choices = Parameter::MACRO_TARGETS;
                let current = choices
                    .iter()
                    .position(|p| p == slot)
                    .expect("validated macro target");
                *slot = choices[(current as i16 + delta).rem_euclid(choices.len() as i16) as usize];
            }
            Capture | Recall | Row::RoutedScene => {
                self.capture_scope = None;
                self.scene_slot = (self.scene_slot as i16 + delta)
                    .rem_euclid(self.mixer_scenes.len() as i16)
                    as usize
            }
            Seed => self.sound.seed = self.sound.seed.saturating_add_signed(i64::from(delta)),
            Factory => {
                self.ensemble =
                    (self.ensemble as i16 + delta).rem_euclid((ENSEMBLES.len() + 1) as i16) as usize
            }
            StepLevels | Row::InstrumentSteps => {
                self.step_field = cycle(&StepField::ALL, self.step_field, delta);
            }
            Row::ImportFile => {
                let len = self.import_files.len().max(1) as isize;
                self.import_index =
                    (self.import_index as isize + delta as isize).rem_euclid(len) as usize;
            }
            Row::ImportNormalize => self.import_normalize = !self.import_normalize,
            Row::RenderTake => {
                self.render.take = cycle(&crate::resample::Take::ALL, self.render.take, delta)
            }
            Row::RenderEffects => self.render.effects = !self.render.effects,
            Row::RenderNote => {
                self.render.note = (i16::from(self.render.note) + delta).clamp(24, 127) as u8
            }
            Row::RenderSlot => {
                self.render_slot = (self.render_slot as i16 + delta)
                    .rem_euclid(crate::storage::USER_SLOTS as i16 + 1)
                    as usize
            }
            Row::SamplePreview => {
                self.sample_slot = (self.sample_slot as i16 - 1 + delta).rem_euclid(
                    (crate::storage::USER_SLOTS + engine::factory_samples::FactorySample::ALL.len())
                        as i16,
                ) as usize
                    + 1
            }
            AudioBuffer => {
                let choice = self.output_buffer.adjusted(delta);
                match choice.save() {
                    Ok(()) => {
                        self.output_buffer = choice;
                        self.status = "Applies on next launch".into();
                    }
                    Err(e) => {
                        eprintln!("Audio settings: {e}");
                        self.status = "Buffer save failed".into();
                    }
                }
            }
            Row::ProgressionLength => {
                self.sound.progression.length =
                    (i16::from(self.sound.progression.length) + delta).clamp(0, 4) as u8
            }
            Row::ChordBars => {
                self.sound.progression.bars =
                    (i16::from(self.sound.progression.bars) + delta).clamp(1, 16) as u8
            }
            Row::ChordSlot => {
                self.chord_slot = (self.chord_slot as i16 + delta).rem_euclid(4) as usize
            }
            Row::ChordRoot => {
                let chord = &mut self.sound.progression.chords[self.chord_slot];
                chord.root = (i16::from(chord.root) + delta).rem_euclid(12) as u8;
            }
            Row::ChordQuality => {
                let chord = &mut self.sound.progression.chords[self.chord_slot];
                chord.quality = cycle(&music::harmony::ChordQuality::ALL, chord.quality, delta);
            }
            SceneBars => {
                self.scene_bars = (i16::from(self.scene_bars) + delta)
                    .clamp(1, i16::from(music::scene::MAX_RECALL_BARS))
                    as u8
            }
            SceneTiming => {
                let choices = music::scene::RecallTime::ALL;
                self.scene_timing = choices
                    [(self.scene_timing as i16 + delta).rem_euclid(choices.len() as i16) as usize];
            }
            Restart => self.stop_at_start = !self.stop_at_start,
            Row::PatternMorph => self.morph_time = self.morph_time.change(delta),
            Row::InstrumentLibrary
            | Row::PatternLibrary
            | Tap
            | Presets
            | Record
            | Row::MusicalTake
            | Row::Meters
            | Row::PhraseRange
            | Row::MidiMappings
            | Row::OscMappings
            | Row::InstrumentRange => {}
        }
    }

    pub fn field(&self, offset: usize) -> (&'static str, String) {
        if let Some(id) = self.gesture_input {
            let value = id.value(&self.sound, self.voice);
            return match offset {
                0 => (
                    id.descriptor().name,
                    id.choice_label(value).unwrap_or_else(|| value.to_string()),
                ),
                1 => (
                    "Route target",
                    self.sound.routes[self.voice][self.route_slot]
                        .target
                        .descriptor()
                        .name
                        .into(),
                ),
                _ => (
                    "Recorded steps",
                    format!(
                        "{} / 16",
                        self.sound
                            .gesture
                            .points
                            .iter()
                            .filter(|&&v| v <= 100)
                            .count()
                    ),
                ),
            };
        }
        if self.input_editor.open {
            return self.mapping_field(offset);
        }
        if self.chain_open() {
            return self.chain_field(offset);
        }
        if let Some(editor) = self.group_editor {
            use music::scene::MixScope;
            let group = MixScope::GROUPS[editor.index];
            return match offset {
                0 => ("Scene group", group.label()),
                1 => (
                    "Include",
                    if editor.selected.is_some_and(|s| s.includes(group)) {
                        "On"
                    } else {
                        "Off"
                    }
                    .into(),
                ),
                _ => (
                    "Selected",
                    format!(
                        "{} / {}",
                        MixScope::GROUPS
                            .iter()
                            .filter(|&&g| editor.selected.is_some_and(|s| s.includes(g)))
                            .count(),
                        MixScope::GROUPS.len()
                    ),
                ),
            };
        }
        if let Some(to) = self.scene_copy_to {
            return match offset {
                0 => (
                    "Copy to mix",
                    format!(
                        "{} · {}",
                        to + 1,
                        self.mixer_scenes[to].map_or_else(|| "Empty".into(), |s| s.scope.label())
                    ),
                ),
                1 => ("From mix", (self.scene_slot + 1).to_string()),
                _ => (
                    "Scope",
                    self.mixer_scenes[self.scene_slot]
                        .map_or_else(|| "Empty".into(), |s| s.scope.label()),
                ),
            };
        }
        if let Some(blend) = &self.scene_blend {
            return match offset {
                0 => ("Scene blend", format!("{}%", blend.amount)),
                1 => (
                    "Target mix",
                    format!("{} · {}", self.scene_slot + 1, blend.target.scope.label()),
                ),
                _ if self.sound.routed_blend.is_some() => {
                    ("Base", format!("{}%", self.sound.scene_position))
                }
                _ => ("Step", "5%".into()),
            };
        }
        if let Some(cursor) = self.step_mod_cursor {
            let route = self.sound.routes[self.voice][self.route_slot];
            return match offset {
                0 => (
                    if route.source == music::modulation::Wave::Function {
                        "Point"
                    } else {
                        "Step"
                    },
                    format!("{} / {}", cursor + 1, route.steps.length),
                ),
                1 => ("Level", format!("{}%", route.steps.levels[cursor])),
                _ => ("Destination", route.target.descriptor().name.into()),
            };
        }
        if let Some(degree) = self.scale_degree {
            use music::harmony::ROOTS;
            let key = self.scale_key();
            return match offset {
                0 => (
                    "Note",
                    format!(
                        "{}   {}",
                        ROOTS[usize::from((degree + key.root) % 12)],
                        if key.custom.contains(degree) {
                            "On"
                        } else {
                            "Off"
                        }
                    ),
                ),
                1 => (
                    "Intervals",
                    (0..12)
                        .map(|n| if key.custom.contains(n) { '●' } else { '·' })
                        .collect(),
                ),
                _ => ("Root", ROOTS[usize::from(key.root)].into()),
            };
        }
        if let Some(browser) = &self.library {
            return browser.field(offset);
        }
        if let Some(browser) = &self.presets {
            return browser.field(offset, &self.sound.channels[self.voice]);
        }
        if self.editing {
            if self.choosing_range {
                return match offset {
                    0 => ("First step", (self.phrase_start + 1).to_string()),
                    1 => ("Last step", (self.phrase_end + 1).to_string()),
                    _ => ("Up/down tool", self.adjustment.label().into()),
                };
            }
            if self.tools_open && self.range_tools && offset == 0 {
                return (
                    "Apply to steps",
                    format!("{}–{}", self.phrase_start + 1, self.phrase_end + 1),
                );
            }
            let notes = self.sound.patterns[self.editor_voice].unwrap_or_default();
            if self.tools_open && self.range_tools && offset == 1 {
                use music::transform::PhraseAdjustment;
                match self.adjustment {
                    PhraseAdjustment::DuplicateCut | PhraseAdjustment::Stretch => {
                        return (
                            "Loop steps",
                            self.sound.lengths[self.editor_voice].to_string(),
                        );
                    }
                    PhraseAdjustment::PitchOrder => return ("Pitches only", "Up/down/OK".into()),
                    PhraseAdjustment::Glide => {
                        let voice = self.editor_voice;
                        let values = (self.phrase_start..=self.phrase_end)
                            .filter(|&i| notes.0[i] != 0)
                            .map(|i| self.sound.expression[voice].glide_ms.0[i]);
                        let limits = values.fold(None, |limits, v| {
                            let (low, high) = limits.unwrap_or((v, v));
                            Some((v.min(low), v.max(high)))
                        });
                        return (
                            "Glide",
                            match limits {
                                None => "No notes".into(),
                                Some((a, b)) if a == b => format!("{a} ms"),
                                Some((a, b)) => format!("{a}–{b} ms"),
                            },
                        );
                    }
                    PhraseAdjustment::Mutate => {
                        return ("Up / down", "Inside / outside".into());
                    }
                    PhraseAdjustment::Density | PhraseAdjustment::Fill => {
                        let selected = &notes.0[self.phrase_start..=self.phrase_end];
                        let hits = selected.iter().filter(|&&n| n != 0).count();
                        return ("Sounding steps", format!("{hits}/{}", selected.len()));
                    }
                    PhraseAdjustment::Invert | PhraseAdjustment::Spread => {
                        let pivot = notes.0[self.phrase_start..=self.phrase_end]
                            .iter()
                            .copied()
                            .find(|&note| note != 0);
                        return (
                            "Pivot note",
                            pivot.map_or_else(|| "No notes".into(), note_name),
                        );
                    }
                    PhraseAdjustment::ScaleDegree
                    | PhraseAdjustment::SnapToKey
                    | PhraseAdjustment::HarmonicThird => {
                        let channel = self.sound.channels[self.editor_voice];
                        let key = if channel.pitch_mode == music::harmony::PitchMode::Local {
                            channel.key
                        } else {
                            self.sound.key
                        };
                        return (
                            "Key",
                            format!(
                                "{} {}",
                                music::harmony::ROOTS[usize::from(key.root)],
                                key.scale.name()
                            ),
                        );
                    }
                    _ => {}
                }
            }
            return match offset {
                0 => (
                    "Step",
                    format!(
                        "{}/{}   {}",
                        self.step + 1,
                        self.sound.lengths[self.editor_voice],
                        note_name(notes.0[self.step])
                    ),
                ),
                1 if self.editing_levels => (
                    self.step_field.name(),
                    match self.step_field {
                        StepField::Accent => format!(
                            "{}%",
                            self.sound.expression[self.editor_voice].accents.0[self.step]
                        ),
                        StepField::Timing => {
                            let voice = self.editor_voice;
                            let requested = self.sound.expression[voice].timing.pulses(self.step);
                            let rate = self.sound.channels[voice].rate.pulses(voice, true);
                            let actual = music::arrangement::effective_offset(requested, rate);
                            if actual == requested {
                                format!("{actual:+} pulses")
                            } else {
                                format!("{requested:+} (plays {actual:+})")
                            }
                        }
                        StepField::Duration => {
                            match self.sound.expression[self.editor_voice].duration.0[self.step] {
                                0 => "Auto".into(),
                                1 => "1 step".into(),
                                n => format!("{n} steps"),
                            }
                        }
                        StepField::Glide => format!(
                            "{} ms",
                            self.sound.expression[self.editor_voice].glide_ms.0[self.step]
                        ),
                        StepField::Velocity => {
                            match self.sound.expression[self.editor_voice].velocity.0[self.step] {
                                music::pattern::AUTO_VELOCITY => "Auto".into(),
                                v => v.to_string(),
                            }
                        }
                        StepField::Gate => {
                            match self.sound.expression[self.editor_voice].gates.0[self.step] {
                                0 => "Free".into(),
                                percent => format!("{percent}%"),
                            }
                        }
                        StepField::Chance => format!(
                            "{}%",
                            self.sound.expression[self.editor_voice].chance.0[self.step]
                        ),
                        StepField::Ratchets => self.sound.expression[self.editor_voice].ratchets.0
                            [self.step]
                            .to_string(),
                        StepField::Lock(target) => lock_text(
                            target,
                            self.sound.expression[self.editor_voice].locks.lanes()[target as usize]
                                [self.step],
                        ),
                    },
                ),
                1 => (
                    if self.sound.channels[self.editor_voice].sample_slot == 0 {
                        "Model"
                    } else {
                        "Sample"
                    },
                    channel_sound_name(&self.sound.channels[self.editor_voice]),
                ),
                _ => (
                    "Pattern",
                    if self.sound.active_pattern(self.editor_voice).is_none() {
                        "Generated".into()
                    } else {
                        (self.step / 16 * 16
                            ..((self.step / 16 + 1) * 16)
                                .min(self.sound.lengths[self.editor_voice] as usize))
                            .map(|i| if notes.0[i] == 0 { '·' } else { '●' })
                            .collect()
                    },
                ),
            };
        }
        if ROWS[self.row] == Recall {
            if offset == 1 {
                return (
                    "Last recall",
                    self.last_recalled_slot
                        .map_or_else(|| "—".into(), |n| (n + 1).to_string()),
                );
            }
            if offset == 2 {
                return ("Queued", self.queued_label().unwrap_or_else(|| "—".into()));
            }
        }
        let route = self.sound.routes[self.voice][self.route_slot];
        let mapped = self.macros[self.map_bank].as_ref();
        let binding = mapped.and_then(|m| m.bindings.get(self.map_slot));
        match self.relative_row(offset as isize) {
            Row::GestureClock => (
                "Gesture clock",
                if self.sound.gesture.free {
                    "Seconds"
                } else {
                    "Beats"
                }
                .into(),
            ),
            Row::GestureFreeze => (
                "Gesture motion",
                if self.sound.gesture.frozen_tick.is_some() {
                    "Frozen"
                } else {
                    "Moving"
                }
                .into(),
            ),
            Row::GestureTake => (
                "Gesture loop",
                if let Some(v) = self.sound.gesture.live {
                    format!("REC {v}%")
                } else {
                    let points = self
                        .sound
                        .gesture
                        .points
                        .iter()
                        .filter(|&&x| x <= 100)
                        .count();
                    format!(
                        "{} · {}{}",
                        self.gesture_action.label(),
                        points,
                        if self.sound.gesture.reverse {
                            " rev"
                        } else {
                            ""
                        }
                    )
                },
            ),
            Row::InstrumentPattern => (
                "Instrument pattern",
                if self.sound.active_pattern(self.voice).is_some() {
                    "Written"
                } else {
                    "Generator"
                }
                .into(),
            ),
            Row::ChannelCount => ("Channels", self.sound.channel_count.to_string()),
            Row::InstrumentName => (
                "Instrument name",
                if let Some(i) = self
                    .name_cursor
                    .filter(|_| ROWS[self.row] == Row::InstrumentName)
                {
                    format!("{} · {}", i + 1, self.name_draft)
                } else {
                    self.channel_names[self.voice].clone()
                },
            ),
            Row::MapName => (
                "Macro name",
                if let Some(i) = self.name_cursor.filter(|_| ROWS[self.row] == Row::MapName) {
                    format!("{} · {}", i + 1, self.name_draft)
                } else {
                    mapped.map_or("—", |m| m.name.as_str()).into()
                },
            ),
            Row::MapBank => ("Edit macro", ["A", "B"][self.map_bank].into()),
            Row::MapPreset => ("Load macro preset", self.map_preset.name().into()),
            Row::MapMode => (
                "Macro mode",
                if mapped.is_some_and(|m| m.enabled) {
                    "Mapped"
                } else {
                    "Direct"
                }
                .into(),
            ),
            Row::MapSlot => ("Mapping slot", (self.map_slot + 1).to_string()),
            Row::MapEnable => (
                "Mapping enabled",
                if binding.is_some_and(|b| b.enabled) {
                    "On"
                } else {
                    "Off"
                }
                .into(),
            ),
            Row::MapVoice => (
                "Mapping voice",
                binding.map_or_else(
                    || "—".into(),
                    |b| format!("{} · {}", b.voice + 1, self.channel_names[b.voice]),
                ),
            ),
            Row::MapTarget => (
                "Mapping target",
                binding.map_or("—", |b| b.target.descriptor().name).into(),
            ),
            Row::MapStart => (
                "At 0%",
                binding.map_or_else(|| "—".into(), |b| format!("{}%", b.start)),
            ),
            Row::MapEnd => (
                "At 100%",
                binding.map_or_else(|| "—".into(), |b| format!("{}%", b.end)),
            ),
            Row::MapCurve => (
                "Mapping curve",
                binding.map_or("—", |b| b.curve.name()).into(),
            ),
            Row::RouteEnable => (
                "Route enabled",
                if route.enabled { "On" } else { "Off" }.into(),
            ),
            Row::RoutePolarity => (
                "Polarity",
                if route.unipolar {
                    "Unipolar"
                } else {
                    "Bipolar"
                }
                .into(),
            ),
            Row::RouteCurve => ("Response", route.curve.name().into()),
            Row::RouteOffset => ("Offset", format!("{:+}%", route.offset)),
            Row::RouteMinimum => ("Route minimum", format!("{}%", route.limits[0])),
            Row::RouteMaximum => ("Route maximum", format!("{}%", route.limits[1])),
            Row::RouteSlew => (
                "Route smoothing",
                if route.slew_ms == 0 {
                    "Off".into()
                } else {
                    format!("{} ms", route.slew_ms)
                },
            ),
            Row::RouteCombine => ("Combine", route.combine.name().into()),
            Row::RouteSlot => ("Mod route", format!("{} / 2", self.route_slot + 1)),
            Row::RouteSource => ("Source", route.source.name().into()),
            Row::RouteTarget => ("Destination", route.target.descriptor().name.into()),
            Row::RouteDepth => ("Depth", format!("{:+}%", route.depth)),
            Row::RouteBeats if route.source.external() => {
                ("Input number", route.input_port.to_string())
            }
            Row::RouteBeats if route.source.uses_generator() => (
                "Generator input",
                route.generator_voice.map_or_else(
                    || "This instrument".into(),
                    |v| format!("{} {}", v + 1, self.channel_names[usize::from(v)]),
                ),
            ),
            Row::RouteBeats if route.source.is_gate_envelope() => {
                let stage = self.envelope_stage % self.envelope_stages();
                let value = route.envelope[stage];
                (
                    ["Attack", "Decay", "Sustain", "Release"][stage],
                    if stage == 2 {
                        format!("{value}%")
                    } else {
                        format!("{} ms", u16::from(value) * 10)
                    },
                )
            }
            Row::RouteBeats if route.source == music::modulation::Wave::ClockPulse => (
                "Clock division",
                if route.clock_rate.is_auto() {
                    "Track".into()
                } else {
                    route.clock_rate.name().into()
                },
            ),
            Row::RouteBeats if route.source == music::modulation::Wave::SequencePosition => (
                "Track length",
                format!("{} steps", self.sound.lengths[self.voice]),
            ),
            Row::RouteBeats => (
                "Cycle",
                format!(
                    "{} {}{}",
                    route.beats,
                    if route.source == music::modulation::Wave::Gesture && self.sound.gesture.free {
                        "second"
                    } else if route.source == music::modulation::Wave::BarPhase {
                        "bar"
                    } else {
                        "beat"
                    },
                    if route.beats == 1 { "" } else { "s" }
                ),
            ),
            Row::OscMappings => ("OSC mappings", self.osc_mappings.len().to_string()),
            Row::MidiMappings => ("MIDI mappings", self.midi_mappings.len().to_string()),
            Row::ControlRate => (
                "Control rate",
                format!("{} Hz", self.sound.control_rate.hz()),
            ),
            Param(id) => {
                let v = id.value(&self.sound, self.voice);
                let text = match id {
                    Parameter::SampleAttack | Parameter::SampleDecay | Parameter::SampleRelease => {
                        format!("{v} ms")
                    }
                    Parameter::SampleSustain => format!("{v}%"),
                    Parameter::SampleStart | Parameter::SampleEnd => format!("{v}%"),
                    Parameter::Solo | Parameter::VoiceLeading => {
                        if v == 1 {
                            "On".into()
                        } else {
                            "Off".into()
                        }
                    }
                    Parameter::BeatsPerBar | Parameter::BeatUnit => format!(
                        "{}/{}",
                        self.sound.meter.beats,
                        self.sound.meter.unit.denominator()
                    ),
                    Parameter::DelayFreeTime => format!("{} ms", v * 5),
                    Parameter::DelayLowPass | Parameter::LowPass | Parameter::HighPass => {
                        filter_label(id, v)
                    }
                    Parameter::EuclideanHits => {
                        let length = self.sound.lengths[self.voice];
                        match self.sound.channels[self.voice].euclidean_hits {
                            Some(hits) => format!("{}/{}", hits.min(length), length),
                            None => format!(
                                "Auto {}/{}",
                                music::arrangement::DEFAULT_HITS
                                    [self.sound.channels[self.voice].role(self.voice)]
                                .min(length),
                                length
                            ),
                        }
                    }
                    Parameter::Tempo => format!("{v} BPM"),
                    Parameter::Pitch => format!("{v:+} st"),
                    Parameter::Pan => format!("{v:+}"),
                    Parameter::Fm => format!("{v:+}%"),
                    Parameter::Swing
                    | Parameter::DelaySend
                    | Parameter::ReverbSend
                    | Parameter::Decay
                    | Parameter::Lpg
                    | Parameter::DelayFeedback
                    | Parameter::DelayCrossfeed
                    | Parameter::Chorus
                    | Parameter::Saturation
                    | Parameter::Drive
                    | Parameter::Aux => format!("{v}%"),
                    Parameter::RetriggerPitch => {
                        if v == 0 { "Allocate" } else { "Reuse voice" }.into()
                    }
                    Parameter::Polyphony => format!("{v} voices"),
                    _ => id.choice_label(v).unwrap_or_else(|| v.to_string()),
                };
                (id.descriptor().name, text)
            }
            Macro(i) => {
                if let Some(m) = self.macros[i].as_ref().filter(|m| m.enabled) {
                    return (
                        ["Macro A", "Macro B"][i],
                        format!("{} {}%", m.name, m.value),
                    );
                }
                let target = self.assignments[i];
                let value = target.value(&self.sound, self.voice);
                let text = match target {
                    Parameter::Model => MODELS[value as usize].into(),
                    Parameter::Fm => format!("{value:+}%"),
                    Parameter::Decay | Parameter::Lpg | Parameter::Aux => format!("{value}%"),
                    Parameter::DelayLowPass | Parameter::LowPass | Parameter::HighPass => {
                        filter_label(target, value)
                    }
                    Parameter::DelayFeedback
                    | Parameter::DelayCrossfeed
                    | Parameter::Chorus
                    | Parameter::Saturation
                    | Parameter::Drive => {
                        format!("{value}%")
                    }
                    _ => value.to_string(),
                };
                (
                    ["Macro A", "Macro B"][i],
                    format!("{} {}", target.descriptor().name, text),
                )
            }
            Assign(i) => (
                ["Assign A", "Assign B"][i],
                self.assignments[i].descriptor().name.into(),
            ),
            action @ (Capture | Recall) => (
                if action == Capture {
                    "Capture mix"
                } else {
                    "Recall mix"
                },
                format!(
                    "{} · {}",
                    self.scene_slot + 1,
                    if action == Capture {
                        self.capture_mix_scope().label()
                    } else if let Some(scene) = self.mixer_scenes[self.scene_slot] {
                        scene.scope.label()
                    } else {
                        "Empty".into()
                    }
                ),
            ),
            Row::Meters => ("Mixer peaks", "Live".into()),
            AudioBuffer => ("Audio buffer", self.output_buffer.label().into()),
            Row::ProgressionLength => (
                "Progression",
                match self.sound.progression.length {
                    0 => "Off".into(),
                    1 => "1 chord".into(),
                    n => format!("{n} chords"),
                },
            ),
            Row::ChordBars => ("Bars per chord", self.sound.progression.bars.to_string()),
            Row::ChordSlot => ("Edit chord", format!("Slot {}", self.chord_slot + 1)),
            Row::ChordRoot => (
                "Chord root",
                music::harmony::ROOTS[usize::from(
                    (self.sound.key.root + self.sound.progression.chords[self.chord_slot].root)
                        % 12,
                )]
                .into(),
            ),
            Row::ChordQuality => (
                "Chord quality",
                self.sound.progression.chords[self.chord_slot]
                    .quality
                    .name()
                    .into(),
            ),
            Row::RoutedScene => (
                "Route to mix",
                format!(
                    "{} · {}",
                    self.scene_slot + 1,
                    self.scene_slot_state(self.scene_slot)
                ),
            ),
            SceneBars => ("Recall bars", self.scene_bars.to_string()),
            SceneTiming => ("Recall timing", self.scene_timing.name().into()),
            Row::ImportFile => (
                "Import WAV",
                self.import_files
                    .get(self.import_index)
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "No WAV files".into()),
            ),
            Row::ImportNormalize => (
                "Normalize WAV",
                if self.import_normalize { "On" } else { "Off" }.into(),
            ),
            Row::RenderTake => ("Render sample", self.render.take.name().into()),
            Row::RenderEffects => (
                "Render effects",
                if self.render.effects { "Wet" } else { "Dry" }.into(),
            ),
            Row::RenderNote => ("Render note", note_name(self.render.note)),
            Row::RenderSlot => (
                "Destination",
                if self.render_slot == 0 {
                    "Next free".into()
                } else {
                    format!("Slot {:02}", self.render_slot)
                },
            ),
            Row::SamplePreview => (
                "Sample preview",
                crate::sample_import::slot_label(self.sample_slot),
            ),
            Row::MusicalTake => (
                "Performance take",
                if self.musical_recording {
                    "Recording"
                } else {
                    "Ready"
                }
                .into(),
            ),
            Record => ("Record master", "Stereo WAV".into()),
            Row::InstrumentRange => ("Phrase range", self.channel_names[self.voice].clone()),
            Row::PhraseRange => ("Bass phrase range", "Select steps".into()),
            Row::InstrumentSteps => ("Instrument steps", self.step_field.name().into()),
            StepLevels => ("Bass steps", self.step_field.name().into()),
            Seed => ("Seed", self.sound.seed.to_string()),
            Tap => ("Tap tempo", "Right: Views".into()),
            Restart => (
                "Restart",
                if self.stop_at_start {
                    "Stop & rewind"
                } else {
                    "Play from beat 1"
                }
                .into(),
            ),
            Row::InstrumentCapture => ("Capture cycle", self.capture_span.label().into()),
            Row::BassCapture => ("Capture bass", self.capture_span.label().into()),
            Row::PatternMorph => ("Pattern morph", self.morph_time.label()),
            Row::InstrumentLibrary => ("Pattern library", self.channel_names[self.voice].clone()),
            Row::PatternLibrary => ("Bass patterns", "OK to open".into()),
            Presets => ("Sound presets", "OK to open".into()),
            Factory => (
                "Ensemble",
                ENSEMBLES
                    .get(self.ensemble)
                    .map_or("My projects", |entry| entry.0)
                    .into(),
            ),
        }
    }
}

fn lock_text(target: LockTarget, encoded: u8) -> String {
    match encoded.checked_sub(1) {
        Some(value) if target == LockTarget::Model => MODELS[usize::from(value)].into(),
        Some(value) if target == LockTarget::Fm => format!("{:+}%", i16::from(value) - 100),
        Some(value) => format!("{value}%"),
        None => "Off".into(),
    }
}

fn note_name(note: u8) -> String {
    if note == 0 {
        "Rest".into()
    } else {
        midi_note_name(i32::from(note))
    }
}

pub(crate) fn midi_note_name(note: i32) -> String {
    const NOTES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NOTES[note.rem_euclid(12) as usize],
        note.div_euclid(12) - 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::{Assignment, Target};

    #[test]
    fn parameter_edits_record_normalized_values_and_overdub_only_touched_steps() {
        let mut c = Controls {
            voice: 2,
            ..Default::default()
        };
        c.go_to(Row::GestureTake);
        c.sound.routes[2][0].target = Parameter::Pan;
        c.gesture_action = GestureAction::RecordEdits;
        c.button(11);
        assert_eq!(c.gesture_input, Some(Parameter::Pan));
        assert_eq!(c.field(0).0, "Pan");
        c.gesture_tick = 2;
        c.set_parameter(Parameter::Pan, 2, -100);
        c.gesture_tick = 5;
        c.set_parameter(Parameter::Pan, 1, 0);
        c.set_parameter(Parameter::Gain, 2, 65);
        c.set_parameter(Parameter::Pan, 2, 100);
        c.gesture_tick = 9;
        c.button(6);
        assert_eq!(c.sound.channels[2].pan, 0);
        c.button(11);
        let take = c.sound.gesture;
        assert_eq!(
            (take.points[2], take.points[5], take.points[9]),
            (0, 100, 50)
        );
        assert_eq!(take.points.iter().filter(|&&n| n <= 100).count(), 3);
        assert_eq!(take.live, None);
        c.gesture_action = GestureAction::OverdubEdits;
        c.gesture_tick = 13;
        c.button(11);
        c.gesture_tick = 5;
        c.set_parameter(Parameter::Pan, 2, 0);
        c.button(5);
        let mut expected = take;
        expected.points[5] = 50;
        assert_eq!(c.sound.gesture, expected);
        assert_eq!(
            c.sound.routes[2][0].source,
            music::modulation::Wave::Gesture
        );
    }

    #[test]
    fn panel_targets_previous_current_or_next_cycle_without_substitution() {
        let mut c = Controls::default();
        c.sound.lengths[2] = 4;
        let original = c.sound;
        let mut e = music::Ensemble::new(original.seed);
        let mut cycles = Vec::new();
        for step in 0..40 {
            e.tick(step * 2, &original);
            if let Some(cycle) = e.take_cycle(2) {
                cycles.push(cycle);
            }
        }
        for (span, expected) in [
            (CaptureSpan::Previous, 3),
            (CaptureSpan::Current, 4),
            (CaptureSpan::Next, 5),
        ] {
            c = Controls::with_sound(original);
            c.editing = false;
            c.current_cycle = 4;
            c.row = ROWS.iter().position(|r| *r == Row::BassCapture).unwrap();
            c.capture_span = span;
            for cycle in &cycles[..3] {
                c.receive_cycle(*cycle);
            }
            c.button(11);
            for cycle in &cycles[3..expected] {
                c.receive_cycle(*cycle);
            }
            assert!(c.editing);
            let mut reference = original;
            assert!(music::cycle_capture::InstrumentCycle::apply_series(
                &cycles[expected - 1..expected],
                &mut reference
            ));
            assert_eq!(c.sound, reference);
            assert_eq!(c.status, format!("Captured cycle {expected}"));
        }
    }

    #[test]
    fn performance_grid_changes_have_per_instrument_undo_and_durable_references() {
        let mut c = Controls::default();
        let old = c.sound;
        c.set_parameter(Parameter::PhaseOffset, 7, -10);
        assert!(c.phrase_references().is_empty());
        c.voice = 2;
        for id in [
            Parameter::Rotation,
            Parameter::TrackRate,
            Parameter::PhaseOffset,
        ] {
            c.row = ROWS.iter().position(|&row| row == Param(id)).unwrap();
            c.button(3);
        }
        c.row = ROWS
            .iter()
            .position(|&row| row == Param(Parameter::Length))
            .unwrap();
        c.button(11);
        c.set_parameter(Parameter::PhaseOffset, 7, 127);
        assert_eq!(c.sound.lengths[2], 32);
        assert_eq!(c.phrase_references().len(), 2);
        let changed = c.sound;
        for voice in [7, 2] {
            c.open_instrument_editor(voice);
            for _ in 0..if voice == 2 { 4 } else { 1 } {
                c.edit_tool(6);
            }
        }
        assert_eq!(c.sound, old);
        for voice in [7, 2] {
            c.open_instrument_editor(voice);
            for _ in 0..if voice == 2 { 4 } else { 1 } {
                c.edit_tool(7);
            }
        }
        assert_eq!(c.sound, changed);
        // A new project must not inherit either undo stack, even with identical sound.
        let mut project =
            crate::storage::decode_project(include_bytes!("../../../factory/blank.json")).unwrap();
        project.performance = c.sound;
        project.phrase_references = c.phrase_references().clone();
        c.apply_project(project);
        c.open_editor();
        c.edit_tool(6);
        assert_eq!(c.status, "Nothing to undo");
        c.edit_tool(8);
        assert_eq!(
            InstrumentState::capture(&c.sound, 2),
            InstrumentState::capture(&old, 2)
        );
        assert_eq!(c.sound.offsets[7], 127);
    }

    #[test]
    fn saved_references_survive_navigation_and_commit_independently() {
        let mut c = Controls::default();
        c.sound.patterns[2] = Some([48; 16].into());
        c.sound.patterns[1] = Some([60; 16].into());
        let original = c.sound;
        for voice in [2, 1] {
            c.open_instrument_editor(voice);
            c.button(0);
        }
        let mut saved =
            crate::storage::decode_project(include_bytes!("../../../factory/blank.json")).unwrap();
        saved.performance = c.sound;
        saved.phrase_references = c.phrase_references().clone();
        let decoded = crate::storage::decode_project(&serde_json::to_vec(&saved).unwrap()).unwrap();
        c.apply_project(decoded);
        c.open_editor();
        c.edit_tool(8);
        assert_eq!(c.sound.patterns[2], original.patterns[2]);
        assert_ne!(c.sound.patterns[1], original.patterns[1]);
        c.edit_tool(6);
        assert_eq!(c.sound.patterns[2], saved.performance.patterns[2]);
        c.edit_tool(9);
        c.open_instrument_editor(1);
        c.edit_tool(8);
        assert_eq!(c.sound.patterns[1], original.patterns[1]);
        c.open_editor();
        c.button(0);
        c.edit_tool(8);
        assert_eq!(c.sound.patterns[2], saved.performance.patterns[2]);
        let mut invalid = saved;
        invalid
            .phrase_references
            .insert(0, invalid.phrase_references[&3]);
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn loading_a_hybrid_phrase_preserves_the_ensemble_and_undo_reference() {
        use music::pattern::{InstrumentPhrase, PatternSource};
        let mut controls = Controls::default();
        controls.sound.channels[0].gain = 27;
        let original = controls.sound;
        let mut donor = crate::storage::decode_project(ENSEMBLES[2].1)
            .unwrap()
            .performance;
        donor.channels[2].pattern_source = PatternSource::GeneratedRhythm;
        donor.patterns[2].get_or_insert_default().0[127] = 45;
        donor.expression[2].ratchets.0[127] = 4;
        donor.expression[2].locks.timbre.0[127] = 81;
        donor.offsets[2] = 3;
        let phrase = InstrumentPhrase::capture(&donor, 2);
        controls.load_pattern(2, phrase);
        assert_eq!(InstrumentPhrase::capture(&controls.sound, 2), phrase);
        let mut restored = controls.sound;
        InstrumentPhrase::capture(&original, 2).apply(&mut restored, 2);
        assert_eq!(restored, original);
        controls.button(5);
        controls.button(6);
        assert_eq!(controls.sound, original);
        controls.button(7);
        assert_eq!(InstrumentPhrase::capture(&controls.sound, 2), phrase);
    }

    #[test]
    fn capturing_opens_an_editable_reference_and_undo_resumes_the_generator() {
        let mut c = Controls::default();
        c.sound.lengths[2] = 4;
        let original = c.sound;
        let mut ensemble = music::Ensemble::new(original.seed);
        for step in 0..8 {
            ensemble.tick(step, &original);
        }
        c.row = ROWS.iter().position(|r| *r == Row::BassCapture).unwrap();
        c.button(3);
        c.button(11);
        assert!(c.waiting_for_cycle);
        assert!(c.receive_cycle(ensemble.take_cycle(2).unwrap()));
        assert!(c.editing);
        let captured = c.sound;
        assert!(captured.patterns[2].is_some());
        c.button(0);
        c.button(5);
        c.button(6);
        assert_eq!(c.sound, captured);
        c.button(6);
        assert_eq!(c.sound, original);
        c.button(7);
        assert_eq!(c.sound, captured);
    }

    #[test]
    fn group_picker_reaches_every_scope_and_keeps_unconfirmed_edits_out_of_the_scene() {
        use music::scene::MixScope;
        let mut c = Controls {
            row: ROWS.iter().position(|r| *r == Capture).unwrap(),
            ..Default::default()
        };
        let sound = c.sound;
        for wanted in MixScope::OPTIONS {
            c.button(9);
            let saved = c.mixer_scenes;
            for group in MixScope::GROUPS {
                c.button(if wanted.includes(group) { 3 } else { 2 });
                c.button(1);
            }
            c.button(11);
            assert_eq!(c.mixer_scenes, saved);
            assert_eq!(c.capture_mix_scope(), wanted);
            c.button(11);
            assert_eq!(c.mixer_scenes[c.scene_slot].unwrap().scope, wanted);
        }
        let saved = c.mixer_scenes;
        c.button(9);
        c.button(6);
        c.button(2);
        c.button(11);
        assert!(c.group_editor.is_some());
        c.button(7);
        assert_eq!(c.field(2).1, "9 / 9");
        c.button(4);
        assert!(c.group_editor.is_none());
        assert_eq!(c.mixer_scenes, saved);
        assert_eq!(c.capture_mix_scope(), saved[c.scene_slot].unwrap().scope);
        assert_eq!(c.sound, sound);
    }

    #[test]
    fn copying_a_scene_preserves_its_scope_the_live_mix_and_an_existing_recall() {
        let mut c = Controls {
            row: ROWS.iter().position(|row| *row == Recall).unwrap(),
            ..Controls::default()
        };
        c.button(9);
        assert!(c.scene_copy_to.is_none());
        let mut scene = MixerScene::capture(&c.sound);
        scene.scope = music::scene::MixScope::Effects;
        c.mixer_scenes[0] = Some(scene);
        c.sound.reverb = 94;
        let live = c.sound;
        c.scene_timing = music::scene::RecallTime::Bar;
        c.button(11);
        let queued = c.queued_scene.unwrap().id;
        c.button(9);
        assert_eq!(c.scene_copy_to, Some(1));
        c.button(2);
        assert_eq!(c.scene_copy_to, Some(3));
        c.button(5);
        assert_eq!(c.scene_slot, 0);
        assert!(c.mixer_scenes[3].is_none());
        c.button(9);
        c.button(11);
        assert_eq!(c.scene_slot, 1);
        assert_eq!(c.mixer_scenes[1], Some(scene));
        assert_eq!(c.queued_scene.unwrap().id, queued);
        assert_eq!(c.sound, live);
        c.row = ROWS.iter().position(|row| *row == Capture).unwrap();
        c.button(11);
        assert_ne!(c.mixer_scenes[1], Some(scene));
        assert_eq!(c.mixer_scenes[0], Some(scene));
    }

    #[test]
    fn holding_a_timed_scene_keeps_live_edits_and_rejects_late_progress() {
        let mut c = Controls {
            row: ROWS.iter().position(|row| *row == Recall).unwrap(),
            scene_timing: music::scene::RecallTime::Fade,
            scene_bars: 4,
            ..Default::default()
        };
        let mut target = MixerScene::capture(&c.sound);
        target.scope = music::scene::MixScope::Effects;
        c.mixer_scenes[0] = Some(target);
        c.button(11);
        let q = c.queued_scene.unwrap();
        assert_eq!(q.boundaries, 4);
        assert_eq!(c.ok_label(), "OK: Hold");
        let mut midway = c.sound;
        midway.reverb = 53;
        let mut mix = MixerScene::capture(&midway);
        mix.scope = target.scope;
        c.sound.channels[0].pan = -71;
        assert!(c.observe_scene_fade(q.id, 42, mix));
        assert_eq!(c.field(2).1, "1 · 42%");
        c.button(11);
        assert!(c.queued_scene.is_none());
        assert!(!c.observe_scene_fade(q.id, 100, target));
        assert!(!c.finish_recall(q.id));
        assert_eq!(c.sound.reverb, 53);
        assert_eq!(c.sound.channels[0].pan, -71);
    }

    #[test]
    fn manual_scene_blend_keeps_start_and_target_and_schedules_only_mutes() {
        let mut c = Controls::default();
        c.sound.running = true;
        c.sound.channels[0].pan = -70;
        let start = c.sound;
        let mut target = start;
        target.channels[0].pan = 30;
        target.channels[0].mute = !start.channels[0].mute;
        target.channels[0].gain = 7;
        c.mixer_scenes[0] = Some(MixerScene::capture(&target));
        c.row = ROWS.iter().position(|row| *row == Recall).unwrap();
        c.button(8);
        c.button(7);
        let first = c.queued_scene.unwrap();
        assert_eq!(first.timing, music::scene::RecallTime::Bar);
        c.button(7);
        assert_eq!(c.queued_scene.unwrap().id, first.id);
        c.button(6);
        assert!(c.queued_scene.is_none() && !c.finish_recall(first.id));
        assert_eq!(c.sound, start);
        for _ in 0..10 {
            c.button(3);
        }
        assert_eq!(c.sound.channels[0].pan, -20);
        c.button(7);
        let end = c.queued_scene.unwrap();
        c.sound.tempo += 1;
        assert!(c.finish_recall(end.id));
        target.tempo += 1;
        assert_eq!(c.sound, target);
        c.button(6);
        let back = c.queued_scene.unwrap();
        c.button(11);
        assert!(c.scene_blend.is_none() && c.finish_recall(back.id));
        assert_eq!(
            c.sound,
            Performance {
                tempo: target.tempo,
                ..start
            }
        );
        assert_eq!(c.mixer_scenes[0], Some(MixerScene::capture(&target)));
    }

    #[test]
    fn newer_queued_scene_wins_and_preserves_edits_to_the_phrase() {
        let mut c = Controls {
            scene_timing: music::scene::RecallTime::Beat,
            ..Default::default()
        };
        c.mixer_scenes[0] = Some(MixerScene::capture(&c.sound));
        c.sound.channels[0].gain = 33;
        c.mixer_scenes[1] = Some(MixerScene::capture(&c.sound));
        c.sound.channels[0].gain = 19;
        c.row = ROWS.iter().position(|row| *row == Recall).unwrap();
        c.button(11);
        let first = c.queued_scene.unwrap().id;
        c.button(3);
        assert_eq!(c.field(2).1, "1 · Next beat");
        c.button(11);
        let second = c.queued_scene.unwrap().id;
        assert!(!c.finish_recall(first));
        assert_eq!(c.sound.channels[0].gain, 19);
        c.sound.patterns[2] = Some([57; 16].into());
        c.button(3);
        assert!(c.finish_recall(second));
        assert_eq!(c.field(1).1, "2");
        assert_eq!(c.field(2).1, "—");
        assert_eq!(c.sound.channels[0].gain, 33);
        assert_eq!(c.sound.patterns[2].unwrap().0[0], 57);
        assert!(!c.finish_recall(second));
    }

    #[test]
    fn custom_note_editor_keeps_local_and_global_scales_independent() {
        use music::harmony::{PitchClasses, Scale};
        let mut controls = Controls {
            voice: 2,
            row: ROWS
                .iter()
                .position(|r| *r == Param(Parameter::LocalScale))
                .unwrap(),
            ..Controls::default()
        };
        controls.sound.channels[2].key.scale = Scale::Custom;
        for key in [11, 7, 1] {
            controls.button(key);
        }
        assert_eq!(controls.sound.channels[2].key.custom, PitchClasses::ROOT);
        assert!(controls.status.contains("at least one"));
        for key in [3, 0, 4] {
            controls.button(key);
        }
        assert_eq!(controls.sound.channels[2].key.custom.bits(), 3);
        assert_eq!(controls.sound.key.custom, PitchClasses::MINOR);
        assert!(controls.scale_degree.is_none());
    }

    #[test]
    fn patch_lock_toggles_from_live_value_and_follows_phrase_edits() {
        let mut controls = Controls::default();
        controls.sound.patterns[2] = Some([36; 16].into());
        controls.row = ROWS.iter().position(|row| *row == StepLevels).unwrap();
        controls.step_field = StepField::Lock(LockTarget::Timbre);
        controls.button(11);
        controls.button(11);
        let live = controls.sound.channels[2].timbre;
        controls.button(0);
        assert_eq!(
            controls.sound.expression[2].locks.at(0),
            [None, Some(live + 1), None, None, None, None, None, None]
        );
        controls.button(11);
        assert_eq!(controls.sound.expression[2].locks.at(0), [None; 8]);
        controls.button(5);
        controls.button(6);
        controls.button(3);
        assert_eq!(controls.sound.expression[2].locks.at(1)[1], Some(live + 1));
        assert_eq!(controls.sound.channels[2].timbre, live);
    }

    #[test]
    fn lock_editor_uses_each_registered_range_and_preserves_the_saved_patch() {
        let mut c = Controls::default();
        c.sound.patterns[2] = Some([48; 16].into());
        c.sound.channels[2].shaping.fm = -37;
        let channel = c.sound.channels[2];
        for target in LockTarget::ALL {
            c.row = ROWS.iter().position(|row| *row == StepLevels).unwrap();
            c.step_field = StepField::Lock(target);
            c.button(11);
            c.button(11);
            let id = target.parameter();
            let desc = id.descriptor();
            let encoded = (id.value(&c.sound, 2) - desc.min) as u8;
            assert_eq!(
                c.sound.expression[2].locks.at(0)[target as usize],
                Some(encoded)
            );
            for _ in 0..22 {
                c.button(8);
            }
            assert_eq!(
                c.sound.expression[2].locks.at(0)[target as usize],
                Some((desc.max - desc.min) as u8)
            );
            c.button(11);
            assert!(c.sound.expression[2].locks.is_empty());
            assert_eq!(c.sound.channels[2], channel);
            c.button(4);
        }
    }

    #[test]
    fn probability_edit_rotates_with_note_and_keeps_accent_independent() {
        let mut controls = Controls::default();
        controls.sound.patterns[2] = Some([36; 16].into());
        controls.row = ROWS.iter().position(|row| *row == StepLevels).unwrap();
        for key in [3, 11, 7, 1, 5, 3] {
            controls.button(key);
        }
        assert_eq!(controls.sound.expression[2].chance.0[..2], [100, 89]);
        assert_eq!(controls.sound.expression[2].accents, Default::default());
        controls.button(6);
        assert_eq!(controls.sound.expression[2].chance.0[..2], [89, 100]);
        controls.button(8);
        assert_eq!(controls.sound.expression[2].chance, Default::default());
    }

    #[test]
    fn step_accents_follow_notes_through_transforms_and_undo() {
        let mut controls = Controls::default();
        controls.sound.lengths[2] = 3;
        controls.sound.patterns[2] =
            Some([36, 40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].into());
        controls.row = ROWS.iter().position(|r| *r == StepLevels).unwrap();
        controls.button(11);
        controls.button(7);
        controls.button(1);
        assert_eq!(controls.sound.expression[2].accents.0[0], 77);
        controls.button(5);
        controls.button(3);
        assert_eq!(controls.sound.patterns[2].unwrap().0[..3], [0, 36, 40]);
        assert_eq!(controls.sound.expression[2].accents.0[..3], [88, 77, 88]);
        controls.button(6);
        controls.button(6);
        assert_eq!(controls.sound.expression[2].accents.0[0], 78);
        controls.button(7);
        controls.button(7);
        controls.button(0);
        assert_eq!(controls.sound.expression[2].accents.0[..3], [88, 77, 88]);
        controls.button(8);
        assert_eq!(controls.sound.expression[2].accents, Default::default());
    }

    #[test]
    fn factory_selection_only_applies_on_ok_and_loads_an_editable_copy() {
        for (index, (_, bytes)) in ENSEMBLES.iter().enumerate() {
            let mut controls = Controls::default();
            controls.button(0);
            for _ in 0..index {
                controls.button(3);
            }
            assert_eq!(controls.sound, Performance::default());
            controls.button(11);
            assert!(controls.live_overview());
            controls.button(11);
            assert!(controls.editing);
            let mut expected = crate::storage::decode_project(bytes).unwrap();
            expected.performance.restart = 1;
            assert_eq!(controls.sound, expected.performance);
            assert_eq!(controls.mixer_scenes, expected.mixer_scenes);
            assert_eq!(controls.assignments, expected.assignments);
            controls.button(0);
            assert_ne!(controls.sound.patterns[2], expected.performance.patterns[2]);
        }
    }

    #[test]
    fn xy_take_overdubs_selected_slots_and_clears_independently() {
        let mut c = Controls {
            xy_pad: true,
            ..Default::default()
        };
        c.sound.gesture.points[3] = 72;
        let scalar = c.sound.gesture;
        c.sound.routes[0][0].beats = 2;
        c.button(7); // Record the initial center.
        c.move_pad([25, 70], 8);
        c.move_pad([80, 10], 16);
        c.button(7); // Loop.
        assert_eq!(c.pad_position(10), [25, 70]);
        let take = c.sound.xy_loop;
        c.gesture_tick = 18;
        c.button(8);
        c.move_pad([5, 95], 18);
        c.button(5);
        assert!(!c.xy_pad);
        assert!(c.sound.xy_loop.playing);
        assert_eq!(c.pad_position(19), [5, 95]);
        assert_eq!(c.sound.xy_loop.points[4], take.points[4]);
        c.xy_pad = true;
        c.button(9); // Hold the current pair.
        assert!(!c.sound.xy_loop.playing);
        assert_eq!(c.pad_position(0), [5, 95]);
        c.button(9);
        c.sound.gesture.reverse = true;
        c.sound.gesture.frozen_tick = Some(22);
        assert_eq!(c.pad_position(100), [25, 70]);
        c.sound.gesture = scalar;
        c.button(4);
        c.row = ROWS.iter().position(|r| *r == Row::GestureTake).unwrap();
        c.gesture_action = GestureAction::ClearXy;
        c.button(11);
        assert_eq!(c.sound.xy_loop, Default::default());
        assert_eq!(c.sound.gesture, scalar);
    }

    #[test]
    fn range_tools_preserve_hidden_steps_rests_and_reference() {
        for voice in 0..VOICES {
            let mut c = Controls {
                voice,
                row: ROWS
                    .iter()
                    .position(|row| *row == Row::InstrumentRange)
                    .unwrap(),
                ..Controls::default()
            };
            c.sound.lengths[voice] = 21;
            let notes = &mut c.sound.patterns[voice].get_or_insert_default().0;
            notes[15..22].copy_from_slice(&[42, 127, 0, 48, 45, 41, 57]);
            c.sound.expression[voice].ratchets.0[16..19].copy_from_slice(&[2, 3, 4]);
            c.sound.expression[voice].accents.0[16..19].copy_from_slice(&[97, 34, 16]);
            c.sound.expression[voice].chance.0[16..19].copy_from_slice(&[6, 53, 88]);
            c.sound.expression[voice].locks.timbre.0[16..19].copy_from_slice(&[21, 0, 99]);
            let original = c.sound;
            for button in [11, 8, 1, 2, 2, 1, 3, 11, 0] {
                c.button(button);
            }
            // Steps 17–19, octave up. The highest note saturates and the rest is retained.
            let mut expected = original;
            expected.patterns[voice].as_mut().unwrap().0[18] = 60;
            assert_eq!(c.sound, expected);
            for (operation, direction) in [(1, 0), (2, 1), (3, 0)] {
                for code in [4, 3, 11, direction] {
                    c.button(code);
                }
                match operation {
                    1 => {
                        expected.expression[voice].accents.0[16..19].copy_from_slice(&[100, 34, 26])
                    }
                    2 => expected.expression[voice].chance.0[16..19].copy_from_slice(&[0, 53, 78]),
                    _ => expected.expression[voice].ratchets.0[16..19].copy_from_slice(&[3, 3, 4]),
                }
                assert_eq!(c.sound, expected);
            }
            c.button(11);
            assert_eq!(
                &c.sound.expression[voice].locks.timbre.0[16..19],
                &[99, 0, 21]
            );
            c.button(6);
            assert_eq!(c.sound, expected);
            c.button(8);
            assert_eq!(c.sound, original);
            // All steps and one-step selection remain reachable at either length limit.
            for length in [1, 128] {
                c.sound.lengths[voice] = length;
                c.open_instrument_editor(voice);
                c.choosing_range = true;
                for _ in 0..9 {
                    c.button(8);
                }
                assert_eq!(c.phrase_start, usize::from(length) - 1);
                c.button(6);
                assert_eq!((c.phrase_start, c.phrase_end), (0, usize::from(length) - 1));
            }
        }
    }

    #[test]
    fn octave_distribution_and_harmonic_third_share_recoverable_history() {
        for voice in 0..VOICES {
            let mut panel = Controls {
                voice,
                row: ROWS
                    .iter()
                    .position(|r| *r == Row::InstrumentRange)
                    .unwrap(),
                ..Default::default()
            };
            panel.sound.channels[voice].pitch_mode = music::harmony::PitchMode::Global;
            panel.sound.key.root = 2;
            panel.sound.lengths[voice] = 7;
            let phrase = panel.sound.patterns[voice].get_or_insert_default();
            phrase.0[..7].copy_from_slice(&[127, 0, 120, 67, 0, 63, 24]);
            let original = panel.sound;
            let tool = music::transform::PhraseAdjustment::OctaveDistribution as usize;
            for code in [11, 1, 1]
                .into_iter()
                .chain(std::iter::repeat_n(3, tool))
                .chain([11, 0])
            {
                panel.button(code);
            }
            let mut distributed = original;
            distributed.patterns[voice].as_mut().unwrap().0[5] = 75;
            assert_eq!(panel.sound, distributed);
            for code in [4, 3, 11, 0] {
                panel.button(code);
            }
            let mut harmonized = distributed;
            harmonized.patterns[voice].as_mut().unwrap().0[..7]
                .copy_from_slice(&[127, 0, 123, 70, 0, 79, 27]);
            assert_eq!(panel.sound, harmonized);
            for (code, expected) in [
                (6, distributed),
                (6, original),
                (7, distributed),
                (7, harmonized),
                (8, original),
            ] {
                panel.button(code);
                assert_eq!(panel.sound, expected);
            }
        }
    }

    #[test]
    fn kick_events_keep_their_phase_while_using_phrase_tools() {
        let mut panel = Controls::default();
        panel.open_editor();
        let mut live = music::Ensemble::new(3576);
        let mut reference = music::Ensemble::new(3576);
        let unchanged = panel.sound;
        for tick in 0..96 {
            match tick {
                3 => panel.button(6),
                5 => panel.button(5),
                8 => panel.button(3),
                15 => panel.button(0),
                23 => panel.button(6),
                29 => panel.button(7),
                37 => panel.button(8),
                _ => {}
            }
            let actual = live.tick(tick, &panel.sound);
            let expected = reference.tick(tick, &unchanged);
            for channel in [0, 1, 3] {
                assert_eq!(actual[channel], expected[channel]);
            }
            assert_eq!(actual[0].is_some(), tick % 4 == 0);
        }
    }

    #[test]
    fn tools_preserve_other_tracks_and_branch_after_undo() {
        let mut panel = Controls::default();
        let original = panel.sound;
        panel.button(11);
        panel.button(6);
        panel.button(8);
        panel.button(5);
        panel.button(6);
        assert_eq!(panel.sound.channels, original.channels);
        panel.button(6);
        assert_eq!(panel.sound, original);
        panel.button(7);
        let phrase = panel.sound;
        panel.button(3);
        assert_eq!(panel.sound.patterns[2].unwrap().0[1], 36);
        panel.button(7);
        assert_eq!(panel.status, "Nothing to redo");
        panel.button(9);
        let reference = panel.sound;
        panel.button(0);
        panel.button(11);
        assert_eq!(panel.sound.patterns[2].unwrap().0[14], 37);
        panel.button(8);
        assert_eq!(panel.sound, reference);
        panel.button(6);
        assert_eq!(panel.sound.patterns[2].unwrap().0[14], 37);
        assert_eq!(panel.sound.channels, phrase.channels);
        assert!(panel.sound.running);
    }

    #[test]
    fn choosing_stop_and_rewind_requires_ok_and_play_resumes_from_reset() {
        let mut panel = Controls::default();
        panel.button(1);
        panel.button(1);
        let prior = panel.sound;
        panel.button(3);
        assert_eq!(panel.sound, prior);
        assert_eq!(panel.ok_label(), "OK: Stop");
        panel.button(11);
        assert!(!panel.sound.running);
        assert_eq!(panel.sound.restart, prior.restart + 1);
        panel.button(5);
        assert!(panel.sound.running);
        assert_eq!(panel.sound.restart, prior.restart + 1);
        panel.button(2);
        panel.button(11);
        assert!(panel.sound.running);
        assert_eq!(panel.sound.restart, prior.restart + 2);
    }

    #[test]
    fn panel_macro_and_command_address_the_same_voice_parameter() {
        let mut panel = Controls::default();
        panel.button(6);
        for _ in 0..10 {
            panel.button(1);
        }
        let before = panel.sound;
        panel.button(3);
        for _ in 0..5 {
            panel.button(1);
        }
        panel.button(3);
        let mut command = before;
        command.assign(
            1,
            Assignment {
                target: Target::Morph,
                value: before.channels[1].morph + 2,
            },
        );
        command.macro_inputs[0] = command.channels[1].morph;
        assert_eq!(panel.sound, command);
        assert_eq!(
            Parameter::Morph.value(&command, 1),
            i16::from(before.channels[1].morph) + 2
        );
    }
}
