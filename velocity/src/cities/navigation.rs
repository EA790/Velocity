//! Full city road-graph loader and A* navigation router with one-way & speed penalties.

use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

#[derive(Debug, Clone, Deserialize)]
pub struct GraphNode {
    pub id: u32,
    pub lat: f64,
    pub lon: f64,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub elevation: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GraphEdge {
    pub id: u32,
    pub from_node: u32,
    pub to_node: u32,
    pub name: String,
    pub road_class: String,
    pub lanes: u8,
    pub speed_limit_kmh: u16,
    pub one_way: bool,
    pub width_m: f32,
    pub surface: String,
    pub slope_deg: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OfficialLandmark {
    pub id: String,
    pub official_name: String,
    pub position: [f32; 3],
    pub kind: String,
    pub height_m: f32,
    pub original_model_notes: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FullCityRoadGraph {
    pub city: String,
    pub origin_lat: f64,
    pub origin_lon: f64,
    pub cell_size_m: f32,
    pub landmarks: Vec<OfficialLandmark>,
    pub signage: Vec<String>,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

/// Turn-by-turn maneuver icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maneuver {
    Straight,
    Left,
    Right,
    UTurn,
    Arrive,
}

/// Single step in a computed GPS route.
#[derive(Debug, Clone)]
pub struct RouteStep {
    pub edge_id: u32,
    pub street_name: String,
    pub maneuver: Maneuver,
    pub distance_m: f32,
    pub eta_sec: f32,
    pub end_pos: [f32; 3],
}

/// Complete A* route result.
#[derive(Debug, Clone)]
pub struct ComputedRoute {
    pub node_ids: Vec<u32>,
    pub steps: Vec<RouteStep>,
    pub total_distance_m: f32,
    pub total_eta_sec: f32,
}

#[derive(Copy, Clone)]
struct State {
    cost: f32,
    node: u32,
}

impl Eq for State {}
impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        self.cost.to_bits() == other.cost.to_bits() && self.node == other.node
    }
}
impl Ord for State {
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.total_cmp(&self.cost)
    }
}
impl PartialOrd for State {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl FullCityRoadGraph {
    /// Loads a full city road graph from a JSON file on disk.
    pub fn load_from_path(path: &std::path::Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| format!("read {}: {}", path.display(), e))?;
        serde_json::from_str(&raw).map_err(|e| format!("parse {}: {}", path.display(), e))
    }

    /// Finds the nearest graph node to world `(x, z)`.
    pub fn nearest_node(&self, x: f32, z: f32) -> Option<&GraphNode> {
        self.nodes.iter().min_by(|a, b| {
            let da = (a.x - x).powi(2) + (a.z - z).powi(2);
            let db = (b.x - x).powi(2) + (b.z - z).powi(2);
            da.total_cmp(&db)
        })
    }

