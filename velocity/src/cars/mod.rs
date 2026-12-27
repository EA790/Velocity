//! Fictional car roster (18 brands x 4 = 72 cars + secret Fio 128 "Il Topo").

use serde::Deserialize;
use std::collections::BTreeSet;

/// Raw TOML container for `data/cars.toml`.
#[derive(Debug, Deserialize)]
struct CarRosterFile {
    cars: Vec<CarSpec>,
}

/// Nitrous system tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum NitroTier {
    Dual,
    Quad,
}

/// Visual color palette for a car's stock livery.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CarPalette {
    pub primary: String,
    pub secondary: String,
    pub accent: String,
}

impl Default for CarPalette {
    fn default() -> Self {
        Self {
            primary: "Silver".to_string(),
            secondary: "Black".to_string(),
            accent: "Gold".to_string(),
        }
    }
}

/// High-Heat & police tuning profile for a vehicle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatProfile {
    pub detection_mult: f32,
    pub escalation_mult: f32,
    pub decay_mult: f32,
    pub cop_spawn_bias: f32,
    pub los_break_bonus: f32,
    pub bounty_mult: f32,
}

impl Default for HeatProfile {
    fn default() -> Self {
        Self {
            detection_mult: 1.0,
            escalation_mult: 1.0,
            decay_mult: 1.0,
            cop_spawn_bias: 0.0,
            los_break_bonus: 0.0,
            bounty_mult: 1.0,
        }
    }
}

/// Rig & suspension defaults derived from vehicle mass and class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarRigConfig {
    pub suspension_rest_len: f32,
    pub suspension_stiffness: f32,
    pub suspension_damping: f32,
    pub wheel_radius: f32,
    pub panel_count: u8,
    pub glass_pane_count: u8,
    pub detachable_part_count: u8,
    pub carbon_unbreakable: bool,
}

/// Full car specification loaded from `velocity/data/cars.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct CarSpec {
    pub id: String,
    pub brand: String,
    pub model: String,
    pub class: String,
    pub drivetrain: String,
    pub look: String,
    pub palette: CarPalette,
    pub mass_kg: f32,
    pub top_speed_kmh: f32,
    pub accel: u8,
    pub handling: u8,
    pub drift: u8,
    pub nitro_tier: NitroTier,
    #[serde(default)]
    pub mascot: bool,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub vertical_slice: bool,
    #[serde(default)]
    pub carbon_unbreakable: bool,
    #[serde(default = "default_one")]
    pub heat_detection_mult: f32,
    #[serde(default = "default_one")]
    pub heat_escalation_mult: f32,
    #[serde(default = "default_one")]
    pub heat_decay_mult: f32,
    #[serde(default)]
    pub cop_spawn_bias: f32,
    #[serde(default)]
    pub los_break_bonus: f32,
    #[serde(default = "default_one")]
    pub bounty_mult: f32,
}

fn default_one() -> f32 {
    1.0
}

impl CarSpec {
    /// Returns the High-Heat tuning parameters for this car.
    pub fn heat_profile(&self) -> HeatProfile {
        HeatProfile {
            detection_mult: self.heat_detection_mult,
            escalation_mult: self.heat_escalation_mult,
            decay_mult: self.heat_decay_mult,
            cop_spawn_bias: self.cop_spawn_bias,
            los_break_bonus: self.los_break_bonus,
            bounty_mult: self.bounty_mult,
        }
    }

    /// Computes suspension and rig configuration for Rapier + deformation.
    pub fn rig_config(&self) -> CarRigConfig {
        let stiffness = (self.mass_kg / 4.0) * 28.0;
        let damping = stiffness.sqrt() * 2.1;
        let is_suv = self.class.contains("SUV");
        let rest_len = if is_suv { 0.42 } else { 0.28 };
        let wheel_radius = if is_suv { 0.40 } else { 0.34 };
        CarRigConfig {
            suspension_rest_len: rest_len,
            suspension_stiffness: stiffness,
            suspension_damping: damping,
            wheel_radius,
            panel_count: 8,
            glass_pane_count: 4,
            detachable_part_count: 6,
            carbon_unbreakable: self.carbon_unbreakable,
        }
    }
}

/// Complete validated car roster.
#[derive(Debug, Clone)]
pub struct CarRoster {
    cars: Vec<CarSpec>,
}

