//! All 14 functional menu state machines, data contracts, and profile persistence.

use serde::{Deserialize, Serialize};

/// All 14 screens in the Velocity UI flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuScreen {
    MainMenu,
    PauseMenu,
    Options,
    Garage,
    Tuning,
    PaintsAndLiveries,
    StoryHub,
    Blacklist,
    RaceSelect,
    MultiplayerLocked,
    LoadingScreen,
    SaveLoadProfile,
    Credits,
    PhotoMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    En,
    Ar,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionsState {
    pub quality_preset: String,
    pub vsync: bool,
    pub master_volume: f32,
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub engine_volume: f32,
    pub control_scheme: String,
    pub metric_units: bool,
    pub prefer_night: bool,
    pub language: Language,
}

impl Default for OptionsState {
    fn default() -> Self {
        Self {
            quality_preset: "High".to_string(),
            vsync: true,
            master_volume: 0.9,
            music_volume: 0.75,
            sfx_volume: 0.85,
            engine_volume: 0.95,
            control_scheme: "Gamepad".to_string(),
            metric_units: true,
            prefer_night: false,
            language: Language::En,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuningState {
    pub engine_lvl: u8,
    pub nitro_quad: bool,
    pub suspension_lvl: u8,
    pub tires_lvl: u8,
    pub gearbox_lvl: u8,
    pub weight_lvl: u8,
    pub ecu_lvl: u8,
    pub brakes_lvl: u8,
}

impl Default for TuningState {
    fn default() -> Self {
        Self {
            engine_lvl: 1,
            nitro_quad: false,
            suspension_lvl: 1,
            tires_lvl: 1,
            gearbox_lvl: 1,
            weight_lvl: 1,
            ecu_lvl: 1,
            brakes_lvl: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaintLiveryState {
    pub primary_rgb: [u8; 3],
    pub secondary_rgb: [u8; 3],
    pub rim_rgb: [u8; 3],
    pub window_tint: f32,
    pub livery_preset: String,
}

impl Default for PaintLiveryState {
    fn default() -> Self {
        Self {
            primary_rgb: [192, 198, 204],
            secondary_rgb: [24, 58, 128],
            rim_rgb: [175, 178, 182],
            window_tint: 0.35,
            livery_preset: "DualCenterStripes".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoModeState {
    pub fov_deg: f32,
    pub dof_strength: f32,
    pub filter: String,
    pub hide_hud: bool,
}

impl Default for PhotoModeState {
    fn default() -> Self {
        Self {
            fov_deg: 55.0,
            dof_strength: 0.25,
            filter: "Natural".to_string(),
            hide_hud: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerProfile {
    pub slot: u8,
    pub cash: u32,
    pub playtime_sec: u64,
    pub owned_cars: Vec<String>,
    pub selected_car_id: Option<String>,
    pub blacklist_rank: u8,
    pub options: OptionsState,
    pub tuning: TuningState,
    pub paint: PaintLiveryState,
}

impl Default for PlayerProfile {
    fn default() -> Self {
        Self {
            slot: 1,
            cash: 50_000,
            playtime_sec: 0,
            owned_cars: vec!["kaizen_altus".to_string()],
            selected_car_id: Some("kaizen_altus".to_string()),
            blacklist_rank: 15,
            options: OptionsState::default(),
            tuning: TuningState::default(),
            paint: PaintLiveryState::default(),
        }
    }
}

/// Master menu router enforcing gameplay transition invariants.
#[derive(Debug, Clone)]
pub struct MenuController {
    pub current: MenuScreen,
    pub profile: PlayerProfile,
    pub photo_mode: PhotoModeState,
    pub loading_progress: f32,
    pub credits_engine_line: &'static str,
}

impl MenuController {
    pub fn new(profile: PlayerProfile) -> Self {
        Self {
            current: MenuScreen::MainMenu,
            profile,
            photo_mode: PhotoModeState::default(),
            loading_progress: 0.0,
            credits_engine_line: "Built on TSBE",
        }
    }

    /// Transitions to `target`, rejecting illegal states (e.g., RaceSelect without an owned car).
    pub fn navigate(&mut self, target: MenuScreen) -> Result<(), String> {
        if target == MenuScreen::RaceSelect && self.profile.selected_car_id.is_none() {
            return Err("Cannot enter Race Select without a selected owned car".to_string());
        }
        self.current = target;
        Ok(())
    }

    /// Returns whether the secret Fio 128 "Il Topo" event is visible in Story/Blacklist.
    pub fn is_fio_secret_visible(&self) -> bool {
        self.profile.blacklist_rank <= 7
    }

    /// Applies an engine upgrade if player has enough cash; returns stat delta.
    pub fn purchase_engine_upgrade(&mut self, cost: u32) -> Result<u8, String> {
        if self.profile.cash < cost {
            return Err("Insufficient cash".to_string());
        }
        self.profile.cash -= cost;
        self.profile.tuning.engine_lvl = (self.profile.tuning.engine_lvl + 1).min(5);
        Ok(self.profile.tuning.engine_lvl)
    }

    /// Serializes profile (including options, tuning, paint) to JSON for save slots.
    pub fn save_profile_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_transitions_profile_persistence_and_fio_visibility_work() {
        let mut empty_profile = PlayerProfile::default();
        empty_profile.owned_cars.clear();
        empty_profile.selected_car_id = None;

        let mut ctrl = MenuController::new(empty_profile);
        assert!(ctrl.navigate(MenuScreen::RaceSelect).is_err());

        ctrl.profile.owned_cars.push("bram_r3_gt".to_string());
        ctrl.profile.selected_car_id = Some("bram_r3_gt".to_string());
        assert!(ctrl.navigate(MenuScreen::RaceSelect).is_ok());
        assert_eq!(ctrl.current, MenuScreen::RaceSelect);

        assert!(!ctrl.is_fio_secret_visible());
        ctrl.profile.blacklist_rank = 7;
        assert!(ctrl.is_fio_secret_visible());

        assert_eq!(ctrl.purchase_engine_upgrade(10_000).expect("upgrade"), 2);
        assert_eq!(ctrl.profile.cash, 40_000);

        let saved = ctrl.save_profile_json().expect("serialize");
        let loaded: PlayerProfile = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(loaded.tuning.engine_lvl, 2);
        assert_eq!(ctrl.credits_engine_line, "Built on TSBE");
    }
}
