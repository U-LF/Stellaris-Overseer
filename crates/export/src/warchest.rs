//! What a war would cost the shown empire, for the Military page's war chest.
//!
//! - **Logistics.** Warships pay trade a month for logistics by where they are
//!   (each hull's `resources.logistics.trade` × `LOGISTIC_FLEET_UPKEEP_*_MULT`:
//!   none docked, half in your own space, full rate elsewhere, double in enemy
//!   space). Today's figure is the save's own budget line (`ships`); at war it
//!   is every warfleet in enemy space, scaled the way today's figure is (the
//!   galaxy setting and your modifiers), so the two agree.
//! - **Losses.** What rebuilding every warship costs: each design's sections
//!   and parts at their `resources.cost`, × your empire-wide ship cost
//!   modifiers. A shipyard's own discount (its starbase buildings) isn't
//!   counted.
//! - **Claims.** Influence for a claim, by the `CLAIM_COST_*` defines and every
//!   `country_claim_influence_cost_mult` the empire has; during a war they cost
//!   `CLAIM_COST_MULT_OFFENSIVE_WAR` more.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_gamedata::GameData;
use stellaris_save::model::FleetKind;
use stellaris_save::Snapshot;

use crate::mods;

/// A warfleet's logistics: where it is, and its trade a month now and at war.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WarFleet {
    pub id: u64,
    /// docked (at one of your upgraded starbases), own (elsewhere in your
    /// space) or away.
    pub place: &'static str,
    pub now: f64,
    pub war: f64,
}

/// Influence for one claim.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct ClaimCost {
    /// A system next to your border with no upgraded starbase or colony.
    pub near: f64,
    /// What an upgraded starbase in it adds, each colony, each further jump.
    pub starbase: f64,
    pub colony: f64,
    pub jump: f64,
    /// During a war a claim costs this many times as much.
    pub war_mult: f64,
    /// No claim costs more than this.
    pub max: f64,
    /// Your claim discounts and surcharges: (name, fraction).
    pub sources: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct WarChest {
    /// Trade a month your warfleets pay for logistics now.
    pub logistics_now: f64,
    /// The same with every warfleet in enemy space.
    pub logistics_war: f64,
    /// How the at-war figure is scaled: "budget" (to match today's figure in
    /// the save's budget) or "rules" (the galaxy setting and your modifiers,
    /// when no warfleet pays anything today).
    pub logistics_basis: String,
    pub fleets: Vec<WarFleet>,
    /// What rebuilding every warship costs, by resource.
    pub navy_cost: BTreeMap<String, f64>,
    pub navy_ships: usize,
    /// Warships whose design could be priced (the rest are left out of `navy_cost`).
    pub navy_priced: usize,
    /// Your empire-wide ship cost modifier (−0.1 = 10% cheaper).
    pub ship_cost_mod: f64,
    pub claim: ClaimCost,
    /// Naval capacity one ship of each hull you have takes.
    pub naval_size: BTreeMap<String, f64>,
}

fn define(game: &GameData, k: &str, or: f64) -> f64 {
    game.world.defines.get(k).copied().unwrap_or(or)
}

