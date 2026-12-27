//! Procedural engine audio synth patch wired into `tsbe-audio`.
//!
//! Zero copyrighted real recordings. Supports dual-personality curves such as
//! Fio 128 "Il Topo" (tired 4-cylinder rattle below 4,000 RPM -> V12 roar above 4,000 RPM
//! + Quad Nitro turbine whine).

use tsbe_audio::{AudioEngine, DspRackConfig};

/// Parametric engine synthesizer patch.
#[derive(Debug, Clone, Copy)]
pub struct EngineSynthPatch {
    pub idle_cylinders: u8,
    pub high_cylinders: u8,
    pub crossover_rpm: f32,
    pub base_pitch_hz: f32,
    pub nitro_whine_hz: f32,
}

impl EngineSynthPatch {
    /// Inline-6 scream for Bram R3 GT.
    pub fn bram_inline6() -> Self {
        Self {
            idle_cylinders: 6,
            high_cylinders: 6,
            crossover_rpm: 4500.0,
            base_pitch_hz: 62.0,
            nitro_whine_hz: 1850.0,
        }
    }

    /// Fio 128 "Il Topo": tired 4-cyl rattle -> V12 roar past 4,000 RPM + Quad Nitro whine.
    pub fn fio_128_sleeper() -> Self {
        Self {
            idle_cylinders: 4,
            high_cylinders: 12,
            crossover_rpm: 4000.0,
            base_pitch_hz: 48.0,
            nitro_whine_hz: 2400.0,
        }
    }

    /// Computes fundamental firing frequency (Hz) and harmonic drive for a given RPM & nitro state.
    pub fn evaluate(&self, rpm: f32, nitro_active: bool) -> (f32, f32) {
        let clamped_rpm = rpm.clamp(800.0, 9500.0);
        let cyls = if clamped_rpm >= self.crossover_rpm {
            self.high_cylinders as f32
        } else {
            self.idle_cylinders as f32
        };
        // 4-stroke firing frequency = (RPM / 60) * (cylinders / 2)
        let firing_hz = (clamped_rpm / 60.0) * (cyls * 0.5) + self.base_pitch_hz * 0.25;
        let nitro_hz = if nitro_active { self.nitro_whine_hz } else { 0.0 };
        (firing_hz, nitro_hz)
    }

    /// Triggers a short procedural voice burst into `tsbe_audio::AudioEngine`.
    pub fn trigger_on_engine(
        &self,
        engine: &mut AudioEngine,
        rpm: f32,
        nitro_active: bool,
        duration_sec: f32,
    ) {
        let (firing_hz, nitro_hz) = self.evaluate(rpm, nitro_active);
        engine.play_spatial_tone(firing_hz, duration_sec, 0.35, [0.0, 0.0, -1.0]);
        if nitro_hz > 0.0 {
            engine.play_spatial_tone(nitro_hz, duration_sec, 0.20, [0.0, 0.0, -1.0]);
        }
    }
}

/// Creates a headless `tsbe-audio` engine configured for Velocity vehicle DSP.
pub fn create_vehicle_audio_engine() -> AudioEngine {
    AudioEngine::new(DspRackConfig::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fio_128_transitions_from_4cyl_idle_to_v12_roar_past_4000_rpm() {
        let patch = EngineSynthPatch::fio_128_sleeper();
        let (low_hz, low_nitro) = patch.evaluate(1200.0, false);
        let (high_hz, high_nitro) = patch.evaluate(6000.0, true);

        assert!(low_hz < 100.0, "Idle 4-cyl should be low rumble, got {} Hz", low_hz);
        assert!(high_hz > 550.0, "V12 at 6000 RPM should roar >550 Hz, got {} Hz", high_hz);
        assert_eq!(low_nitro, 0.0);
        assert_eq!(high_nitro, 2400.0);

        let mut engine = create_vehicle_audio_engine();
        patch.trigger_on_engine(&mut engine, 6200.0, true, 0.05);
        let mut buf = [0.0_f32; 256];
        engine.render_interleaved_stereo(&mut buf);
        let peak = buf.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()));
        assert!(peak > 0.001, "tsbe-audio must synthesize non-zero audio frames");
    }
}