    /// Computes an A* route from `start_id` to `goal_id`, enforcing one-way edges.
    pub fn route_astar(&self, start_id: u32, goal_id: u32) -> Option<ComputedRoute> {
        let node_map: HashMap<u32, &GraphNode> = self.nodes.iter().map(|n| (n.id, n)).collect();
        let goal = *node_map.get(&goal_id)?;

        // Build adjacency list respecting `one_way`.
        let mut adj: HashMap<u32, Vec<(u32, &GraphEdge)>> = HashMap::with_capacity(self.nodes.len());
        for e in &self.edges {
            adj.entry(e.from_node).or_default().push((e.to_node, e));
            if !e.one_way {
                adj.entry(e.to_node).or_default().push((e.from_node, e));
            }
        }

        let mut dist: HashMap<u32, f32> = HashMap::new();
        let mut prev: HashMap<u32, (u32, &GraphEdge)> = HashMap::new();
        let mut heap = BinaryHeap::new();

        dist.insert(start_id, 0.0);
        heap.push(State { cost: 0.0, node: start_id });

        while let Some(State { cost: _, node }) = heap.pop() {
            if node == goal_id {
                break;
            }
            let cur_g = *dist.get(&node).unwrap_or(&f32::INFINITY);
            let cur_node = node_map[&node];
            if let Some(neighbors) = adj.get(&node) {
                for &(next_id, edge) in neighbors {
                    let next_node = node_map[&next_id];
                    let dx = next_node.x - cur_node.x;
                    let dz = next_node.z - cur_node.z;
                    let seg_len = (dx * dx + dz * dz).sqrt().max(1.0);
                    let speed_mps = (edge.speed_limit_kmh.max(20) as f32) / 3.6;
                    let time_cost = seg_len / speed_mps;
                    let next_g = cur_g + time_cost;
                    if next_g < *dist.get(&next_id).unwrap_or(&f32::INFINITY) {
                        dist.insert(next_id, next_g);
                        prev.insert(next_id, (node, edge));
                        let h = ((goal.x - next_node.x).powi(2) + (goal.z - next_node.z).powi(2)).sqrt() / 35.0;
                        heap.push(State { cost: next_g + h, node: next_id });
                    }
                }
            }
        }

        if !prev.contains_key(&goal_id) && start_id != goal_id {
            return None;
        }

        let mut rev_nodes = vec![goal_id];
        let mut rev_edges = Vec::new();
        let mut cur = goal_id;
        while let Some(&(p, edge)) = prev.get(&cur) {
            rev_edges.push((p, cur, edge));
            rev_nodes.push(p);
            cur = p;
        }
        rev_nodes.reverse();
        rev_edges.reverse();

        let mut steps = Vec::with_capacity(rev_edges.len());
        let mut total_distance_m = 0.0_f32;
        let mut total_eta_sec = 0.0_f32;
        let mut prev_dir: Option<(f32, f32)> = None;

        for (i, (u, v, edge)) in rev_edges.iter().enumerate() {
            let nu = node_map[u];
            let nv = node_map[v];
            let dx = nv.x - nu.x;
            let dz = nv.z - nu.z;
            let seg_len = (dx * dx + dz * dz).sqrt().max(1.0);
            let dir = (dx / seg_len, dz / seg_len);
            let maneuver = if i + 1 == rev_edges.len() {
                Maneuver::Arrive
            } else if let Some((px, pz)) = prev_dir {
                let cross = px * dir.1 - pz * dir.0;
                let dot = px * dir.0 + pz * dir.1;
                if dot < -0.7 {
                    Maneuver::UTurn
                } else if cross > 0.35 {
                    Maneuver::Left
                } else if cross < -0.35 {
                    Maneuver::Right
                } else {
                    Maneuver::Straight
                }
            } else {
                Maneuver::Straight
            };
            prev_dir = Some(dir);
            let eta = seg_len / ((edge.speed_limit_kmh.max(20) as f32) / 3.6);
            total_distance_m += seg_len;
            total_eta_sec += eta;
            steps.push(RouteStep {
                edge_id: edge.id,
                street_name: edge.name.clone(),
                maneuver,
                distance_m: seg_len,
                eta_sec: eta,
                end_pos: [nv.x, nv.y, nv.z],
            });
        }

        Some(ComputedRoute {
            node_ids: rev_nodes,
            steps,
            total_distance_m,
            total_eta_sec,
        })
    }

    /// Searches both named streets and official landmarks by case-insensitive substring.
    pub fn search(&self, query: &str) -> Vec<String> {
        let q = query.to_lowercase();
        let mut results = Vec::new();
        for lm in &self.landmarks {
            if lm.official_name.to_lowercase().contains(&q) {
                results.push(format!("Landmark: {}", lm.official_name));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for e in &self.edges {
            if e.name.to_lowercase().contains(&q) && seen.insert(e.name.as_str()) {
                results.push(format!("Street: {}", e.name));
                if results.len() >= 25 {
                    break;
                }
            }
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn full_city_graphs_meet_scale_targets_and_route_cleanly() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/cities");
        let la = FullCityRoadGraph::load_from_path(&base.join("los_angeles_roads.json")).expect("LA graph");
        let bcn = FullCityRoadGraph::load_from_path(&base.join("barcelona_roads.json")).expect("BCN graph");
        let tyo = FullCityRoadGraph::load_from_path(&base.join("tokyo_roads.json")).expect("TYO graph");

        assert!(la.edges.len() > 5_000, "LA edges {} <= 5000", la.edges.len());
        assert!(bcn.edges.len() > 3_000, "BCN edges {} <= 3000", bcn.edges.len());
        assert!(tyo.edges.len() > 15_000, "TYO edges {} <= 15000", tyo.edges.len());

        // Official landmark names check.
        assert!(tyo.search("Shibuya Crossing").iter().any(|r| r.contains("Shibuya Crossing")));
        assert!(tyo.search("Route 246").iter().any(|r| r.contains("Route 246")));
        assert!(tyo.landmarks.iter().any(|l| l.official_name == "Tokyo Tower"));
        assert!(bcn.landmarks.iter().any(|l| l.official_name == "Sagrada Familia"));

        // Route across LA from Downtown to Coastal PCH.
        let start = la.nearest_node(0.0, 0.0).expect("start").id;
        let goal = la.nearest_node(-1500.0, 750.0).expect("goal").id;
        let route = la.route_astar(start, goal).expect("LA route must exist");
        assert!(route.total_distance_m > 1400.0);
        assert!(route.total_eta_sec > 30.0);
    }
}
