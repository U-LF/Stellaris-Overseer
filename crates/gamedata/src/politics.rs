//! Faction demands and the game's ways to steer ethics, from the game files.
//!
//! - `common/pop_faction_types`: each faction type's `demand` blocks, with its
//!   inline scripts (`pop_faction_types/demands/*`) expanded.
//! - `common/council_agendas`: what an agenda does while it runs (`modifier`)
//!   and the static modifier it leaves when it finishes (`finish_modifier`).
//! - `common/edicts`, `common/ascension_perks`, `common/policies`: when each
//!   is offered (`potential`) and allowed (`allow`, `possible`, `valid`).
//! - `common/governments/councilors`: the leader class each seat takes.
//! - `common/buildings`: buildings whose `planet_modifier` pulls pops toward ethics.
//! - `common/inline_scripts/ethics/governor_pop_attraction.txt`: what a governor adds.
//! - `@promote_suppress_faction_unity_cost`: the unity a promotion costs.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stellaris_core::clausewitz::{Block, Node};

use crate::cond::Cond;
use crate::modifiers::Fields;
use crate::script::{definitions, expand_inline, load_dir, ScriptVars};

/// One `demand = { ... }` of a faction type.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Demand {
    /// `title`: shown when met.
    pub title: String,
    /// `unfulfilled_title`: shown when not met.
    pub unfulfilled_title: String,
    /// `desc`: what the faction wants, in the game's words.
    pub desc: Option<String>,
    /// `fulfilled_effect` / `unfulfilled_effect`: approval points (100 = all of it).
    pub met: f64,
    pub unmet: f64,
    /// `potential`: whether the demand counts at all.
    pub potential: Cond,
    /// `trigger`: whether it is met.
    pub trigger: Cond,
}

/// A council agenda.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agenda {
    pub potential: Cond,
    pub allow: Cond,
    /// `modifier`: what it does while the council works on it.
    pub modifier: Fields,
    /// `finish_modifier`: the static modifier it gives when it finishes.
    pub finish_modifier: Option<String>,
}

/// When something can be picked: `potential` (offered at all) and
/// `allow`/`possible`/`valid` (can be picked now).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gated {
    pub potential: Cond,
    pub allow: Cond,
    /// Edicts: `resources.category`, e.g. `campaigns` or `edicts`.
    #[serde(default)]
    pub category: Option<String>,
    /// Edicts: `prerequisites`, the techs it needs.
    #[serde(default)]
    pub prerequisites: Vec<String>,
}

/// One option of a policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyOption {
    pub policy: String,
    pub option: String,
    /// `policy_flags`: flags the empire holds while this option is picked.
    pub flags: Vec<String>,
    pub potential: Cond,
    pub valid: Cond,
}

/// A building whose `planet_modifier` changes ethic attraction on its planet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttractionBuilding {
    /// The attraction fields of `planet_modifier`.
    pub fields: Fields,
    /// `prerequisites`: techs it needs.
    pub techs: Vec<String>,
    pub potential: Cond,
}

/// One line of `governor_pop_attraction.txt`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GovernorPull {
    /// `planet` (the planet's own governor) or `sector` (when it has none).
    pub kind: String,
    /// The governor holds the opposed ethic.
    pub opposed: bool,
    pub add: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PoliticsDefs {
    /// Faction type → its demands, in file order.
    pub demands: BTreeMap<String, Vec<Demand>>,
    pub agendas: BTreeMap<String, Agenda>,
    pub edicts: BTreeMap<String, Gated>,
    pub perks: BTreeMap<String, Gated>,
    /// `policy/option` → the option.
    pub policies: BTreeMap<String, PolicyOption>,
    /// Council position → the leader classes it takes (`leader_class`).
    pub council_classes: BTreeMap<String, Vec<String>>,
    pub buildings: BTreeMap<String, AttractionBuilding>,
    /// Colony type → the attraction fields of its `planet_modifier` (the capital's +100%).
    #[serde(default)]
    pub colony_types: BTreeMap<String, Fields>,
    pub governor: Vec<GovernorPull>,
    /// `@promote_suppress_faction_unity_cost`.
    pub promote_cost: Option<f64>,
}

fn cond_of(b: &Block, key: &str) -> Cond {
    b.block(key)
        .map(Cond::from_block)
        .unwrap_or(Cond::All(Vec::new()))
}

/// Attraction fields: `pop_ethic_<ethic>_attraction_mult`,
/// `pop_government_ethic_attraction` and the like.
pub fn is_attraction_field(k: &str) -> bool {
    (k.starts_with("pop_ethic_") && k.ends_with("_attraction_mult"))
        || k == "pop_government_ethic_attraction"
}

