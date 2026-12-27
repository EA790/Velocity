//! Velocity input system: on-screen touch, tilt steering, and Auto/Manual transmission.

pub mod gear;
pub mod tilt;
pub mod touch;

use gear::GearMode;

/// Unified driver input state consumed by physics & vehicle controller.
#[derive(Debug, Clone, Copy)]
pub struct InputState {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
    pub nitro: bool,
    pub gear_mode: GearMode,
    pub gear_up: bool,
    pub gear_down: bool,
    pub tilt_enabled: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            throttle: 0.0,
            brake: 0.0,
            steer: 0.0,
            handbrake: false,
            nitro: false,
            gear_mode: GearMode::Auto,
            gear_up: false,
            gear_down: false,
            tilt_enabled: false,
        }
    }
}
