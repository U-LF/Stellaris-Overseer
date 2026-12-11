//! Small lookup tables from common/ used to name things in the export.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::script::{definitions, load_dir, ScriptVars};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Defs {
    /// starbase level key → ship_size key (whose localisation is the name).
    pub starbase_level_ship_size: BTreeMap<String, String>,
    /// tradition category → its traditions (adoption bonus, picks, finish bonus).
    pub tradition_categories: BTreeMap<String, TraditionCategory>,
    /// megastructure type → base data from common/megastructures.
    pub megastructures: BTreeMap<String, MegastructureDef>,
}

/// Base values of a megastructure type, as written in the game files
/// (before any modifiers).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MegastructureDef {
    /// `build_time` in days.
    pub build_time: Option<f64>,
    /// Unconditional `resources.upkeep` amounts.
    pub upkeep: BTreeMap<String, f64>,
    /// `use_planet_resource = yes`: output comes from the planet/star it is built on.
    pub use_planet_resource: bool,
    /// `upgrade_from`: the previous stage(s).
    pub upgrade_from: Vec<String>,
    /// Build cost of this stage for an empire without bio-ships: `cost` blocks
    /// with no trigger or with `country_uses_bio_ships = no` (blocks add up).
    #[serde(default)]
    pub cost: BTreeMap<String, f64>,
    /// Monthly `produces` (same rule as cost).
    #[serde(default)]
    pub produces: BTreeMap<String, f64>,
    /// `prerequisites`: techs needed.
    #[serde(default)]
    pub prerequisites: Vec<String>,
    /// Modifiers of the finished stage: (scope, key, value) from
    /// `country_modifier`, `planet_modifier`, `system_modifier`, `station_modifier`.
    #[serde(default)]
    pub effects: Vec<(String, String, f64)>,
    /// `potential = { always = no }`: only scripts create it.
    #[serde(default)]
    pub scripted_only: bool,
    /// Unlocks written in `potential`: each group is met by any one of its
    /// (kind, key) entries; kind is tech, civic, origin or flag.
    #[serde(default)]
    pub potential_any: Vec<Vec<(String, String)>>,
    /// The whole `potential` block, for checking against an empire (DLCs, perks...).
    #[serde(default)]
    pub potential: Option<crate::cond::Cond>,
}

