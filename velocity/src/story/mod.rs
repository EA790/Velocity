//! Velocity Blacklist (15 ranked rivals) and visual-novel story tree.

/// One ranked rival on the 15-tier Blacklist (#15 lowest → #1 boss).
#[derive(Debug, Clone)]
pub struct BlacklistRival {
    pub rank: u8,
    pub callsign: &'static str,
    pub city: &'static str,
    pub car_id: &'static str,
    pub difficulty: u8,
    pub reward_cash: u32,
}

/// Visual-novel story chapter node.
#[derive(Debug, Clone)]
pub struct StoryChapter {
    pub id: &'static str,
    pub title: &'static str,
    pub requires_rank: Option<u8>,
    pub unlocks_secret_car: Option<&'static str>,
}

/// Full 15-rival Blacklist roster (all fictional, legal-safe car refs, zero SoE refs).
pub fn default_blacklist() -> Vec<BlacklistRival> {
    vec![
        BlacklistRival { rank: 15, callsign: "Kiko", city: "Los Angeles", car_id: "kaizen_altus", difficulty: 1, reward_cash: 25_000 },
        BlacklistRival { rank: 14, callsign: "Mako", city: "Los Angeles", car_id: "volk_gt1", difficulty: 1, reward_cash: 35_000 },
        BlacklistRival { rank: 13, callsign: "Sable", city: "Los Angeles", car_id: "suzaku_veloce", difficulty: 2, reward_cash: 50_000 },
        BlacklistRival { rank: 12, callsign: "Rico", city: "Los Angeles", car_id: "dredge_charge", difficulty: 2, reward_cash: 70_000 },
        BlacklistRival { rank: 11, callsign: "Nora", city: "Barcelona", car_id: "merkur_a40_r", difficulty: 2, reward_cash: 95_000 },
        BlacklistRival { rank: 10, callsign: "Vega", city: "Barcelona", car_id: "bram_r2", difficulty: 3, reward_cash: 125_000 },
        BlacklistRival { rank: 9, callsign: "Kenji", city: "Tokyo", car_id: "mazura_r7", difficulty: 3, reward_cash: 160_000 },
        BlacklistRival { rank: 8, callsign: "Dante", city: "Barcelona", car_id: "mazzeri_tempest", difficulty: 3, reward_cash: 200_000 },
        BlacklistRival { rank: 7, callsign: "Haru", city: "Tokyo", car_id: "suzaku_rx_spec", difficulty: 4, reward_cash: 260_000 },
        BlacklistRival { rank: 6, callsign: "Elena", city: "Barcelona", car_id: "ferro_corsa", difficulty: 4, reward_cash: 340_000 },
        BlacklistRival { rank: 5, callsign: "Jax", city: "Los Angeles", car_id: "dredge_reaper", difficulty: 4, reward_cash: 450_000 },
        BlacklistRival { rank: 4, callsign: "Sora", city: "Tokyo", car_id: "torro_huron", difficulty: 5, reward_cash: 600_000 },
        BlacklistRival { rank: 3, callsign: "Lucia", city: "Barcelona", car_id: "pavani_zephyr", difficulty: 5, reward_cash: 800_000 },
        BlacklistRival { rank: 2, callsign: "Viktor", city: "Tokyo", car_id: "konig_storm", difficulty: 5, reward_cash: 1_100_000 },
        BlacklistRival { rank: 1, callsign: "Kaine", city: "Los Angeles", car_id: "bram_r3_gt", difficulty: 5, reward_cash: 2_000_000 },
    ]
}

/// Vertical-slice story tree including the opening loss and Top 7 Fio 128 unlock.
pub fn story_chapters() -> Vec<StoryChapter> {
    vec![
        StoryChapter {
            id: "ch01_opening_loss",
            title: "Pink Slip at Sunset (Lose the Bram R3 GT)",
            requires_rank: None,
            unlocks_secret_car: None,
        },
        StoryChapter {
            id: "ch02_la_underground",
            title: "First Blood on the LA Freeway (Blacklist #15)",
            requires_rank: Some(15),
            unlocks_secret_car: None,
        },
        StoryChapter {
            id: "ch08_old_mans_fio",
            title: "The Old Man's Fio (Top 7 LA Back-Alley Sleeper)",
            requires_rank: Some(7),
            unlocks_secret_car: Some("fio_128_il_topo"),
        },
        StoryChapter {
            id: "ch15_reclaim_bram",
            title: "Crown of the Triangle (Reclaim the Bram R3 GT)",
            requires_rank: Some(1),
            unlocks_secret_car: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::CarRoster;

    #[test]
    fn blacklist_has_15_unique_ranks_and_valid_car_refs() {
        let roster = CarRoster::load_embedded().expect("roster");
        let list = default_blacklist();
        assert_eq!(list.len(), 15);
        for (i, rival) in list.iter().enumerate() {
            assert_eq!(rival.rank, (15 - i) as u8);
            assert!(
                roster.by_id(rival.car_id).is_some(),
                "Rival {} references unknown car '{}'",
                rival.callsign,
                rival.car_id
            );
        }
        assert_eq!(list.last().expect("boss").car_id, "bram_r3_gt");

        let chapters = story_chapters();
        let fio_chapter = chapters
            .iter()
            .find(|c| c.id == "ch08_old_mans_fio")
            .expect("Fio chapter missing");
        assert_eq!(fio_chapter.requires_rank, Some(7));
        assert_eq!(fio_chapter.unlocks_secret_car, Some("fio_128_il_topo"));
    }
}
