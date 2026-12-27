# Velocity

An open-world street racing game ("Son of NFS": MW 2005, Heat, Rivals, Underground) **Built on TSBE**.

## Highlights
- **73 Legal-Safe Fictional Cars** (18 brands × 4 + secret sleeper **Fio 128 "Il Topo"** with High-Heat pursuit mechanics)
- **3 Interconnected Triangle Island Cities:** Barcelona (Top), Los Angeles (Bottom), Tokyo (Left) — 26,688 road edges with A* GPS navigation, 60Hz deviation auto re-route, 5-driver circuits with shortcuts, and open-world Free Roam
- **Controls & Diagnostics:** Touch + Tilt steering, Auto/Manual transmission with rev-limiter & downshift protection, and `Off`/`Minimal`/`Advanced` Performance Monitor
- **14 Functional Menu State Machines** & **5 Vertical Slice Rigged glTF 2.0 Car Specs** (`velocity/assets/cars/`)

## Legal Notice
- All 18 car brands, 73 car names, and commercial signage are 100% fictional and verified trademark-free by automated unit tests.
- Public street, district, and landmark names (`Shibuya Crossing`, `Tokyo Tower`, `Sagrada Familia`, `Wilshire Blvd`, `Las Ramblas`, `Route 246`) are factual geographic names; all 3D models are authored from scratch.

## Running Tests
Requires the TSBE engine workspace alongside this crate (`../_engine/TSBE/core-rust/crates/`):
```bash
cd velocity && cargo test -- --test-threads=1
```

## License
MIT (or TBD by author).
