//! Report sections built from the planets inside the borders, the galaxy
//! settings and the megastructure definitions: where to settle next, what to
//! terraform, game settings, and what each megastructure costs and gives.
//!
//! Habitability, costs, times and outputs are worked out from the game files
//! with the empire's own modifiers (techs, traditions, perks, civics, ethics,
//! policies, edicts, council and empire modifiers, see `mods`); market values
//! use today's prices from the save. Each section names the bonuses it used.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_gamedata::cond::{Cond, Evaluator, Facts, Tri};
use stellaris_gamedata::world::{eval3, leaves, modifier_name, DepositDef, EmpireHab};
use stellaris_gamedata::GameData;
use stellaris_save::model::{Body, Snapshot};

use crate::report::{Named, Names};

// ---------------------------------------------------------------- settings

#[derive(Debug, Clone, Serialize)]
pub struct GalaxySettings {
    pub groups: Vec<SettingGroup>,
    /// DLCs the save needs (from `meta`).
    pub dlcs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingGroup {
    pub name: String,
    pub items: Vec<Setting>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Setting {
    pub key: String,
    pub label: String,
    pub value: String,
    /// The setting differs from the game's usual default (for highlighting).
    pub raw: String,
}

/// (group, key, label, kind). Kinds: x = multiplier, n = number, b = yes/no,
/// y = year after the start, t = text.
const SETTINGS: &[(&str, &str, &str, &str)] = &[
    ("Galaxy", "template", "Galaxy size", "t"),
    ("Galaxy", "shape", "Shape", "t"),
    ("Galaxy", "num_empires", "AI empires", "n"),
    ("Galaxy", "num_advanced_empires", "Advanced AI starts", "n"),
    ("Galaxy", "num_fallen_empires", "Fallen empires", "n"),
    ("Galaxy", "num_marauder_empires", "Marauder empires", "n"),
    ("Galaxy", "num_nomad_empires", "Nomad empires", "n"),
    ("Galaxy", "caravaneers_enabled", "Caravaneers", "b"),
    ("Galaxy", "habitability", "Habitable worlds", "x"),
    (
        "Galaxy",
        "num_guaranteed_colonies",
        "Guaranteed habitable worlds",
        "n",
    ),
    ("Galaxy", "primitive", "Pre-FTL civilizations", "x"),
    ("Galaxy", "resource_abundance", "Resource abundance", "x"),
    ("Galaxy", "num_hyperlanes", "Hyperlane density", "x"),
    ("Galaxy", "num_wormhole_pairs", "Wormhole pairs", "x"),
    ("Galaxy", "num_gateways", "Gateways", "x"),
    ("Galaxy", "lgate_enabled", "L-Gates", "b"),
    ("Galaxy", "player_locations", "Player start locations", "t"),
    (
        "Galaxy",
        "advanced_starts_near_player",
        "Advanced starts near players",
        "b",
    ),
    ("Galaxy", "clustered", "Clustered starts", "b"),
    ("Difficulty", "difficulty", "Difficulty", "t"),
    ("Difficulty", "scaling", "Difficulty scaling", "t"),
    (
        "Difficulty",
        "technology_difficulty_scale",
        "Tech difficulty scaling",
        "t",
    ),
    (
        "Difficulty",
        "difficulty_adjusted_ai_modifiers",
        "Difficulty-adjusted AI modifiers",
        "b",
    ),
    ("Difficulty", "aggressiveness", "AI aggressiveness", "t"),
    (
        "Difficulty",
        "fallen_empire_strength_scale",
        "Fallen empire strength",
        "x",
    ),
    ("Difficulty", "ironman", "Ironman", "b"),
    (
        "Timeline and crises",
        "mid_game_start",
        "Mid-game starts",
        "y",
    ),
    (
        "Timeline and crises",
        "end_game_start",
        "Endgame starts",
        "y",
    ),
    ("Timeline and crises", "victory_year", "Victory year", "y"),
    ("Timeline and crises", "crises", "Crisis strength", "x"),
    ("Timeline and crises", "crisis_type", "Crisis type", "t"),
    (
        "Timeline and crises",
        "voidworms_scaling",
        "Voidworm strength",
        "x",
    ),
    (
        "Timeline and crises",
        "cutholoids_scaling",
        "Cutholoid strength",
        "x",
    ),
    ("Economy and rules", "technology", "Tech cost", "x"),
    ("Economy and rules", "traditions", "Tradition cost", "x"),
    ("Economy and rules", "growth_scale", "Pop growth", "x"),
    (
        "Economy and rules",
        "naval_capacity_mult",
        "Naval capacity",
        "x",
    ),
    (
        "Economy and rules",
        "command_limit_galaxy_mult",
        "Command limit",
        "x",
    ),
    (
        "Economy and rules",
        "logistic_ceiling_v2",
        "Logistic ceiling",
        "n",
    ),
    (
        "Economy and rules",
        "logistics_fleet_upkeep_costs",
        "Fleet logistics upkeep",
        "x",
    ),
    (
        "Economy and rules",
        "logistics_planet_deficit_costs",
        "Planet deficit costs",
        "x",
    ),
    ("Economy and rules", "ideologies_enabled", "Ideologies", "b"),
    (
        "Economy and rules",
        "ideology_reach_scaling",
        "Ideology reach",
        "x",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_devastation",
        "Storm devastation",
        "x",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_early_game_spawn_chance_scale",
        "Early-game storm chance",
        "x",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_mid_game_spawn_chance_scale",
        "Mid-game storm chance",
        "x",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_late_game_spawn_chance_scale",
        "Late-game storm chance",
        "x",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_early_game_spawn_max_cap",
        "Early-game storm cap",
        "n",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_mid_game_spawn_max_cap",
        "Mid-game storm cap",
        "n",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_late_game_spawn_max_cap",
        "Late-game storm cap",
        "n",
    ),
    (
        "Cosmic storms",
        "cosmic_storm_spawn_cooldown_scale",
        "Storm cooldown",
        "x",
    ),
];

fn num_text(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn readable(raw: &str) -> String {
    let raw = raw.trim_matches('"');
    match raw {
        "scaling_off" => return "Off".into(),
        "scaling_mid" => return "Mid-game".into(),
        "scaling_late" => return "Late-game".into(),
        _ => {}
    }
    let s = raw.replace(['_'], " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

pub fn galaxy_settings(snap: &Snapshot, game: &GameData) -> Option<GalaxySettings> {
    if snap.galaxy.is_empty() {
        return None;
    }
    let start = game
        .world
        .defines
        .get("START_YEAR")
        .copied()
        .unwrap_or(2200.0) as i64;
    let get = |k: &str| {
        snap.galaxy
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
    };
    let mut groups: Vec<SettingGroup> = Vec::new();
    for (group, key, label, kind) in SETTINGS {
        let Some(raw) = get(key) else { continue };
        let value = match *kind {
            "x" => raw
                .parse::<f64>()
                .map(|v| format!("{}×", num_text(v)))
                .unwrap_or_else(|_| readable(raw)),
            "n" => raw
                .parse::<f64>()
                .map(num_text)
                .unwrap_or_else(|_| readable(raw)),
            "b" => {
                if raw == "yes" {
                    "On".into()
                } else if raw == "no" {
                    "Off".into()
                } else {
                    readable(raw)
                }
            }
            "y" => raw
                .parse::<f64>()
                .map(|v| format!("{} (year {})", start + v as i64, v as i64))
                .unwrap_or_else(|_| readable(raw)),
            _ => game
                .loc
                .text(raw.trim_matches('"'))
                .filter(|t| !t.trim().is_empty() && !t.contains('$'))
                .unwrap_or_else(|| readable(raw)),
        };
        let item = Setting {
            key: key.to_string(),
            label: label.to_string(),
            value,
            raw: raw.to_string(),
        };
        match groups.iter_mut().find(|g| g.name == *group) {
            Some(g) => g.items.push(item),
            None => groups.push(SettingGroup {
                name: group.to_string(),
                items: vec![item],
            }),
        }
    }
    Some(GalaxySettings {
        groups,
        dlcs: snap.save.required_dlcs.clone(),
    })
}

// ---------------------------------------------------------------- colonization

#[derive(Debug, Clone, Serialize)]
pub struct Colonization {
    pub species: Option<SpeciesPref>,
    /// Your species' habitability on your own colonies, by planet class (recorded).
    pub seen: Vec<SeenHab>,
    pub systems: usize,
    pub bodies: usize,
    /// What your empire adds to every species' habitability (techs,
    /// traditions, council...), and where it comes from.
    pub empire_bonus: f64,
    pub bonus_sources: Vec<(String, f64)>,
    /// Your terraforming bonuses, already in every terraform cost and time:
    /// `terraforming_cost_mult` and `terraform_speed_mult`, with their sources.
    pub terraform_cost_bonus: f64,
    pub terraform_speed_bonus: f64,
    pub terraform_sources: Vec<(String, f64)>,
    /// Planets you can settle as they are.
    pub targets: Vec<ColonyTarget>,
    /// Planets you could terraform into a world you can settle.
    pub terraform: Vec<TerraformTarget>,
    /// Best planets you can have, by district slots × habitability.
    pub best: Vec<BestPick>,
    /// Uncolonized planet classes in your systems, for the record.
    pub class_counts: Vec<(Named, usize)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeciesPref {
    pub name: String,
    pub preference: Option<Named>,
    pub ideal_class: Option<Named>,
    pub climate: Option<String>,
    pub traits: Vec<Named>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeenHab {
    pub class: Named,
    pub min: f64,
    pub max: f64,
    pub colonies: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ColonyTarget {
    pub planet_id: u64,
    pub name: String,
    pub system: Option<String>,
    pub class: Named,
    pub size: Option<i64>,
    /// size + blockers and planet modifiers (`planet_max_districts_add/mult`).
    pub district_slots: i64,
    /// Your species' habitability there, worked out as the game does: traits,
    /// world type, the planet's modifiers and your empire's bonuses.
    pub habitability: f64,
    pub features: Vec<Named>,
    pub blockers: Vec<Named>,
    pub modifiers: Vec<Named>,
    /// Pre-FTL owner, if any: such a world cannot be settled.
    pub pre_ftl: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerraformTarget {
    pub planet_id: u64,
    pub name: String,
    pub system: Option<String>,
    pub class: Named,
    pub size: Option<i64>,
    pub district_slots: i64,
    pub options: Vec<TerraformOption>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerraformOption {
    pub to: Named,
    pub cost: BTreeMap<String, f64>,
    pub days: Option<f64>,
    /// Your species' habitability there once terraformed.
    pub habitability: f64,
    /// "ready": you meet every requirement; "locked": something is missing;
    /// "unknown": depends on something the save does not show.
    pub status: String,
    pub requirements: Vec<Requirement>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Requirement {
    pub kind: String,
    pub name: String,
    pub met: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BestPick {
    pub planet_id: u64,
    pub name: String,
    pub system: Option<String>,
    pub class: Named,
    /// The planet's class today.
    pub from_class: Named,
    pub district_slots: i64,
    pub habitability: f64,
    pub route: String,
    pub ready: bool,
}

fn body_name(n: &Names, b: &Body) -> String {
    let s = n.template(&b.name).trim().to_string();
    if s.is_empty() {
        format!("Planet {}", b.id.0)
    } else {
        s
    }
}

pub fn colonization(snap: &Snapshot, game: &GameData) -> Colonization {
    let n = Names { game };
    let w = &game.world;
    let em = crate::mods::empire_modifiers(snap, game);
    let ehab = EmpireHab {
        tolerance: em.get("pop_environment_tolerance"),
        floor: em.get("habitability_floor_add"),
        ceil: em.get("habitability_ceil_add"),
    };
    let tf_cost = em.get("terraforming_cost_mult");
    let tf_speed = em.get("terraform_speed_mult");
    let species = snap
        .empire
        .founder_species
        .and_then(|r| snap.species.get(&r));
    let traits: Vec<String> = species.map(|s| s.traits.clone()).unwrap_or_default();
    let pref_trait = traits.iter().find(|t| {
        w.hab_traits
            .get(*t)
            .is_some_and(|h| h.classes.values().any(|v| *v >= 0.75))
    });
    let ideal = pref_trait.and_then(|t| {
        w.hab_traits[t]
            .classes
            .iter()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(c, _)| c.clone())
    });
    let species_pref = species.map(|s| SpeciesPref {
        name: s
            .name
            .as_ref()
            .map(|t| game.loc.name(t))
            .unwrap_or_else(|| "Your species".into()),
        preference: pref_trait.map(|t| n.key(t)),
        climate: ideal
            .as_ref()
            .and_then(|c| w.planet_classes.get(c))
            .and_then(|c| c.climate.clone()),
        ideal_class: ideal.as_ref().map(|c| n.key(c)),
        traits: s
            .traits
            .iter()
            .filter(|t| w.hab_traits.contains_key(*t))
            .map(|t| n.key(t))
            .collect(),
    });
    // recorded habitability of the founder species on the player's colonies
    let mut seen_map: BTreeMap<String, (f64, f64, usize)> = BTreeMap::new();
    if let Some(fs) = snap.empire.founder_species {
        for p in &snap.planets {
            let Some(class) = &p.class else { continue };
            for s in p.species.iter().filter(|s| s.species == fs) {
                if let (Some(lo), Some(hi)) = (s.habitability_min, s.habitability_max) {
                    let e = seen_map
                        .entry(class.clone())
                        .or_insert((f64::MAX, f64::MIN, 0));
                    e.0 = e.0.min(lo);
                    e.1 = e.1.max(hi);
                    e.2 += 1;
                }
            }
        }
    }
    let techs: BTreeSet<&str> = snap
        .research
        .researched
        .iter()
        .map(|t| t.tech.as_str())
        .collect();
    let perks: BTreeSet<&str> = snap
        .traditions
        .ascension_perks
        .iter()
        .map(String::as_str)
        .collect();
    let origin = snap.empire.origin.clone().unwrap_or_default();
    let wilderness = origin.contains("wilderness");
    let cflags: BTreeSet<&str> = snap
        .gating
        .country_flags
        .iter()
        .map(String::as_str)
        .collect();
    let pflags: BTreeSet<&str> = snap
        .gating
        .policy_flags
        .iter()
        .map(String::as_str)
        .collect();

    let free: Vec<&Body> = snap
        .territory
        .iter()
        .filter(|b| !b.owned_by_player)
        .filter(|b| {
            b.class
                .as_deref()
                .is_some_and(|c| w.planet_classes.get(c).is_some_and(|d| !d.star))
        })
        .collect();
    let mut class_counts: BTreeMap<String, usize> = BTreeMap::new();
    for b in free.iter().filter(|b| b.owner.is_none()) {
        *class_counts
            .entry(b.class.clone().unwrap_or_default())
            .or_default() += 1;
    }
    let named_list = |keys: &mut dyn Iterator<Item = &String>| -> Vec<Named> {
        keys.map(|k| {
            let mut x = n.key(k);
            x.name = x.name.trim().to_string();
            x
        })
        .collect()
    };
    let auth = snap.empire.authority.clone().unwrap_or_default();
    // hive and machine worlds only suit hive minds and machine empires
    let suits = |class: &str| match class {
        "pc_hive" => auth.contains("hive"),
        "pc_machine" => auth.contains("machine"),
        _ => true,
    };

    let mut targets = Vec::new();
    let mut terraform = Vec::new();
    let mut best = Vec::new();
    for b in &free {
        let class = b.class.clone().unwrap_or_default();
        let def = &w.planet_classes[&class];
        let slots = w.district_slots(b.size.unwrap_or(0), &b.modifiers, &b.deposits);
        let feats = |blocker: bool| -> Vec<Named> {
            named_list(&mut b.deposits.iter().filter(|d| {
                w.deposits
                    .get(*d)
                    .is_some_and(|x| x.for_colonizable && x.blocker == blocker)
            }))
        };
        let mods = named_list(&mut b.modifiers.iter().filter(|m| {
            w.static_modifiers.get(*m).is_some_and(|f| {
                f.iter().any(|(k, _)| {
                    k.starts_with("pop_environment")
                        || k.contains("districts")
                        || k.contains("produces")
                })
            })
        }));
        let base = |to: &str| w.habitability(&traits, to, &b.modifiers, &b.deposits, ehab);
        if def.colonizable {
            let pre_ftl = b.owner.is_some();
            let t = ColonyTarget {
                planet_id: b.id.0,
                name: body_name(&n, b),
                system: b.system.as_ref().map(|s| n.template(&s.name)),
                class: n.key(&class),
                size: b.size,
                district_slots: slots,
                habitability: base(&class),
                features: feats(false),
                blockers: feats(true),
                modifiers: mods.clone(),
                pre_ftl,
            };
            if !pre_ftl {
                let hab = t.habitability;
                best.push(BestPick {
                    planet_id: b.id.0,
                    name: t.name.clone(),
                    system: t.system.clone(),
                    class: t.class.clone(),
                    from_class: t.class.clone(),
                    district_slots: slots,
                    habitability: hab,
                    route: "Colonize as it is".into(),
                    ready: hab > 0.0,
                });
            }
            targets.push(t);
        }
        if b.owner.is_some() {
            continue; // pre-FTL worlds are not ours to change
        }
        // terraforming options from this class
        let leaf = |k: &str, v: &str| -> Option<bool> {
            let yes = v != "no";
            Some(match k {
                "has_technology" => techs.contains(v),
                "has_ascension_perk" => perks.contains(v),
                "has_modifier" => b.modifiers.iter().any(|m| m == v),
                "has_planet_flag" => b.flags.iter().any(|f| f == v),
                "has_country_flag" => cflags.contains(v),
                "has_policy_flag" => pflags.contains(v),
                "has_origin" => origin == v,
                "exists" => true,
                "should_show_standard_terraforming" => wilderness != yes,
                "is_wilderness_empire" => wilderness == yes,
                "is_colony" => !yes,
                _ => return None,
            })
        };
        let mut options = Vec::new();
        for l in w.terraform.iter().filter(|l| l.from == class) {
            let Some(to_def) = w.planet_classes.get(&l.to) else {
                continue;
            };
            if !to_def.colonizable || !suits(&l.to) {
                continue;
            }
            let pot = eval3(&l.potential, &leaf);
            if pot == Some(false) {
                continue;
            }
            let cond = eval3(&l.condition, &leaf);
            let status = match (pot, cond) {
                (Some(true), Some(true)) => "ready",
                (_, Some(false)) => "locked",
                _ => "unknown",
            };
            let mut ls = Vec::new();
            leaves(&l.potential, &mut ls);
            leaves(&l.condition, &mut ls);
            let mut requirements: Vec<Requirement> = Vec::new();
            for (k, v) in ls {
                let kind = match k.as_str() {
                    "has_technology" => "Tech",
                    "has_ascension_perk" => "Ascension perk",
                    "has_modifier" => "Planet",
                    "has_origin" => "Origin",
                    _ => continue,
                };
                if requirements
                    .iter()
                    .any(|r| r.kind == kind && r.name == game.loc.display(&v))
                {
                    continue;
                }
                requirements.push(Requirement {
                    kind: kind.into(),
                    name: game.loc.display(&v),
                    met: leaf(&k, &v),
                });
            }
            let hab_after = base(&l.to);
            let now = if def.colonizable { base(&class) } else { 0.0 };
            if hab_after <= now {
                continue; // no better for your species
            }
            options.push(TerraformOption {
                to: n.key(&l.to),
                // the empire's terraforming cost and speed modifiers
                cost: l
                    .cost
                    .iter()
                    .map(|(k, v)| (k.clone(), v * (1.0 + tf_cost).max(0.0)))
                    .collect(),
                days: l.duration.map(|d| d / (1.0 + tf_speed).max(0.01)),
                habitability: hab_after,
                status: status.into(),
                requirements,
            });
        }
        options.sort_by(|a, b| {
            let rank = |s: &str| match s {
                "ready" => 0,
                "unknown" => 1,
                _ => 2,
            };
            rank(&a.status)
                .cmp(&rank(&b.status))
                .then(b.habitability.total_cmp(&a.habitability))
        });
        options.truncate(4);
        if let Some(o) = options.first() {
            let hab = o.habitability;
            best.push(BestPick {
                planet_id: b.id.0,
                name: body_name(&n, b),
                system: b.system.as_ref().map(|s| n.template(&s.name)),
                class: o.to.clone(),
                from_class: n.key(&class),
                district_slots: slots,
                habitability: hab,
                route: format!("Terraform from {} to {}", n.key(&class).name, o.to.name),
                ready: o.status == "ready",
            });
            terraform.push(TerraformTarget {
                planet_id: b.id.0,
                name: body_name(&n, b),
                system: b.system.as_ref().map(|s| n.template(&s.name)),
                class: n.key(&class),
                size: b.size,
                district_slots: slots,
                options,
            });
        }
    }
    // one row per planet: its best route
    best.sort_by(|a, b| {
        (b.district_slots as f64 * b.habitability)
            .total_cmp(&(a.district_slots as f64 * a.habitability))
    });
    let mut seen_ids = BTreeSet::new();
    best.retain(|b| seen_ids.insert(b.planet_id));
    best.sort_by(|a, b| {
        (b.district_slots as f64 * b.habitability)
            .total_cmp(&(a.district_slots as f64 * a.habitability))
            .then(b.ready.cmp(&a.ready))
    });
    best.truncate(10);
    terraform.sort_by(|a, b| b.district_slots.cmp(&a.district_slots));
    targets.sort_by(|a, b| {
        a.pre_ftl
            .cmp(&b.pre_ftl)
            .then(b.district_slots.cmp(&a.district_slots))
    });
    let mut merged: BTreeMap<String, (Named, usize)> = BTreeMap::new();
    for (k, v) in class_counts {
        let nm = n.key(&k);
        merged.entry(nm.name.clone()).or_insert((nm, 0)).1 += v;
    }
    let mut cc: Vec<(Named, usize)> = merged.into_values().collect();
    cc.sort_by(|a, b| b.1.cmp(&a.1));
    let systems: BTreeSet<u64> = snap
        .territory
        .iter()
        .filter_map(|b| b.system.as_ref().map(|s| s.id.0))
        .collect();
    Colonization {
        species: species_pref,
        seen: seen_map
            .into_iter()
            .map(|(k, (lo, hi, c))| SeenHab {
                class: n.key(&k),
                min: lo,
                max: hi,
                colonies: c,
            })
            .collect(),
        systems: systems.len(),
        bodies: snap.territory.len(),
        empire_bonus: ehab.tolerance,
        bonus_sources: em
            .sources_of("pop_environment_tolerance")
            .into_iter()
            .map(|(kind, key, v)| (crate::mods::source_name(game, kind, &key), v))
            .collect(),
        terraform_cost_bonus: tf_cost,
        terraform_speed_bonus: tf_speed,
        terraform_sources: ["terraforming_cost_mult", "terraform_speed_mult"]
            .iter()
            .flat_map(|k| em.sources_of(k))
            .map(|(kind, key, v)| (crate::mods::source_name(game, kind, &key), v))
            .collect(),
        targets,
        terraform,
        best,
        class_counts: cc,
    }
}

// ---------------------------------------------------------------- megastructures

#[derive(Debug, Clone, Serialize)]
pub struct Megastructures {
    pub owned: Vec<OwnedMega>,
    pub catalog: Vec<MegaFamily>,
    /// Your monthly gross income per resource (to size costs and outputs).
    pub income: BTreeMap<String, f64>,
    /// `budget.current_month.expenses.megastructures*`, summed.
    pub recorded_upkeep: BTreeMap<String, f64>,
    /// `budget.current_month.income.orbital_mining_deposits`: where Dyson Swarm
    /// and Arc Furnace output is booked.
    pub mining_deposits_income: BTreeMap<String, f64>,
    /// Your empire-wide mining station bonus per resource, worked out from the save's own
    /// mining income (recorded − deposits − bodies' own bonuses, over deposits).
    pub station_bonus: BTreeMap<String, f64>,
    pub year: i64,
    /// Your megastructure modifiers, already applied to every time, cost and
    /// upkeep here: (modifier, total, sources).
    pub modifiers: Vec<MegaModifier>,
    /// The prices every value here uses.
    pub market: MarketView,
    /// Every stage of each Dyson Swarm and Arc Furnace already standing anywhere in the galaxy,
    /// valued as if it were yours: (family, system id) → stages. For the galaxy map, not the report.
    #[serde(skip)]
    pub site_ladders: BTreeMap<(String, u64), Vec<StageRow>>,
}

/// A megastructure modifier: its key, the total, and (source name, amount).
pub type MegaModifier = (String, f64, Vec<(String, f64)>);

/// Today's market prices used for every value, in trade (the market's currency).
#[derive(Debug, Clone, Serialize, Default)]
pub struct MarketView {
    /// "galactic market", "internal market" or "base prices" (no market in the save).
    pub source: String,
    pub prices: Vec<PriceRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceRow {
    pub resource: Named,
    /// Trade for one unit today.
    pub price: f64,
    /// Trade for one unit at the base price.
    pub base: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Effect {
    pub name: String,
    pub value: f64,
    pub percent: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnedMega {
    pub id: u64,
    pub kind: Named,
    pub family: String,
    pub family_name: String,
    pub stage: usize,
    pub stages: usize,
    pub system: Option<String>,
    pub location: Option<String>,
    pub upkeep: BTreeMap<String, f64>,
    pub produces: BTreeMap<String, f64>,
    pub effects: Vec<Effect>,
    /// Output it adds through deposits (Dyson Swarm, Arc Furnace), with the
    /// station bonuses that apply (they add together); booked by the game under
    /// Mining/Research Deposits.
    pub deposit_output: BTreeMap<String, f64>,
    pub deposit_note: Option<String>,
    pub upgrade: Option<Upgrade>,
    pub next: Option<NextStage>,
    pub mode: Option<String>,
    /// What it is worth: output against upkeep, at today's market prices.
    pub value: MegaValue,
    /// Every stage of it here: what each makes, costs to keep and to build (`stage` is the one built).
    pub ladder: Vec<StageRow>,
    /// Arc Furnace: bodies in its system with a furnace deposit, and how many have a mining station.
    pub bodies: Option<usize>,
    pub stations: Option<usize>,
    /// What mining stations on the bodies without one would add a month.
    pub idle_gain: BTreeMap<String, f64>,
    /// Its output as a share of your income: (resource, percent).
    pub shares: Vec<(String, f64)>,
}

/// One stage of a megastructure at a place.
#[derive(Debug, Clone, Serialize, Default)]
pub struct StageRow {
    pub stage: usize,
    pub name: String,
    /// What it makes a month in all at this stage.
    pub makes: BTreeMap<String, f64>,
    pub upkeep: BTreeMap<String, f64>,
    /// Output less upkeep a month, valued at today's market prices (in trade).
    pub net_value: f64,
    /// Output value over upkeep value.
    pub multiple: Option<f64>,
    /// What building this stage costs, and how long it takes (days).
    pub cost: BTreeMap<String, f64>,
    pub days: f64,
    /// Months this stage's own cost takes to earn back from what it adds over the stage before.
    pub payback_months: Option<f64>,
    /// The smelting process assumed (Arc Furnace stages 3 and 4).
    pub process: Option<String>,
    pub effects: Vec<Effect>,
}

/// A place a megastructure could go.
#[derive(Debug, Clone, Serialize)]
pub struct MegaSite {
    pub system: String,
    pub body: Option<String>,
    /// Who holds the system; None when it is yours or unclaimed.
    pub owner: Option<String>,
    /// Arc Furnace: bodies there that would get a furnace deposit, and how many have your mining station.
    pub bodies: Option<usize>,
    pub stations: Option<usize>,
    /// Each stage built here (empty when it gives the same anywhere).
    pub ladder: Vec<StageRow>,
    /// Fully built here: output less upkeep a month (in trade at today's prices), and months to pay back
    /// its whole cost.
    pub full_value: Option<f64>,
    pub payback_months: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SiteZone {
    /// Places in this zone; `sites` holds the best of them.
    pub total: usize,
    pub sites: Vec<MegaSite>,
}

/// Where it could go: your systems, your neighbours' (bordering empires) and the rest of the galaxy.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Places {
    pub yours: SiteZone,
    pub neighbours: SiteZone,
    pub galaxy: SiteZone,
}

/// How much an owned megastructure gives back for what it costs to keep.
#[derive(Debug, Clone, Serialize, Default)]
pub struct MegaValue {
    /// Best value, Good value, Pays its way, Costs more than it gives, Utility, Not finished...
    pub verdict: String,
    /// best | good | ok | waste | utility | unfinished
    pub cls: String,
    /// Monthly output and upkeep in trade at today's market prices.
    pub output_value: f64,
    pub upkeep_value: f64,
    /// output_value / upkeep_value.
    pub multiple: Option<f64>,
    pub reasons: Vec<String>,
    /// What the next stage would add a month, and how long its cost takes to pay back.
    pub next_gain: BTreeMap<String, f64>,
    pub next_payback_months: Option<f64>,
    /// 1 = the best value of yours.
    pub rank: usize,
    /// The verdict in one plain sentence.
    pub why: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Upgrade {
    pub to: Named,
    pub progress: Option<f64>,
    pub days: Option<f64>,
    pub halted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NextStage {
    pub to: Named,
    pub cost: BTreeMap<String, f64>,
    pub days: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MegaFamily {
    pub key: String,
    /// The finished stage's key (for its picture).
    pub icon_key: String,
    /// What it gives when it is not a plain monthly output.
    pub gives: Option<String>,
    pub name: String,
    pub stages: usize,
    pub cost: BTreeMap<String, f64>,
    pub days: f64,
    pub upkeep: BTreeMap<String, f64>,
    pub produces: BTreeMap<String, f64>,
    pub effects: Vec<Effect>,
    pub techs: Vec<Requirement>,
    pub owned: usize,
    /// Sites in your systems where it could go (None: any system).
    pub sites: Option<usize>,
    pub site_rule: String,
    /// Months of your net alloy income its alloy cost is.
    pub alloy_months: Option<f64>,
    pub verdict: String,
    /// What stops you building it now: a missing tech or no place for it.
    pub blocker: Option<String>,
    pub reasons: Vec<String>,
    /// Monthly output at your best site when finished, with the bonuses that apply there.
    pub potential: BTreeMap<String, f64>,
    pub potential_note: Option<String>,
    /// Total cost at today's market prices, in trade.
    pub cost_value: f64,
    /// Months of its output (less upkeep) to earn back its cost, at today's market prices.
    pub payback_months: Option<f64>,
    /// Bang-for-buck rank among what you can build now (1 = best); None when locked.
    pub rank: Option<usize>,
    /// The verdict in one plain sentence.
    pub why: String,
    /// Every stage at your best site (or anywhere, when the place does not matter).
    pub ladder: Vec<StageRow>,
    /// Places it could go, for megastructures that need a particular place.
    pub places: Option<Places>,
    /// The same with only the systems whose planets and deposits you know, for a brief that
    /// keeps to your intel.
    #[serde(skip)]
    pub known_places: Option<Places>,
    /// The game's build cap for it and how many the game counts as yours: [cap, count].
    pub cap: Option<[f64; 2]>,
}

/// Families shown in the catalog, in this order: (family prefix, explicit stage
/// keys or empty to take `<prefix>_<n>`, site rule).
const FAMILIES: &[(&str, &[&str], &str)] = &[
    ("dyson_swarm", &[], "star_deposit"),
    ("orbital_arc_furnace", &[], "molten"),
    ("dyson_sphere", &[], "star_no_colony"),
    ("think_tank", &[], "any"),
    ("matter_decompressor", &[], "black_hole"),
    ("strategic_coordination_center", &[], "any"),
    ("interstellar_assembly", &[], "any"),
    ("mega_shipyard", &[], "any"),
    (
        "mega_art_installation",
        &[
            "mega_art_installation_0",
            "mega_art_installation_1",
            "mega_art_installation_2",
            "mega_art_installation_3",
        ],
        "any",
    ),
    ("spy_orb", &[], "any"),
    ("quantum_catapult", &[], "neutron"),
    ("dyson_gun", &[], "neutron"),
    (
        "ring_world",
        &[
            "ring_world_1",
            "ring_world_2_intermediate",
            "ring_world_3_intermediate",
        ],
        "any",
    ),
    (
        "habitat_central_complex",
        &["habitat_central_complex"],
        "any",
    ),
    ("gateway", &["gateway_0", "gateway_final"], "any"),
    ("hyper_relay", &["hyper_relay"], "any"),
];

fn stages_of(game: &GameData, prefix: &str, explicit: &[&str]) -> Vec<String> {
    if !explicit.is_empty() {
        return explicit
            .iter()
            .filter(|k| game.defs.megastructures.contains_key(**k))
            .map(|k| k.to_string())
            .collect();
    }
    let mut v: Vec<(u32, String)> = game
        .defs
        .megastructures
        .iter()
        .filter(|(_, d)| !d.scripted_only)
        .filter_map(|(k, _)| {
            k.strip_prefix(prefix)
                .and_then(|r| r.strip_prefix('_'))
                .and_then(|r| r.parse::<u32>().ok())
                .map(|i| (i, k.clone()))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, k)| k).collect()
}

fn family_of(kind: &str) -> String {
    for (p, explicit, _) in FAMILIES {
        if explicit.contains(&kind) || kind.strip_prefix(p).is_some_and(|r| r.starts_with('_')) {
            return p.to_string();
        }
    }
    kind.rsplit_once('_')
        .map(|(a, _)| a.to_string())
        .unwrap_or_else(|| kind.to_string())
}

fn effect_of(game: &GameData, key: &str, value: f64) -> Effect {
    let percent = key.ends_with("_mult")
        || (!key.ends_with("_add") && value.abs() < 1.0 && value.fract() != 0.0);
    Effect {
        name: modifier_name(&game.loc, key),
        value,
        percent,
    }
}

fn add_into(into: &mut BTreeMap<String, f64>, from: &BTreeMap<String, f64>, times: f64) {
    for (k, v) in from {
        *into.entry(k.clone()).or_insert(0.0) += v * times;
    }
}

/// Today's price of one unit of each resource, in trade (the market's currency,
/// `MARKET_RESOURCE`): its base price (`market_price` / `market_amount` in
/// `common/strategic_resources`) × (1 + today's change / 100). The change is the
/// galactic market's where you can trade a resource there, else your internal
/// market's; before trade fees.
pub fn market_prices(snap: &Snapshot, game: &GameData) -> BTreeMap<String, f64> {
    let w = &game.world;
    let mut out = BTreeMap::new();
    for (i, r) in w.resource_order.iter().enumerate() {
        let Some(base) = w.market_value.get(r) else {
            continue;
        };
        let change = snap
            .market
            .as_ref()
            .and_then(|m| {
                let galactic = m.galactic_enabled
                    && m.galactic_access
                    && m.galactic_traded.get(i).copied().unwrap_or(false);
                if galactic {
                    m.galactic.get(i).copied()
                } else {
                    m.internal.get(r).copied()
                }
            })
            .unwrap_or(0.0);
        out.insert(r.clone(), base * (1.0 + change / 100.0));
    }
    // resources defined without a market list fall back to their base price
    for (r, base) in &w.market_value {
        out.entry(r.clone()).or_insert(*base);
    }
    out.insert("trade".to_string(), 1.0);
    out
}

/// Monthly amounts valued at today's market prices, in trade; the second part
/// lists resources that have no market price (they add nothing to the value).
fn market(prices: &BTreeMap<String, f64>, m: &BTreeMap<String, f64>) -> (f64, Vec<String>) {
    let mut v = 0.0;
    let mut other = Vec::new();
    for (k, a) in m {
        if *a == 0.0 {
            continue;
        }
        match prices.get(k) {
            Some(p) => v += a * p,
            None => other.push(k.clone()),
        }
    }
    (v, other)
}

fn amounts_text(game: &GameData, m: &BTreeMap<String, f64>) -> String {
    let mut parts: Vec<(f64, String)> = m
        .iter()
        .filter(|(_, v)| v.abs() >= 0.05)
        .map(|(k, v)| {
            (
                *v,
                format!(
                    "{} {}",
                    num_text((v * 10.0).round() / 10.0),
                    game.loc.display(k)
                ),
            )
        })
        .collect();
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let p: Vec<String> = parts.into_iter().map(|x| x.1).collect();
    if p.is_empty() {
        "nothing".into()
    } else {
        p.join(", ")
    }
}

fn months_text(m: f64) -> String {
    if m >= 24.0 {
        format!("{} years", num_text((m / 12.0).round()))
    } else {
        format!("{} months", num_text(m.round().max(1.0)))
    }
}

/// The trailing stage number of a key ("dyson_swarm_2_mod" → 2, "d_arc_furnace_3" → 3).
fn level_in(key: &str, prefix: &str) -> Option<u32> {
    key.strip_prefix(prefix)?.split('_').next()?.parse().ok()
}

/// Why a megastructure gets its verdict, in one plain sentence.
fn plain_why(fam: &str, payback: Option<f64>, snap: &Snapshot, game: &GameData) -> String {
    let pays = payback
        .map(|m| format!(" It pays for itself in about {}.", months_text(m)))
        .unwrap_or_default();
    match fam {
        "dyson_swarm" => format!("It multiplies a star's own deposit, so it is only as good as that star.{pays}"),
        "orbital_arc_furnace" => format!("Every planet, moon and asteroid in its system becomes a bigger mine.{pays}"),
        "dyson_sphere" => format!("Enormous energy once done, but it takes decades and the system can never hold colonies.{pays}"),
        "think_tank" => "A big, steady research boost in all three fields.".into(),
        "matter_decompressor" => format!("Enormous minerals, but only at a black hole.{pays}"),
        "strategic_coordination_center" => "More ships and starbases allowed, and faster fleets: worth it when you are gearing up for war.".into(),
        "interstellar_assembly" => {
            let size = snap.economy.empire_size.unwrap_or(0.0);
            let pen = game.world.defines.get("EMPIRE_SIZE_TECH_COST_PENALTY").copied().unwrap_or(0.002);
            let base = game.world.defines.get("EMPIRE_SIZE_BASE").copied().unwrap_or(100.0);
            let now = 1.0 + pen * (size - base);
            let after = 1.0 + pen * (size * 0.9 - base);
            if size > base {
                format!(
                    "Mainly diplomacy; its −10% empire size would make your techs and traditions about {}% cheaper.",
                    num_text(((1.0 - after / now) * 100.0).round())
                )
            } else {
                "Mainly diplomacy; your empire is too small for its empire-size cut to matter.".into()
            }
        }
        "mega_shipyard" => "Builds ships much faster, so it only pays off if you plan to build a lot of ships.".into(),
        "mega_art_installation" => "Mostly unity and happier pops, for a very large alloy bill.".into(),
        "spy_orb" => "Only spy intel and a little combat speed; it makes no resources.".into(),
        "quantum_catapult" | "dyson_gun" => "A weapon of war that needs a neutron star or pulsar.".into(),
        "ring_world" => "Four huge habitable worlds, but the slowest and most expensive build, and it removes the system's other planets.".into(),
        "habitat_central_complex" => "A new colony in orbit: worth it once you run out of good planets to settle.".into(),
        "gateway" | "hyper_relay" => "Moves your fleets faster; it makes no resources.".into(),
        _ => "Depends on how you play.".into(),
    }
}

/// What the save records about the empire, for checking a megastructure's `potential`.
fn empire_facts(snap: &Snapshot) -> Facts {
    let mut f = Facts::default();
    let e = &snap.empire;
    f.ethics = e.ethics.iter().cloned().collect();
    f.civics = e.civics.iter().cloned().collect();
    f.origin = e.origin.clone();
    f.authority = e.authority.clone();
    f.government = e.government.clone();
    f.ascension_perks = snap.traditions.ascension_perks.iter().cloned().collect();
    f.traditions = snap.traditions.picks.iter().cloned().collect();
    f.technologies = snap
        .research
        .researched
        .iter()
        .map(|t| t.tech.clone())
        .collect();
    f.country_flags = snap.gating.country_flags.iter().cloned().collect();
    f.global_flags = snap.gating.global_flags.iter().cloned().collect();
    f.policy_flags = snap.gating.policy_flags.iter().cloned().collect();
    f.country_type = snap.gating.country_type.clone();
    f.dlcs.active = snap.gating.required_dlcs.iter().cloned().collect();
    f
}

/// Ascension perks a condition asks for (`has_ascension_perk`), through scripted triggers.
fn perks_in(c: &Cond, triggers: &BTreeMap<String, Cond>, out: &mut Vec<String>, depth: usize) {
    if depth > 8 {
        return;
    }
    match c {
        Cond::All(v) | Cond::Any(v) => v.iter().for_each(|x| perks_in(x, triggers, out, depth + 1)),
        Cond::Leaf { key, value, .. } => {
            if key == "has_ascension_perk" {
                out.push(value.trim_matches('"').to_string());
            } else if let Some(t) = triggers.get(key) {
                perks_in(t, triggers, out, depth + 1);
            }
        }
        Cond::Scope { inner, .. } => perks_in(inner, triggers, out, depth + 1),
        _ => {}
    }
}

/// What one stage makes at a place: monthly amounts, and the process it runs (if it has a choice).
type StageMakes = (BTreeMap<String, f64>, Option<String>);
/// The best place in a system: its worth, the body, its stage ladder, and its
/// body and station counts.
type BestSite<'a> = (f64, &'a Body, Vec<StageRow>, Option<usize>, Option<usize>);
pub fn megastructures(snap: &Snapshot, game: &GameData) -> Megastructures {
    let n = Names { game };
    // the empire's megastructure modifiers (build speed, cost, upkeep), applied
    // to every stage's definition so all times, costs and upkeep below are yours
    let em = crate::mods::empire_modifiers(snap, game);
    let build_speed = em.get("megastructure_build_speed_mult");
    let cost_mult = em.get("megastructures_cost_mult");
    let unity_cost_mult = em.get("megastructures_unity_cost_mult");
    let upkeep_mult = em.get("megastructures_upkeep_mult");
    let scaled: BTreeMap<String, stellaris_gamedata::defs::MegastructureDef> = game
        .defs
        .megastructures
        .iter()
        .map(|(k, d)| {
            let mut d = d.clone();
            d.build_time = d.build_time.map(|t| t / (1.0 + build_speed).max(0.01));
            for (r, v) in d.cost.iter_mut() {
                let extra = if r == "unity" { unity_cost_mult } else { 0.0 };
                *v *= (1.0 + cost_mult + extra).max(0.0);
            }
            for v in d.upkeep.values_mut() {
                *v *= (1.0 + upkeep_mult).max(0.0);
            }
            (k.clone(), d)
        })
        .collect();
    let defs = &scaled;
    let prices = market_prices(snap, game);
    let mod_sources = |key: &str| -> Vec<(String, f64)> {
        em.sources_of(key)
            .into_iter()
            .map(|(kind, k, v)| (crate::mods::source_name(game, kind, &k), v))
            .collect()
    };
    let w = &game.world;
    let e = &snap.economy;
    let income: BTreeMap<String, f64> = e.income.iter().map(|(k, v)| (k.clone(), *v)).collect();
    let mut recorded_upkeep = BTreeMap::new();
    for (k, m) in e
        .expenses_by_category
        .iter()
        .filter(|(k, _)| k.starts_with("megastructures"))
    {
        let _ = k;
        add_into(
            &mut recorded_upkeep,
            &m.iter().map(|(a, b)| (a.clone(), *b)).collect(),
            1.0,
        );
    }
    let mining_deposits_income = e
        .income_by_category
        .iter()
        .find(|(k, _)| k == "orbital_mining_deposits")
        .map(|(_, m)| m.iter().map(|(a, b)| (a.clone(), *b)).collect())
        .unwrap_or_default();
    let year = snap
        .save
        .date
        .get(..4)
        .and_then(|y| y.parse().ok())
        .unwrap_or(2200);
    let body_by_id: BTreeMap<u64, &Body> = snap.territory.iter().map(|b| (b.id.0, b)).collect();

    // ---- mining and research stations, as the game works them out (checked against the
    // save's own income): a deposit makes its amount × (1 + your empire's station bonus +
    // the body's own bonuses, such as a Dyson Swarm or an Arc Furnace). Bonuses add up.
    const GATHER: &str = "station_gatherers_produces_mult";
    const RESEARCH: &str = "station_researchers_produces_mult";
    let sys_id = |b: &Body| b.system.as_ref().map(|s| s.id.0).unwrap_or(0);
    let is_research = |def: &DepositDef| {
        def.category
            .as_deref()
            .is_some_and(|c| c.contains("research"))
    };
    let is_station_deposit = |def: &DepositDef| {
        def.category
            .as_deref()
            .is_some_and(|c| c.starts_with("orbital_"))
    };
    let mod_value = |key: &str, field: &str| -> f64 {
        w.static_modifiers
            .get(key)
            .map(|m| m.iter().filter(|(k, _)| k == field).map(|(_, v)| v).sum())
            .unwrap_or(0.0)
    };
    let bonus_of = |b: &Body, research: bool, prefix: Option<&str>| -> f64 {
        let field = if research { RESEARCH } else { GATHER };
        b.modifiers
            .iter()
            .filter(|m| prefix.is_none_or(|p| m.starts_with(p)))
            .map(|m| mod_value(m, field))
            .sum()
    };
    let hosts: BTreeSet<u64> = snap
        .megastructures
        .iter()
        .filter_map(|m| m.planet.map(|p| p.0))
        .collect();
    // a megastructure works its own planet's deposits (use_planet_resource), other bodies need a station
    let me = snap.player.country.0;
    let worked = |b: &Body| (b.has_station || hosts.contains(&b.id.0)) && b.controller == Some(me);
    // smelting process of each system's Arc Furnace: minerals, balanced, alloys, obsessional_directive
    let mode_suffix = |oc: &str| {
        oc.strip_prefix("overclock_arc_furnace_")
            .and_then(|x| x.split_once('_'))
            .map(|x| x.1.to_string())
    };
    let furnace_mode: BTreeMap<u64, String> = snap
        .megastructures
        .iter()
        .filter(|m| family_of(&m.kind) == "orbital_arc_furnace")
        .filter_map(|m| {
            let oc = snap.megastructure_state.get(&m.id.0)?.overclock.as_ref()?;
            Some((m.system.as_ref()?.id.0, mode_suffix(oc)?))
        })
        .collect();
    // a deposit's amounts; furnace stages 3 and 4 make nothing until a smelting process is set
    let amounts = |def: &DepositDef, mode: Option<&str>| -> BTreeMap<String, f64> {
        let mut m = def.produces.clone();
        if let Some(md) = mode {
            if let Some((_, a)) = def
                .produces_when
                .iter()
                .find(|(t, _)| t.strip_prefix("arc_furnace_overclock_") == Some(md))
            {
                add_into(&mut m, a, 1.0);
            }
        }
        m
    };
    let (mut base_g, mut body_g, mut base_r, mut body_r) = (
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
    );
    for b in snap.territory.iter().filter(|b| worked(b)) {
        let mode = furnace_mode.get(&sys_id(b)).map(String::as_str);
        for def in b
            .deposits
            .iter()
            .filter_map(|d| w.deposits.get(d))
            .filter(|d| is_station_deposit(d))
        {
            let r = is_research(def);
            let a = amounts(def, mode);
            add_into(if r { &mut base_r } else { &mut base_g }, &a, 1.0);
            add_into(
                if r { &mut body_r } else { &mut body_g },
                &a,
                bonus_of(b, r, None),
            );
        }
    }
    let by_cat = |cat: &str| -> BTreeMap<String, f64> {
        e.income_by_category
            .iter()
            .find(|(k, _)| k == cat)
            .map(|(_, m)| m.iter().map(|(a, b)| (a.clone(), *b)).collect())
            .unwrap_or_default()
    };
    // your empire-wide station bonus, per resource: what the save records beyond the deposits' own amounts
    let implied = |base: &BTreeMap<String, f64>,
                   body: &BTreeMap<String, f64>,
                   rec: &BTreeMap<String, f64>|
     -> (BTreeMap<String, f64>, Option<f64>) {
        let per: BTreeMap<String, f64> = base
            .iter()
            .filter(|(_, b)| **b >= 1.0)
            .filter_map(|(k, b)| {
                rec.get(k)
                    .map(|r| (k.clone(), (r - b - body.get(k).copied().unwrap_or(0.0)) / b))
            })
            .filter(|(_, x)| (-0.95..=20.0).contains(x))
            .collect();
        let mut v: Vec<f64> = per.values().copied().collect();
        v.sort_by(f64::total_cmp);
        let median = (!v.is_empty()).then(|| v[v.len() / 2]);
        (per, median)
    };
    let (emp_g, emp_g_all) = implied(&base_g, &body_g, &by_cat("orbital_mining_deposits"));
    let station_bonus = |res: &str| emp_g.get(res).copied().or(emp_g_all).unwrap_or(0.0);
    let bonus_known = emp_g_all.is_some();
    let civics: Vec<&String> = snap
        .empire
        .civics
        .iter()
        .chain(snap.empire.origin.iter())
        .collect();
    let mode_upkeep_mult = |oc: &str| -> f64 {
        w.overclocks
            .get(oc)
            .map(|m| {
                m.iter()
                    .filter(|(k, _)| k == "megastructures_energy_upkeep_mult")
                    .map(|(_, v)| v)
                    .sum()
            })
            .unwrap_or(0.0)
    };
    // monthly upkeep of a stage in a smelting process
    let stage_upkeep = |kind: &str, oc: Option<&str>| -> BTreeMap<String, f64> {
        let mut u = defs.get(kind).map(|d| d.upkeep.clone()).unwrap_or_default();
        if let (Some(oc), Some(en)) = (oc, u.get_mut("energy")) {
            *en *= 1.0 + mode_upkeep_mult(oc);
        }
        u
    };
    // your other upkeep modifiers: what the save records against what the stages cost
    let mut upkeep_sum = BTreeMap::new();
    for m in &snap.megastructures {
        let oc = snap
            .megastructure_state
            .get(&m.id.0)
            .and_then(|s| s.overclock.clone());
        add_into(&mut upkeep_sum, &stage_upkeep(&m.kind, oc.as_deref()), 1.0);
    }
    let upkeep_scale: BTreeMap<String, f64> = upkeep_sum
        .iter()
        .filter_map(|(k, v)| {
            let r = recorded_upkeep.get(k)? / v;
            (*v > 0.0 && (r - 1.0).abs() > 0.01 && (0.2..5.0).contains(&r)).then(|| (k.clone(), r))
        })
        .collect();
    let scaled = |mut u: BTreeMap<String, f64>| {
        for (k, v) in u.iter_mut() {
            *v *= upkeep_scale.get(k).copied().unwrap_or(1.0);
        }
        u
    };
    // the furnace process with the best value: its output against its upkeep, at market prices
    let best_mode = |dep: &DepositDef,
                     stage_key: &str,
                     out_of: &dyn Fn(Option<&str>) -> BTreeMap<String, f64>|
     -> Option<String> {
        let lvl = level_in(stage_key, "orbital_arc_furnace_")?;
        dep.produces_when
            .iter()
            .filter_map(|(t, _)| t.strip_prefix("arc_furnace_overclock_"))
            .filter(|md| {
                *md != "obsessional_directive"
                    || civics
                        .iter()
                        .any(|c| c.as_str() == "civic_machine_obsessional_directive")
            })
            .map(|md| {
                let oc = format!("overclock_arc_furnace_{lvl}_{md}");
                let v = market(&prices, &out_of(Some(md))).0
                    - market(&prices, &scaled(stage_upkeep(stage_key, Some(&oc)))).0;
                (v, md.to_string())
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    };

    // ---- stage by stage
    // a Dyson Swarm stage: the star's own deposits × that stage's bonus (what it adds over a station)
    let swarm_stage = |key: &str, host: &Body| -> BTreeMap<String, f64> {
        let mut o = BTreeMap::new();
        if let Some(l) = level_in(key, "dyson_swarm_") {
            for def in host
                .deposits
                .iter()
                .filter_map(|d| w.deposits.get(d))
                .filter(|d| is_station_deposit(d))
            {
                let field = if is_research(def) { RESEARCH } else { GATHER };
                add_into(
                    &mut o,
                    &def.produces,
                    mod_value(&format!("dyson_swarm_{l}_mod"), field),
                );
            }
        }
        o
    };
    // an Arc Furnace stage over a system's bodies: the stage's furnace deposit on each body that is
    // worked (or on all, when `assume`), with every station bonus there, and the stage's share of the
    // bonus on their other mining deposits; also (bodies, bodies with a station)
    let furnace_stage = |l: u32,
                         md: Option<&str>,
                         bodies: &[&Body],
                         assume: bool,
                         host: Option<u64>|
     -> (BTreeMap<String, f64>, usize, usize) {
        let mut o = BTreeMap::new();
        let (mut nb, mut ns) = (0, 0);
        let Some(dep) = w.deposits.get(&format!("d_arc_furnace_{l}")) else {
            return (o, 0, 0);
        };
        let fm = mod_value(&format!("orbital_arc_furnace_{l}_mod"), GATHER);
        for b in bodies {
            nb += 1;
            let here = worked(b) || host == Some(b.id.0);
            if here {
                ns += 1;
            }
            if !(here || assume) {
                continue;
            }
            let other = bonus_of(b, false, None) - bonus_of(b, false, Some("orbital_arc_furnace"));
            for (k, v) in amounts(dep, md) {
                let full = v * (1.0 + station_bonus(&k) + other + fm);
                *o.entry(k).or_insert(0.0) += full;
            }
            for def in b
                .deposits
                .iter()
                .filter(|d| !d.starts_with("d_arc_furnace"))
                .filter_map(|d| w.deposits.get(d))
            {
                if is_station_deposit(def) && !is_research(def) {
                    add_into(&mut o, &def.produces, fm);
                }
            }
        }
        (o, nb, ns)
    };
    // the smelting process of a furnace stage: the one asked for if the stage has it, else the best
    let furnace_mode_for = |l: u32,
                            want: Option<&str>,
                            bodies: &[&Body],
                            assume: bool,
                            host: Option<u64>|
     -> Option<String> {
        let dep = w.deposits.get(&format!("d_arc_furnace_{l}"))?;
        if dep.produces_when.is_empty() {
            return None;
        }
        if let Some(m) = want {
            if dep
                .produces_when
                .iter()
                .any(|(t, _)| t.strip_prefix("arc_furnace_overclock_") == Some(m))
            {
                return Some(m.to_string());
            }
        }
        best_mode(dep, &format!("orbital_arc_furnace_{l}"), &|md: Option<
            &str,
        >| {
            furnace_stage(l, md, bodies, assume, host).0
        })
    };
    // every stage of a chain: what it makes (`makes` gives the place's own share and the process),
    // its upkeep, worth, cost and how fast that cost pays back
    let build_ladder =
        |fam: &str, chain: &[String], makes: &dyn Fn(&str) -> StageMakes| -> Vec<StageRow> {
            let mut rows = Vec::new();
            let mut prev = 0.0;
            for (i, key) in chain.iter().enumerate() {
                let Some(d) = defs.get(key) else { continue };
                let (mut out, process) = makes(key);
                add_into(&mut out, &d.produces, 1.0);
                out.retain(|_, v| v.abs() >= 0.005);
                let oc = process.as_ref().and_then(|m| {
                    level_in(key, "orbital_arc_furnace_")
                        .map(|l| format!("overclock_arc_furnace_{l}_{m}"))
                });
                let upkeep = scaled(stage_upkeep(key, oc.as_deref()));
                let (mv, _) = market(&prices, &out);
                let (uv, _) = market(&prices, &upkeep);
                let net = mv - uv;
                // a ring world builds four segments in its last stage
                let times = if fam == "ring_world" && i + 1 == chain.len() {
                    4.0
                } else {
                    1.0
                };
                let mut cost = BTreeMap::new();
                add_into(&mut cost, &d.cost, times);
                let (cv, _) = market(&prices, &cost);
                let step = net - prev;
                rows.push(StageRow {
                    stage: i + 1,
                    name: n.key(key).name,
                    makes: out,
                    upkeep,
                    net_value: net,
                    multiple: (uv > 0.0 && mv > 0.0).then(|| mv / uv),
                    cost,
                    days: d.build_time.unwrap_or(0.0),
                    payback_months: (step > 0.005 && cv > 0.0).then(|| cv / step),
                    process: oc.map(|o| {
                        n.key(&o)
                            .name
                            .trim_start_matches("Process:")
                            .trim()
                            .to_string()
                    }),
                    effects: d
                        .effects
                        .iter()
                        .map(|(_, k, v)| effect_of(game, k, *v))
                        .collect(),
                });
                prev = net;
            }
            rows
        };

    let mut owned = Vec::new();
    for m in &snap.megastructures {
        let fam = family_of(&m.kind);
        let explicit = FAMILIES
            .iter()
            .find(|f| f.0 == fam)
            .map(|f| f.1)
            .unwrap_or(&[]);
        let chain = stages_of(game, &fam, explicit);
        let stage = chain
            .iter()
            .position(|k| k == &m.kind)
            .map(|i| i + 1)
            .unwrap_or(0);
        let def = defs.get(&m.kind).cloned().unwrap_or_default();
        let effects: Vec<Effect> = def
            .effects
            .iter()
            .map(|(_, k, v)| effect_of(game, k, *v))
            .collect();
        let host = m.planet.and_then(|p| body_by_id.get(&p.0).copied());
        let mut deposit_output = BTreeMap::new();
        let mut deposit_note = None;
        let state = snap.megastructure_state.get(&m.id.0);
        let mode = state.and_then(|s| s.overclock.clone());
        let mut next_gain: BTreeMap<String, f64> = BTreeMap::new();
        if let Some(h) = host {
            if fam == "dyson_swarm" {
                // the next swarm stage's modifier on the same deposits
                let cur = h
                    .modifiers
                    .iter()
                    .find_map(|md| level_in(md, "dyson_swarm_"));
                let lvl_boost = |lvl: u32, research: bool| -> Option<f64> {
                    let key = if research {
                        "station_researchers_produces_mult"
                    } else {
                        "station_gatherers_produces_mult"
                    };
                    w.static_modifiers
                        .get(&format!("dyson_swarm_{lvl}_mod"))
                        .map(|m| m.iter().filter(|(k, _)| k == key).map(|(_, v)| v).sum())
                };
                if let Some(c) = cur {
                    for def in h.deposits.iter().filter_map(|d| w.deposits.get(d)) {
                        let research = def
                            .category
                            .as_deref()
                            .is_some_and(|c| c.contains("research"));
                        if let (Some(a), Some(b)) =
                            (lvl_boost(c, research), lvl_boost(c + 1, research))
                        {
                            add_into(&mut next_gain, &def.produces, b - a);
                        }
                    }
                }
                let boost = |cat: &str| -> f64 {
                    let key = if cat.contains("research") {
                        "station_researchers_produces_mult"
                    } else {
                        "station_gatherers_produces_mult"
                    };
                    h.modifiers
                        .iter()
                        .filter_map(|md| w.static_modifiers.get(md))
                        .flatten()
                        .filter(|(k, _)| k == key)
                        .map(|(_, v)| v)
                        .sum()
                };
                let mut parts = Vec::new();
                for def in h.deposits.iter().filter_map(|d| w.deposits.get(d)) {
                    let cat = def.category.clone().unwrap_or_default();
                    let b = boost(&cat);
                    for (r, v) in &def.produces {
                        *deposit_output.entry(r.clone()).or_insert(0.0) += v * b;
                        parts.push(format!("{} {}", num_text(*v), game.loc.display(r)));
                    }
                }
                if !parts.is_empty() {
                    deposit_note = Some(format!(
                        "Raises the star's {} deposit by +{}%, worked by the swarm itself. Station bonuses add together, so this is exactly what it adds; the game books it under Mining or Research Deposits.",
                        parts.join(" and "),
                        num_text(boost("mining") * 100.0)
                    ));
                }
            }
        }
        let mut next_mode: Option<String> = None;
        let (mut f_bodies, mut f_stations) = (None, None);
        let mut idle_out: BTreeMap<String, f64> = BTreeMap::new();
        if fam == "orbital_arc_furnace" {
            let sys = m.system.as_ref().map(|s| s.id.0).unwrap_or(0);
            let fmode = mode.as_deref().and_then(mode_suffix);
            let in_sys: Vec<&Body> = snap.territory.iter().filter(|b| sys_id(b) == sys).collect();
            let has_furnace = |b: &Body| b.deposits.iter().any(|d| d.starts_with("d_arc_furnace"));
            let (mut working, mut idle) = (0, 0);
            let mut idle_gain: BTreeMap<String, f64> = BTreeMap::new();
            let mut level = None;
            for b in in_sys.iter().filter(|b| has_furnace(b)) {
                let fm = bonus_of(b, false, Some("orbital_arc_furnace"));
                let all = bonus_of(b, false, None);
                let here = worked(b);
                if here {
                    working += 1
                } else {
                    idle += 1
                }
                for d in &b.deposits {
                    let Some(def) = w.deposits.get(d) else {
                        continue;
                    };
                    if !is_station_deposit(def) || is_research(def) {
                        continue;
                    }
                    let a = amounts(def, fmode.as_deref());
                    let furnace = d.starts_with("d_arc_furnace");
                    if furnace {
                        level = level.or(level_in(d, "d_arc_furnace_"));
                    }
                    for (k, v) in &a {
                        let full = v * (1.0 + station_bonus(k) + all);
                        match (here, furnace) {
                            // its own deposit, with every bonus that applies there
                            (true, true) => *deposit_output.entry(k.clone()).or_insert(0.0) += full,
                            // the body's other deposits: only the furnace's share of the bonus
                            (true, false) => {
                                *deposit_output.entry(k.clone()).or_insert(0.0) += v * fm
                            }
                            // no mining station yet: what building one would add
                            (false, _) => *idle_gain.entry(k.clone()).or_insert(0.0) += full,
                        }
                    }
                }
            }
            // the next stage: every furnace deposit one level up, and the bonus one step higher
            if let Some(l) = level {
                let (fc, fnx) = (
                    mod_value(&format!("orbital_arc_furnace_{l}_mod"), GATHER),
                    mod_value(&format!("orbital_arc_furnace_{}_mod", l + 1), GATHER),
                );
                let next_stage = format!("orbital_arc_furnace_{}", l + 1);
                if let (Some(cd), Some(nd)) = (
                    w.deposits.get(&format!("d_arc_furnace_{l}")),
                    w.deposits.get(&format!("d_arc_furnace_{}", l + 1)),
                ) {
                    let gain_for = |md: Option<&str>| -> BTreeMap<String, f64> {
                        let mut g = BTreeMap::new();
                        for b in in_sys.iter().filter(|b| has_furnace(b) && worked(b)) {
                            let all = bonus_of(b, false, None);
                            for d in &b.deposits {
                                let Some(def) = w.deposits.get(d) else {
                                    continue;
                                };
                                if !is_station_deposit(def) || is_research(def) {
                                    continue;
                                }
                                if d.starts_with("d_arc_furnace") {
                                    for (k, v) in amounts(nd, md) {
                                        *g.entry(k.clone()).or_insert(0.0) +=
                                            v * (1.0 + station_bonus(&k) + all - fc + fnx);
                                    }
                                    for (k, v) in amounts(cd, fmode.as_deref()) {
                                        *g.entry(k.clone()).or_insert(0.0) -=
                                            v * (1.0 + station_bonus(&k) + all);
                                    }
                                } else {
                                    add_into(&mut g, &amounts(def, fmode.as_deref()), fnx - fc);
                                }
                            }
                        }
                        g
                    };
                    let md = if nd.produces_when.is_empty() {
                        None
                    } else if fmode
                        .as_deref()
                        .is_some_and(|f| nd.produces_when.iter().any(|(t, _)| t.ends_with(f)))
                    {
                        fmode.clone()
                    } else {
                        best_mode(nd, &next_stage, &gain_for)
                    };
                    next_gain = gain_for(md.as_deref());
                    next_mode = md.map(|x| format!("overclock_arc_furnace_{}_{x}", l + 1));
                }
            }
            if working + idle > 0 {
                f_bodies = Some(working + idle);
                f_stations = Some(working);
                idle_out = idle_gain.clone();
                let bonus_txt = if bonus_known {
                    format!(" Includes your empire's +{}% mining station bonus, worked out from the save's own mining income.", num_text((station_bonus("minerals") * 100.0).round()))
                } else {
                    String::new()
                };
                let idle_txt = if idle > 0 {
                    format!(" {idle} more bodies there have a furnace deposit but no mining station: stations on them would add {} a month.", amounts_text(game, &idle_gain))
                } else {
                    String::new()
                };
                let fm = in_sys
                    .iter()
                    .find(|b| has_furnace(b))
                    .map(|b| bonus_of(b, false, Some("orbital_arc_furnace")))
                    .unwrap_or(0.0);
                deposit_note = Some(format!(
                    "Gives every body in its system that is not a star, a habitable world or a research site a furnace deposit, and +{}% output for the mining station there. {working} of them have a station.{idle_txt}{bonus_txt}",
                    num_text(fm * 100.0)
                ));
            }
        }
        let upgrade = state.and_then(|s| {
            s.upgrade_to.as_ref().map(|to| Upgrade {
                to: n.key(to),
                progress: s.upgrade_progress,
                days: defs.get(to).and_then(|d| d.build_time),
                halted: s.upgrade_halted.unwrap_or(false),
            })
        });
        let next = if upgrade.is_none() && stage > 0 && stage < chain.len() {
            let to = &chain[stage];
            defs.get(to).map(|d| NextStage {
                to: n.key(to),
                cost: d.cost.clone(),
                days: d.build_time,
            })
        } else {
            None
        };
        // ---- every stage of it, here
        let ladder: Vec<StageRow> = match (fam.as_str(), host) {
            ("dyson_swarm", Some(h)) => {
                build_ladder(&fam, &chain, &|key: &str| (swarm_stage(key, h), None))
            }
            ("orbital_arc_furnace", _) => {
                let sys = m.system.as_ref().map(|s| s.id.0).unwrap_or(0);
                let bodies: Vec<&Body> = snap
                    .territory
                    .iter()
                    .filter(|b| {
                        sys_id(b) == sys
                            && b.deposits.iter().any(|d| d.starts_with("d_arc_furnace"))
                    })
                    .collect();
                let want = mode.as_deref().and_then(mode_suffix);
                build_ladder(
                    &fam,
                    &chain,
                    &|key: &str| match level_in(key, "orbital_arc_furnace_") {
                        Some(l) => {
                            let md = furnace_mode_for(l, want.as_deref(), &bodies, false, None);
                            (furnace_stage(l, md.as_deref(), &bodies, false, None).0, md)
                        }
                        None => (BTreeMap::new(), None),
                    },
                )
            }
            _ => build_ladder(&fam, &chain, &|_: &str| (BTreeMap::new(), None)),
        };
        // ---- what it is worth
        let mut out_map = deposit_output.clone();
        add_into(&mut out_map, &def.produces, 1.0);
        let (ov, untradable) = market(&prices, &out_map);
        let upkeep_now = scaled(stage_upkeep(&m.kind, mode.as_deref()));
        let (uv, _) = market(&prices, &upkeep_now);
        let mut reasons = Vec::new();
        let mut shares_out: Vec<(String, f64)> = Vec::new();
        let has_out = out_map.values().any(|v| *v > 0.0);
        let upkeep_txt = if upkeep_now.is_empty() {
            "no upkeep".to_string()
        } else {
            format!("{} upkeep", amounts_text(game, &upkeep_now))
        };
        let (verdict, cls, multiple) = if has_out {
            reasons.push(format!(
                "Gives {} a month for {}.",
                amounts_text(game, &out_map),
                upkeep_txt
            ));
            let shares: Vec<String> = out_map
                .iter()
                .filter(|(_, v)| **v > 0.0)
                .filter_map(|(k, v)| pct_of(*v, income.get(k).copied()).map(|p| (k, p)))
                .filter(|(_, p)| *p >= 0.5)
                .map(|(k, p)| {
                    format!(
                        "{}% of your {} income",
                        num_text(p.round()),
                        game.loc.display(k)
                    )
                })
                .collect();
            if !shares.is_empty() {
                reasons.push(format!("That is {}.", shares.join(" and ")));
            }
            shares_out = out_map
                .iter()
                .filter(|(_, v)| **v > 0.0)
                .filter_map(|(k, v)| pct_of(*v, income.get(k).copied()).map(|p| (k.clone(), p)))
                .filter(|(_, p)| *p >= 0.5)
                .collect();
            // research, unity...: no market price, judged by its share of your income
            let by_share = || {
                let best = untradable
                    .iter()
                    .filter_map(|k| pct_of(out_map[k], income.get(k).copied()))
                    .fold(0.0_f64, f64::max);
                if best >= 5.0 {
                    ("Good value", "good")
                } else if best >= 1.0 {
                    ("Pays its way", "ok")
                } else {
                    ("Low value", "waste")
                }
            };
            if ov > 0.0 {
                let mult = if uv > 0.0 { Some(ov / uv) } else { None };
                match mult {
                    Some(x) => reasons.push(format!(
                        "At today's market prices its output is worth {} trade a month against {} for its upkeep: {}× what it costs to run.",
                        num_text(ov.round()),
                        num_text(uv.round()),
                        num_text((x * 10.0).round() / 10.0)
                    )),
                    None => reasons.push(format!("Its output is worth {} trade a month at today's market prices, and it costs nothing to run.", num_text(ov.round()))),
                }
                let (v, c) = match mult {
                    None => ("Best value", "best"),
                    Some(x) if x >= 8.0 => ("Best value", "best"),
                    Some(x) if x >= 3.0 => ("Good value", "good"),
                    Some(x) if x >= 1.0 => ("Pays its way", "ok"),
                    // the market part alone doesn't cover the upkeep, but it isn't all it makes
                    _ if !untradable.is_empty() => by_share(),
                    _ => ("Costs more than it gives", "waste"),
                };
                if fam == "dyson_swarm" && mult.is_some_and(|x| x < 3.0) {
                    reasons.push("Its star's deposit is small, and the swarm multiplies only that deposit; a star with a bigger deposit would give far more.".into());
                }
                (v.to_string(), c.to_string(), mult)
            } else {
                let (v, c) = by_share();
                (v.to_string(), c.to_string(), None)
            }
        } else if matches!(fam.as_str(), "gateway" | "hyper_relay") || !effects.is_empty() {
            reasons.push(format!(
                "Makes no resources; it is there for what it does ({}).",
                if effects.is_empty() {
                    "fleet movement".to_string()
                } else {
                    effects
                        .iter()
                        .take(3)
                        .map(|e| e.name.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            ));
            if uv > 0.0 {
                reasons.push(format!(
                    "It costs {} a month to keep.",
                    amounts_text(game, &upkeep_now)
                ));
            }
            ("Utility".to_string(), "utility".to_string(), None)
        } else if stage < chain.len() {
            reasons.push(format!("Stage {stage} of {}: it gives nothing until it is built further, and costs {} a month meanwhile.", chain.len(), amounts_text(game, &upkeep_now)));
            ("Not finished".to_string(), "unfinished".to_string(), None)
        } else {
            reasons.push("No output found for it in the game files.".into());
            ("No output".to_string(), "waste".to_string(), None)
        };
        if state.and_then(|s| s.upgrade_halted).unwrap_or(false) {
            reasons.push("Its upgrade is halted.".into());
        }
        next_gain.retain(|_, v| v.abs() >= 0.01);
        let next_cost = if upgrade.is_none() && stage > 0 && stage < chain.len() {
            defs.get(&chain[stage]).map(|d| d.cost.clone())
        } else {
            None
        };
        let next_upkeep_rise: BTreeMap<String, f64> = if next_cost.is_some() {
            let mut up = scaled(stage_upkeep(&chain[stage], next_mode.as_deref()));
            add_into(&mut up, &upkeep_now, -1.0);
            up.retain(|_, v| v.abs() >= 0.01);
            up
        } else {
            BTreeMap::new()
        };
        let next_payback_months = match &next_cost {
            Some(c) if !next_gain.is_empty() => {
                let gv = market(&prices, &next_gain).0 - market(&prices, &next_upkeep_rise).0;
                let (cv, _) = market(&prices, c);
                (gv > 0.0 && cv > 0.0).then(|| cv / gv)
            }
            _ => None,
        };
        if let Some(c) = &next_cost {
            if !next_gain.is_empty() {
                let in_mode = next_mode
                    .as_ref()
                    .map(|m| {
                        format!(
                            " in the {} process",
                            n.key(m).name.trim_start_matches("Process: ").trim()
                        )
                    })
                    .unwrap_or_default();
                let up_txt = if next_upkeep_rise.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", with {} more upkeep",
                        amounts_text(game, &next_upkeep_rise)
                    )
                };
                reasons.push(match next_payback_months {
                    Some(pb) => format!(
                        "The next stage adds {} a month{in_mode}{up_txt}, for {}: it pays for itself in {}.",
                        amounts_text(game, &next_gain),
                        amounts_text(game, c),
                        months_text(pb)
                    ),
                    None => format!("The next stage adds {} a month{in_mode}{up_txt}, for {}: it never pays back its cost.", amounts_text(game, &next_gain), amounts_text(game, c)),
                });
            }
        }
        let why = match cls.as_str() {
            "best" | "good" | "ok" => match multiple {
                Some(x) => format!(
                    "Its output is worth {}× what it costs to run.",
                    num_text((x * 10.0).round() / 10.0)
                ),
                None => "It makes resources and costs nothing to run.".to_string(),
            },
            "waste" if has_out => "Its output is worth less than its upkeep.".to_string(),
            "utility" => "It makes no resources; you keep it for what it does.".to_string(),
            "unfinished" => "It makes nothing until its next stage is built.".to_string(),
            _ => "No output found for it in the game files.".to_string(),
        };
        let value = MegaValue {
            why,
            verdict,
            cls,
            output_value: ov,
            upkeep_value: uv,
            multiple,
            reasons,
            next_gain,
            next_payback_months,
            rank: 0,
        };
        owned.push(OwnedMega {
            value,
            id: m.id.0,
            kind: n.key(&m.kind),
            family_name: chain
                .last()
                .map(|k| n.key(k).name)
                .unwrap_or_else(|| n.key(&m.kind).name),
            family: fam,
            stage,
            stages: chain.len(),
            system: m.system.as_ref().map(|s| n.template(&s.name)),
            location: m.planet_name.as_ref().map(|t| game.loc.name(t)),
            upkeep: upkeep_now.clone(),
            produces: def.produces.clone(),
            effects,
            deposit_output,
            deposit_note,
            upgrade,
            next,
            mode: mode.map(|m| n.key(&m).name),
            ladder,
            bodies: f_bodies,
            stations: f_stations,
            idle_gain: idle_out,
            shares: shares_out,
        });
    }

    // catalog
    let techs: BTreeSet<&str> = snap
        .research
        .researched
        .iter()
        .map(|t| t.tech.as_str())
        .collect();
    let facts = empire_facts(snap);
    let ev = Evaluator::new(&game.triggers, &facts, Some(&game.loc));
    let perks_taken: BTreeSet<&str> = snap
        .traditions
        .ascension_perks
        .iter()
        .map(String::as_str)
        .collect();
    // every body in the galaxy, grouped by system: yours first, then everyone else's
    let sys_of = |b: &Body| b.system.as_ref().map(|s| s.id.0).unwrap_or(0);
    let all_bodies: Vec<&Body> = snap
        .territory
        .iter()
        .chain(snap.galaxy_bodies.iter())
        .collect();
    let mut by_sys: BTreeMap<u64, Vec<&Body>> = BTreeMap::new();
    for b in &all_bodies {
        by_sys.entry(sys_of(b)).or_default().push(b);
    }
    let in_sys = |sys: u64| -> &[&Body] { by_sys.get(&sys).map(|v| v.as_slice()).unwrap_or(&[]) };
    let my_systems: BTreeSet<u64> = snap.territory.iter().map(sys_of).collect();
    // neighbours: empires whose borders touch yours (`relation.borders`)
    let neighbours: BTreeSet<u64> = snap
        .diplomacy
        .empires
        .iter()
        .filter(|e| e.player_view.as_ref().is_some_and(|v| v.borders))
        .map(|e| e.header.country.0)
        .collect();
    let owner_name: BTreeMap<u64, String> = snap
        .diplomacy
        .empires
        .iter()
        .map(|e| (e.header.country.0, n.template(&e.header.name)))
        .collect();
    // 0 yours, 1 a neighbour's, 2 the rest of the galaxy
    let zone_of = |b: &Body| -> usize {
        if my_systems.contains(&sys_of(b)) || b.system_owner == Some(me) {
            0
        } else if b.system_owner.is_some_and(|o| neighbours.contains(&o)) {
            1
        } else {
            2
        }
    };
    let class_is = |b: &Body, c: &str| b.class.as_deref() == Some(c);
    let is_star = |b: &Body| {
        b.class
            .as_deref()
            .is_some_and(|c| w.planet_classes.get(c).is_some_and(|d| d.star))
    };
    let has_mega = |b: &Body| {
        b.megastructure
            || !b.mega_kinds.is_empty()
            || b.flags
                .iter()
                .any(|f| f == "megastructure" || f == "has_megastructure")
    };
    let stars_in = |sys: u64| in_sys(sys).iter().filter(|b| is_star(b)).count();
    let fam_in = |sys: u64, fam: &str| {
        in_sys(sys)
            .iter()
            .any(|b| b.mega_kinds.iter().any(|k| family_of(k) == fam))
            || snap.megastructures.iter().any(|m| {
                m.system.as_ref().map(|s| s.id.0) == Some(sys) && family_of(&m.kind) == fam
            })
    };
    // `has_no_non_gate_megastructure`: gateways and relays do not count
    let sys_mega = |sys: u64| {
        in_sys(sys).iter().any(|b| {
            b.mega_kinds.iter().any(|k| {
                !k.starts_with("gateway")
                    && !k.starts_with("lgate")
                    && !k.starts_with("hyper_relay")
            }) || (b.megastructure && b.mega_kinds.is_empty())
        })
    };
    // `colonizable_planet`: a planet class people can live on
    let sys_colonizable = |sys: u64| {
        in_sys(sys).iter().any(|b| {
            b.class
                .as_deref()
                .is_some_and(|c| w.planet_classes.get(c).is_some_and(|d| d.colonizable))
        })
    };
    // 18_dyson_swarm.txt: a single, stable star that is not a black hole, neutron star, pulsar or
    // protostar, with a mining or research deposit and no megastructure on it
    let swarm_site = |b: &Body| {
        is_star(b)
            && ![
                "pc_black_hole",
                "pc_neutron_star",
                "pc_pulsar",
                "pc_protostar",
            ]
            .iter()
            .any(|c| class_is(b, c))
            && !b.flags.iter().any(|f| f == "red_giant_unstable")
            && !has_mega(b)
            && stars_in(sys_of(b)) == 1
            && b.deposits
                .iter()
                .filter_map(|d| w.deposits.get(d))
                .any(is_station_deposit)
    };
    // 17_orbital_arc_furnace.txt: a molten world with no megastructure, in a system without
    // an Arc Furnace or a Dyson Sphere
    let furnace_site = |b: &Body| {
        class_is(b, "pc_molten")
            && !has_mega(b)
            && !fam_in(sys_of(b), "orbital_arc_furnace")
            && !fam_in(sys_of(b), "dyson_sphere")
    };
    // machine_age_events_2.txt (cybernetics.1000): bodies that get a furnace deposit and bonus
    let furnace_body = |b: &Body| {
        !is_star(b)
            && !class_is(b, "pc_astral_scar")
            && !b
                .class
                .as_deref()
                .is_some_and(|c| w.planet_classes.get(c).is_some_and(|d| d.colonizable))
            && !b
                .deposits
                .iter()
                .filter_map(|d| w.deposits.get(d))
                .any(is_research)
    };
    // the placement rules of the other megastructures that need a particular place
    let site_ok = |rule: &str, b: &Body| -> bool {
        let sys = sys_of(b);
        match rule {
            "star_deposit" => swarm_site(b),
            "molten" => furnace_site(b),
            // 06_matter_decompressor.txt: a black hole, in a system with no habitable planet
            "black_hole" => {
                is_star(b)
                    && class_is(b, "pc_black_hole")
                    && !sys_colonizable(sys)
                    && !sys_mega(sys)
            }
            // 13_quantum_catapult.txt, 31_dyson_gun.txt: a neutron star or pulsar
            "neutron" => {
                is_star(b)
                    && (class_is(b, "pc_neutron_star") || class_is(b, "pc_pulsar"))
                    && !sys_mega(sys)
            }
            // 00_ring_world.txt: a star (not a protostar) in a system with no habitable planet and
            // something else to build it from
            "ring" => {
                is_star(b)
                    && !class_is(b, "pc_protostar")
                    && !sys_colonizable(sys)
                    && in_sys(sys).iter().any(|x| !is_star(x))
                    && !sys_mega(sys)
            }
            // 01_dyson_sphere.txt: a star that is not a protostar
            "star_no_colony" => is_star(b) && !class_is(b, "pc_protostar") && !sys_mega(sys),
            _ => false,
        }
    };
    // build caps: dyson_swarm_limit / arc_furnace_limit = the *_limit_add modifiers of your techs
    // and civics; the build check is `counter <= limit` on the save's own counter
    let cap_of = |modifier: &str| -> f64 {
        let t: f64 = snap
            .research
            .researched
            .iter()
            .filter_map(|r| game.techs.get(&r.tech))
            .flat_map(|t| t.modifiers.iter())
            .filter(|(k, _)| k == modifier)
            .map(|(_, v)| v)
            .sum();
        let c: f64 = civics
            .iter()
            .filter_map(|c| w.civic_limits.get(c.as_str()))
            .flatten()
            .filter(|(k, _)| k == modifier)
            .map(|(_, v)| v)
            .sum();
        t + c
    };
    let body_label = |b: &Body| b.name.as_ref().map(|t| game.loc.name(t));
    let sys_label = |b: &Body| {
        b.system
            .as_ref()
            .map(|s| n.template(&s.name))
            .unwrap_or_default()
    };
    let alloy_income = e.net.get("alloys").copied().filter(|v| *v > 0.0);
    let mut catalog = Vec::new();
    let mut site_ladders: BTreeMap<(String, u64), Vec<StageRow>> = BTreeMap::new();
    for (fam, explicit, rule) in FAMILIES {
        let chain = stages_of(game, fam, explicit);
        if chain.is_empty() {
            continue;
        }
        let first = &defs[&chain[0]];
        // the game's own `potential`: some are not in this game at all (a DLC replaced them), some
        // need an ascension perk first
        let gate = first.potential.as_ref().map(|p| ev.eval(p));
        if gate
            .as_ref()
            .is_some_and(|o| o.value == Tri::No && o.reasons.iter().any(|r| r.contains("DLC")))
        {
            continue;
        }
        let mut perks: Vec<String> = Vec::new();
        if let (Some(o), Some(p)) = (&gate, &first.potential) {
            if o.value == Tri::No {
                perks_in(p, &game.triggers, &mut perks, 0);
            }
        }
        let mut cost = BTreeMap::new();
        let mut days = 0.0;
        for (i, k) in chain.iter().enumerate() {
            let d = &defs[k];
            // a ring world builds four segments in its last stage
            let times = if *fam == "ring_world" && i == chain.len() - 1 {
                4.0
            } else {
                1.0
            };
            add_into(&mut cost, &d.cost, times);
            days += d.build_time.unwrap_or(0.0);
        }
        let last = &defs[chain.last().unwrap()];
        let mut techs_req: Vec<Requirement> = first
            .prerequisites
            .iter()
            .map(|t| Requirement {
                kind: "Tech".into(),
                name: game.loc.display(t),
                met: Some(techs.contains(t.as_str())),
            })
            .collect();
        // techs the normal draw never offers come only from an ascension perk (Galactic Wonders)
        for t in first
            .prerequisites
            .iter()
            .filter(|t| !techs.contains(t.as_str()))
        {
            if let Some(ps) = w.perk_techs.get(t) {
                if !ps.iter().any(|p| perks_taken.contains(p.as_str())) {
                    perks.extend(ps.iter().cloned());
                }
            }
        }
        // unlocks written in `potential` (Habitats, Gateways, Hyper Relays): any one of each group
        for group in &first.potential_any {
            let has = |(kind, key): &(String, String)| match kind.as_str() {
                "tech" => Some(techs.contains(key.as_str())),
                "civic" | "origin" => Some(civics.iter().any(|c| c.as_str() == key)),
                _ => None,
            };
            let met = group.iter().any(|g| has(g) == Some(true));
            let tech = group.iter().find(|(k, _)| k == "tech");
            let others: Vec<String> = group
                .iter()
                .filter(|(k, _)| k == "civic" || k == "origin")
                .map(|(_, c)| game.loc.display(c))
                .collect();
            let Some((_, t)) = tech else { continue };
            if techs_req.iter().any(|r| r.name == game.loc.display(t)) {
                continue;
            }
            techs_req.push(Requirement {
                kind: "Tech".into(),
                name: if others.is_empty() {
                    game.loc.display(t)
                } else {
                    format!(
                        "{} (or the {} civic)",
                        game.loc.display(t),
                        others.join(" or ")
                    )
                },
                met: Some(met),
            });
        }
        let mut perk_names: Vec<String> = Vec::new();
        for p in perks.iter().filter(|p| !perks_taken.contains(p.as_str())) {
            let name = game.loc.display(p);
            if !perk_names.contains(&name) {
                perk_names.push(name);
            }
        }
        for (i, p) in perk_names.iter().enumerate() {
            techs_req.insert(
                i,
                Requirement {
                    kind: "Ascension perk".into(),
                    name: format!("{p} (ascension perk)"),
                    met: Some(false),
                },
            );
        }
        if gate.as_ref().is_some_and(|o| o.value == Tri::No)
            && perk_names.is_empty()
            && !techs_req.iter().any(|r| r.met == Some(false))
        {
            let why = gate
                .as_ref()
                .and_then(|o| o.reasons.first().cloned())
                .unwrap_or_else(|| "a condition your empire does not meet".into());
            techs_req.insert(
                0,
                Requirement {
                    kind: "Condition".into(),
                    name: why,
                    met: Some(false),
                },
            );
        }
        let owned_n = owned.iter().filter(|o| o.family == *fam).count();
        // ---- where it could go: your systems, your neighbours' and the rest of the galaxy
        let site_valued = matches!(*fam, "dyson_swarm" | "orbital_arc_furnace");
        let ladder_at = |h: &Body| -> (Vec<StageRow>, Option<usize>, Option<usize>) {
            match *fam {
                "dyson_swarm" => (
                    build_ladder(fam, &chain, &|key: &str| (swarm_stage(key, h), None)),
                    None,
                    None,
                ),
                "orbital_arc_furnace" => {
                    let bodies: Vec<&Body> = in_sys(sys_of(h))
                        .iter()
                        .copied()
                        .filter(|b| furnace_body(b))
                        .collect();
                    let (_, nb, ns) = furnace_stage(1, None, &bodies, true, Some(h.id.0));
                    let lad = build_ladder(fam, &chain, &|key: &str| match level_in(
                        key,
                        "orbital_arc_furnace_",
                    ) {
                        Some(l) => {
                            let md = furnace_mode_for(l, None, &bodies, true, Some(h.id.0));
                            (
                                furnace_stage(l, md.as_deref(), &bodies, true, Some(h.id.0)).0,
                                md,
                            )
                        }
                        None => (BTreeMap::new(), None),
                    });
                    (lad, Some(nb), Some(ns))
                }
                _ => (Vec::new(), None, None),
            }
        };
        let (cost_value, _) = market(&prices, &cost);
        let (places, known_places): (Option<Places>, Option<Places>) = if *rule == "any" {
            (None, None)
        } else {
            let mut zones: [Vec<MegaSite>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            let mut known: [Vec<MegaSite>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            // one place per system: the body there that gives the most
            let mut best_in: BTreeMap<u64, BestSite> = BTreeMap::new();
            for b in all_bodies.iter().copied().filter(|b| site_ok(rule, b)) {
                let (ladder, nb, ns) = ladder_at(b);
                let v = ladder.last().map(|r| r.net_value).unwrap_or(0.0);
                if best_in.get(&sys_of(b)).is_none_or(|x| v > x.0) {
                    best_in.insert(sys_of(b), (v, b, ladder, nb, ns));
                }
            }
            for (_, (_, b, ladder, nb, ns)) in best_in {
                let full = ladder.last().map(|r| r.net_value);
                if site_valued
                    && !ladder
                        .last()
                        .is_some_and(|r| r.makes.values().any(|v| *v > 0.0))
                {
                    continue;
                }
                let z = zone_of(b);
                let site = MegaSite {
                    system: sys_label(b),
                    body: body_label(b),
                    owner: if z == 0 {
                        None
                    } else {
                        b.system_owner.and_then(|o| owner_name.get(&o).cloned())
                    },
                    bodies: nb,
                    stations: if z == 0 { ns } else { None },
                    payback_months: full
                        .filter(|v| *v > 0.0 && cost_value > 0.0)
                        .map(|v| cost_value / v),
                    full_value: full,
                    ladder,
                };
                let seen = snap.surveyed_systems.as_ref();
                if z == 0 || seen.is_none_or(|s| s.contains(&sys_of(b))) {
                    known[z].push(site.clone());
                }
                zones[z].push(site);
            }
            let finish = |mut v: Vec<MegaSite>, keep: usize| -> SiteZone {
                if site_valued {
                    v.sort_by(|a, b| {
                        b.full_value
                            .unwrap_or(0.0)
                            .total_cmp(&a.full_value.unwrap_or(0.0))
                    });
                } else {
                    v.sort_by(|a, b| a.owner.cmp(&b.owner).then(a.system.cmp(&b.system)));
                }
                let total = v.len();
                v.truncate(keep);
                SiteZone { total, sites: v }
            };
            let all = |[y, nz, g]: [Vec<MegaSite>; 3]| {
                Some(Places {
                    yours: finish(y, 12),
                    neighbours: finish(nz, 8),
                    galaxy: finish(g, 8),
                })
            };
            (all(zones), all(known))
        };
        if site_valued {
            for b in all_bodies
                .iter()
                .copied()
                .filter(|b| b.mega_kinds.iter().any(|k| family_of(k) == *fam))
            {
                site_ladders.insert((fam.to_string(), sys_of(b)), ladder_at(b).0);
            }
        }
        let sites = places.as_ref().map(|p| p.yours.total);
        let site_rule = match *rule {
            "star_deposit" => "A single star with a mining or research deposit, not a black hole, neutron star, pulsar or unstable star, with no megastructure on it",
            "molten" => "A molten world without a megastructure, in a system with no Arc Furnace or Dyson Sphere",
            "star_no_colony" => "A star (not a protostar) in a system with no other megastructure",
            "black_hole" => "A black hole in a system with no habitable planet and no other megastructure",
            "neutron" => "A neutron star or pulsar in a system with no other megastructure",
            "ring" => "A star in a system with no habitable planet, at least one other body and no other megastructure",
            _ => "Any of your systems without another megastructure",
        };
        let alloy_months = cost.get("alloys").and_then(|a| alloy_income.map(|i| a / i));
        let effects: Vec<Effect> = last
            .effects
            .iter()
            .map(|(_, k, v)| effect_of(game, k, *v))
            .collect();
        let (verdict, mut reasons) = judge(
            fam,
            &cost,
            days,
            last,
            &income,
            alloy_months,
            sites,
            owned_n,
            &techs_req,
            year,
            snap,
            game,
        );
        // ---- every stage at your best site (anywhere, when the place does not matter), and how fast it pays back
        let best_yours = places
            .as_ref()
            .and_then(|p| p.yours.sites.first())
            .filter(|_| site_valued);
        let ladder: Vec<StageRow> = match best_yours {
            Some(sb) => sb.ladder.clone(),
            None if site_valued => Vec::new(),
            None => build_ladder(fam, &chain, &|_: &str| (BTreeMap::new(), None)),
        };
        let top = ladder.last();
        let potential: BTreeMap<String, f64> = top
            .map(|r| r.makes.clone())
            .unwrap_or_else(|| last.produces.clone());
        let potential_upkeep: BTreeMap<String, f64> = top
            .map(|r| r.upkeep.clone())
            .unwrap_or_else(|| last.upkeep.clone());
        let potential_note = best_yours.map(|sb| {
            let process = top.and_then(|r| r.process.as_ref()).map(|p| format!(" in the {p} process")).unwrap_or_default();
            let bodies = match (sb.bodies, sb.stations) {
                (Some(nb), Some(ns)) => format!(": {nb} bodies there get a furnace deposit, {ns} of them have a mining station now"),
                _ => String::new(),
            };
            format!("At your best site, {} in {}, fully built{process}{bodies}.", sb.body.clone().unwrap_or_default(), sb.system)
        });
        if site_valued {
            if let Some(r) = reasons.iter_mut().find(|r| r.starts_with("Upkeep ")) {
                *r = format!("Upkeep {} a month.", amounts_text(game, &potential_upkeep));
            }
        }
        let (pot_value, unpriced_out) = market(&prices, &potential);
        let (up_value, _) = market(&prices, &potential_upkeep);
        let payback_months = (pot_value - up_value > 0.0 && cost_value > 0.0)
            .then(|| cost_value / (pot_value - up_value));
        let verdict = match payback_months {
            Some(m) if m <= 120.0 => "Best value".to_string(),
            Some(m) if m <= 300.0 => "Good value".to_string(),
            Some(_) => "Slow payback".to_string(),
            // it makes something, but at today's prices less than its upkeep: it never pays back,
            // whatever its family is usually good for (unless it also makes something the market
            // doesn't price, such as research)
            None if pot_value > 0.0 && cost_value > 0.0 && unpriced_out.is_empty() => {
                "Costs more than it gives".to_string()
            }
            None => verdict,
        };
        if let Some(m) = payback_months {
            let (_, unpriced) = market(&prices, &cost);
            let extra = if unpriced.is_empty() {
                String::new()
            } else {
                let only: BTreeMap<String, f64> = cost
                    .iter()
                    .filter(|(k, _)| unpriced.contains(k))
                    .map(|(k, v)| (k.clone(), *v))
                    .collect();
                format!(
                    " (plus {}, which has no market price)",
                    amounts_text(game, &only)
                )
            };
            reasons.insert(
                0,
                format!(
                    "At today's market prices it costs {} trade in all{extra} and makes {} a month after upkeep: it pays for itself in {} once finished.",
                    num_text(cost_value.round()),
                    num_text((pot_value - up_value).round()),
                    months_text(m)
                ),
            );
        }
        // the game's own build cap
        let cap = match *fam {
            "dyson_swarm" => Some(("dyson_swarm_limit_add", "dyson_swarm_counter")),
            "orbital_arc_furnace" => Some(("arc_furnace_limit_add", "arc_furnace_counter")),
            _ => None,
        }
        .map(|(md, var)| {
            (
                cap_of(md),
                snap.country_variables
                    .get(var)
                    .copied()
                    .unwrap_or(owned_n as f64),
            )
        });
        if let Some((limit, count)) = cap {
            reasons.push(format!(
                "Your cap is {} (from your techs{}); the game counts {} as built by you{}.",
                num_text(limit),
                if civics.iter().any(|c| w.civic_limits.contains_key(c.as_str())) { " and civics" } else { "" },
                num_text(count),
                if count == limit { ", and its build check (count no higher than the cap) still lets you start one more" } else { "" }
            ));
        }
        let missing: Vec<String> = techs_req
            .iter()
            .filter(|t| t.met == Some(false))
            .map(|t| {
                if t.kind == "Tech" && !t.name.contains('(') {
                    format!("{} (tech)", t.name)
                } else {
                    t.name.clone()
                }
            })
            .collect();
        let blocker = if !missing.is_empty() {
            Some(format!("Needs {}", missing.join(", ")))
        } else if cap.is_some_and(|(limit, count)| count > limit) {
            Some(format!(
                "At your cap of {}",
                num_text(cap.map(|c| c.0).unwrap_or(0.0))
            ))
        } else if sites == Some(0) {
            Some("No site in your systems".into())
        } else {
            None
        };
        catalog.push(MegaFamily {
            key: fam.to_string(),
            icon_key: chain.last().unwrap().clone(),
            gives: gives_text(fam, game),
            name: family_name(fam, &game.loc.display(chain.last().unwrap())),
            stages: chain.len(),
            cost,
            days,
            upkeep: last.upkeep.clone(),
            produces: last.produces.clone(),
            effects,
            techs: techs_req,
            owned: owned_n,
            sites,
            site_rule: site_rule.into(),
            alloy_months,
            verdict,
            blocker,
            reasons,
            potential,
            potential_note,
            cost_value,
            payback_months,
            rank: None,
            why: plain_why(fam, payback_months, snap, game),
            ladder,
            places,
            known_places,
            cap: cap.map(|(l, c)| [l, c]),
        });
    }
    // bang for buck: what you can build now, fastest payback first, then by verdict
    let vrank = |v: &str| match v {
        "Best value" => 0,
        "Good value" => 1,
        "Strong" => 2,
        "Strong for war" => 3,
        "Strong, slow" => 4,
        "Slow payback" => 5,
        "Situational" => 6,
        "Mobility only" => 7,
        "Niche" => 8,
        "Costs more than it gives" => 10,
        _ => 9,
    };
    catalog.sort_by(|a, b| {
        a.blocker
            .is_some()
            .cmp(&b.blocker.is_some())
            .then(a.payback_months.is_none().cmp(&b.payback_months.is_none()))
            .then(
                a.payback_months
                    .unwrap_or(0.0)
                    .total_cmp(&b.payback_months.unwrap_or(0.0)),
            )
            .then(vrank(&a.verdict).cmp(&vrank(&b.verdict)))
    });
    let mut r = 0;
    for c in catalog.iter_mut().filter(|c| c.blocker.is_none()) {
        r += 1;
        c.rank = Some(r);
    }
    // yours: best value first (output worth per upkeep), utility and unfinished last
    let crank = |c: &str| match c {
        "best" => 0,
        "good" => 1,
        "ok" => 2,
        "waste" => 3,
        "utility" => 4,
        _ => 5,
    };
    owned.sort_by(|a, b| {
        crank(&a.value.cls).cmp(&crank(&b.value.cls)).then(
            (b.value.output_value - b.value.upkeep_value)
                .total_cmp(&(a.value.output_value - a.value.upkeep_value)),
        )
    });
    for (i, o) in owned.iter_mut().enumerate() {
        o.value.rank = i + 1;
    }
    Megastructures {
        owned,
        catalog,
        income,
        recorded_upkeep,
        mining_deposits_income,
        station_bonus: emp_g.clone(),
        year,
        modifiers: [
            "megastructure_build_speed_mult",
            "megastructures_cost_mult",
            "megastructures_unity_cost_mult",
            "megastructures_upkeep_mult",
        ]
        .iter()
        .map(|k| (k.to_string(), em.get(k), mod_sources(k)))
        .filter(|(_, v, _)| *v != 0.0)
        .collect(),
        market: MarketView {
            source: match &snap.market {
                Some(m) if m.galactic_enabled && m.galactic_access => "galactic market",
                Some(_) => "internal market",
                None => "base prices",
            }
            .to_string(),
            prices: [
                "energy",
                "minerals",
                "food",
                "consumer_goods",
                "alloys",
                "volatile_motes",
                "exotic_gases",
                "rare_crystals",
                "sr_living_metal",
                "sr_zro",
                "sr_dark_matter",
            ]
            .iter()
            .filter_map(|k| {
                Some(PriceRow {
                    resource: n.key(k),
                    price: *prices.get(*k)?,
                    base: *game.world.market_value.get(*k)?,
                })
            })
            .collect(),
        },
        site_ladders,
    }
}

/// A type's name without its stage number ("Stellar Cannon 3" → "Stellar Cannon").
fn family_name(fam: &str, last: &str) -> String {
    match fam {
        "ring_world" => return "Ring World".into(),
        "habitat_central_complex" => return "Habitat".into(),
        _ => {}
    }
    let t = last.trim();
    match t.rsplit_once(' ') {
        Some((a, b))
            if b.chars().all(|c| c.is_ascii_digit())
                || matches!(b, "I" | "II" | "III" | "IV" | "V") =>
        {
            a.to_string()
        }
        _ => t.to_string(),
    }
}

/// What a type gives when the definition has no monthly output to show.
fn gives_text(fam: &str, game: &GameData) -> Option<String> {
    let swarm_top = game
        .world
        .static_modifiers
        .get("dyson_swarm_3_mod")
        .and_then(|m| {
            m.iter()
                .find(|(k, _)| k == "station_gatherers_produces_mult")
        })
        .map(|(_, v)| *v);
    Some(match fam {
        "dyson_swarm" => match swarm_top {
            Some(v) => format!("Up to +{}% from a star's deposit", num_text(v * 100.0)),
            None => "Boosts a star's deposit".into(),
        },
        "orbital_arc_furnace" => "A furnace deposit on every body in its system".into(),
        "gateway" => "Instant travel between gateways".into(),
        "hyper_relay" => "Fast travel along relay chains".into(),
        "habitat_central_complex" => "A new colony in orbit".into(),
        "ring_world" => "Four habitable ring segments".into(),
        _ => return None,
    })
}

fn pct_of(v: f64, of: Option<f64>) -> Option<f64> {
    of.filter(|o| *o > 0.0).map(|o| v / o * 100.0)
}

/// Verdict and reasons for one family, from its numbers and your empire.
#[allow(clippy::too_many_arguments)]
fn judge(
    fam: &str,
    cost: &BTreeMap<String, f64>,
    days: f64,
    last: &stellaris_gamedata::defs::MegastructureDef,
    income: &BTreeMap<String, f64>,
    alloy_months: Option<f64>,
    sites: Option<usize>,
    owned: usize,
    techs: &[Requirement],
    year: i64,
    snap: &Snapshot,
    game: &GameData,
) -> (String, Vec<String>) {
    let mut r = Vec::new();
    let years = days / 360.0;
    let alloys = cost.get("alloys").copied().unwrap_or(0.0);
    if alloys > 0.0 {
        r.push(match alloy_months {
            Some(m) => format!(
                "Costs {} alloys in total: {} of your net alloy income.",
                num_text(alloys.round()),
                crate::years_months(m.round() as i64)
            ),
            None => format!("Costs {} alloys in total.", num_text(alloys.round())),
        });
    }
    if days > 0.0 {
        r.push(format!(
            "All stages take {} at base speed; started now it would finish around {}.",
            crate::years_months((days / 30.0).round() as i64),
            year + years.round() as i64
        ));
    }
    for (res, v) in &last.produces {
        let name = game.loc.display(res);
        match pct_of(*v, income.get(res).copied()) {
            Some(p) => r.push(format!(
                "Finished, it makes {} {} a month: +{}% of your {} income.",
                num_text(*v),
                name,
                num_text(p.round()),
                name
            )),
            None => r.push(format!(
                "Finished, it makes {} {} a month.",
                num_text(*v),
                name
            )),
        }
    }
    let upkeep_e = last.upkeep.get("energy").copied().unwrap_or(0.0);
    if upkeep_e > 0.0 {
        r.push(format!("Upkeep {} energy a month.", num_text(upkeep_e)));
    }
    let need_tech = techs
        .iter()
        .filter(|t| t.met == Some(false))
        .map(|t| t.name.clone())
        .collect::<Vec<_>>();
    if !need_tech.is_empty() {
        r.push(format!("Needs the tech {}.", need_tech.join(", ")));
    }
    if sites == Some(0) {
        r.push("No place for it in your systems right now.".into());
    }
    let empire_size = snap.economy.empire_size.unwrap_or(0.0);
    let verdict = match fam {
        "dyson_swarm" => {
            r.push("Cheapest per output: it multiplies the star's own deposit, so a big deposit gives the most.".into());
            if owned > 0 {
                r.push(format!(
                    "You have {owned}; each is limited by your swarm cap from techs."
                ));
            }
            "Best value"
        }
        "orbital_arc_furnace" => {
            r.push("Cheap; every body in the system gets a furnace deposit, so systems with many planets, moons and asteroids give the most.".into());
            "Best value"
        }
        "dyson_sphere" => {
            r.push("Huge energy and no upkeep once running, but very slow to build and the system cannot hold colonies.".into());
            if years > 40.0 {
                "Strong, slow"
            } else {
                "Strong"
            }
        }
        "think_tank" => {
            r.push(
                "Also +15% research speed for every field; the most direct research boost.".into(),
            );
            "Strong"
        }
        "matter_decompressor" => {
            r.push("Needs a black hole in your territory.".into());
            "Strong"
        }
        "strategic_coordination_center" => {
            let used = snap.economy.naval_capacity_used.unwrap_or(0.0);
            r.push(format!("+300 naval capacity, +6 starbase capacity and +15% ship speed when finished (you use {} naval capacity).", num_text(used.round())));
            "Strong for war"
        }
        "interstellar_assembly" => {
            if empire_size > 100.0 {
                let pen = game
                    .world
                    .defines
                    .get("EMPIRE_SIZE_TECH_COST_PENALTY")
                    .copied()
                    .unwrap_or(0.002);
                let base = game
                    .world
                    .defines
                    .get("EMPIRE_SIZE_BASE")
                    .copied()
                    .unwrap_or(100.0);
                let now = 1.0 + pen * (empire_size - base);
                let after = 1.0 + pen * (empire_size * 0.9 - base);
                r.push(format!(
                    "Finished, −10% empire size: your {} would drop to {}, cutting tech and tradition costs by about {}%.",
                    num_text(empire_size.round()),
                    num_text((empire_size * 0.9).round()),
                    num_text(((1.0 - after / now) * 100.0).round())
                ));
            }
            "Situational"
        }
        "mega_shipyard" => {
            r.push("Builds ships much faster; worth it only for a big fleet build-up.".into());
            "Situational"
        }
        "mega_art_installation" => {
            r.push("Mostly unity and amenities for a very large alloy cost.".into());
            "Low value"
        }
        "spy_orb" => {
            r.push("Only intel and a little ship wind-up speed; no resources.".into());
            "Low value"
        }
        "quantum_catapult" | "dyson_gun" => {
            r.push(
                "Needs a neutron star or pulsar; a military tool rather than an economy one."
                    .into(),
            );
            "Niche"
        }
        "ring_world" => {
            r.push("Four new habitable segments, but the most expensive and slow; it removes the system's other planets.".into());
            "Situational"
        }
        "habitat_central_complex" => {
            r.push("A new colony in orbit; worth it when you have few good planets left.".into());
            "Situational"
        }
        "gateway" | "hyper_relay" => {
            r.push("Moves fleets faster; it makes no resources.".into());
            "Mobility only"
        }
        _ => "Situational",
    };
    (verdict.to_string(), r)
}
