//! Race definitions (5-driver Circuits with shortcuts + Open-World Free Roam).

use crate::cities::navigation::FullCityRoadGraph;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum RaceMode {
    Circuit,
    Sprint,
    FreeRoam,
    Drift,
    Pursuit,
    Bounty,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShortcutDef {
    pub from_node: u32,
    pub to_node: u32,
    pub allowed_in_circuit: bool,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RaceDefinition {
    pub id: String,
    pub name: String,
    pub city: String,
    pub mode: RaceMode,
    pub time_of_day: String,
    pub laps: u8,
    pub driver_count: u8,
    pub barriers_enabled: bool,
    pub reward_cash: u32,
    pub checkpoint_nodes: Vec<u32>,
    #[serde(default)]
    pub shortcuts: Vec<ShortcutDef>,
}

impl RaceDefinition {
    /// Loads a race definition from TOML text.
    pub fn from_toml_str(raw: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(raw)
    }

    /// Validates checkpoints and shortcuts against the city's full road graph.
    pub fn validate_against_graph(&self, graph: &FullCityRoadGraph) -> Result<(), String> {
        for &cp in &self.checkpoint_nodes {
            if !graph.nodes.iter().any(|n| n.id == cp) {
                return Err(format!("Race '{}' checkpoint node {} missing from {}", self.id, cp, graph.city));
            }
        }
        for sc in &self.shortcuts {
            if sc.allowed_in_circuit && graph.route_astar(sc.from_node, sc.to_node).is_none() {
                return Err(format!("Shortcut '{}' does not reconnect on {}", sc.name, graph.city));
            }
        }
        Ok(())
    }
}

/// Open-world Free Roam session allowing arbitrary GPS waypoints with zero barriers.
#[derive(Debug, Clone)]
pub struct FreeRoamSession {
    pub city: String,
    pub waypoint_node: Option<u32>,
    pub distance_driven_m: f32,
    pub stunt_score: u32,
}

impl FreeRoamSession {
    pub fn new(city: &str) -> Self {
        Self {
            city: city.to_string(),
            waypoint_node: None,
            distance_driven_m: 0.0,
            stunt_score: 0,
        }
    }

    /// Sets any arbitrary waypoint on the city road graph and verifies a route exists.
    pub fn set_arbitrary_waypoint(
        &mut self,
        graph: &FullCityRoadGraph,
        start_node: u32,
        target_node: u32,
    ) -> bool {
        if graph.route_astar(start_node, target_node).is_some() {
            self.waypoint_node = Some(target_node);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn three_five_driver_circuits_and_three_free_roams_validate() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let la = FullCityRoadGraph::load_from_path(&base.join("cities/los_angeles_roads.json")).expect("LA");
        let bcn = FullCityRoadGraph::load_from_path(&base.join("cities/barcelona_roads.json")).expect("BCN");
        let tyo = FullCityRoadGraph::load_from_path(&base.join("cities/tokyo_roads.json")).expect("TYO");

        let circuits = [
            ("races/la_day_circuit.toml", &la),
            ("races/barcelona_day_circuit.toml", &bcn),
            ("races/tokyo_night_circuit.toml", &tyo),
        ];
        for (rel, graph) in circuits {
            let raw = std::fs::read_to_string(base.join(rel)).expect(rel);
            let race = RaceDefinition::from_toml_str(&raw).expect("parse race");
            assert_eq!(race.mode, RaceMode::Circuit);
            assert_eq!(race.driver_count, 5, "First races must be 5 drivers");
            assert_eq!(race.laps, 2);
            assert!(!race.shortcuts.is_empty());
            race.validate_against_graph(graph).expect("circuit must validate");
        }

        for (rel, graph, start, goal) in [
            ("races/la_free_roam.toml", &la, 100u32, 2200u32),
            ("races/barcelona_free_roam.toml", &bcn, 80u32, 1400u32),
            ("races/tokyo_free_roam.toml", &tyo, 200u32, 5000u32),
        ] {
            let raw = std::fs::read_to_string(base.join(rel)).expect(rel);
            let roam = RaceDefinition::from_toml_str(&raw).expect("parse free roam");
            assert_eq!(roam.mode, RaceMode::FreeRoam);
            assert!(!roam.barriers_enabled);
            let mut session = FreeRoamSession::new(&roam.city);
            assert!(session.set_arbitrary_waypoint(graph, start, goal));
        }
    }
}
