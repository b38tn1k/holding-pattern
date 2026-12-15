//! Translate instrument gates into ordered note releases and strikes.
use music::VOICES;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub channel: u8,
    pub pitch: u8,
}

#[derive(Clone, Copy, Default)]
pub struct Notes {
    pub off: [Option<Key>; VOICES],
    pub on: [Option<(Key, u8)>; VOICES],
}

#[derive(Clone, Copy, Default)]
pub struct Voices([Option<Key>; VOICES]);

impl Voices {
    pub fn update(
        &mut self,
        channels: &[u8; VOICES],
        gates: u8,
        strikes: &[Option<engine::Strike>; VOICES],
        reset: bool,
    ) -> Option<Notes> {
        let old = self.0;
        let mut result = Notes::default();
        let mut attacked = false;
        for (i, slot) in self.0.iter_mut().enumerate() {
            let channel = channels[i];
            if reset || gates & (1 << i) == 0 || slot.is_some_and(|k| k.channel != channel) {
                *slot = None;
            }
            if channel == 0 || gates & (1 << i) == 0 {
                continue;
            }
            if let Some(s) = strikes[i] {
                let velocity = if s.velocity == music::pattern::AUTO_VELOCITY {
                    ((u16::from(s.accent) * 127 + 50) / 100) as u8
                } else {
                    s.velocity
                };
                if velocity == 0 {
                    *slot = None;
                    continue;
                }
                let key = Key {
                    channel,
                    pitch: s.note.clamp(0, 127) as u8,
                };
                *slot = Some(key);
                // Two simultaneous owners of one MIDI key share one attack.
                if let Some((_, level)) = result.on.iter_mut().flatten().find(|(k, _)| *k == key) {
                    *level = (*level).max(velocity);
                } else {
                    result.on[i] = Some((key, velocity));
                }
                attacked = true;
            }
        }
        if !attacked && self.0 == old {
            return None;
        }
        for (i, &key) in old.iter().enumerate() {
            let Some(key) = key else { continue };
            if !old[..i].contains(&Some(key))
                && (!self.0.contains(&Some(key))
                    || result.on.iter().flatten().any(|(k, _)| *k == key))
            {
                result.off[i] = Some(key);
            }
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_pitch_retriggers_once_and_releases_after_the_last_owner() {
        let mut channels = [0; VOICES];
        channels[0] = 6;
        channels[1] = 6;
        let hit = Some(engine::Strike {
            note: 62,
            velocity: 81,
            accent: 90,
        });
        let mut strikes = [None; VOICES];
        strikes[..2].fill(hit);
        let mut state = Voices::default();
        let attack = state.update(&channels, 3, &strikes, false).unwrap();
        assert_eq!(attack.on.iter().flatten().count(), 1);
        assert!(attack.off.iter().all(Option::is_none));
        strikes[0] = None;
        let repeat = state.update(&channels, 2, &strikes, false).unwrap();
        assert_eq!(repeat.off.iter().flatten().count(), 1);
        assert_eq!(repeat.on.iter().flatten().count(), 1);
        channels[1] = 3;
        strikes[1] = None;
        let moved = state.update(&channels, 2, &strikes, false).unwrap();
        assert_eq!(moved.off.iter().flatten().next().unwrap().channel, 6);
        assert!(moved.on.iter().all(Option::is_none));
        assert!(state.update(&channels, 2, &strikes, false).is_none());
        strikes[1] = hit;
        let attack = state.update(&channels, 2, &strikes, false).unwrap();
        assert_eq!(attack.on[1].unwrap().0.channel, 3);
        let stop = state.update(&channels, 0, &[None; VOICES], false).unwrap();
        assert_eq!(stop.off[1].unwrap().pitch, 62);
    }
}
