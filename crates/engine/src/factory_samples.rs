//! Original procedural one-shots. Generate these on a control or loading thread.
use crate::SAMPLE_RATE;
use std::f64::consts::TAU;

#[derive(Clone, Copy)]
pub enum FactorySample {
    Kick,
    Snare,
    ClosedHat,
    Zap,
}

impl FactorySample {
    pub const ALL: [Self; 4] = [Self::Kick, Self::Snare, Self::ClosedHat, Self::Zap];

    pub fn name(self) -> &'static str {
        music::parameters::FACTORY_SAMPLE_NAMES[self as usize]
    }

    pub fn frames(self) -> Vec<[f32; 2]> {
        let length_ms = match self {
            Self::Kick => 450,
            Self::Snare => 280,
            Self::ClosedHat => 110,
            Self::Zap => 320,
        };
        let count = (SAMPLE_RATE * length_ms / 1000) as usize;
        let mut phase = 0.0_f64;
        let mut seed = 0x781c9a0d_u32;
        let mut last_noise = 0.0;
        (0..count)
            .map(|i| {
                let t = i as f64 / f64::from(SAMPLE_RATE);
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = 2.0 * f64::from(seed) / f64::from(u32::MAX) - 1.0;
                let high = (noise - last_noise) * 0.5;
                last_noise = noise;
                let (hz, tonal, hiss) = match self {
                    Self::Kick => (
                        49.0 + 135.0 * (-55.0 * t).exp(),
                        0.9 * (-11.0 * t).exp(),
                        0.12 * (-240.0 * t).exp(),
                    ),
                    Self::Snare => (
                        172.0 + 50.0 * (-40.0 * t).exp(),
                        0.42 * (-28.0 * t).exp(),
                        0.55 * (-19.0 * t).exp(),
                    ),
                    Self::ClosedHat => (6921.0, 0.08 * (-75.0 * t).exp(), 0.8 * (-55.0 * t).exp()),
                    Self::Zap => (
                        115.0 + 1500.0 * (-19.0 * t).exp(),
                        0.8 * (-14.0 * t).exp(),
                        0.0,
                    ),
                };
                let fade = (i as f64 / 16.0).min(1.0) * ((count - i - 1) as f64 / 96.0).min(1.0);
                let sample = (phase.sin() * tonal + high * hiss) * fade;
                phase += TAU * hz / f64::from(SAMPLE_RATE);
                [sample as f32; 2]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_shots_have_distinct_timbres_and_silent_edges() {
        let clips = FactorySample::ALL.map(FactorySample::frames);
        for (index, clip) in clips.iter().enumerate() {
            assert_eq!(clip.first(), Some(&[0.0; 2]));
            assert_eq!(clip.last(), Some(&[0.0; 2]));
            assert!(clip.iter().flatten().all(|x| x.abs() <= 1.0));
            assert!(clip.iter().any(|f| f[0].abs() > 0.3));
            assert_eq!(*clip, FactorySample::ALL[index].frames());
            for other in &clips[..index] {
                assert_ne!(clip[..480], other[..480]);
            }
        }
    }
}
