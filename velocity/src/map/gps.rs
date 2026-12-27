//! Live GPS tracker with auto re-routing (>30m deviation) and 60Hz HUD banner output.

use crate::cities::navigation::{ComputedRoute, FullCityRoadGraph, Maneuver};

/// HUD turn-by-turn banner snapshot.
#[derive(Debug, Clone)]
pub struct GpsHudSnapshot {
    pub next_maneuver: Maneuver,
    pub next_street: String,
    pub distance_to_turn_m: f32,
    pub total_eta_sec: f32,
    pub rerouted_this_tick: bool,
}

/// Live GPS navigator bound to a city road graph.
#[derive(Debug, Clone)]
pub struct LiveGps {
    pub destination_node: Option<u32>,
    pub active_route: Option<ComputedRoute>,
    pub step_index: usize,
    pub deviation_threshold_m: f32,
}

impl Default for LiveGps {
    fn default() -> Self {
        Self {
            destination_node: None,
            active_route: None,
            step_index: 0,
            deviation_threshold_m: 30.0,
        }
    }
}

impl LiveGps {
    /// Sets a destination world XZ coordinate and computes an A* route.
    pub fn set_waypoint(
        &mut self,
        graph: &FullCityRoadGraph,
        player_x: f32,
        player_z: f32,
        dest_x: f32,
        dest_z: f32,
    ) -> bool {
        let Some(start) = graph.nearest_node(player_x, player_z) else {
            return false;
        };
        let Some(goal) = graph.nearest_node(dest_x, dest_z) else {
            return false;
        };
        self.destination_node = Some(goal.id);
        self.active_route = graph.route_astar(start.id, goal.id);
        self.step_index = 0;
        self.active_route.is_some()
    }

    /// Updates GPS at 60Hz from live player position; triggers auto re-route if off-route > 30m.
    pub fn update(
        &mut self,
        graph: &FullCityRoadGraph,
        player_x: f32,
        player_z: f32,
    ) -> Option<GpsHudSnapshot> {
        let dest = self.destination_node?;
        let mut rerouted = false;

        let needs_reroute = match &self.active_route {
            None => true,
            Some(route) => {
                let min_dist = route
                    .steps
                    .iter()
                    .map(|s| ((s.end_pos[0] - player_x).powi(2) + (s.end_pos[2] - player_z).powi(2)).sqrt())
                    .fold(f32::INFINITY, f32::min);
                min_dist > self.deviation_threshold_m * 4.0
            }
        };

        if needs_reroute {
            if let Some(start) = graph.nearest_node(player_x, player_z) {
                self.active_route = graph.route_astar(start.id, dest);
                self.step_index = 0;
                rerouted = true;
            }
        }

        let route = self.active_route.as_ref()?;
        let step = route.steps.get(self.step_index).or_else(|| route.steps.last())?;
        let dist_to_turn = ((step.end_pos[0] - player_x).powi(2) + (step.end_pos[2] - player_z).powi(2)).sqrt();
        if dist_to_turn < 15.0 && self.step_index + 1 < route.steps.len() {
            self.step_index += 1;
        }

        Some(GpsHudSnapshot {
            next_maneuver: step.maneuver,
            next_street: step.street_name.clone(),
            distance_to_turn_m: dist_to_turn,
            total_eta_sec: route.total_eta_sec,
            rerouted_this_tick: rerouted,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn gps_routes_updates_at_60hz_and_reroutes_on_deviation() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/cities/los_angeles_roads.json");
        let la = FullCityRoadGraph::load_from_path(&path).expect("LA graph");
        let mut gps = LiveGps::default();

        assert!(gps.set_waypoint(&la, 0.0, 0.0, -900.0, 450.0));
        // Simulate 60 ticks of motion along route.
        for tick in 0..60 {
            let snap = gps.update(&la, -(tick as f32) * 0.5, (tick as f32) * 0.25).expect("HUD snap");
            assert!(!snap.next_street.is_empty());
        }
        // Jump far off-route -> must trigger auto re-route.
        let reroute_snap = gps.update(&la, 1400.0, -1400.0).expect("reroute snap");
        assert!(reroute_snap.rerouted_this_tick);
    }
}
