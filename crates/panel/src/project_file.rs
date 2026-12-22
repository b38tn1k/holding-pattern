//! Versioned panel project slot. Only the UI thread performs file I/O.
use super::{Controls, bass_file};
use crate::storage::{autosave_project, commit_project, restore_project};
use music::project::Project;

use std::io;

pub(super) fn snapshot(controls: &Controls) -> Project {
    let mut performance = music::Performance {
        macro_targets: Default::default(),
        restart: 0,
        ..controls.sound
    };
    if let Some(browser) = &controls.library {
        browser.restore_preview(&mut performance);
    }
    Project {
        loop_banks: controls.pad.banks.clone(),
        pad_tracks: controls.pad.tracks,
        touch_grid_pulses: (controls.pad.grid != 0)
            .then_some(crate::play_pad::GRIDS[controls.pad.grid].0),
        version: music::project::PROJECT_VERSION,
        active_morph: controls
            .library
            .as_ref()
            .and_then(|b| b.active_morph(controls.playback.as_ref().map(|(_, p)| p))),
        playback: controls
            .playback
            .filter(|(restart, saved)| {
                *restart == controls.sound.restart && saved.generators.seed() == performance.seed
            })
            .map(|(_, mut saved)| {
                saved.sweep = None;
                saved
            }),
        name: controls.project_name.clone(),
        channel_names: controls.channel_names.clone(),
        mixer_scenes: controls.mixer_scenes,
        scene_patterns: controls.scene_patterns.clone(),
        routed_phrases: controls.routed_phrases(),
        phrase_references: controls.phrase_references().clone(),
        input_mappings: controls.input_mappings.clone(),
        midi_mappings: controls.midi_mappings.clone(),
        osc_mappings: controls.osc_mappings.clone(),
        gpio_mappings: controls.gpio_mappings.clone(),
        gpio_transport: controls.gpio_transport,
        gpio_scenes: controls.gpio_scenes,
        scene_chain: controls.scene_chain.clone(),
        scene_timing: controls.scene_timing,
        scene_bars: controls.scene_bars,
        reference_scene: controls.reference_scene,
        arrangement_actions: controls.arrangement_actions,
        generator_targets: controls.generator_targets,
        voice_targets: controls.voice_targets,
        performance,
        macros: controls.macros.clone(),
        assignments: controls.assignments,
    }
}

pub(super) fn load(controls: &mut Controls) -> io::Result<&'static str> {
    match restore_project(&crate::storage::data_dir()?) {
        Ok((project, status)) => {
            controls.apply_project(project);
            Ok(status)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let (notes, model) = bass_file::load()?;
            controls.sound.patterns[2] = Some(notes.into());
            controls.sound.channels[2].engine = model;
            Ok("Loaded bass phrase")
        }
        Err(e) => Err(e),
    }
}

pub(super) fn autosave(project: &Project) -> io::Result<()> {
    autosave_project(&crate::storage::data_dir()?, project)
}

