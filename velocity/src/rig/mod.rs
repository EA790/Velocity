//! Rigged vehicle deformation, breakable glass, detachable parts, alignment & breakdown.
//!
//! Driven by real Rapier contact impulses (not cosmetic texture swaps).

use crate::pools::{DetachedPart, GlassShard, PoolHandle, WorldPools};

/// Body panel zones mapped to rigged armature bones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BodyPanel {
    FrontBumper = 0,
    RearBumper = 1,
    Hood = 2,
    Trunk = 3,
    LeftDoor = 4,
    RightDoor = 5,
    Roof = 6,
    Spoiler = 7,
}

/// Breakable glass panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum GlassPane {
    Windshield = 0,
    RearWindow = 1,
    LeftWindow = 2,
    RightWindow = 3,
}

/// Per-panel deformation state fed to the rigged bone & vertex-dent buffer.
#[derive(Debug, Clone, Copy, Default)]
pub struct PanelState {
    pub bend_amount: f32,
    pub dent_depth: f32,
    pub detached: bool,
}

/// Engine health state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    Healthy,
    Smoking,
    Stalled,
}

/// Contact event forwarded from Rapier physics.
#[derive(Debug, Clone, Copy)]
pub struct ImpactEvent {
    pub panel: BodyPanel,
    pub impulse_ns: f32,
    pub contact_point: [f32; 3],
    pub contact_normal: [f32; 3],
    pub hits_wheel: bool,
}

/// Complete runtime damage & rig state for a single vehicle.
#[derive(Debug, Clone)]
pub struct VehicleRigState {
    pub panels: [PanelState; 8],
    pub glass_intact: [bool; 4],
    pub steering_alignment_bias: f32,
    pub engine_health: f32,
    pub engine_state: EngineState,
    pub carbon_unbreakable: bool,
    pub spawned_shards: Vec<PoolHandle>,
    pub spawned_parts: Vec<PoolHandle>,
}

impl VehicleRigState {
    pub fn new(carbon_unbreakable: bool) -> Self {
        Self {
            panels: [PanelState::default(); 8],
            glass_intact: [true; 4],
            steering_alignment_bias: 0.0,
            engine_health: 1.0,
            engine_state: EngineState::Healthy,
            carbon_unbreakable,
            spawned_shards: Vec::new(),
            spawned_parts: Vec::new(),
        }
    }

    /// Applies a Rapier contact impulse to the rigged panels, glass, alignment, and engine.
    pub fn apply_impact(&mut self, impact: ImpactEvent, pools: &mut WorldPools) {
        if impact.impulse_ns <= 250.0 {
            return;
        }
        let idx = impact.panel as usize;
        let resistance = if self.carbon_unbreakable { 0.12 } else { 1.0 };
        let severity = ((impact.impulse_ns - 250.0) / 4500.0).clamp(0.0, 1.0) * resistance;

        let panel = &mut self.panels[idx];
        panel.bend_amount = (panel.bend_amount + severity * 0.75).min(1.0);
        panel.dent_depth = (panel.dent_depth + severity * 0.25).min(0.35);

        // Detachable parts fly off on high-speed impacts (unless unbreakable carbon chassis).
        let detachable = matches!(
            impact.panel,
            BodyPanel::FrontBumper
                | BodyPanel::RearBumper
                | BodyPanel::Hood
                | BodyPanel::LeftDoor
                | BodyPanel::RightDoor
                | BodyPanel::Spoiler
        );
        if detachable && !panel.detached && !self.carbon_unbreakable && impact.impulse_ns >= 3800.0 {
            panel.detached = true;
            if let Some(handle) = pools.detached_parts.spawn(DetachedPart {
                part_id: impact.panel as u8,
                position: impact.contact_point,
                velocity: [
                    impact.contact_normal[0] * 8.0,
                    4.5,
                    impact.contact_normal[2] * 8.0,
                ],
                lifetime_sec: 12.0,
            }) {
                self.spawned_parts.push(handle);
            }
        }

        // Breakable glass shatters into pooled fragments.
        if impact.impulse_ns >= 2400.0 {
            let pane = match impact.panel {
                BodyPanel::FrontBumper | BodyPanel::Hood | BodyPanel::Roof => GlassPane::Windshield,
                BodyPanel::RearBumper | BodyPanel::Trunk | BodyPanel::Spoiler => GlassPane::RearWindow,
                BodyPanel::LeftDoor => GlassPane::LeftWindow,
                BodyPanel::RightDoor => GlassPane::RightWindow,
            };
            let p_idx = pane as usize;
            if self.glass_intact[p_idx] {
                self.glass_intact[p_idx] = false;
                for shard_i in 0..8 {
                    let spread = (shard_i as f32 - 3.5) * 0.8;
                    if let Some(handle) = pools.glass_shards.spawn(GlassShard {
                        position: impact.contact_point,
                        velocity: [
                            impact.contact_normal[0] * 5.0 + spread,
                            2.5 + (shard_i % 3) as f32,
                            impact.contact_normal[2] * 5.0,
                        ],
                        lifetime_sec: 4.0,
                    }) {
                        self.spawned_shards.push(handle);
                    }
                }
            }
        }

        // Curb / wheel hit pulls steering alignment.
        if impact.hits_wheel {
            let dir = if impact.contact_point[0] >= 0.0 { 1.0 } else { -1.0 };
            self.steering_alignment_bias =
                (self.steering_alignment_bias + dir * severity * 0.15).clamp(-0.35, 0.35);
        }

        // Front impacts degrade engine health toward smoking / stalled states.
        if matches!(impact.panel, BodyPanel::FrontBumper | BodyPanel::Hood) {
            self.engine_health = (self.engine_health - severity * 0.55).max(0.0);
            self.engine_state = if self.engine_health <= 0.10 {
                EngineState::Stalled
            } else if self.engine_health <= 0.55 {
                EngineState::Smoking
            } else {
                EngineState::Healthy
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_impulse_detaches_bumper_shatters_windshield_and_degrades_engine() {
        let mut pools = WorldPools::default();
        let mut rig = VehicleRigState::new(false);

        rig.apply_impact(
            ImpactEvent {
                panel: BodyPanel::FrontBumper,
                impulse_ns: 4600.0,
                contact_point: [0.6, 0.4, 2.1],
                contact_normal: [0.0, 0.2, -1.0],
                hits_wheel: true,
            },
            &mut pools,
        );

        assert!(rig.panels[BodyPanel::FrontBumper as usize].detached);
        assert!(!rig.glass_intact[GlassPane::Windshield as usize]);
        assert_eq!(pools.detached_parts.active_count(), 1);
        assert_eq!(pools.glass_shards.active_count(), 8);
        assert!(rig.steering_alignment_bias > 0.0);
        assert_ne!(rig.engine_state, EngineState::Healthy);
    }

    #[test]
    fn fio_128_carbon_chassis_resists_detachment() {
        let mut pools = WorldPools::default();
        let mut rig = VehicleRigState::new(true);

        rig.apply_impact(
            ImpactEvent {
                panel: BodyPanel::FrontBumper,
                impulse_ns: 5000.0,
                contact_point: [0.0, 0.4, 2.0],
                contact_normal: [0.0, 0.0, -1.0],
                hits_wheel: false,
            },
            &mut pools,
        );

        assert!(!rig.panels[BodyPanel::FrontBumper as usize].detached);
        assert_eq!(pools.detached_parts.active_count(), 0);
    }
}
