//! Velocity — Street racing game vertical slice built on the TSBE engine library.
//!
//! Strict one-way dependency: `velocity` depends on TSBE crates (`tsbe-core`,
//! `tsbe-physics`, `tsbe-anim`, `tsbe-audio`, `tsbe-content`, `tsbe-sim`).
//! Nothing in `_engine/TSBE/` references `velocity`.

pub mod audio;
pub mod cars;
pub mod cities;
pub mod diagnostics;
pub mod input;
pub mod map;
pub mod menus;
pub mod physics;
pub mod pools;
pub mod race;
pub mod rig;
pub mod story;
