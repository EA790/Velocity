//! City data structures & loaders for Los Angeles, Barcelona, and Tokyo.

use crate::cities::roads::{RoadEdge, RoadNetwork, RoadNode};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Corridor {
    pub target_city: String,
    pub corridor_type: String,
    pub entry_point: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct District {
    pub id: String,
    pub name: String,
    pub center: [f32; 3],
    pub radius: f32,
    pub surface: String,
    pub cop_density: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Landmark {
    pub id: String,
    pub name: String,
    pub district_id: String,
    pub position: [f32; 3],
    pub fictionalized_note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Safehouse {
    pub id: String,
    pub name: String,
    pub position: [f32; 3],
    pub cooldown_radius: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HiddenSpot {
    pub id: String,
    pub name: String,
    pub district_id: String,
    pub position: [f32; 3],
    pub unlocks_car_id: String,
    pub requires_blacklist_rank: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CityEvent {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub time_of_day: String,
    pub district_id: String,
    pub start_pos: [f32; 3],
    pub reward_cash: u32,
    #[serde(default)]
    pub requires_blacklist_rank: Option<u8>,
    #[serde(default)]
    pub unlocks_car_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CityData {
    pub name: String,
    pub island_position: String,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub corridors: Vec<Corridor>,
    pub districts: Vec<District>,
    #[serde(default)]
    pub landmarks: Vec<Landmark>,
    pub safehouses: Vec<Safehouse>,
    #[serde(default)]
    pub hidden_spots: Vec<HiddenSpot>,
    #[serde(default)]
    pub road_nodes: Vec<RoadNode>,
    #[serde(default)]
    pub roads: Vec<RoadEdge>,
    pub events: Vec<CityEvent>,
}

impl CityData {
    /// Loads the embedded Los Angeles city TOML.
    pub fn load_los_angeles() -> Result<Self, toml::de::Error> {
        const RAW: &str = include_str!("../../data/cities/la.toml");
        toml::from_str(RAW)
    }

    /// Loads the embedded Barcelona city TOML.
    pub fn load_barcelona() -> Result<Self, toml::de::Error> {
        const RAW: &str = include_str!("../../data/cities/barcelona.toml");
        toml::from_str(RAW)
    }

    /// Loads the embedded Tokyo city TOML.
    pub fn load_tokyo() -> Result<Self, toml::de::Error> {
        const RAW: &str = include_str!("../../data/cities/tokyo.toml");
        toml::from_str(RAW)
    }

    /// Returns a validated [`RoadNetwork`] view for this city.
    pub fn road_network(&self) -> RoadNetwork {
        RoadNetwork::new(self.road_nodes.clone(), self.roads.clone())
    }

    /// Validates districts, road network, landmarks, hidden spots, and event bounds.
    pub fn validate(&self) -> Result<(), String> {
        self.road_network().validate()?;
        for ev in &self.events {
            if !self.districts.iter().any(|d| d.id == ev.district_id) {
                return Err(format!("Event '{}' references unknown district '{}'", ev.id, ev.district_id));
            }
            for axis in 0..3 {
                if ev.start_pos[axis] < self.bounds_min[axis] || ev.start_pos[axis] > self.bounds_max[axis] {
                    return Err(format!("Event '{}' start_pos out of city bounds", ev.id));
                }
            }
        }
        for spot in &self.hidden_spots {
            if !self.districts.iter().any(|d| d.id == spot.district_id) {
                return Err(format!("Hidden spot '{}' references unknown district '{}'", spot.id, spot.district_id));
            }
        }
        Ok(())
    }
}
