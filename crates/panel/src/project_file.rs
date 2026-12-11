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
        phrase_references: controls.phrase_references().clone(),
        input_mappings: controls.input_mappings.clone(),
        midi_mappings: controls.midi_mappings.clone(),
        osc_mappings: controls.osc_mappings.clone(),
        scene_chain: controls.scene_chain.clone(),
        scene_timing: controls.scene_timing,
        scene_bars: controls.scene_bars,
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
    fn project_errors_identify_the_version_channel_or_reference() {
        use crate::storage::decode_project;
        for (bytes, expected) in [
            (r#"{"version":8,"new_schema":[]}"#, "Project v8 unsupported"),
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
            version: music::project::PROJECT_VERSION,
            active_morph: None,
            playback: None,
            name: String::new(),
            channel_names: controls.channel_names.clone(),
            mixer_scenes: controls.mixer_scenes,
            scene_patterns: controls.scene_patterns.clone(),
            phrase_references: controls.phrase_references().clone(),
            input_mappings: controls.input_mappings.clone(),
            midi_mappings: controls.midi_mappings.clone(),
            osc_mappings: controls.osc_mappings.clone(),
            scene_chain: controls.scene_chain.clone(),
            scene_timing: controls.scene_timing,
            scene_bars: controls.scene_bars,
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
