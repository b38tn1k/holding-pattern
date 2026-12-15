use mi_plaits_dsp::voice::{Modulations, Patch, Voice};
use music::{Event, modulation::Channel};

use crate::{
    BLOCK, SAMPLE_RATE, VoiceAllocation,
    instruments::{InstrumentBlock, InstrumentEngine},
    processors::StereoBlock,
};

pub struct Synth {
    voice: Box<Voice<'static>>,
    pitch: crate::glide::Glide,
    gain: f32,
    wait_for_note: bool,
    pan: f32,
    accent: f32,
    velocity: u8,
    aux_mix: f32,
    hold: usize,
    timed_gate: bool,
    trigger_high: bool,
    retrigger_pending: bool,
    gate_delay: u8,
    patch_locks: music::pattern::TriggerLocks,
}

impl Synth {
    pub fn new() -> Self {
        let mut voice = Box::new(Voice::new(BLOCK, SAMPLE_RATE as f32));
        voice.init();
        Self {
            voice,
            pitch: crate::glide::Glide::unplayed(48.0),
            gain: 0.0,
            wait_for_note: false,
            pan: 0.0,
            accent: 0.8,
            velocity: music::pattern::AUTO_VELOCITY,
            aux_mix: 0.0,
            hold: 0,
            timed_gate: false,
            trigger_high: false,
            retrigger_pending: false,
            gate_delay: 0,
            patch_locks: [None; 8],
        }
    }

    pub fn silence_until_note(&mut self) {
        self.pitch = Default::default();
        self.wait_for_note = true;
        self.gain = 0.0;
        self.hold = 0;
        self.trigger_high = false;
        self.retrigger_pending = false;
        self.gate_delay = 0;
    }

    pub fn render(
        &mut self,
        mix: &mut [[f32; 2]; BLOCK],
        channel: Channel,
        event: Option<Event>,
        running: bool,
        gate_open: bool,
    ) -> bool {
        if self.wait_for_note && event.is_none() {
            return false;
        }
        self.wait_for_note = false;
        if let Some(event) = event {
            self.retrigger_pending = self.trigger_high && (self.timed_gate || event.timed());
            self.timed_gate = event.timed();
            self.patch_locks = event.patch_locks;
            self.pitch.strike(f64::from(event.note), event.glide_ms);
            self.velocity = event.velocity;
            self.accent = f32::from(event.accent) * 0.01;
            // Plaits delays the trigger by eight blocks internally.
            self.hold = 12;
        }
        let [harmonics, timbre, morph, decay, lpg, aux_level, fm, model] = self.patch_locks;
        let patch = Patch {
            note: self.pitch.value as f32,
            engine: usize::from(model.unwrap_or(channel.engine).min(23)),
            harmonics: f32::from(harmonics.unwrap_or(channel.harmonics)) * 0.01,
            timbre: f32::from(timbre.unwrap_or(channel.timbre)) * 0.01,
            morph: f32::from(morph.unwrap_or(channel.morph)) * 0.01,
            decay: f32::from(decay.unwrap_or(channel.shaping.decay)) / 100.0,
            lpg_colour: f32::from(lpg.unwrap_or(channel.shaping.lpg)) / 100.0,
            frequency_modulation_amount: fm
                .map_or(f32::from(channel.shaping.fm), |v| f32::from(v) - 100.0)
                / 100.0,
            ..Patch::default()
        };
        self.pitch.advance(BLOCK);
        // A held gate needs a low block between consecutive Plaits attacks.
        let retrigger_gap = event.is_some() && self.retrigger_pending;
        self.trigger_high = if retrigger_gap {
            false
        } else if std::mem::take(&mut self.retrigger_pending) {
            true
        } else if self.timed_gate {
            running && gate_open
        } else {
            self.hold > 0
        };
        // Match the pinned Plaits eight-slot trigger delay (write, then read).
        // Applying the same delay to the gain gate keeps very short hits audible.
        self.gate_delay = (self.gate_delay << 1) | u8::from(self.trigger_high);
        let level_patched = self.velocity != music::pattern::AUTO_VELOCITY;
        let strike = if level_patched {
            f32::from(self.velocity) / 127.0
        } else {
            1.0
        };
        let modulation = Modulations {
            level_patched,
            level: if self.gate_delay & 0x80 != 0 {
                strike
            } else {
                0.0
            },
            trigger: if self.trigger_high { 1.0 } else { 0.0 },
            trigger_patched: true,
            ..Modulations::default()
        };
        self.hold = self.hold.saturating_sub(1);
        let mut output = [0.0; BLOCK];
        let mut aux = [0.0; BLOCK];
        self.voice
            .render(&patch, &modulation, &mut output, &mut aux);

        let target_gain =
            if channel.mute || !running || (self.timed_gate && self.gate_delay & 0x80 == 0) {
                0.0
            } else {
                f32::from(channel.gain) * 0.0028 * self.accent * strike
            };
        let target_pan = f32::from(channel.pan) * 0.01;
        let target_aux = f32::from(aux_level.unwrap_or(channel.shaping.aux)) * 0.01;
        for ((stereo, main), aux) in mix.iter_mut().zip(output).zip(aux) {
            self.aux_mix += (target_aux - self.aux_mix) * 0.01;
            let sample = main + (aux - main) * self.aux_mix;
            self.gain += (target_gain - self.gain) * 0.01;
            self.pan += (target_pan - self.pan) * 0.01;
            let sample = sample * self.gain;
            stereo[0] += sample * (1.0 - self.pan) * 0.5;
            stereo[1] += sample * (1.0 + self.pan) * 0.5;
        }
        true
    }
}