impl PoliticsDefs {
    pub fn load(game: &Path, vars: &ScriptVars, warnings: &mut Vec<String>) -> Self {
        let common = game.join("common");
        let mut d = PoliticsDefs::default();

        for (_, doc) in load_dir(&common.join("pop_faction_types"), warnings) {
            for (key, b) in definitions(&doc) {
                let b = expand_inline(b, &common);
                let list: Vec<Demand> = b
                    .get_all("demand")
                    .filter_map(Node::as_block)
                    .map(|db| Demand {
                        title: db.string("title").unwrap_or_default(),
                        unfulfilled_title: db.string("unfulfilled_title").unwrap_or_default(),
                        desc: db.string("desc"),
                        met: db.f64("fulfilled_effect").unwrap_or(0.0),
                        unmet: db.f64("unfulfilled_effect").unwrap_or(0.0),
                        potential: cond_of(db, "potential"),
                        trigger: cond_of(db, "trigger"),
                    })
                    .collect();
                if !list.is_empty() {
                    d.demands.insert(key.to_string(), list);
                }
            }
        }

        for (_, doc) in load_dir(&common.join("council_agendas"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let modifier: Fields = b
                    .block("modifier")
                    .map(|m| {
                        m.fields
                            .iter()
                            .filter_map(|f| {
                                f.value
                                    .as_str()
                                    .and_then(|x| local.number(x))
                                    .map(|v| (f.key.clone(), v))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                d.agendas.insert(
                    key.to_string(),
                    Agenda {
                        potential: cond_of(b, "potential"),
                        allow: cond_of(b, "allow"),
                        modifier,
                        finish_modifier: b.string("finish_modifier"),
                    },
                );
            }
        }

        for (_, doc) in load_dir(&common.join("edicts"), warnings) {
            for (key, b) in definitions(&doc) {
                d.edicts.insert(
                    key.to_string(),
                    Gated {
                        potential: cond_of(b, "potential"),
                        allow: cond_of(b, "allow"),
                        category: b
                            .path_block(&["resources"])
                            .and_then(|r| r.string("category")),
                        prerequisites: b
                            .block("prerequisites")
                            .map(|p| p.items_str().into_iter().map(String::from).collect())
                            .unwrap_or_default(),
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("ascension_perks"), warnings) {
            for (key, b) in definitions(&doc) {
                if !key.starts_with("ap_") {
                    continue;
                }
                d.perks.insert(
                    key.to_string(),
                    Gated {
                        potential: cond_of(b, "potential"),
                        allow: cond_of(b, "possible"),
                        category: None,
                        prerequisites: Vec::new(),
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("policies"), warnings) {
            for (key, b) in definitions(&doc) {
                for opt in b.get_all("option").filter_map(Node::as_block) {
                    let Some(name) = opt.string("name") else {
                        continue;
                    };
                    let flags = opt
                        .block("policy_flags")
                        .map(|f| f.items_str().into_iter().map(String::from).collect())
                        .unwrap_or_default();
                    d.policies.insert(
                        format!("{key}/{name}"),
                        PolicyOption {
                            policy: key.to_string(),
                            option: name,
                            flags,
                            potential: cond_of(opt, "potential"),
                            valid: cond_of(opt, "valid"),
                        },
                    );
                }
            }
        }
        for (_, doc) in load_dir(&common.join("governments").join("councilors"), warnings) {
            for (key, b) in definitions(&doc) {
                let classes = match b.get("leader_class") {
                    Some(Node::Block(c)) => c.items_str().into_iter().map(String::from).collect(),
                    Some(n) => n.as_str().map(|s| vec![s.to_string()]).unwrap_or_default(),
                    None => Vec::new(),
                };
                if !classes.is_empty() {
                    d.council_classes.insert(key.to_string(), classes);
                }
            }
        }
        for (_, doc) in load_dir(&common.join("buildings"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let b = expand_inline(b, &common);
                let fields: Fields = b
                    .get_all("planet_modifier")
                    .filter_map(Node::as_block)
                    .flat_map(|m| m.fields.iter())
                    .filter(|f| is_attraction_field(&f.key))
                    .filter_map(|f| {
                        f.value
                            .as_str()
                            .and_then(|x| local.number(x))
                            .map(|v| (f.key.clone(), v))
                    })
                    .collect();
                if fields.is_empty() {
                    continue;
                }
                d.buildings.insert(
                    key.to_string(),
                    AttractionBuilding {
                        fields,
                        techs: b
                            .block("prerequisites")
                            .map(|p| p.items_str().into_iter().map(String::from).collect())
                            .unwrap_or_default(),
                        potential: cond_of(&b, "potential"),
                    },
                );
            }
        }
        for (_, doc) in load_dir(&common.join("colony_types"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let fields: Fields = b
                    .get_all("planet_modifier")
                    .filter_map(Node::as_block)
                    .flat_map(|m| m.fields.iter())
                    .filter(|f| is_attraction_field(&f.key))
                    .filter_map(|f| {
                        f.value
                            .as_str()
                            .and_then(|x| local.number(x))
                            .map(|v| (f.key.clone(), v))
                    })
                    .collect();
                if !fields.is_empty() {
                    d.colony_types.insert(key.to_string(), fields);
                }
            }
        }
        // governor_pop_attraction.txt: modifier = { add = x  from.leader? = { is_$ETHIC$ = yes } }
        let gov = common.join("inline_scripts/ethics/governor_pop_attraction.txt");
        if let Ok(raw) = std::fs::read(&gov) {
            if let Ok(doc) = stellaris_core::clausewitz::parse_document(&raw) {
                for m in doc.get_all("modifier").filter_map(Node::as_block) {
                    let Some(add) = m.f64("add") else { continue };
                    let text = format!("{m:?}");
                    let kind = if m.has("from.sector?") || m.has("from.sector") {
                        "sector"
                    } else {
                        "planet"
                    };
                    d.governor.push(GovernorPull {
                        kind: kind.to_string(),
                        opposed: text.contains("ETHIC_OPPOSED"),
                        add,
                    });
                }
            }
        }
        d.promote_cost = vars.number("@promote_suppress_faction_unity_cost");
        d
    }

    /// The `policy/option` that sets a policy flag.
    pub fn policy_with_flag(&self, flag: &str) -> Option<&PolicyOption> {
        self.policies
            .values()
            .find(|o| o.flags.iter().any(|f| f == flag))
    }
}