impl CarRoster {
    /// Loads the embedded `data/cars.toml` roster.
    pub fn load_embedded() -> Result<Self, toml::de::Error> {
        const RAW: &str = include_str!("../../data/cars.toml");
        Self::from_toml_str(RAW)
    }

    /// Parses a car roster from TOML text.
    pub fn from_toml_str(input: &str) -> Result<Self, toml::de::Error> {
        let parsed: CarRosterFile = toml::from_str(input)?;
        Ok(Self { cars: parsed.cars })
    }

    /// All cars in the roster.
    pub fn all(&self) -> &[CarSpec] {
        &self.cars
    }

    /// Looks up a car by unique ID.
    pub fn by_id(&self, id: &str) -> Option<&CarSpec> {
        self.cars.iter().find(|c| c.id == id)
    }

    /// Returns the 5 vertical-slice cars.
    pub fn vertical_slice_cars(&self) -> Vec<&CarSpec> {
        self.cars.iter().filter(|c| c.vertical_slice).collect()
    }

    /// Returns the distinct brand names in sorted order.
    pub fn brands(&self) -> BTreeSet<&str> {
        self.cars.iter().map(|c| c.brand.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_72_plus_fio_128_and_18_brands() {
        let roster = CarRoster::load_embedded().expect("cars.toml must parse cleanly");
        assert_eq!(roster.all().len(), 73, "Expected 72 standard cars + 1 secret Fio 128");
        assert_eq!(roster.brands().len(), 18, "Expected exactly 18 fictional brands");

        let vs = roster.vertical_slice_cars();
        assert_eq!(vs.len(), 5, "Expected 5 vertical slice cars");

        let mascot = roster.by_id("bram_r3_gt").expect("Bram R3 GT missing");
        assert!(mascot.mascot);
        assert_eq!(mascot.drivetrain, "RWD");
        assert!(!mascot.look.is_empty());

        let fio = roster.by_id("fio_128_il_topo").expect("Fio 128 missing");
        assert!(fio.secret);
        assert!(fio.carbon_unbreakable);
        let heat = fio.heat_profile();
        assert!((heat.detection_mult - 1.75).abs() < 1e-4);
        assert!((heat.escalation_mult - 1.80).abs() < 1e-4);
        assert!((heat.decay_mult - 0.60).abs() < 1e-4);
        assert!((heat.cop_spawn_bias - 0.40).abs() < 1e-4);
        assert!((heat.los_break_bonus - 0.25).abs() < 1e-4);
        assert!((heat.bounty_mult - 1.75).abs() < 1e-4);

        // Balance twist: Fio 128 top speed must remain below hypercars.
        let bugat = roster.by_id("bugat_sarthe").expect("Bugat Sarthe missing");
        assert!(fio.top_speed_kmh < bugat.top_speed_kmh);
    }

    #[test]
    fn all_73_car_names_are_legal_safe_with_visual_specs() {
        let roster = CarRoster::load_embedded().expect("cars.toml must parse");
        let forbidden = [
            "toyota", "supra", "celica", "subaru", "wrx", "sti", "impreza", "mazda", "rx-7",
            "rx-8", "kia", "stinger", "bmw", "m3", "m5", "volkswagen", "golf", "gti", "scirocco",
            "mercedes", "amg", "c63", "koenigsegg", "jesko", "lamborghini", "aventador", "huracan",
            "ferrari", "pagani", "zonda", "maserati", "fiat", "dodge", "challenger", "charger",
            "hellcat", "viper", "ford", "mustang", "shelby", "bronco", "jeep", "wrangler",
            "cherokee", "bugatti", "veyron", "chiron", "aston martin", "db9", "valkyrie",
        ];

        for car in roster.all() {
            assert!(!car.look.trim().is_empty(), "Car {} missing look description", car.id);
            assert!(!car.palette.primary.trim().is_empty(), "Car {} missing primary palette", car.id);
            let combined = format!("{} {}", car.brand, car.model).to_lowercase();
            for term in forbidden {
                assert!(
                    !combined.split_whitespace().any(|w| w == term),
                    "Car '{}' contains forbidden trademark token '{}'",
                    combined,
                    term
                );
            }
        }
    }
}
