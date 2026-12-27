//! Accelerometer / gyroscope tilt steering with calibration, sensitivity, and low-pass smoothing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltSensitivity {
    Low,
    Medium,
    High,
}

impl TiltSensitivity {
    pub fn gain(self) -> f32 {
        match self {
            TiltSensitivity::Low => 1.4,
            TiltSensitivity::Medium => 2.2,
            TiltSensitivity::High => 3.2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TiltController {
    pub neutral_rad: f32,
    pub sensitivity: TiltSensitivity,
    pub smoothing_alpha: f32,
    pub invert: bool,
    filtered_steer: f32,
}

impl Default for TiltController {
    fn default() -> Self {
        Self {
            neutral_rad: 0.0,
            sensitivity: TiltSensitivity::Medium,
            smoothing_alpha: 0.25,
            invert: false,
            filtered_steer: 0.0,
        }
    }
}

impl TiltController {
    /// Calibrates neutral phone tilt angle.
    pub fn calibrate(&mut self, current_roll_rad: f32) {
        self.neutral_rad = current_roll_rad;
        self.filtered_steer = 0.0;
    }

    /// Updates smoothed steering output in `[-1.0, 1.0]` from raw roll angle (radians).
    pub fn sample(&mut self, roll_rad: f32) -> f32 {
        let mut raw = (roll_rad - self.neutral_rad) * self.sensitivity.gain();
        if self.invert {
            raw = -raw;
        }
        let clamped = raw.clamp(-1.0, 1.0);
        self.filtered_steer += self.smoothing_alpha * (clamped - self.filtered_steer);
        self.filtered_steer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_calibration_and_smoothing_produce_monotonic_steer() {
        let mut tilt = TiltController::default();
        tilt.calibrate(0.10);
        let mut prev = -2.0_f32;
        for step in 0..10 {
            let angle = 0.10 + (step as f32) * 0.05;
            let s = tilt.sample(angle);
            assert!(s >= prev, "steer must increase monotonically: {} < {}", s, prev);
            prev = s;
        }
        assert!(prev > 0.5);
    }
}
