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
                if let Some(res) = b.block("resources") {
                    // Only upkeep blocks without a `trigger` apply unconditionally.
                    for u in res.get_all("upkeep").filter_map(|n| n.as_block()) {
                        if u.has("trigger") {
                            continue;
                        }
                        for f in &u.fields {
                            if let Some(v) = f.value.as_str().and_then(|x| local.number(x)) {
                                *upkeep.entry(f.key.clone()).or_insert(0.0) += v;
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
