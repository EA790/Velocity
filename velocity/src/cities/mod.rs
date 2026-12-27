//! World map (3 interconnected triangle islands) and city modules.

pub mod la;
pub mod navigation;
pub mod roads;
pub mod streaming;

use la::CityData;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct IslandEntry {
    pub id: String,
    pub name: String,
    pub position: String,
    pub center_km: [f32; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorldCorridor {
    pub id: String,
    pub from_city: String,
    pub to_city: String,
    pub kind: String,
    pub length_km: f32,
    pub lanes: u8,
    pub speed_limit_kmh: u16,
    pub interchange_plaza: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorldMap {
    pub world_name: String,
    pub chunk_size_m: f32,
    pub islands: Vec<IslandEntry>,
    pub corridors: Vec<WorldCorridor>,
}

impl WorldMap {
    /// Loads the embedded `data/cities/world_map.toml`.
    pub fn load_embedded() -> Result<Self, toml::de::Error> {
        const RAW: &str = include_str!("../../data/cities/world_map.toml");
        toml::from_str(RAW)
    }

    /// Returns true if a direct bridge/tunnel corridor connects `a` and `b`.
    pub fn directly_connected(&self, a: &str, b: &str) -> bool {
        self.corridors.iter().any(|c| {
            (c.from_city == a && c.to_city == b) || (c.from_city == b && c.to_city == a)
        })
    }
}

/// Loads all 3 cities (Los Angeles, Barcelona, Tokyo) and the triangle world map.
pub fn load_all_cities() -> Result<(WorldMap, [CityData; 3]), toml::de::Error> {
    let map = WorldMap::load_embedded()?;
    let la = CityData::load_los_angeles()?;
    let bcn = CityData::load_barcelona()?;
    let tyo = CityData::load_tokyo()?;
    Ok((map, [la, bcn, tyo]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_cities_real_streets_triangle_corridors_and_fio_garage_validate() {
        let (map, [la, bcn, tyo]) = load_all_cities().expect("all city TOMLs must parse");
        la.validate().expect("LA valid");
        bcn.validate().expect("Barcelona valid");
        tyo.validate().expect("Tokyo valid");

        // Triangle connectivity: every city connects directly to both others.
        assert!(map.directly_connected("Barcelona", "Los Angeles"));
        assert!(map.directly_connected("Barcelona", "Tokyo"));
        assert!(map.directly_connected("Tokyo", "Los Angeles"));
        assert_eq!(map.corridors.len(), 3);

        // Verify real street names in LA.
        let la_net = la.road_network();
        for s in ["Wilshire Blvd", "Figueroa St", "Sunset Blvd", "Pacific Coast Hwy", "I-10", "I-110", "I-5"] {
            assert!(la_net.has_street(s), "Missing LA street {}", s);
        }

        // Verify real street names in Barcelona.
        let bcn_net = bcn.road_network();
        for s in ["Las Ramblas", "Passeig de Gracia", "Avinguda Diagonal", "Gran Via", "Ronda de Dalt", "C-31", "B-10"] {
            assert!(bcn_net.has_street(s), "Missing Barcelona street {}", s);
        }

        // Verify real street names in Tokyo.
        let tyo_net = tyo.road_network();
        for s in ["Shibuya Crossing", "Route 246", "Shuto Expressway", "Meiji-dori", "Omotesando", "Roppongi-dori", "Yasukuni-dori"] {
            assert!(tyo_net.has_street(s), "Missing Tokyo street {}", s);
        }

        // Verify Fio 128 hidden garage is in LA back-alley & event is at Top 7.
        let fio_garage = la
            .hidden_spots
            .iter()
            .find(|h| h.id == "la_fio_128_garage")
            .expect("Fio 128 garage missing");
        assert_eq!(fio_garage.district_id, "la_back_alleys");
        assert_eq!(fio_garage.requires_blacklist_rank, 7);
        assert_eq!(fio_garage.unlocks_car_id, "fio_128_il_topo");

        let fio_ev = la
            .events
            .iter()
            .find(|e| e.id == "la_secret_old_mans_fio")
            .expect("The Old Man's Fio event missing");
        assert_eq!(fio_ev.requires_blacklist_rank, Some(7));
    }
}