pub fn war_chest(snap: &Snapshot, game: &GameData) -> WarChest {
    let em = mods::empire_modifiers(snap, game);
    let w = &game.world;

    // ---- logistics
    let place_mult = |p: &str| match p {
        "docked" => define(game, "LOGISTIC_FLEET_UPKEEP_DOCKED_MULT", 0.0),
        "own" => define(game, "LOGISTIC_FLEET_UPKEEP_FRIENDLY_SPACE_MULT", 0.5),
        _ => define(game, "LOGISTIC_FLEET_UPKEEP_NEUTRAL_SPACE_MULT", 1.0),
    };
    let hostile = define(game, "LOGISTIC_FLEET_UPKEEP_HOSTILE_SPACE_MULT", 2.0);
    let docks: BTreeSet<u64> = snap
        .starbases
        .iter()
        .filter(|s| s.level.as_deref() != Some("starbase_level_outpost"))
        .filter_map(|s| s.system.as_ref().map(|r| r.id.0))
        .collect();
    let own: BTreeSet<u64> = snap
        .starbases
        .iter()
        .filter_map(|s| s.system.as_ref().map(|r| r.id.0))
        .collect();
    let mut raw: Vec<(u64, &'static str, f64)> = Vec::new();
    for f in snap.fleets.iter().filter(|f| f.kind == FleetKind::Military) {
        let r: f64 = f
            .ship_counts
            .iter()
            .map(|(size, n)| w.ship_size_logistics.get(size).copied().unwrap_or(0.0) * *n as f64)
            .sum();
        if r <= 0.0 {
            continue;
        }
        let at = f.location.as_ref().map(|l| l.id.0);
        let place = match at {
            Some(s) if docks.contains(&s) => "docked",
            Some(s) if own.contains(&s) => "own",
            _ => "away",
        };
        raw.push((f.id.0, place, r));
    }
    let predicted: f64 = raw.iter().map(|(_, p, r)| r * place_mult(p)).sum();
    let budget = snap.economy.budget_found.then(|| {
        snap.economy
            .expenses_by_category
            .iter()
            .filter(|(k, _)| k == "ships")
            .filter_map(|(_, m)| m.get("trade").copied())
            .sum::<f64>()
    });
    let setting = snap
        .galaxy
        .iter()
        .find(|(k, _)| k == "logistics_fleet_upkeep_costs")
        .and_then(|(_, v)| v.parse::<f64>().ok())
        .unwrap_or(1.0);
    let by_rules = (setting * (1.0 + em.get("ships_logistics_mult"))).max(0.0);
    // today's figure fixes the scale when warfleets pay anything now; a scale far
    // from the rules' means today's places were read wrong, so the rules win
    let (scale, basis) = match budget {
        Some(b) if predicted > 0.01 => {
            let s = b / predicted;
            if (0.2..=5.0).contains(&s) {
                (s, "budget")
            } else {
                (by_rules, "rules")
            }
        }
        _ => (by_rules, "rules"),
    };
    let fleets: Vec<WarFleet> = raw
        .iter()
        .map(|&(id, place, r)| WarFleet {
            id,
            place,
            now: r * place_mult(place) * scale,
            war: r * hostile * scale,
        })
        .collect();
    let logistics_now = budget.unwrap_or_else(|| fleets.iter().map(|f| f.now).sum());
    let logistics_war = fleets.iter().map(|f| f.war).sum();

    // ---- losses
    let me = snap.player.country.0;
    let mine = snap
        .diplomacy
        .empires
        .iter()
        .find(|e| e.header.country.0 == me);
    let mut navy_cost: BTreeMap<String, f64> = BTreeMap::new();
    let (mut navy_ships, mut navy_priced) = (0, 0);
    let mut naval_size: BTreeMap<String, f64> = BTreeMap::new();
    let general = em.get("starbase_shipyard_build_cost_mult") + em.get("ship_military_cost_mult");
    let designs = mine.map(|e| e.designs.as_slice()).unwrap_or_default();
    // the game prices bio-ship parts by whether the country uses bio ships
    // (`country_uses_bio_ships`): an empire that flies bio hulls
    let bio = designs.iter().any(|d| w.ship_size_bio.contains(&d.size));
    for d in designs {
        navy_ships += d.count;
        if let Some(v) = w.ship_size_naval.get(&d.size) {
            naval_size.insert(d.size.clone(), *v);
        }
        // each actual design under the name: ships that share a name can
        // carry different parts
        let m = (1.0 + general + em.get(&format!("ship_{}_cost_mult", d.size))).max(0.0);
        for b in &d.builds {
            let mut one: BTreeMap<String, f64> = BTreeMap::new();
            let mut known = false;
            for s in &b.sections {
                let c = bio
                    .then(|| w.section_cost_bio.get(s))
                    .flatten()
                    .or_else(|| w.section_cost.get(s));
                if let Some(c) = c {
                    known = true;
                    for (k, v) in c {
                        *one.entry(k.clone()).or_insert(0.0) += v;
                    }
                }
            }
            for c in &b.components {
                if let Some(c) = w.components.get(c) {
                    let cost = bio
                        .then_some(c.cost_bio.as_ref())
                        .flatten()
                        .unwrap_or(&c.cost);
                    for (k, v) in cost {
                        *one.entry(k.clone()).or_insert(0.0) += v;
                    }
                }
            }
            if !known {
                continue;
            }
            navy_priced += b.count;
            for (k, v) in one {
                *navy_cost.entry(k).or_insert(0.0) += v * m * b.count as f64;
            }
        }
    }
    for size in ["corvette", "cruiser"] {
        if let Some(v) = w.ship_size_naval.get(size) {
            naval_size.entry(size.to_string()).or_insert(*v);
        }
    }

    // ---- claims
    let cm = "country_claim_influence_cost_mult";
    let mult = (1.0 + em.get(cm)).max(0.0);
    let claim = ClaimCost {
        near: (define(game, "CLAIM_COST_BASE", 50.0) + define(game, "CLAIM_COST_DISTANCE", 25.0))
            * mult,
        starbase: define(game, "CLAIM_COST_STARBASE", 25.0) * mult,
        colony: define(game, "CLAIM_COST_COLONY", 25.0) * mult,
        jump: define(game, "CLAIM_COST_DISTANCE", 25.0) * mult,
        war_mult: 1.0 + define(game, "CLAIM_COST_MULT_OFFENSIVE_WAR", 1.0),
        max: define(game, "CLAIM_COST_MAX", 1000.0),
        sources: em
            .sources_of(cm)
            .into_iter()
            .map(|(kind, key, v)| (mods::source_name(game, kind, &key), v))
            .collect(),
    };

    WarChest {
        logistics_now,
        logistics_war,
        logistics_basis: basis.to_string(),
        fleets,
        navy_cost,
        navy_ships,
        navy_priced,
        ship_cost_mod: general,
        claim,
        naval_size,
    }
}
