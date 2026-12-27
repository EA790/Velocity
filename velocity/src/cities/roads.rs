//! Real-world road network graph structures (nodes, edges, lane counts, speed limits, elevation).

use serde::Deserialize;

/// A road graph intersection / waypoint with real elevation data.
#[derive(Debug, Clone, Deserialize)]
pub struct RoadNode {
    pub id: u32,
    pub pos: [f32; 3],
    pub elevation_m: f32,
}

/// A road segment connecting two [`RoadNode`]s with real street name & geometry metadata.
#[derive(Debug, Clone, Deserialize)]
pub struct RoadEdge {
    pub street_name: String,
    pub from_node: u32,
    pub to_node: u32,
    pub lanes: u8,
    pub speed_limit_kmh: u16,
    pub road_class: String,
    pub slope_deg: f32,
}

/// Validated road network for a single city.
#[derive(Debug, Clone)]
pub struct RoadNetwork {
    pub nodes: Vec<RoadNode>,
    pub edges: Vec<RoadEdge>,
}

impl RoadNetwork {
    /// Builds a road network from parsed nodes and edges.
    pub fn new(nodes: Vec<RoadNode>, edges: Vec<RoadEdge>) -> Self {
        Self { nodes, edges }
    }

    /// Validates that every road edge references existing nodes and has valid lanes/speed.
    pub fn validate(&self) -> Result<(), String> {
        for edge in &self.edges {
            if !self.nodes.iter().any(|n| n.id == edge.from_node) {
                return Err(format!("Road '{}' references missing from_node {}", edge.street_name, edge.from_node));
            }
            if !self.nodes.iter().any(|n| n.id == edge.to_node) {
                return Err(format!("Road '{}' references missing to_node {}", edge.street_name, edge.to_node));
            }
            if edge.lanes == 0 || edge.speed_limit_kmh == 0 {
                return Err(format!("Road '{}' has invalid lanes or speed limit", edge.street_name));
            }
        }
        Ok(())
    }

    /// Checks whether a street name exists in this city's road network.
    pub fn has_street(&self, name: &str) -> bool {
        self.edges.iter().any(|e| e.street_name == name)
    }
}
