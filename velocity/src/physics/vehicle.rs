//! Rapier 3D raycast-suspension vehicle controller with gearbox, slip, handbrake, and nitro.

use crate::cars::{CarSpec, NitroTier};
use rapier3d::prelude::*;

/// Driver control inputs for one fixed physics step.
#[derive(Debug, Clone, Copy, Default)]
pub struct VehicleInput {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
    pub nitro: bool,
}

/// Telemetry snapshot for HUD, audio synth, and deformation rig.
#[derive(Debug, Clone, Copy)]
pub struct VehicleTelemetry {
    pub speed_kmh: f32,
    pub rpm: f32,
    pub gear: u8,
    pub wheel_compression: [f32; 4],
    pub lateral_slip: f32,
    pub nitro_charge: f32,
    pub nitro_active: bool,
}

/// Headless Rapier 3D vehicle simulation world for a single vehicle.
pub struct VehicleWorld {
    gravity: Vector,
    integration_parameters: IntegrationParameters,
    physics_pipeline: PhysicsPipeline,
    island_manager: IslandManager,
    broad_phase: DefaultBroadPhase,
    narrow_phase: NarrowPhase,
    rigid_body_set: RigidBodySet,
    collider_set: ColliderSet,
    impulse_joint_set: ImpulseJointSet,
    multibody_joint_set: MultibodyJointSet,
    soft_body_set: SoftBodySet,
    ccd_solver: CCDSolver,
    chassis_handle: RigidBodyHandle,
    spec: CarSpec,
    gear: u8,
    rpm: f32,
    nitro_charge: f32,
    wheel_compression: [f32; 4],
}

impl VehicleWorld {
    /// Spawns a flat ground plane and a dynamic chassis rigid body for `spec`.
    pub fn new(spec: CarSpec) -> Self {
        let mut rigid_body_set = RigidBodySet::new();
        let mut collider_set = ColliderSet::new();

        // Ground collider at y = 0.
        let ground = ColliderBuilder::cuboid(500.0, 0.5, 500.0)
            .translation(Vector::new(0.0, -0.5, 0.0))
            .build();
        collider_set.insert(ground);

        // Dynamic chassis rigid body.
        let chassis = RigidBodyBuilder::dynamic()
            .translation(Vector::new(0.0, 0.65, 0.0))
            .linear_damping(0.15)
            .angular_damping(1.2)
            .build();
        let chassis_handle = rigid_body_set.insert(chassis);
        let chassis_collider = ColliderBuilder::cuboid(0.95, 0.35, 2.2)
            .mass(spec.mass_kg)
            .friction(0.6)
            .build();
        collider_set.insert_with_parent(chassis_collider, chassis_handle, &mut rigid_body_set);

        Self {
            gravity: Vector::new(0.0, -9.81, 0.0),
            integration_parameters: IntegrationParameters::default(),
            physics_pipeline: PhysicsPipeline::new(),
            island_manager: IslandManager::new(),
            broad_phase: DefaultBroadPhase::new(),
            narrow_phase: NarrowPhase::new(),
            rigid_body_set,
            collider_set,
            impulse_joint_set: ImpulseJointSet::new(),
            multibody_joint_set: MultibodyJointSet::new(),
            soft_body_set: SoftBodySet::new(),
            ccd_solver: CCDSolver::new(),
            chassis_handle,
            spec,
            gear: 1,
            rpm: 900.0,
            nitro_charge: 1.0,
            wheel_compression: [0.0; 4],
        }
    }

