//! Auto / Manual transmission controller with rev limiter & downshift protection.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GearMode {
    Auto,
    Manual,
}

#[derive(Debug, Clone)]
pub struct Transmission {
    pub mode: GearMode,
    pub gear: u8,
    pub max_gears: u8,
    pub redline_rpm: f32,
    pub shift_cut_timer_sec: f32,
}

impl Default for Transmission {
    fn default() -> Self {
        Self {
            mode: GearMode::Auto,
            gear: 1,
            max_gears: 6,
            redline_rpm: 8200.0,
            shift_cut_timer_sec: 0.0,
        }
    }
}

impl Transmission {
    /// Updates transmission; returns effective throttle multiplier (`0.0` during rev-limit cut or shift cut).
    pub fn step(&mut self, rpm: f32, gear_up: bool, gear_down: bool, dt_sec: f32) -> f32 {
        self.shift_cut_timer_sec = (self.shift_cut_timer_sec - dt_sec).max(0.0);

        match self.mode {
            GearMode::Auto => {
                if rpm >= self.redline_rpm * 0.90 && self.gear < self.max_gears {
                    self.gear += 1;
                    self.shift_cut_timer_sec = 0.08;
                } else if rpm <= 2400.0 && self.gear > 1 {
                    self.gear -= 1;
                }
            }
            GearMode::Manual => {
                if gear_up && self.gear < self.max_gears {
                    self.gear += 1;
                    self.shift_cut_timer_sec = 0.09;
                } else if gear_down && self.gear > 1 {
                    // Block downshift if projected RPM would exceed safe redline.
                    let projected_rpm = rpm * 1.38;
                    if projected_rpm <= self.redline_rpm {
                        self.gear -= 1;
                        self.shift_cut_timer_sec = 0.06;
                    }
                }
            }
        }

        if self.shift_cut_timer_sec > 0.0 || rpm >= self.redline_rpm {
            0.0
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_gear_upshifts_cuts_overrev_and_blocks_unsafe_downshift() {
        let mut tx = Transmission { mode: GearMode::Manual, gear: 2, ..Default::default() };

        // Upshift at 6500 RPM works.
        let _ = tx.step(6500.0, true, false, 1.0 / 60.0);
        assert_eq!(tx.gear, 3);

        // Over-rev at 8500 RPM cuts throttle to 0.0.
        let cut = tx.step(8500.0, false, false, 0.2);
        assert_eq!(cut, 0.0);

        // Unsafe downshift at 7200 RPM is blocked (7200 * 1.38 > 8200).
        let _ = tx.step(7200.0, false, true, 0.2);
        assert_eq!(tx.gear, 3);

        // Safe downshift at 4000 RPM succeeds.
        let _ = tx.step(4000.0, false, true, 0.2);
        assert_eq!(tx.gear, 2);
    }
}
