//! How every regular empire's research compares, for the Research page: what
//! each makes a month and what its researched techs are worth, by area.
//!
//! A tech is worth its base research cost from the game files, and a
//! repeatable tech counts once per level at that cost. The game rates
//! technology the same way: a country's `tech_power` is `TECH_BASE_POWER` +
//! this sum ÷ `TECH_POWER_COST_DIV` (every country in the test saves matches
//! it exactly). Rare and late techs cost more, so they count for more than a
//! plain count of techs would give them.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_gamedata::tech::TechDb;
use stellaris_gamedata::GameData;
use stellaris_save::model::ResearchedTech;
use stellaris_save::Snapshot;

/// The three research areas, in the game's order.
pub const AREAS: [&str; 3] = ["physics", "society", "engineering"];

/// Country types compared: regular empires (fallen empires, marauders and
/// the like research on other terms).
const REGULAR: &str = "default";

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct PaceRow {
    pub id: u64,
    pub you: bool,
    pub size: Option<f64>,
    /// What techs cost it relative to their base cost, by its empire size (see
    /// [`size_cost_mult`]).
    pub cost_mult: Option<f64>,
    /// Research a month by area (its budget's net); empty when the save has no
    /// budget for it.
    pub output: BTreeMap<String, f64>,
    /// What its researched techs are worth, by area.
    pub value: BTreeMap<String, f64>,
    /// Researched techs, by area.
    pub techs: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Pace {
    /// Every regular empire in the save, the shown empire first.
    pub empires: Vec<PaceRow>,
    /// `EMPIRE_SIZE_BASE` and `EMPIRE_SIZE_TECH_COST_PENALTY`.
    pub size_base: f64,
    pub size_penalty: f64,
}

/// What techs cost an empire of `size` relative to their base cost: the
/// galaxy's tech cost setting × (1 + `EMPIRE_SIZE_TECH_COST_PENALTY` × (size −
/// `EMPIRE_SIZE_BASE`)), with no discount below the base.
pub fn size_cost_mult(game: &GameData, galaxy: &[(String, String)], size: f64) -> f64 {
    cost_mult_by(&game.world.defines, galaxy, size)
}

fn cost_mult_by(defines: &BTreeMap<String, f64>, galaxy: &[(String, String)], size: f64) -> f64 {
    let (base, pen) = size_rule(defines);
    let setting = galaxy
        .iter()
        .find(|(k, _)| k == "technology")
        .and_then(|(_, v)| v.parse::<f64>().ok())
        .unwrap_or(1.0);
    setting * (1.0 + pen * (size - base).max(0.0))
}

fn size_rule(d: &BTreeMap<String, f64>) -> (f64, f64) {
    (
        d.get("EMPIRE_SIZE_BASE").copied().unwrap_or(100.0),
        d.get("EMPIRE_SIZE_TECH_COST_PENALTY")
            .copied()
            .unwrap_or(0.002),
    )
}

/// What researched techs are worth and how many there are, by area. Techs
/// the game files don't have (a mod's, say) are left out of both.
pub fn tech_worth(
    techs_db: &TechDb,
    researched: &[ResearchedTech],
) -> (BTreeMap<String, f64>, BTreeMap<String, usize>) {
    let mut value: BTreeMap<String, f64> = AREAS.iter().map(|a| (a.to_string(), 0.0)).collect();
    let mut techs: BTreeMap<String, usize> = AREAS.iter().map(|a| (a.to_string(), 0)).collect();
    // a tech listed twice (it can happen in old saves) counts once, at its highest level
    let mut seen: BTreeMap<&str, i64> = BTreeMap::new();
    for r in researched {
        let l = seen.entry(r.tech.as_str()).or_insert(0);
        *l = (*l).max(r.level.max(1));
    }
    for (key, level) in seen {
        let Some(t) = techs_db.get(key) else {
            continue;
        };
        let Some(area) = t.area.as_deref().filter(|a| AREAS.contains(a)) else {
            continue;
        };
        let times = if t.is_repeatable { level as f64 } else { 1.0 };
        *value.entry(area.to_string()).or_insert(0.0) += t.cost.unwrap_or(0.0) * times;
        *techs.entry(area.to_string()).or_insert(0) += 1;
    }
    (value, techs)
}

/// Every regular empire's research, the shown empire first.
pub fn pace(snap: &Snapshot, game: &GameData) -> Pace {
    let (size_base, size_penalty) = size_rule(&game.world.defines);
    let me = snap.player.country.0;
    let mut empires: Vec<PaceRow> = Vec::new();
    let mut have: BTreeSet<u64> = BTreeSet::new();
    for e in &snap.diplomacy.empires {
        let id = e.header.country.0;
        if e.country_type != REGULAR && id != me {
            continue;
        }
        let (value, techs) = if id == me {
            tech_worth(&game.techs, &snap.research.researched)
        } else {
            tech_worth(&game.techs, &e.research)
        };
        let size = if id == me {
            snap.economy.empire_size.or(e.empire_size)
        } else {
            e.empire_size
        };
        let output = if e.budget_found {
            AREAS
                .iter()
                .map(|a| {
                    let k = format!("{a}_research");
                    (a.to_string(), e.net.get(&k).copied().unwrap_or(0.0))
                })
                .collect()
        } else {
            BTreeMap::new()
        };
        have.insert(id);
        empires.push(PaceRow {
            id,
            you: id == me,
            size,
            cost_mult: size.map(|s| size_cost_mult(game, &snap.galaxy, s)),
            output,
            value,
            techs,
        });
    }
    if !have.contains(&me) {
        let (value, techs) = tech_worth(&game.techs, &snap.research.researched);
        let size = snap.economy.empire_size;
        empires.push(PaceRow {
            id: me,
            you: true,
            size,
            cost_mult: size.map(|s| size_cost_mult(game, &snap.galaxy, s)),
            output: BTreeMap::new(),
            value,
            techs,
        });
    }
    empires.sort_by_key(|r| !r.you);
    Pace {
        empires,
        size_base,
        size_penalty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellaris_gamedata::tech::Tech;

    fn tech(key: &str, area: &str, cost: f64, repeatable: bool) -> Tech {
        Tech {
            key: key.into(),
            area: Some(area.into()),
            cost: Some(cost),
            is_repeatable: repeatable,
            ..Default::default()
        }
    }

    #[test]
    fn worth_counts_repeatables_per_level_and_each_tech_once() {
        let mut db = TechDb::default();
        for t in [
            tech("a", "physics", 100.0, false),
            tech("b", "society", 250.0, false),
            tech("rep", "engineering", 50.0, true),
        ] {
            db.techs.insert(t.key.clone(), t);
        }
        let r = |t: &str, l: i64| ResearchedTech {
            tech: t.into(),
            level: l,
        };
        let (v, n) = tech_worth(
            &db,
            &[r("a", 1), r("b", 1), r("rep", 4), r("a", 1), r("modded", 1)],
        );
        assert_eq!(v["physics"], 100.0);
        assert_eq!(v["society"], 250.0);
        assert_eq!(v["engineering"], 200.0);
        assert_eq!((n["physics"], n["society"], n["engineering"]), (1, 1, 1));
    }

    #[test]
    fn size_cost_follows_the_defines_and_the_galaxy_setting() {
        let mut d = BTreeMap::new();
        d.insert("EMPIRE_SIZE_TECH_COST_PENALTY".to_string(), 0.002);
        d.insert("EMPIRE_SIZE_BASE".to_string(), 100.0);
        let g = vec![("technology".to_string(), "1.5".to_string())];
        assert!((cost_mult_by(&d, &g, 766.0) - 1.5 * (1.0 + 0.002 * 666.0)).abs() < 1e-9);
        assert_eq!(cost_mult_by(&d, &[], 60.0), 1.0);
    }
}
