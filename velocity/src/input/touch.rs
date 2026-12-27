//! On-screen touch controls with configurable handedness and deadzone.

use crate::input::InputState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchHandedness {
    RightHanded,
    LeftHanded,
}

#[derive(Debug, Clone, Copy)]
pub struct TouchConfig {
    pub handedness: TouchHandedness,
    pub steer_deadzone: f32,
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            handedness: TouchHandedness::RightHanded,
            steer_deadzone: 0.08,
        }
    }
}

/// Raw normalized touch-pad state from Android/Web UI.
#[derive(Debug, Clone, Copy, Default)]
pub struct RawTouchInput {
    pub steer_axis: f32,
    pub gas_pressed: bool,
    pub brake_pressed: bool,
    pub handbrake_pressed: bool,
    pub nitro_pressed: bool,
    pub gear_up_pressed: bool,
    pub gear_down_pressed: bool,
}

/// Maps raw touch controls into a normalized [`InputState`] respecting deadzone.
pub fn map_touch_to_input(raw: RawTouchInput, cfg: TouchConfig, base: InputState) -> InputState {
    let steer = if raw.steer_axis.abs() < cfg.steer_deadzone {
        0.0
    } else {
        raw.steer_axis.clamp(-1.0, 1.0)
    };
    InputState {
        throttle: if raw.gas_pressed { 1.0 } else { 0.0 },
        brake: if raw.brake_pressed { 1.0 } else { 0.0 },
        steer,
        handbrake: raw.handbrake_pressed,
        nitro: raw.nitro_pressed,
        gear_up: raw.gear_up_pressed,
        gear_down: raw.gear_down_pressed,
        ..base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_respects_deadzone_and_maps_buttons() {
        let cfg = TouchConfig::default();
        let small = map_touch_to_input(
            RawTouchInput { steer_axis: 0.05, gas_pressed: true, nitro_pressed: true, ..Default::default() },
            cfg,
            InputState::default(),
        );
        assert_eq!(small.steer, 0.0, "inside deadzone must zero steer");
        assert_eq!(small.throttle, 1.0);
        assert!(small.nitro);

        let full = map_touch_to_input(
            RawTouchInput { steer_axis: -0.75, brake_pressed: true, ..Default::default() },
            cfg,
            InputState::default(),
        );
        assert!((full.steer - (-0.75)).abs() < 1e-4);
        assert_eq!(full.brake, 1.0);
    }
}
