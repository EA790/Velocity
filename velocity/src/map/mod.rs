//! Interactive Map rendering data contract & projection.

pub mod gps;

/// Orthographic top-down world XZ <-> screen UV projection.
#[derive(Debug, Clone, Copy)]
pub struct MapProjection {
    pub center_x: f32,
    pub center_z: f32,
    pub zoom: f32,
    pub rotation_rad: f32,
}

impl MapProjection {
    pub fn world_to_uv(&self, wx: f32, wz: f32) -> [f32; 2] {
        let dx = (wx - self.center_x) * self.zoom;
        let dz = (wz - self.center_z) * self.zoom;
        let (s, c) = self.rotation_rad.sin_cos();
        let rx = dx * c - dz * s;
        let rz = dx * s + dz * c;
        [0.5 + rx * 0.0005, 0.5 + rz * 0.0005]
    }
}

/// Point-of-interest marker rendered on the interactive map.
#[derive(Debug, Clone)]
pub struct PoiMarker {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub pos: [f32; 2],
    pub unlocked: bool,
}

/// Complete map view state consumed by the UI/renderer.
#[derive(Debug, Clone)]
pub struct MapView {
    pub projection: MapProjection,
    pub player_pos: [f32; 2],
    pub player_heading_rad: f32,
    pub waypoint: Option<[f32; 2]>,
    pub route_polyline: Vec<[f32; 2]>,
    pub pois: Vec<PoiMarker>,
    pub favorites: Vec<(String, [f32; 2])>,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            projection: MapProjection {
                center_x: 0.0,
                center_z: 0.0,
                zoom: 1.0,
                rotation_rad: 0.0,
            },
            player_pos: [0.0, 0.0],
            player_heading_rad: 0.0,
            waypoint: None,
            route_polyline: Vec::new(),
            pois: Vec::new(),
            favorites: Vec::new(),
        }
    }
}
