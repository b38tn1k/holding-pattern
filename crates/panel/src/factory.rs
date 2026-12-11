//! Built-in ensembles use the same portable project files as user imports.
pub const ENSEMBLES: [(&str, &[u8]); 6] = [
    ("Blank", include_bytes!("../../../factory/blank.json")),
    (
        "Berlin School",
        include_bytes!("../../../factory/berlin-school.json"),
    ),
    (
        "Detroit Techno",
        include_bytes!("../../../factory/detroit-techno.json"),
    ),
    ("Ambient", include_bytes!("../../../factory/ambient.json")),
    ("Electro", include_bytes!("../../../factory/electro.json")),
    (
        "Experimental",
        include_bytes!("../../../factory/experimental.json"),
    ),
];

#[cfg(test)]
mod tests {
    use music::{Performance, arrangement::Ensemble};

    fn hats(state: &Performance) -> Vec<bool> {
        let mut ensemble = Ensemble::new(state.seed);
        (0..512)
            .map(|tick| ensemble.tick(tick, state)[1].is_some())
            .collect()
    }

    #[test]
    fn berlin_arpeggios_follow_four_bar_chords_with_independent_rhythms() {
        let state =
            crate::storage::decode_project(include_bytes!("../../../factory/berlin-school.json"))
                .unwrap()
                .performance;
        let mut ensemble = Ensemble::new(state.seed);
        let mut pedal = state;
        pedal.progression.length = 0;
        let mut reference = Ensemble::new(state.seed);
        let chords: [&[i16]; 4] = [&[9, 0, 4, 7], &[5, 9, 0, 4], &[2, 5, 9, 0], &[7, 9, 2]];
        for (section, tones) in chords.into_iter().cycle().take(5).enumerate() {
            let mut pitches = [0u16; 2];
            let mut onsets = [0u64; 2];
            for tick in section * 64..(section + 1) * 64 {
                let events = ensemble.tick(tick as u64, &state);
                let unchanged = reference.tick(tick as u64, &pedal);
                assert_eq!(events[..2], unchanged[..2]);
                let pedal_note = events[0].map(|event| (event.note, event.duration));
                assert_eq!(pedal_note, (tick % 16 == 0).then_some((33, 16)));
                for (i, channel) in [2, 3].into_iter().enumerate() {
                    let event = events[channel];
                    assert_eq!(event.is_some(), unchanged[channel].is_some());
                    if let Some(event) = event {
                        let class = event.note.rem_euclid(12);
                        assert!(tones.contains(&class));
                        pitches[i] |= 1 << class;
                        onsets[i] |= 1 << (tick % 64);
                    }
                }
            }
            assert!(pitches.iter().all(|mask| mask.count_ones() >= 2));
            assert_ne!(onsets[0], onsets[1]);
        }
    }

    #[test]
    fn electro_mutates_the_hat_rhythm_while_the_fm_bass_keeps_its_ratchets() {
        let mut state =
            crate::storage::decode_project(include_bytes!("../../../factory/electro.json"))
                .unwrap()
                .performance;
        let original = state;
        assert_eq!(state.channels[2].engine, 10);
        let mut take = Ensemble::new(state.seed);
        let mut reference = Ensemble::new(state.seed);
        let mut doubles = 0;
        let mut triples = 0;
        let mut changed_hits = 0;
        for tick in 0..512 {
            if tick == 64 {
                state.channels[1].mutations += 1;
            }
            let events = take.tick(tick, &state);
            let baseline = reference.tick(tick, &original);
            if tick < 64 {
                assert_eq!(events, baseline);
            }
            for i in [0, 2, 3] {
                assert_eq!(events[i], baseline[i]);
            }
            if events[1].is_some() != baseline[1].is_some() {
                changed_hits += 1;
            }
            if let Some(bass) = events[2] {
                doubles += usize::from(bass.ratchets == 2);
                triples += usize::from(bass.ratchets == 3);
            }
        }
        assert!(changed_hits > 0 && doubles > 0 && triples > 0);
    }

    #[test]
    fn detroit_intensity_opens_and_densifies_the_probabilistic_hats() {
        let mut project =
            crate::storage::decode_project(include_bytes!("../../../factory/detroit-techno.json"))
                .unwrap();
        let intensity = project.macros[0].as_mut().unwrap();
        let mut low = project.performance;
        intensity.adjust(&mut low, -100);
        let mut high = low;
        intensity.adjust(&mut high, 100);
        assert!(low.channels[1].filters[0] > high.channels[1].filters[0]);

        let sparse = hats(&low);
        let dense = hats(&high);
        assert!(sparse.iter().any(|&hit| hit));
        assert!(
            dense.iter().filter(|&&hit| hit).count() > sparse.iter().filter(|&&hit| hit).count()
        );
        let mut certain = high;
        certain.expression[1].chance.0.fill(100);
        let all = hats(&certain);
        assert!(
            dense
                .iter()
                .zip(&all)
                .any(|(&hit, &eligible)| eligible && !hit)
        );
        assert!(
            dense
                .iter()
                .zip(&all)
                .all(|(&hit, &eligible)| !hit || eligible)
        );
        assert_eq!(dense, hats(&high));
    }
}
