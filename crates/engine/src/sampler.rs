//! Immutable sample storage and preallocated one-shot voices.
use crate::{
    instruments::{InstrumentBlock, InstrumentEngine},
    processors::StereoBlock,
};
use music::{Event, modulation::Channel};
use std::sync::OnceLock;

/// Slot zero selects Plaits. Positive slots index the user and factory libraries.
#[derive(Default)]
pub struct SampleBank {
    clips: [OnceLock<Vec<[f32; 2]>>; music::modulation::SAMPLE_SLOTS as usize],
}

impl SampleBank {
    pub fn clip(&self, slot: u8) -> Option<&[[f32; 2]]> {
        self.clips
            .get(usize::from(slot.checked_sub(1)?))?
            .get()
            .map(Vec::as_slice)
    }

    /// The control thread publishes fully decoded frames before selecting a slot.
    pub fn insert(&self, slot: u8, frames: Vec<[f32; 2]>) {
        if let Some(cell) = slot
            .checked_sub(1)
            .and_then(|i| self.clips.get(usize::from(i)))
        {
            let _ = cell.set(frames);
        }
    }
}

#[derive(Default)]
struct Amplitude {
    shape: [u8; 4],
    age: u64,
    released: Option<u64>,
    end_frame: Option<u64>,
}

impl Amplitude {
    fn release_frames(&self) -> u64 {
        u64::from(self.shape[3]) * u64::from(super::SAMPLE_RATE / 100)
    }

    fn next(&mut self) -> Option<f32> {
        if self.shape == music::modulation::FLAT_SAMPLE_ENVELOPE {
            return self.released.is_none().then_some(1.0);
        }
        let age = self.age;
        self.age = self.age.saturating_add(1);
        let release = self.release_frames();
        let mut scale = 1.0;
        if let Some(off) = self.released {
            let elapsed = age - off;
            if elapsed >= release {
                return None;
            }
            scale = 1.0 - elapsed as f64 / release as f64;
        }
        if let Some(end) = self.end_frame
            && release > 0
        {
            // Preserve the attack on short one-shots. The final selected frame
            // reaches zero even when its gate is longer than the sample.
            let tail = release.min(end.saturating_sub(1));
            if tail > 0 {
                scale *= (end.saturating_sub(age + 1) as f64 / tail as f64).min(1.0);
            }
        }
        let [attack, decay, sustain, _] = self.shape;
        let unit = f64::from(super::SAMPLE_RATE) / 100.0;
        let held = super::control_clock::held_envelope(
            self.released.unwrap_or(age),
            f64::from(attack) * unit,
            f64::from(decay) * unit,
            f64::from(sustain) / 100.0,
        );
        Some((held * scale) as f32)
    }
}

#[derive(Default)]
struct Voice {
    live: bool,
    envelope: Amplitude,
    position: f64,
    start: usize,
    length: usize,
    mode: music::modulation::PlaybackMode,
    rate: crate::glide::Glide,
    gain: f32,
    end_pulse: f64,
}

#[derive(Default)]
pub(crate) struct Sampler {
    voices: [Voice; 2],
    allocation: super::VoiceAllocation,
    slot: u8,
    last: [f32; 2],
    choke_tail: [f32; 2],
    fade_frames: u8,
    level: f32,
}

impl Sampler {
    pub fn active_voices(&self) -> u8 {
        self.allocation
            .pitches
            .iter()
            .filter(|pitch| pitch.is_some())
            .count() as u8
    }

    pub fn release_live(&mut self, key: Option<u8>) {
        for (pitch, voice) in self.allocation.pitches.iter().zip(&mut self.voices) {
            if voice.live && pitch.is_some() && (key.is_none() || *pitch == key.map(i16::from)) {
                voice.envelope.released.get_or_insert(voice.envelope.age);
            }
        }
    }
    /// One-shots ring out. Loops and held keys enter their configured release.
    pub fn release_sustained(&mut self) {
        for voice in &mut self.voices {
            if voice.live || voice.mode.looping() {
                voice.envelope.released.get_or_insert(voice.envelope.age);
            }
        }
    }

    pub fn choke(&mut self) {
        if self.allocation.pitches.iter().any(Option::is_some) {
            self.allocation = Default::default();
            self.choke_tail = self.last;
            self.fade_frames = 48;
        }
    }

    pub fn leave(&mut self) -> bool {
        if self.slot == 0 {
            return false;
        }
        *self = Self::default();
        true
    }

