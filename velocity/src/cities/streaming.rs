//! Open-world deterministic cell streaming for 3 bridged island cities.
//!
//! Computes exact load/unload cell deltas around the player's world position
//! without heap thrashing or blocking I/O.

use std::collections::BTreeSet;

/// Integer 2D streaming cell coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellCoord {
    pub cx: i32,
    pub cz: i32,
}

/// Per-frame streaming delta returned by [`CellStreamer::update`].
#[derive(Debug, Clone, Default)]
pub struct StreamingDelta {
    pub to_load: Vec<CellCoord>,
    pub to_unload: Vec<CellCoord>,
}

/// Deterministic square-radius open-world cell streamer.
#[derive(Debug, Clone)]
pub struct CellStreamer {
    cell_size_m: f32,
    load_radius_cells: i32,
    loaded: BTreeSet<CellCoord>,
}

impl CellStreamer {
    /// Creates a new streamer with `cell_size_m` chunk size and `load_radius_cells` ring radius.
    pub fn new(cell_size_m: f32, load_radius_cells: i32) -> Self {
        Self {
            cell_size_m: cell_size_m.max(32.0),
            load_radius_cells: load_radius_cells.max(1),
            loaded: BTreeSet::new(),
        }
    }

    /// Converts a world XZ position to its [`CellCoord`].
    pub fn world_to_cell(&self, x: f32, z: f32) -> CellCoord {
        CellCoord {
            cx: (x / self.cell_size_m).floor() as i32,
            cz: (z / self.cell_size_m).floor() as i32,
        }
    }

    /// Updates the active cell set around `(x, z)` and returns cells to load and unload.
    pub fn update(&mut self, x: f32, z: f32) -> StreamingDelta {
        let center = self.world_to_cell(x, z);
        let r = self.load_radius_cells;
        let mut desired = BTreeSet::new();
        for dx in -r..=r {
            for dz in -r..=r {
                desired.insert(CellCoord {
                    cx: center.cx + dx,
                    cz: center.cz + dz,
                });
            }
        }

        let to_load: Vec<CellCoord> = desired.difference(&self.loaded).copied().collect();
        let to_unload: Vec<CellCoord> = self.loaded.difference(&desired).copied().collect();
        self.loaded = desired;

        StreamingDelta { to_load, to_unload }
    }

    /// Number of currently resident cells.
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamer_loads_initial_ring_and_slides_cleanly() {
        let mut streamer = CellStreamer::new(256.0, 1);
        let first = streamer.update(10.0, 10.0);
        assert_eq!(first.to_load.len(), 9, "3x3 ring around (0,0)");
        assert!(first.to_unload.is_empty());
        assert_eq!(streamer.loaded_count(), 9);

        // Move one full cell east (+256m): 3 new cells load, 3 old cells unload.
        let second = streamer.update(266.0, 10.0);
        assert_eq!(second.to_load.len(), 3);
        assert_eq!(second.to_unload.len(), 3);
        assert_eq!(streamer.loaded_count(), 9);
    }
}