/// True for a `cost`/`produces`/`upkeep` block that applies to an empire
/// without bio-ships: no trigger, or a trigger of `country_uses_bio_ships = no`.
/// Whether a cost/upkeep block applies to an ordinary empire: one without bio
/// ships and without one-off country flags (such as a used Flash Forge).
/// Blocks whose trigger depends on anything else are counted.
fn applies_without_bio(b: &stellaris_core::clausewitz::Block) -> bool {
    match b.block("trigger") {
        None => true,
        Some(t) => {
            let c = crate::cond::Cond::from_block(t);
            crate::world::eval3(&c, &|k, v| match k {
                "country_uses_bio_ships" => Some(v == "no"),
                "has_country_flag" => Some(false),
                _ => None,
            }) != Some(false)
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TraditionCategory {
    pub adoption_bonus: Option<String>,
    pub finish_bonus: Option<String>,
    pub traditions: Vec<String>,
}

impl TraditionCategory {
    /// Every tradition key that belongs to the tree, adoption and finish included.
    pub fn all(&self) -> impl Iterator<Item = &String> {
        self.adoption_bonus
            .iter()
            .chain(self.traditions.iter())
            .chain(self.finish_bonus.iter())
    }
}

impl Defs {
    pub fn load(game: &Path, vars: &ScriptVars, warnings: &mut Vec<String>) -> Self {
        let mut d = Defs::default();
        for (_, doc) in load_dir(&game.join("common").join("megastructures"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let mut upkeep = BTreeMap::new();
                let mut cost = BTreeMap::new();
                let mut produces = BTreeMap::new();
                if let Some(res) = b.block("resources") {
                    for (name, into) in [
                        ("upkeep", &mut upkeep),
                        ("cost", &mut cost),
                        ("produces", &mut produces),
                    ] {
                        for u in res.get_all(name).filter_map(|n| n.as_block()) {
                            if !applies_without_bio(u) {
                                continue;
                            }
                            let mult = u
                                .get("mult")
                                .and_then(|n| n.as_str())
                                .and_then(|x| local.number(x))
                                .unwrap_or(1.0);
                            for f in u
                                .fields
                                .iter()
                                .filter(|f| f.key != "mult" && f.key != "trigger")
                            {
                                if let Some(v) = f.value.as_str().and_then(|x| local.number(x)) {
                                    *into.entry(f.key.clone()).or_insert(0.0) += v * mult;
                                }
                            }
                        }
                    }
                }
                let mut effects = Vec::new();
                for scope in [
                    "country_modifier",
                    "planet_modifier",
                    "system_modifier",
                    "station_modifier",
                ] {
                    for m in b.get_all(scope).filter_map(|n| n.as_block()) {
                        for f in &m.fields {
                            if let Some(v) = f.value.as_str().and_then(|x| local.number(x)) {
                                effects.push((
                                    scope.trim_end_matches("_modifier").to_string(),
                                    f.key.clone(),
                                    v,
                                ));
                            }
                        }
                    }
                }
                let prerequisites = b
                    .block("prerequisites")
                    .map(|p| p.items_str().into_iter().map(String::from).collect())
                    .unwrap_or_default();
                let scripted_only = b.block("potential").is_some_and(|p| {
                    p.fields.len() == 1 && p.string("always").as_deref() == Some("no")
                });
                // `potential = { has_technology = x }` or `OR = { has_technology = x has_civic = y }`
                let unlock = |f: &stellaris_core::clausewitz::Field| -> Option<(String, String)> {
                    let kind = match f.key.as_str() {
                        "has_technology" => "tech",
                        "has_civic" => "civic",
                        "has_origin" => "origin",
                        "has_country_flag" => "flag",
                        _ => return None,
                    };
                    f.value.as_str().map(|v| (kind.to_string(), v.to_string()))
                };
                let mut potential_any = Vec::new();
                if let Some(p) = b.block("potential") {
                    for f in &p.fields {
                        if let Some(u) = unlock(f) {
                            potential_any.push(vec![u]);
                        } else if f.key == "OR" {
                            if let Some(o) = f.value.as_block() {
                                let alts: Vec<(String, String)> =
                                    o.fields.iter().filter_map(unlock).collect();
                                if alts.iter().any(|(k, _)| k == "tech") {
                                    potential_any.push(alts);
                                }
                            }
                        }
                    }
                }
                d.megastructures.insert(
                    key.to_string(),
                    MegastructureDef {
                        build_time: b
                            .get("build_time")
                            .and_then(|n| n.as_str())
                            .and_then(|x| local.number(x)),
                        upkeep,
                        use_planet_resource: b.bool("use_planet_resource").unwrap_or(false),
                        upgrade_from: b
                            .get_all("upgrade_from")
                            .flat_map(|n| match n.as_block() {
                                Some(blk) => blk
                                    .items_str()
                                    .into_iter()
                                    .map(String::from)
                                    .collect::<Vec<_>>(),
                                None => n.as_str().map(String::from).into_iter().collect(),
                            })
                            .collect(),
                        cost,
                        produces,
                        prerequisites,
                        effects,
                        scripted_only,
                        potential_any,
                        potential: b.block("potential").map(crate::cond::Cond::from_block),
                    },
                );
            }
        }
        for (_, doc) in load_dir(&game.join("common").join("starbase_levels"), warnings) {
            for (key, b) in definitions(&doc) {
                if let Some(ss) = b.string("ship_size") {
                    d.starbase_level_ship_size.insert(key.to_string(), ss);
                }
            }
        }
        for (_, doc) in load_dir(&game.join("common").join("tradition_categories"), warnings) {
            for (key, b) in definitions(&doc) {
                d.tradition_categories.insert(
                    key.to_string(),
                    TraditionCategory {
                        adoption_bonus: b.string("adoption_bonus"),
                        finish_bonus: b.string("finish_bonus"),
                        traditions: b
                            .block("traditions")
                            .map(|t| t.items_str().into_iter().map(String::from).collect())
                            .unwrap_or_default(),
                    },
                );
            }
        }
        d
    }

    /// The category a tradition belongs to, per common/tradition_categories.
    pub fn tradition_category_of(&self, tradition: &str) -> Option<&str> {
        self.tradition_categories
            .iter()
            .find(|(_, c)| c.all().any(|t| t == tradition))
            .map(|(k, _)| k.as_str())
    }
}