    pub fn render(
        &mut self,
        mix: &mut [[f32; 2]],
        clip: &[[f32; 2]],
        ch: Channel,
        hit: Option<Event>,
        timing: (f64, u64),
        (running, live_hit): (bool, bool),
    ) {
        let (pulse, step_pulses) = timing;
        if self.slot != ch.sample_slot {
            *self = Self {
                slot: ch.sample_slot,
                ..Self::default()
            };
        }
        if !ch.dual_voice && self.allocation.pitches[1].is_some() {
            let secondary = &mut self.voices[1];
            if secondary.live || secondary.mode.looping() {
                secondary
                    .envelope
                    .released
                    .get_or_insert(secondary.envelope.age);
            }
        }
        for (pitch, voice) in self.allocation.pitches.iter_mut().zip(&mut self.voices) {
            if pulse >= voice.end_pulse {
                voice.envelope.released.get_or_insert(voice.envelope.age);
            }
            if voice.position >= voice.length as f64
                || (voice.envelope.released.is_some() && voice.envelope.release_frames() == 0)
                || (!running && !voice.live && voice.mode.looping())
            {
                *pitch = None;
            }
        }
        if let Some(hit) = hit.filter(|_| running || live_hit) {
            let index = if ch.dual_voice {
                self.allocation
                    .trigger(hit.note, ch.retrigger_pitch, ch.voice_steal)
            } else {
                self.allocation.pitches[0] = Some(hit.note);
                self.allocation.oldest = 1;
                0
            };
            let velocity = if hit.velocity == music::pattern::AUTO_VELOCITY {
                1.0
            } else {
                f32::from(hit.velocity) / 127.0
            };
            let region = ch.sample_region;
            let start = clip.len() * usize::from(region.start.min(99)) / 100;
            let end = (clip.len() * usize::from(region.end.min(100))).div_ceil(100);
            let mut rate = self.voices[index].rate;
            rate.strike(2.0_f64.powf(f64::from(hit.note - 60) / 12.0), hit.glide_ms);
            let length = end.saturating_sub(start);
            self.voices[index] = Voice {
                live: live_hit,
                envelope: Amplitude {
                    shape: ch.sample_envelope,
                    end_frame: (!region.mode.looping()).then(|| rate.playback_frames(length)),
                    ..Default::default()
                },
                start,
                length,
                mode: region.mode,
                position: 0.0,
                rate,
                gain: velocity * f32::from(hit.accent) / 100.0,
                end_pulse: if live_hit {
                    f64::INFINITY
                } else {
                    hit.sounding_pulses(step_pulses)
                        .map_or(f64::INFINITY, |length| pulse + length)
                },
            };
        }
        let live_active = self
            .voices
            .iter()
            .zip(self.allocation.pitches)
            .any(|(v, pitch)| v.live && pitch.is_some());
        let target = if (running || live_active) && !ch.mute {
            f32::from(ch.gain) * 0.0028
        } else {
            0.0
        };
        let pan = f32::from(ch.pan) / 100.0;
        let balance = [(1.0 - pan) * 0.5, (1.0 + pan) * 0.5];
        for frame in mix {
            let mut output = [0.0; 2];
            self.level += (target - self.level) * 0.01;
            for (voice, pitch) in self.voices.iter_mut().zip(&mut self.allocation.pitches) {
                if pitch.is_none() {
                    continue;
                }
                let index = voice.position as usize;
                if index >= voice.length {
                    *pitch = None;
                    continue;
                }
                let Some(amplitude) = voice.envelope.next() else {
                    *pitch = None;
                    continue;
                };
                let neighbor = if index + 1 < voice.length {
                    index + 1
                } else if voice.mode.looping() {
                    0
                } else {
                    index
                };
                let source = |i| {
                    if voice.mode.reversed() {
                        voice.start + voice.length - 1 - i
                    } else {
                        voice.start + i
                    }
                };
                let first: [f32; 2] = clip[source(index)];
                let next: [f32; 2] = clip[source(neighbor)];
                let fraction = (voice.position - index as f64) as f32;
                for side in 0..2 {
                    if !running && live_active && !voice.live {
                        continue;
                    }
                    output[side] += (first[side] + (next[side] - first[side]) * fraction)
                        * (voice.gain * amplitude)
                        * self.level
                        * balance[side];
                }
                voice.position += voice.rate.value;
                voice.rate.advance(1);
                if voice.mode.looping() && voice.position >= voice.length as f64 {
                    voice.position %= voice.length as f64;
                }
            }
            if self.fade_frames > 0 {
                self.fade_frames -= 1;
                for (sample, tail) in output.iter_mut().zip(self.choke_tail) {
                    *sample += tail * (f32::from(self.fade_frames) / 48.0);
                }
            }
            self.last = output;
            for (sample, value) in frame.iter_mut().zip(output) {
                *sample += value;
            }
        }
    }
}