pub(crate) struct Plaits {
    primary: Synth,
    second: Synth,
    allocation: VoiceAllocation,
    live_keys: [Option<u8>; 2],
    gate_ends: [f64; 2],
    fade_blocks: u8,
}

impl Plaits {
    pub(crate) fn new() -> Self {
        Self {
            primary: Synth::new(),
            second: Synth::new(),
            allocation: Default::default(),
            live_keys: [None; 2],
            gate_ends: [f64::INFINITY; 2],
            fade_blocks: 0,
        }
    }
}

impl InstrumentEngine for Plaits {
    fn release_live(&mut self, key: Option<u8>) {
        for (held, end) in self.live_keys.iter().zip(&mut self.gate_ends) {
            if held.is_some() && (key.is_none() || *held == key) {
                *end = f64::NEG_INFINITY;
            }
        }
    }
    fn release_sustained(&mut self) {
        self.gate_ends.fill(f64::NEG_INFINITY);
    }
    fn deactivate(&mut self) {
        self.primary.silence_until_note();
        self.second.silence_until_note();
        self.allocation = Default::default();
        self.gate_ends = [f64::INFINITY; 2];
    }
    fn reset_transport(&mut self) {
        self.allocation = Default::default();
        for end in &mut self.gate_ends {
            if end.is_finite() {
                *end = 0.0;
            }
        }
    }
    fn render(&mut self, mix: &mut StereoBlock, input: &InstrumentBlock<'_>) -> u8 {
        let InstrumentBlock {
            channel,
            event,
            running,
            live_hit,
            pulse,
            step_pulses,
            ..
        } = *input;
        let use_second = channel.dual_voice
            && event.is_some_and(|e| {
                for (pitch, end) in self.allocation.pitches.iter_mut().zip(self.gate_ends) {
                    if pulse >= end {
                        *pitch = None;
                    }
                }
                self.allocation
                    .trigger(e.note, channel.retrigger_pitch, channel.voice_steal)
                    == 1
            });
        if let Some(hit) = event {
            let slot = usize::from(use_second);
            if !channel.dual_voice {
                self.allocation.pitches[0] = Some(hit.note);
                self.allocation.oldest = 1;
            }
            self.live_keys[slot] = live_hit.then_some(hit.note as u8);
            self.gate_ends[slot] = if live_hit {
                f64::INFINITY
            } else {
                hit.sounding_pulses(step_pulses)
                    .map_or(f64::INFINITY, |duration| pulse + duration)
            };
        }
        let primary = self.primary.render(
            mix,
            channel,
            event.filter(|_| !use_second),
            running || self.live_keys[0].is_some(),
            pulse < self.gate_ends[0],
        );
        let secondary = if channel.dual_voice {
            self.fade_blocks = 28;
            self.second.render(
                mix,
                channel,
                event.filter(|_| use_second),
                running || self.live_keys[1].is_some(),
                pulse < self.gate_ends[1],
            )
        } else {
            self.allocation.pitches[1] = None;
            self.live_keys[1] = None;
            if self.fade_blocks > 0 {
                // Let the previous second voice finish its gain ramp.
                self.fade_blocks -= 1;
                self.second.render(mix, channel, None, false, false)
            } else {
                false
            }
        };
        u8::from(primary) + u8::from(secondary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(
        voices: &mut Plaits,
        block: &mut StereoBlock,
        channel: Channel,
        event: Option<Event>,
        pulse: f64,
    ) {
        voices.render(
            block,
            &InstrumentBlock {
                channel,
                event,
                pulse,
                step_pulses: 24,
                running: true,
                live_hit: false,
                clip: &[],
            },
        );
    }

    #[test]
    fn timed_gates_release_the_allocated_voice_and_retrigger_even_when_held() {
        let mut voices = Plaits::new();
        let mut channel = music::Performance::default().channels[2];
        let mut target = music::Performance::default();
        target.channels[2].dual_voice = true;
        let scene =
            music::scene::MixerScene::capture_scoped(&target, music::scene::MixScope::Synth);
        let hit = Event {
            glide_ms: 0,
            note: 48,
            accent: 100,
            ratchets: 2,
            velocity: music::pattern::AUTO_VELOCITY,
            duration: 0,
            gate: 50,
            patch_locks: [None; 8],
        };
        let mut block = [[0.0; 2]; BLOCK];
        play(&mut voices, &mut block, channel, Some(hit), 0.0);
        let mut live = music::Performance::default();
        scene.recall(&mut live);
        channel = live.channels[2];
        play(
            &mut voices,
            &mut block,
            channel,
            Some(Event {
                note: 60,
                gate: 100,
                ..hit
            }),
            1.0,
        );
        assert_eq!(voices.gate_ends, [6.0, 13.0]);
        play(&mut voices, &mut block, channel, None, 6.0);
        assert!(!voices.primary.trigger_high && voices.second.trigger_high);
        channel.retrigger_pitch = true;
        play(
            &mut voices,
            &mut block,
            channel,
            Some(Event { note: 60, ..hit }),
            7.0,
        );
        assert!(!voices.second.trigger_high);
        play(&mut voices, &mut block, channel, None, 7.1);
        assert!(voices.second.trigger_high);
        play(&mut voices, &mut block, channel, None, 13.0);
        assert!(!voices.second.trigger_high);

        // A released upper note is reusable even under lowest-note priority.
        channel.voice_steal = music::modulation::VoiceSteal::Lowest;
        let long = Event {
            gate: 100,
            ratchets: 1,
            ..hit
        };
        play(&mut voices, &mut block, channel, Some(long), 14.0);
        play(
            &mut voices,
            &mut block,
            channel,
            Some(Event {
                note: 72,
                gate: 5,
                ..long
            }),
            15.0,
        );
        play(
            &mut voices,
            &mut block,
            channel,
            Some(Event { note: 64, ..long }),
            20.0,
        );
        assert_eq!(voices.allocation.pitches, [Some(48), Some(64)]);
    }

    #[test]
    fn note_duration_spans_rests_and_preserves_overlapping_voice_deadlines() {
        let mut voices = Plaits::new();
        let mut channel = music::Performance::default().channels[7];
        channel.dual_voice = true;
        let sustained = Event {
            glide_ms: 0,
            note: 64,
            accent: 88,
            ratchets: 1,
            velocity: 96,
            duration: 4,
            gate: 0,
            patch_locks: [None; 8],
        };
        let mut block = [[0.0; 2]; BLOCK];
        play(&mut voices, &mut block, channel, Some(sustained), 0.0);
        let ratchet = Event {
            note: 72,
            duration: 3,
            ratchets: 2,
            gate: 50,
            ..sustained
        };
        play(&mut voices, &mut block, channel, Some(ratchet), 24.0);
        assert_eq!(voices.gate_ends, [96.0, 42.0]);
        for pulse in [42.0, 48.0, 72.0, 95.9] {
            play(&mut voices, &mut block, channel, None, pulse);
            assert!(voices.primary.trigger_high);
            assert!(!voices.second.trigger_high);
        }
        play(&mut voices, &mut block, channel, None, 96.0);
        assert!(!voices.primary.trigger_high);
        let longest = Event {
            duration: 128,
            ..sustained
        };
        assert_eq!(longest.sounding_pulses(72), Some(9216.0));
    }

    #[test]
    fn overlapping_notes_keep_their_own_locks_until_voice_reuse() {
        let mut voices = Plaits::new();
        let mut channel = music::Performance::default().channels[2];
        channel.dual_voice = true;
        let mut block = [[0.0; 2]; BLOCK];
        let first = Event {
            glide_ms: 0,
            note: 36,
            accent: 88,
            ratchets: 1,
            duration: 0,
            velocity: 35,
            gate: 0,
            patch_locks: [
                None,
                Some(78),
                None,
                Some(90),
                None,
                Some(0),
                Some(50),
                Some(4),
            ],
        };
        let second = Event {
            note: 43,
            velocity: 118,
            patch_locks: [
                Some(0),
                None,
                Some(25),
                None,
                Some(75),
                None,
                Some(200),
                Some(6),
            ],
            ..first
        };
        play(&mut voices, &mut block, channel, Some(first), 0.0);
        play(&mut voices, &mut block, channel, Some(second), 0.0);
        play(&mut voices, &mut block, channel, None, 0.0);
        assert_eq!(voices.primary.velocity, 35);
        assert_eq!(voices.second.velocity, 118);
        assert_eq!(voices.primary.patch_locks, first.patch_locks);
        assert_eq!(voices.second.patch_locks, second.patch_locks);
        play(
            &mut voices,
            &mut block,
            channel,
            Some(Event {
                patch_locks: [None; 8],
                ..first
            }),
            0.0,
        );
        assert_eq!(voices.primary.patch_locks, [None; 8]);
        assert_eq!(voices.second.patch_locks, second.patch_locks);
    }
}