pub(super) fn save(controls: &Controls) -> io::Result<()> {
    commit_project(&crate::storage::data_dir()?, &snapshot(controls))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{AUTOSAVE, SAVED, read_project, write_project};
    use music::Parameter;
    use std::fs;

    #[test]
    fn loop_versions_survive_reload_with_independent_pitch_and_y_assignments() {
        use crate::play_pad::Phrase;
        use music::jam::Axis;
        let mut c = Controls::default();
        c.voice = 2;
        let mut take = Phrase {
            voice: 2,
            ..Default::default()
        };
        take.notes[8] = 55;
        take.motion.axis = Axis::Cutoff;
        take.motion.secondary = Some(Axis::DelaySend);
        take.motion.strokes.record(192 * 256, 55);
        take.motion.strokes.record(210 * 256, 0);
        take.motion.sample(192, 30);
        take.motion.finish();
        c.keep_capture(take);
        let first = c.pad.banks[2][1];
        take.motion_only = true;
        take.motion.axis = Axis::ReverbSend;
        take.motion.sample(192, 87);
        c.keep_capture(take);
        assert_eq!(c.sound.jam.slots[2], 3);
        c.pad.scene_keep = 1;
        c.loop_scene_button(12);
        c.apply_project(
            crate::storage::decode_project(&serde_json::to_vec(&snapshot(&c)).unwrap()).unwrap(),
        );
        assert_eq!(c.pad.banks[2][1], first);
        let revised = c.pad.banks[2][2].motion.unwrap();
        assert_eq!(revised.strokes, first.motion.unwrap().strokes);
        assert_eq!((revised.axis, revised.value(192)), (Axis::ReverbSend, 87));
        assert!(c.scene_patterns[0].as_ref().unwrap().uses_loop(2, 3));
        let mut other = c.sound;
        other.jam.stopped = 5;
        c.scene_patterns[0]
            .as_ref()
            .unwrap()
            .apply_track(&mut other, 0);
        c.scene_patterns[0]
            .as_ref()
            .unwrap()
            .apply_track(&mut other, 2);
        assert_eq!(other.jam.stopped, 1);
    }

    #[test]
    fn arrangement_assignments_round_trip_and_reject_invalid_slots() {
        let mut c = Controls::default();
        let mut project = snapshot(&c);
        let assignments = [Some(4), None, Some(1), Some(4)];
        project.arrangement_actions = assignments;
        let encoded = serde_json::to_vec(&project).unwrap();
        c.apply_project(crate::storage::decode_project(&encoded).unwrap());
        assert_eq!(snapshot(&c).arrangement_actions, assignments);
        for invalid in [0, 5] {
            project.arrangement_actions[1] = Some(invalid);
            assert!(project.validate().is_err());
        }
    }

    #[test]
    fn reference_assignment_round_trips_and_rejects_out_of_range_slots() {
        let mut c = Controls::default();
        let mut project = snapshot(&c);
        for slot in [None, Some(1), Some(4)] {
            project.reference_scene = slot;
            let encoded = serde_json::to_vec(&project).unwrap();
            c.apply_project(crate::storage::decode_project(&encoded).unwrap());
            assert_eq!(snapshot(&c).reference_scene, slot);
        }
        for slot in [0, 5] {
            project.reference_scene = Some(slot);
            assert!(project.validate().is_err());
        }
    }

    #[test]
    fn routed_phrase_recovery_preserves_edits_and_partially_switched_tracks() {
        use music::{
            pattern::Pattern,
            scene::{MixScope, MixerScene, RoutedBlend},
            scene_patterns::{RoutedPhrases, ScenePatterns},
        };
        let mut c = Controls::default();
        let mut project = snapshot(&c);
        let s = &mut project.performance;
        let scope = MixScope::Generators.union(MixScope::Phrases);
        let mix = MixerScene::capture_scoped(s, scope);
        s.channels[1].rotation = 7;
        let destination = MixerScene::capture_scoped(s, scope);
        s.channels[1].rotation = 0;
        s.routed_blend = Some(RoutedBlend {
            start: mix,
            target: destination,
            slot: 1,
        });
        let start = ScenePatterns::capture(s);
        s.patterns[0] = Some(Pattern::default());
        s.patterns[0].as_mut().unwrap().0[0] = 36;
        let target = ScenePatterns::capture(s);
        s.patterns[0].as_mut().unwrap().0[0] = 39;
        project.routed_phrases = Some(RoutedPhrases {
            start: start.into(),
            target: target.into(),
            target_mask: 1,
        });
        let bytes = serde_json::to_vec(&project).unwrap();
        c.apply_project(crate::storage::decode_project(&bytes).unwrap());
        let bank = c.blend_request.take().unwrap();
        assert_eq!(bank.target_mask, 1);
        let mut progress = crate::audio::PatternProgress {
            sequence: 1,
            ..Default::default()
        };
        progress.changed[1] = 1;
        progress.slots[1] = 1;
        assert!(c.receive_blend_phrases(bank.id, progress));
        let saved = snapshot(&c);
        assert_eq!(saved.performance.channels[1].rotation, 7);
        let again = crate::storage::decode_project(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert!(again.routed_phrases == saved.routed_phrases);
        assert_eq!(saved.routed_phrases.unwrap().target_mask, 3);
        assert_eq!(saved.performance.patterns[0].unwrap().0[0], 39);
        project.performance.routed_blend = None;
        assert!(project.validate().is_err());
    }

    #[test]
    fn project_errors_identify_the_version_channel_or_reference() {
        use crate::storage::decode_project;
        for (bytes, expected) in [
            ("{", "Invalid project JSON"),
            (
                r#"{"version":8,"new_schema":[]}"#,
                "Use v1–7 project (got v8)",
            ),
            (r#"{"version":"7"}"#, "missing or invalid project version"),
            ("[]", "missing or invalid project version"),
        ] {
            let error = decode_project(bytes.as_bytes()).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(error.to_string().contains(expected));
        }
        let mut project = snapshot(&Controls::default());
        let voice = 6;
        project.performance.channels[voice].accent_depth = 125;
        let detail = "Ch 7 Accent variation: 125 (0–100)";
        assert_eq!(project.validate().unwrap_err().to_string(), detail);
        let reference = music::project::InstrumentState::capture(&project.performance, voice);
        project.phrase_references.insert(7, reference);
        project.performance.channels[voice].accent_depth = 0;
        assert_eq!(
            project.validate().unwrap_err().to_string(),
            format!("Reference: {detail}")
        );
    }

    #[test]
    fn restart_selects_the_last_complete_checkpoint() {
        let dir = std::env::temp_dir().join(format!("pulse-recovery-{}", std::process::id()));
        let mut project = snapshot(&Controls::default());
        commit_project(&dir, &project).unwrap();
        let original = project.performance;
        project.performance.tempo = 152;
        fs::write(dir.join(".pulse-interrupted.tmp"), b"{").unwrap();
        assert_eq!(restore_project(&dir).unwrap().0.performance, original);
        write_project(&dir.join(AUTOSAVE), &project).unwrap();
        assert_eq!(
            restore_project(&dir).unwrap().0.performance,
            project.performance
        );
        assert_eq!(
            read_project(&dir.join(SAVED)).unwrap().performance,
            original
        );
        fs::write(dir.join(AUTOSAVE), b"{").unwrap();
        let (fallback, status) = restore_project(&dir).unwrap();
        assert_eq!(fallback.performance, original);
        assert!(status.contains("failed"));
        commit_project(&dir, &project).unwrap();
        assert!(!dir.join(AUTOSAVE).exists());
        assert_eq!(
            restore_project(&dir).unwrap().0.performance,
            project.performance
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reject_invalid_channel_counts_and_partial_legacy_arrays() {
        let mut project = snapshot(&Controls::default());
        for count in [0, 9] {
            project.performance.channel_count = count;
            assert!(project.validate().is_err());
        }
        let mut legacy: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../factory/blank.json")).unwrap();
        legacy["performance"]["channels"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(crate::storage::decode_project(&serde_json::to_vec(&legacy).unwrap()).is_err());
    }

    #[test]
    fn instrument_names_are_validated_and_older_projects_gain_role_names() {
        let mut project = snapshot(&Controls::default());
        let mut json = serde_json::to_value(&project).unwrap();
        json.as_object_mut().unwrap().remove("channel_names");
        let restored = crate::storage::decode_project(&serde_json::to_vec(&json).unwrap()).unwrap();
        assert_eq!(
            restored.channel_names[..4],
            ["Kick", "Hats", "Bass", "Strings"]
        );
        for invalid in ["", "  ", "Name\n", "abcdefghijklmnopq"] {
            project.channel_names[0] = invalid.into();
            assert!(project.validate().is_err());
        }
        project.channel_names[0] = "abcdefghijklmnop".into();
        assert!(project.validate().is_ok());
    }

    #[test]
    fn project_round_trip_and_invalid_replacement() {
        let path = std::env::temp_dir().join(format!("pulse-project-{}.json", std::process::id()));
        let mut controls = Controls::default();
        controls.button(0);
        controls.button(11);
        assert!(controls.live_overview());
        controls.button(11);
        controls.button(6);
        controls.sound.tempo = 151;
        controls.sound.channels[3].freeze = true;
        let mut project = Project {
            loop_banks: Default::default(),
            pad_tracks: Default::default(),
            touch_grid_pulses: None,
            version: music::project::PROJECT_VERSION,
            active_morph: None,
            playback: None,
            name: String::new(),
            channel_names: controls.channel_names.clone(),
            mixer_scenes: controls.mixer_scenes,
            scene_patterns: controls.scene_patterns.clone(),
            routed_phrases: controls.routed_phrases(),
            phrase_references: controls.phrase_references().clone(),
            input_mappings: controls.input_mappings.clone(),
            midi_mappings: controls.midi_mappings.clone(),
            osc_mappings: controls.osc_mappings.clone(),
            gpio_mappings: controls.gpio_mappings.clone(),
            gpio_transport: controls.gpio_transport,
            gpio_scenes: controls.gpio_scenes,
            scene_chain: controls.scene_chain.clone(),
            scene_timing: controls.scene_timing,
            scene_bars: controls.scene_bars,
            reference_scene: controls.reference_scene,
            arrangement_actions: controls.arrangement_actions,
            generator_targets: controls.generator_targets,
            voice_targets: controls.voice_targets,
            performance: controls.sound,
            macros: [None, None],
            assignments: [Parameter::Reverb, Parameter::Timbre],
        };
        write_project(&path, &project).unwrap();
        for invalid in [0, 65] {
            project.scene_bars = invalid;
            assert!(write_project(&path, &project).is_err());
        }
        project.scene_bars = music::scene::default_recall_bars();
        project.performance.channels[0].engine = 255;
        assert!(write_project(&path, &project).is_err());
        let restored = read_project(&path).unwrap();
        assert_eq!(restored.performance, snapshot(&controls).performance);
        assert_eq!(restored.assignments, [Parameter::Reverb, Parameter::Timbre]);
        assert_eq!(restored.performance.patterns[2].unwrap().0[0], 36);
        assert!(restored.performance.channels[0].mute);
        let mut legacy = serde_json::to_value(&restored).unwrap();
        legacy.as_object_mut().unwrap().remove("channel_names");
        for field in ["channels", "offsets", "routes", "lengths"] {
            legacy["performance"][field]
                .as_array_mut()
                .unwrap()
                .truncate(4);
        }
        legacy["assignments"] = serde_json::json!([5, 1]);
        legacy["performance"]["bass"] = legacy["performance"]["patterns"][2].clone();
        legacy["performance"]
            .as_object_mut()
            .unwrap()
            .remove("patterns");
        legacy["version"] = 1.into();
        legacy["performance"]
            .as_object_mut()
            .unwrap()
            .remove("seed");
        for channel in legacy["performance"]["channels"].as_array_mut().unwrap() {
            channel.as_object_mut().unwrap().remove("dual_voice");
        }
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let migrated = read_project(&path).unwrap();
        assert_eq!(migrated.assignments, restored.assignments);
        assert_eq!(migrated.performance, restored.performance);
        fs::remove_file(path).unwrap();
    }
}