impl InstrumentEngine for Sampler {
    fn render(&mut self, audio: &mut StereoBlock, input: &InstrumentBlock<'_>) -> u8 {
        Sampler::render(
            self,
            audio,
            input.clip,
            input.channel,
            input.event,
            (input.pulse, input.step_pulses),
            (input.running, input.live_hit),
        );
        self.active_voices()
    }
    fn active_voices(&self) -> u8 {
        Sampler::active_voices(self)
    }
    fn release_live(&mut self, key: Option<u8>) {
        Sampler::release_live(self, key);
    }
    fn release_sustained(&mut self) {
        Sampler::release_sustained(self);
    }
    fn choke(&mut self) {
        Sampler::choke(self);
    }
    fn deactivate(&mut self) {
        self.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_direction_and_loop_seam_follow_the_triggered_region() {
        use music::modulation::{PlaybackMode::*, SampleRegion};
        let clip = [[0.0; 2], [0.25; 2], [0.75; 2], [-1.0; 2]];
        let mut ch = music::Performance::default().channels[0];
        ch.sample_slot = 1;
        ch.gain = 100;
        ch.pan = 0;
        let hit = Event {
            glide_ms: 0,
            note: 48,
            velocity: 127,
            accent: 100,
            ratchets: 1,
            gate: 0,
            duration: 0,
            patch_locks: Default::default(),
        };
        for (mode, expected) in [
            (Forward, [0.25, 0.5, 0.75, 0.75, 0.0, 0.0]),
            (Reverse, [0.75, 0.5, 0.25, 0.25, 0.0, 0.0]),
            (Loop, [0.25, 0.5, 0.75, 0.5, 0.25, 0.5]),
            (ReverseLoop, [0.75, 0.5, 0.25, 0.5, 0.75, 0.5]),
        ] {
            ch.sample_region = SampleRegion {
                start: 25,
                end: 75,
                mode,
            };
            let mut sampler = Sampler {
                level: 0.28,
                slot: 1,
                ..Default::default()
            };
            let mut output = [[0.0; 2]; 6];
            sampler.render(
                &mut output[..1],
                &clip,
                ch,
                Some(hit),
                (0.0, 24),
                (true, false),
            );
            ch.sample_region = SampleRegion::FULL;
            sampler.render(&mut output[1..], &clip, ch, None, (0.0, 24), (true, false));
            for (frame, value) in output.iter().zip(expected) {
                assert!(
                    (frame[0] - value * 0.14).abs() < 0.000001,
                    "{mode:?}: {output:?}"
                );
            }
        }
    }

    #[test]
    fn arrangement_removal_releases_a_loop_through_its_envelope() {
        let mut ch = music::Performance::default().channels[0];
        ch.sample_slot = 1;
        ch.sample_region.mode = music::modulation::PlaybackMode::Loop;
        ch.sample_envelope = [0, 0, 100, 5];
        let clip = [[1.0; 2]; 24];
        let hit = Event {
            note: 60,
            velocity: 127,
            accent: 100,
            ratchets: 1,
            gate: 0,
            duration: 0,
            glide_ms: 0,
            patch_locks: Default::default(),
        };
        let mut sampler = Sampler::default();
        let mut onset = [[0.0; 2]; 256];
        sampler.render(&mut onset, &clip, ch, Some(hit), (0.0, 24), (true, false));
        sampler.release_sustained();
        let mut tail = vec![[0.0; 2]; sampler.voices[0].envelope.release_frames() as usize + 2];
        sampler.render(&mut tail, &clip, ch, None, (1.0, 24), (true, false));
        assert!(tail[0][0] > 0.0);
        assert!(tail[tail.len() / 2][0] > 0.0 && tail[tail.len() / 2][0] < tail[0][0]);
        assert_eq!(tail.last(), Some(&[0.0; 2]));
        assert_eq!(sampler.active_voices(), 0);
    }

    #[test]
    fn tiny_loops_wrap_large_pitch_steps_and_stop_at_gate_or_pause() {
        let mut ch = music::Performance::default().channels[0];
        ch.sample_slot = 1;
        ch.sample_region = music::modulation::SampleRegion {
            start: 99,
            end: 100,
            mode: music::modulation::PlaybackMode::ReverseLoop,
        };
        let clip = [[0.5, -0.5]];
        let hit = Event {
            glide_ms: 0,
            note: 120,
            velocity: 127,
            accent: 100,
            ratchets: 1,
            gate: 50,
            duration: 1,
            patch_locks: Default::default(),
        };
        let mut sampler = Sampler::default();
        let mut output = [[0.0; 2]; 24];
        sampler.render(&mut output, &clip, ch, Some(hit), (0.0, 24), (true, false));
        assert!(output.iter().all(|s| s[0] > 0.0 && s[1] < 0.0));
        assert_eq!(sampler.voices[0].position, 0.0);
        for (pulse, running) in [(12.0, true), (0.0, false)] {
            let mut silent = [[0.0; 2]; 24];
            sampler.render(&mut silent, &clip, ch, None, (pulse, 24), (running, false));
            assert_eq!(silent, [[0.0; 2]; 24]);
            sampler.render(&mut output, &clip, ch, Some(hit), (0.0, 24), (true, false));
        }
    }

    #[test]
    fn single_voice_recall_preserves_a_one_shot_and_releases_a_secondary_loop() {
        use music::modulation::PlaybackMode;
        for mode in [PlaybackMode::Forward, PlaybackMode::Loop] {
            let mut state = music::Performance::default();
            state.channels[0].sample_slot = 17;
            state.channels[0].sample_region.mode = mode;
            state.channels[0].sample_envelope = [0, 0, 100, 1];
            let single =
                music::scene::MixerScene::capture_scoped(&state, music::scene::MixScope::Synth);
            state.channels[0].dual_voice = true;
            let mut sampler = Sampler::default();
            let clip = [[0.4, 0.4]; 1024];
            let mut block = [[0.; 2]; 24];
            for note in [60, 60] {
                let event = Event {
                    note,
                    glide_ms: 0,
                    velocity: 127,
                    accent: 100,
                    ratchets: 1,
                    gate: 0,
                    duration: 0,
                    patch_locks: Default::default(),
                };
                sampler.render(
                    &mut block,
                    &clip,
                    state.channels[0],
                    Some(event),
                    (0., 24),
                    (true, false),
                );
            }
            single.recall(&mut state);
            for _ in 0..2 {
                sampler.render(
                    &mut block,
                    &clip,
                    state.channels[0],
                    None,
                    (0., 24),
                    (true, false),
                );
            }
            assert_eq!(sampler.active_voices(), 2);
            assert_eq!(
                sampler.voices[1].envelope.released.is_some(),
                mode.looping()
            );
            for _ in 0..20 {
                sampler.render(
                    &mut block,
                    &clip,
                    state.channels[0],
                    None,
                    (0., 24),
                    (true, false),
                );
            }
            assert_eq!(sampler.active_voices(), if mode.looping() { 1 } else { 2 });
            for _ in 0..24 {
                sampler.render(
                    &mut block,
                    &clip,
                    state.channels[0],
                    None,
                    (0., 24),
                    (true, false),
                );
            }
            assert_eq!(sampler.active_voices(), u8::from(mode.looping()));
        }
    }

    #[test]
    fn choke_stops_both_playheads_and_fades_the_last_stereo_frame() {
        let mut ch = music::Performance::default().channels[0];
        ch.sample_slot = 1;
        ch.dual_voice = true;
        ch.sample_region.mode = music::modulation::PlaybackMode::Loop;
        let clip = [[0.5, -0.25]; 4];
        let hit = Event {
            glide_ms: 0,
            note: 60,
            velocity: 127,
            accent: 100,
            ratchets: 1,
            gate: 0,
            duration: 0,
            patch_locks: Default::default(),
        };
        let mut sampler = Sampler::default();
        for note in [60, 67] {
            sampler.render(
                &mut [[0.0; 2]; 24],
                &clip,
                ch,
                Some(Event { note, ..hit }),
                (0.0, 24),
                (true, false),
            );
        }
        assert_eq!(sampler.allocation.pitches, [Some(60), Some(67)]);
        let last = sampler.last;
        assert!(last[0] > 0.0 && last[1] < 0.0);
        sampler.choke();
        let mut tail = [[0.0; 2]; 72];
        sampler.render(&mut tail, &clip, ch, None, (1.0, 24), (true, false));
        for (i, frame) in tail.iter().enumerate() {
            let amount = (47_i32 - i as i32).max(0) as f32 / 48.0;
            assert_eq!(*frame, last.map(|x| x * amount));
        }
    }

    #[test]
    fn sample_adsr_uses_audio_frames_and_releases_from_the_current_attack_level() {
        let mut envelope = Amplitude {
            shape: [1, 1, 25, 2],
            ..Default::default()
        };
        let levels: Vec<_> = (0..1201).map(|_| envelope.next().unwrap()).collect();
        assert_eq!(
            [
                levels[0],
                levels[240],
                levels[480],
                levels[720],
                levels[960],
                levels[1200]
            ],
            [0.0, 0.5, 1.0, 0.625, 0.25, 0.25]
        );
        envelope.age = 240;
        envelope.released = Some(240);
        let release: Vec<_> = (0..961).map(|_| envelope.next()).collect();
        assert_eq!(
            [release[0], release[480], release[960]],
            [Some(0.5), Some(0.25), None]
        );
    }

    #[test]
    fn natural_release_fits_the_selected_region_at_the_triggered_pitch() {
        let mut env = Amplitude {
            shape: [0, 0, 100, 1],
            end_frame: Some(961),
            ..Default::default()
        };
        let levels: Vec<_> = (0..961).map(|_| env.next().unwrap()).collect();
        assert_eq!(
            [levels[0], levels[480], levels[720], levels[960]],
            [1.0, 1.0, 0.5, 0.0]
        );
    }

    #[test]
    fn overlapping_strikes_keep_their_own_envelope_after_a_live_edit() {
        let mut ch = music::Performance::default().channels[0];
        ch.sample_slot = 1;
        ch.dual_voice = true;
        ch.sample_region.mode = music::modulation::PlaybackMode::Loop;
        ch.sample_envelope = [10, 5, 15, 1];
        let hit = Event {
            glide_ms: 0,
            note: 60,
            velocity: 127,
            accent: 100,
            ratchets: 1,
            gate: 50,
            duration: 1,
            patch_locks: Default::default(),
        };
        let clip = [[0.4, -0.3]; 2];
        let mut sampler = Sampler::default();
        sampler.render(
            &mut [[0.0; 2]; 48],
            &clip,
            ch,
            Some(hit),
            (0.0, 24),
            (true, false),
        );
        ch.sample_envelope = [0, 0, 90, 5];
        sampler.render(
            &mut [[0.0; 2]; 48],
            &clip,
            ch,
            Some(Event { note: 67, ..hit }),
            (6.0, 24),
            (true, false),
        );
        sampler.render(
            &mut [[0.0; 2]; 240],
            &clip,
            ch,
            None,
            (12.0, 24),
            (true, false),
        );
        assert_eq!(sampler.voices[0].envelope.shape, [10, 5, 15, 1]);
        assert_eq!(sampler.voices[0].envelope.released, Some(96));
        assert_eq!(sampler.voices[1].envelope.released, None);
        sampler.render(
            &mut [[0.0; 2]; 241],
            &clip,
            ch,
            None,
            (18.0, 24),
            (true, false),
        );
        assert_eq!(sampler.allocation.pitches, [None, Some(67)]);
        assert_eq!(sampler.voices[1].envelope.released, Some(288));
    }

    #[test]
    fn distinct_notes_overlap_and_each_gate_releases_its_own_voice() {
        let mut ch = music::Performance::default().channels[0];
        ch.sample_slot = 1;
        ch.dual_voice = true;
        let clip = [[0.5, -0.25]; 100];
        let mut sampler = Sampler::default();
        let hit = Event {
            glide_ms: 0,
            note: 60,
            velocity: 127,
            accent: 100,
            ratchets: 1,
            gate: 50,
            duration: 1,
            patch_locks: Default::default(),
        };
        let mut output = [[0.0; 2]; 8];
        sampler.render(&mut output, &clip, ch, Some(hit), (0.0, 24), (true, false));
        assert_eq!(sampler.voices[0].position, 8.0);
        assert!(output[7][0] > 0.0 && output[7][1] < 0.0);
        sampler.render(
            &mut output,
            &clip,
            ch,
            Some(Event { note: 72, ..hit }),
            (6.0, 24),
            (true, false),
        );
        assert_eq!(sampler.allocation.pitches, [Some(60), Some(72)]);
        assert_eq!(sampler.voices[1].position, 16.0);
        sampler.render(&mut output, &clip, ch, None, (12.0, 24), (true, false));
        assert_eq!(sampler.allocation.pitches, [None, Some(72)]);
        sampler.render(&mut output, &clip, ch, None, (18.0, 24), (true, false));
        assert_eq!(sampler.allocation.pitches, [None, None]);
    }
}