    /// Advances Rapier by one fixed tick (`dt_sec`) with raycast wheel suspension & powertrain.
    pub fn step(&mut self, input: VehicleInput, dt_sec: f32) -> VehicleTelemetry {
        self.integration_parameters.dt = dt_sec;
        let rig = self.spec.rig_config();

        let (pos, linvel, rot) = {
            let body = &self.rigid_body_set[self.chassis_handle];
            (body.translation(), body.linvel(), *body.rotation())
        };

        // 4 wheel attachment offsets in chassis-local space (FL, FR, RL, RR).
        let wheel_offsets = [
            Vector::new(-0.85, -0.25, 1.45),
            Vector::new(0.85, -0.25, 1.45),
            Vector::new(-0.85, -0.25, -1.45),
            Vector::new(0.85, -0.25, -1.45),
        ];

        // Compute spring-damper suspension force per wheel against y = 0 ground.
        let mut total_up_force = 0.0_f32;
        let mut grounded_wheels = 0_u8;
        for (i, offset) in wheel_offsets.iter().enumerate() {
            let world_anchor = pos + rot * (*offset);
            let dist_to_ground = world_anchor.y;
            let max_reach = rig.suspension_rest_len + rig.wheel_radius;
            if dist_to_ground < max_reach {
                let compression = (max_reach - dist_to_ground).clamp(0.0, rig.suspension_rest_len);
                self.wheel_compression[i] = compression / rig.suspension_rest_len;
                let spring_f = compression * rig.suspension_stiffness;
                let damper_f = -linvel.y * rig.suspension_damping;
                total_up_force += (spring_f + damper_f).max(0.0);
                grounded_wheels += 1;
            } else {
                self.wheel_compression[i] = 0.0;
            }
        }

        // Powertrain, gearbox, nitro, steering & lateral grip.
        let forward = rot * Vector::new(0.0, 0.0, 1.0);
        let right = rot * Vector::new(1.0, 0.0, 0.0);
        let forward_speed = linvel.dot(forward);
        let lateral_speed = linvel.dot(right);
        let speed_kmh = forward_speed.abs() * 3.6;

        let nitro_active = input.nitro && self.nitro_charge > 0.01 && input.throttle > 0.1;
        if nitro_active {
            let drain = match self.spec.nitro_tier {
                NitroTier::Dual => 0.22,
                NitroTier::Quad => 0.16,
            };
            self.nitro_charge = (self.nitro_charge - drain * dt_sec).max(0.0);
        } else {
            self.nitro_charge = (self.nitro_charge + 0.04 * dt_sec).min(1.0);
        }

        let max_speed_mps = self.spec.top_speed_kmh / 3.6;
        let gear_ratio = [0.0, 3.4, 2.3, 1.65, 1.25, 1.0, 0.82];
        let speed_frac = (forward_speed.abs() / max_speed_mps).clamp(0.0, 1.2);
        self.gear = ((speed_frac * 5.0).floor() as u8 + 1).clamp(1, 6);
        self.rpm = (900.0 + speed_frac * 7100.0 * (gear_ratio[self.gear as usize] / 1.5))
            .clamp(900.0, 8800.0);

        if grounded_wheels > 0 {
            let base_accel = (self.spec.accel as f32 / 100.0) * 14.5;
            let nitro_boost = if nitro_active {
                match self.spec.nitro_tier {
                    NitroTier::Dual => 1.35,
                    NitroTier::Quad => 1.55,
                }
            } else {
                1.0
            };
            let drive_force = if forward_speed < max_speed_mps * nitro_boost {
                input.throttle.clamp(0.0, 1.0) * base_accel * self.spec.mass_kg * nitro_boost
            } else {
                0.0
            };
            let brake_force = input.brake.clamp(0.0, 1.0) * 18.0 * self.spec.mass_kg;
            let grip = if input.handbrake { 0.25 } else { 0.92 };
            let lateral_counter = -lateral_speed * grip * self.spec.mass_kg * 4.5;

            let net_force = forward * (drive_force - brake_force * forward_speed.signum())
                + right * lateral_counter
                + Vector::new(0.0, total_up_force, 0.0);
            let yaw_torque =
                Vector::new(0.0, input.steer.clamp(-1.0, 1.0) * self.spec.mass_kg * 2.8, 0.0);

            let body = &mut self.rigid_body_set[self.chassis_handle];
            body.add_force(net_force, true);
            body.add_torque(yaw_torque, true);
        }

        self.physics_pipeline.step(
            self.gravity,
            &self.integration_parameters,
            &mut self.island_manager,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.rigid_body_set,
            &mut self.collider_set,
            &mut self.impulse_joint_set,
            &mut self.multibody_joint_set,
            &mut self.soft_body_set,
            &mut self.ccd_solver,
            &(),
            &(),
        );

        VehicleTelemetry {
            speed_kmh,
            rpm: self.rpm,
            gear: self.gear,
            wheel_compression: self.wheel_compression,
            lateral_slip: lateral_speed.abs(),
            nitro_charge: self.nitro_charge,
            nitro_active,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::CarRoster;

    #[test]
    fn headless_rapier_vehicle_accelerates_and_engages_nitro() {
        let roster = CarRoster::load_embedded().expect("roster");
        let bram = roster.by_id("bram_r3_gt").expect("Bram R3 GT").clone();
        let mut world = VehicleWorld::new(bram);

        let mut last = VehicleTelemetry {
            speed_kmh: 0.0,
            rpm: 900.0,
            gear: 1,
            wheel_compression: [0.0; 4],
            lateral_slip: 0.0,
            nitro_charge: 1.0,
            nitro_active: false,
        };
        for _ in 0..90 {
            last = world.step(
                VehicleInput {
                    throttle: 1.0,
                    brake: 0.0,
                    steer: 0.0,
                    handbrake: false,
                    nitro: true,
                },
                1.0 / 60.0,
            );
        }

        assert!(last.speed_kmh > 40.0, "Expected vehicle to accelerate, got {} km/h", last.speed_kmh);
        assert!(last.nitro_active);
        assert!(last.nitro_charge < 1.0);
        assert!(last.rpm > 1200.0);
    }
}
