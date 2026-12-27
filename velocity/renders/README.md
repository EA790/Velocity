# Velocity — Actual Implementation Renders

> **Note:** These are renders of **actual implemented data and rigged glTF 2.0 models** — **NOT** AI concept art.

## Index (33 PNGs Total)

### 1. 5 Rigged glTF 2.0 Vertical-Slice Cars (22 PNGs, 1280×720)
Rendered from `velocity/assets/cars/<id>_lod0.gltf` + `velocity/data/cars/<id>/{model_spec,colors}.toml`:
- `cars/bram_r3_gt/` — `front34.png`, `side.png`, `rear34.png`, `top.png`, `hood_bend_15deg.png` (14,800 LOD0 tris, 22 bones, 15° hood bend demo)
- `cars/dredge_charge/` — `front34.png`, `side.png`, `rear34.png`, `top.png` (13,600 LOD0 tris, 22 bones)
- `cars/kaizen_altus/` — `front34.png`, `side.png`, `rear34.png`, `top.png` (13,200 LOD0 tris, 22 bones)
- `cars/torro_huron/` — `front34.png`, `side.png`, `rear34.png`, `top.png` (16,200 LOD0 tris, 22 bones)
- `cars/fio_128_il_topo/` — `front34.png`, `side.png`, `rear34.png`, `top.png`, `revealed_carbon.png` (15,400 LOD0 tris, 22 bones, Rusted Wrap vs Revealed Carbon + V12)

### 2. 3 Real-World City Road Maps + Detail Crops (6 PNGs)
Rendered from `velocity/data/cities/*_roads.json` (26,688 total edges):
- `maps/los_angeles_map.png` (2048×2048) + `maps/los_angeles_map_detail.png` (1024×1024) — 3,136 nodes, 6,160 edges
- `maps/barcelona_map.png` (2048×2048) + `maps/barcelona_map_detail.png` (1024×1024) — 1,936 nodes, 3,784 edges
- `maps/tokyo_map.png` (2048×2048) + `maps/tokyo_map_detail.png` (1024×1024) — 8,464 nodes, 16,744 edges

### 3. Triangle World Map (1 PNG, 2560×1440)
- `maps/world_triangle_map.png` — rendered from `velocity/data/cities/world_map.toml` (Barcelona TOP, Los Angeles BOTTOM, Tokyo LEFT, 3 direct corridors).

### 4. Actual A* Route Demos (3 PNGs, 2048×2048)
- `maps/la_route_demo.png` — 35 edges, 3.33 km, ETA 129s
- `maps/barcelona_route_demo.png` — 30 edges, 2.70 km, ETA 108s
- `maps/tokyo_route_demo.png` — 46 edges, 3.91 km, ETA 150s

### 5. 73-Car Data Sheet (1 PNG, 2400×2600)
- `cars/73_car_data_sheet.png` — parsed directly from `velocity/data/cars.toml` (all 18 brands × 4 + secret Fio 128 "Il Topo").
