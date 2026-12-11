//! The project file codec must preserve musical state on host and device.
use music::{
    Ensemble, Performance, VOICES, arrangement::GeneratorCheckpoint, modulation::Wave,
    pattern::PatternSource,
};
use serde_json::Value;

#[test]
fn json_checkpoint_resumes_all_tracks_at_the_next_pulse() {
    let mut state = Performance {
        channel_count: 8,
        seed: u64::MAX,
        ..Default::default()
    };
    let modes = [
        PatternSource::GeneratedPitch,
        PatternSource::Brownian,
        PatternSource::ArpPendulum,
        PatternSource::AnalogRegister,
        PatternSource::Weighted,
        PatternSource::SettlingPitch,
        PatternSource::EvolvingOctaves,
        PatternSource::DrumFills,
    ];
    for (i, source) in modes.into_iter().enumerate() {
        state.patterns[i] =
            Some([48, 55, 0, 63, 41, 66, 54, 0, 47, 59, 0, 61, 72, 0, 64, 0].into());
        state.channels[i].pattern_source = source;
        state.channels[i].rotation = i as u8;
        state.channels[i].accent_depth = 30;
        state.channels[i].voice_leading = true;
        state.lengths[i] = 9 + i as u8;
        state.expression[i].timing.0[0] = music::pattern::TIMING_CENTER - 3;
        state.expression[i].ratchets.0[4] = 3;
    }
    let mut live = Ensemble::new(state.seed);
    for pulse in 0..2791 {
        if pulse == 1777 {
            state.channels[1].freeze = true;
        }
        if pulse == 2001 {
            state.channels[5].mutations += 1;
        }
        live.pulse(pulse, &state);
    }
    let json = serde_json::to_vec(&live.checkpoint()).unwrap();
    let file: GeneratorCheckpoint = serde_json::from_slice(&json).unwrap();
    assert_eq!(file.next_pulse(), 2791);
    assert_eq!(file.seed(), u64::MAX);
    let mut resumed = Ensemble::from_checkpoint(&file).unwrap();
    let mut count = [0; VOICES];
    for pulse in file.next_pulse()..6000 {
        if pulse == 3799 {
            state.channels[1].freeze = false;
            state.key.root = 4;
        }
        if pulse == 4251 {
            state.channels[5].mutations += 1;
        }
        let expected = live.pulse(pulse, &state);
        assert_eq!(resumed.pulse(pulse, &state), expected, "pulse {pulse}");
        for (i, note) in expected.iter().enumerate() {
            count[i] += usize::from(note.is_some());
            assert_eq!(live.display_step(i), resumed.display_step(i));
            for source in [Wave::AnalogTap, Wave::EnigmaRegister, Wave::GeneratorPitch] {
                assert_eq!(
                    live.generator_signal(&state, i, source),
                    resumed.generator_signal(&state, i, source)
                );
            }
        }
    }
    assert!(count.iter().all(|n| *n > 0));
    assert_eq!(live.checkpoint(), resumed.checkpoint());
    for (field, value) in [
        ("/tracks/3/analog_register/head", 32),
        ("/tracks/1/role", 8),
        ("/tracks/2/picker/arp/1", 255),
        ("/active_key/0/root", 20),
    ] {
        let mut invalid: Value = serde_json::from_slice(&json).unwrap();
        *invalid.pointer_mut(field).unwrap() = value.into();
        let bad: GeneratorCheckpoint = serde_json::from_value(invalid).unwrap();
        assert!(Ensemble::from_checkpoint(&bad).is_err(), "{field}");
    }
}

#[test]
fn clock_resumes_within_the_swung_step_at_the_same_audio_frame() {
    use music::sequencing::{Clock, ClockCheckpoint};
    let mut live = Clock::new(48000);
    for _ in 0..1731 {
        live.advance_pulse(24, 143, true, 69);
    }
    let json = serde_json::to_value(live.checkpoint()).unwrap();
    let saved: ClockCheckpoint = serde_json::from_value(json.clone()).unwrap();
    let mut restored = Clock::from_checkpoint(48000, &saved).unwrap();
    assert!(Clock::from_checkpoint(44100, &saved).is_err());
    for frame in 0..71999 {
        let running = !(15000..22000).contains(&frame);
        let (tempo, swing) = if frame < 41000 { (143, 69) } else { (179, 57) };
        assert_eq!(
            live.advance_pulse(1, tempo, running, swing),
            restored.advance_pulse(1, tempo, running, swing)
        );
        assert_eq!(live.pulse_position(), restored.pulse_position());
    }
    for field in ["period", "tick", "phase", "first_half"] {
        let mut invalid = json.clone();
        invalid[field] = u64::MAX.into();
        let invalid = serde_json::from_value(invalid).unwrap();
        assert!(Clock::from_checkpoint(48000, &invalid).is_err());
    }
}
