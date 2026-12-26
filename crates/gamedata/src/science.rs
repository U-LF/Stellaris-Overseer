//! What the game files say about the work of science ships: dig sites, anomalies, astral
//! rifts and actions, relics, special projects, and what each leader trait does for them.
//!
//! What a find *pays* is decided by event scripts, which the app never reads; that is our own
//! data (`crates/map/data/science`). Everything here follows the player's own install.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stellaris_core::clausewitz::{Block, Node};

use crate::cond::Cond;
use crate::modifiers::{Fields, Triggered};
use crate::script::{definitions, expand_inline, load_dir, ScriptVars};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScienceDefs {
    /// `common/archaeological_site_types`
    pub sites: BTreeMap<String, SiteDef>,
    /// `common/anomalies`
    pub anomalies: BTreeMap<String, AnomalyDef>,
    /// `common/astral_rifts`
    pub rifts: BTreeMap<String, RiftDef>,
    /// `common/astral_actions`
    pub actions: BTreeMap<String, ActionDef>,
    /// `common/relics`
    pub relics: BTreeMap<String, RelicDef>,
    /// `common/special_projects`, by `key`
    pub projects: BTreeMap<String, ProjectDef>,
    /// `common/traits`: only the traits that change a leader's own work, learning or age.
    pub traits: BTreeMap<String, TraitDef>,
    /// `SCIENCE_SHIP_ANOMALY_RESEARCH_DAYS`: days by how far the scientist is above the
    /// anomaly, best first; the middle entry is an equal level.
    pub anomaly_days: Vec<f64>,
    /// `common/strategic_resources`: how much of a resource an empire can store to begin with.
    pub room: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SiteDef {
    /// Difficulty of each stage. A range counts as its middle.
    pub stages: Vec<f64>,
    /// `GFX_evt_...` sprite.
    pub picture: Option<String>,
    /// `max_instances`
    pub max: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnomalyDef {
    pub level: f64,
    pub picture: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RiftDef {
    /// Localisation key of its name.
    pub name: Option<String>,
    /// Relics this story can end in (its `flags`).
    pub relics: Vec<String>,
    /// Only started by script, never picked at random.
    pub special: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionDef {
    /// Astral threads for the first use, what each use adds, and the most it can cost.
    pub threads: f64,
    pub step: f64,
    pub most: f64,
    /// Country variable that counts its uses, when the price goes up with them.
    pub counter: Option<String>,
    /// Everything else it costs (influence, ...).
    pub also: Fields,
    /// Rifts to explore before it opens (`unlock_threshold`).
    pub rifts: i64,
    /// Uses in one game, when limited.
    pub uses: Option<i64>,
    pub cooldown_days: Option<f64>,
    pub picture: Option<String>,
    /// Technologies named in `allow`, `allow_unlock` or `potential`.
    pub techs: Vec<String>,
    /// `potential`: whether this empire ever gets to see it.
    pub potential: Option<Cond>,
    /// Another action this one turns into.
    pub upgrade: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RelicDef {
    /// `portrait`: the sprite of its picture.
    pub portrait: Option<String>,
    pub cost: Fields,
    pub cooldown_days: Option<f64>,
    /// What owning it does to the whole empire.
    pub passive: Fields,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectDef {
    /// Research it uses up, in `area`.
    pub cost: Option<f64>,
    /// `physics`, `society` or `engineering`.
    pub area: Option<String>,
    /// Days a ship has to stay for.
    pub days: Option<f64>,
    pub picture: Option<String>,
    /// Ship classes needed: `shipclass_science_ship` → how many.
    pub ships: BTreeMap<String, f64>,
    /// Fleet power needed.
    pub power: Option<f64>,
    /// Class of the leader needed.
    pub leader: Option<String>,
    /// Lowest leader level that will do.
    pub skill: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TraitDef {
    /// While leading a ship (`modifier`): only this leader's own work.
    pub ship: Fields,
    /// On the leader (`self_modifier`): learning and lifespan.
    pub own: Fields,
    /// For everybody while on the council (`councilor_modifier`).
    pub council: Fields,
    /// The same three with a condition, tagged with where they belong.
    pub when: Vec<(Slot, Triggered)>,
    /// `veteran`, `subclass`, `destiny`, `negative`; None for a common one.
    pub tier: Option<String>,
    /// Offered when a leader levels up (`selectable_weight`), and to whom.
    pub offered: bool,
    pub potential: Option<Cond>,
    /// `opposites`
    pub not_with: Vec<String>,
    /// `immortal_leaders`: never dies of old age.
    pub immortal: bool,
    /// `replace_traits`: the trait this is the next step of.
    pub replaces: Vec<String>,
    pub scientist: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    Ship,
    Own,
    Council,
}

/// Modifiers that change digs, anomalies, rifts, a leader's learning or lifespan.
pub const DIG_CLUES: &str = "ship_archaeological_site_clues_add";
pub const DIG_SPEED: &str = "ship_archaeological_site_excavation_speed_mult";
pub const ANOMALY_SPEED: &str = "ship_anomaly_research_speed_mult";
pub const RIFT_CLUES: &str = "ship_astral_rift_clues_add";
pub const EXP: &[&str] = &["species_leader_exp_gain", "scientist_exp_gain"];
pub const LIFE_ADD: &str = "leader_lifespan_add";
pub const LIFE_MULT: &str = "leader_lifespan_mult";

fn matters(k: &str) -> bool {
    [
        DIG_CLUES,
        DIG_SPEED,
        ANOMALY_SPEED,
        RIFT_CLUES,
        "ship_astral_rift_speed_mult",
        "country_astral_rift_speed_mult",
        "astral_rift_difficulty_add",
        LIFE_ADD,
        LIFE_MULT,
        "leader_organic_lifespan_mult",
        "leader_lifespan_min",
        "scientist_exp_gain",
        "species_leader_exp_gain",
    ]
    .contains(&k)
}

fn numbers(b: Option<&Block>, vars: &ScriptVars, keep: impl Fn(&str) -> bool) -> Fields {
    let mut out: Fields = Vec::new();
    for f in b.map(|b| b.fields.as_slice()).unwrap_or(&[]) {
        if !keep(&f.key) {
            continue;
        }
        if let Some(v) = f.value.as_str().and_then(|x| vars.number(x)) {
            match out.iter_mut().find(|(k, _)| *k == f.key) {
                Some(e) => e.1 += v,
                None => out.push((f.key.clone(), v)),
            }
        }
    }
    out
}

/// A number, or the middle of `{ min = a max = b }` / `{ a b }`.
fn middle(n: &Node, vars: &ScriptVars) -> Option<f64> {
    if let Some(s) = n.as_str() {
        return vars.number(s);
    }
    let b = n.as_block()?;
    let num = |k: &str| b.str(k).and_then(|x| vars.number(x));
    if let (Some(a), Some(z)) = (num("min"), num("max")) {
        return Some((a + z) / 2.0);
    }
    let l: Vec<f64> = b
        .items_str()
        .into_iter()
        .filter_map(|x| vars.number(x))
        .collect();
    (!l.is_empty()).then(|| l.iter().sum::<f64>() / l.len() as f64)
}

fn picture(b: &Block) -> Option<String> {
    b.string("picture").or_else(|| {
        // `picture = { trigger = ... picture = GFX_... }`: the first one named
        b.block("picture")
            .and_then(|p| p.string("picture").or_else(|| p.string("default")))
    })
}

/// `value:scaled_astral_action_cost|BASE|250|INCREASE|50|...|MAX|1750|` → (250, 50, 1750)
fn scaled(raw: &str) -> Option<(f64, f64, f64)> {
    let p: Vec<&str> = raw.split('|').collect();
    let at = |k: &str| {
        p.iter()
            .position(|x| *x == k)
            .and_then(|i| p.get(i + 1))
            .and_then(|x| x.parse::<f64>().ok())
    };
    let base = at("BASE")?;
    Some((
        base,
        at("INCREASE").unwrap_or(0.0),
        at("MAX").unwrap_or(base),
    ))
}

fn techs_in(c: &Cond, out: &mut Vec<String>) {
    match c {
        Cond::All(v) | Cond::Any(v) => v.iter().for_each(|x| techs_in(x, out)),
        Cond::Leaf { key, value, .. } if key == "has_technology" => {
            let t = value.trim_matches('"').to_string();
            if !out.contains(&t) {
                out.push(t);
            }
        }
        Cond::Scope { inner, .. } => techs_in(inner, out),
        _ => {}
    }
}

impl ScienceDefs {
    pub fn load(game: &Path, vars: &ScriptVars, warnings: &mut Vec<String>) -> Self {
        let common = game.join("common");
        let mut s = ScienceDefs::default();

        for (_, doc) in load_dir(&common.join("archaeological_site_types"), warnings) {
            let v = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let stages: Vec<f64> = b
                    .get_all("stage")
                    .filter_map(Node::as_block)
                    .map(|x| {
                        x.get("difficulty")
                            .and_then(|d| middle(d, &v))
                            .unwrap_or(0.0)
                    })
                    .collect();
                // `stages` says how many are dug; more may be written down than that
                let n = b
                    .str("stages")
                    .and_then(|x| v.number(x))
                    .map(|n| n as usize)
                    .unwrap_or(stages.len());
                s.sites.insert(
                    key.to_string(),
                    SiteDef {
                        stages: stages.into_iter().take(n.max(1)).collect(),
                        picture: picture(b),
                        max: b.i64("max_instances"),
                    },
                );
            }
        }

        for (_, doc) in load_dir(&common.join("anomalies"), warnings) {
            let v = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let Some(level) = b.get("level").and_then(|l| middle(l, &v)) else {
                    continue;
                };
                s.anomalies.insert(
                    key.to_string(),
                    AnomalyDef {
                        level,
                        picture: picture(b),
                    },
                );
            }
        }

        for (_, doc) in load_dir(&common.join("astral_rifts"), warnings) {
            for (key, b) in definitions(&doc) {
                let flags: Vec<String> = b
                    .block("flags")
                    .map(|f| f.items_str().into_iter().map(String::from).collect())
                    .unwrap_or_default();
                s.rifts.insert(
                    key.to_string(),
                    RiftDef {
                        name: b.string("name"),
                        relics: flags
                            .iter()
                            .filter(|f| f.starts_with("r_"))
                            .cloned()
                            .collect(),
                        special: b.str("randomized") == Some("no"),
                    },
                );
            }
        }

        for (_, doc) in load_dir(&common.join("astral_actions"), warnings) {
            let v = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let mut a = ActionDef {
                    rifts: b
                        .str("unlock_threshold")
                        .and_then(|x| v.number(x))
                        .unwrap_or(0.0) as i64,
                    uses: b.i64("usages"),
                    cooldown_days: b.str("cooldown").and_then(|x| v.number(x)),
                    picture: picture(b),
                    potential: b.block("potential").map(Cond::from_block),
                    upgrade: b.string("upgrade"),
                    ..Default::default()
                };
                // several `cost` blocks are the same price under different conditions, or
                // prices to add up: the first one with threads is the price
                for c in b
                    .block("activation_cost")
                    .into_iter()
                    .flat_map(|x| x.get_all("cost"))
                    .filter_map(Node::as_block)
                {
                    let times = c.str("multiplier").or_else(|| c.str("mult"));
                    let (base, step, most) = times.and_then(scaled).unwrap_or((1.0, 0.0, 1.0));
                    if let Some(t) = times {
                        let p: Vec<&str> = t.split('|').collect();
                        a.counter = p
                            .iter()
                            .position(|x| *x == "INCREASE_VARIABLE")
                            .and_then(|i| p.get(i + 1))
                            .map(|x| x.to_string());
                    }
                    for (k, n) in numbers(Some(c), &v, |k| {
                        !matches!(k, "multiplier" | "mult" | "trigger")
                    }) {
                        if k == "astral_threads" {
                            if a.threads == 0.0 {
                                (a.threads, a.step, a.most) = (n * base, n * step, n * most);
                            }
                        } else if !a.also.iter().any(|(x, _)| *x == k) {
                            a.also.push((k, n));
                        }
                    }
                }
                for k in ["potential", "allow", "allow_unlock"] {
                    if let Some(c) = b.block(k) {
                        techs_in(&Cond::from_block(c), &mut a.techs);
                    }
                }
                s.actions.insert(key.to_string(), a);
            }
        }

        for (_, doc) in load_dir(&common.join("relics"), warnings) {
            let v = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                let mut passive: Fields = Vec::new();
                for t in b
                    .fields
                    .iter()
                    .filter(|f| {
                        f.key == "triggered_country_modifier" || f.key == "country_modifier"
                    })
                    .filter_map(|f| f.value.as_block())
                {
                    for (k, n) in numbers(Some(t), &v, |_| true) {
                        if !passive.iter().any(|(x, _)| *x == k) {
                            passive.push((k, n));
                        }
                    }
                }
                s.relics.insert(
                    key.to_string(),
                    RelicDef {
                        portrait: b.string("portrait"),
                        cost: numbers(b.path_block(&["resources", "cost"]), &v, |k| {
                            !matches!(k, "multiplier" | "mult")
                        }),
                        cooldown_days: b.str("activation_duration").and_then(|x| v.number(x)),
                        passive,
                    },
                );
            }
        }

        for (_, doc) in load_dir(&common.join("special_projects"), warnings) {
            let v = vars.with_local(&doc);
            for (_, b) in definitions(&doc).filter(|(k, _)| *k == "special_project") {
                let Some(key) = b.string("key") else { continue };
                let req = b.block("requirements");
                let mut ships = BTreeMap::new();
                for (k, n) in numbers(req, &v, |k| k.starts_with("shipclass_")) {
                    ships.insert(k, n);
                }
                // `triggered_requirement = { trigger = { is_ship_class = ... } }` asks for ships too
                for t in b
                    .get_all("triggered_requirement")
                    .filter_map(Node::as_block)
                {
                    let mut l = Vec::new();
                    if let Some(c) = t.block("trigger") {
                        crate::world::leaves(&Cond::from_block(c), &mut l);
                    }
                    let classes: Vec<&String> = l
                        .iter()
                        .filter(|(k, _)| k == "is_ship_class")
                        .map(|(_, v)| v)
                        .collect();
                    // any of them will do, so a science ship is enough where it is one of them
                    let one = classes
                        .iter()
                        .find(|c| c.as_str() == "shipclass_science_ship")
                        .or(classes.first());
                    if let Some(c) = one {
                        ships.insert(c.to_string(), 1.0);
                    }
                }
                // `skill > 1` asks for 2, `skill = 2` for 2
                let skill = req.and_then(|r| {
                    let f = r.fields.iter().find(|f| f.key == "skill")?;
                    let n = f.value.as_str().and_then(|x| v.number(x))?;
                    Some(if f.op == ">" { n + 1.0 } else { n })
                });
                s.projects.insert(
                    key,
                    ProjectDef {
                        cost: b.get("cost").and_then(|c| match c {
                            Node::Block(_) => None,
                            n => middle(n, &v),
                        }),
                        area: b
                            .str("tech_department")
                            .and_then(|d| d.strip_suffix("_technology"))
                            .map(String::from),
                        days: b.str("days_to_research").and_then(|x| v.number(x)),
                        picture: picture(b),
                        ships,
                        power: numbers(req, &v, |k| k == "fleet_power")
                            .first()
                            .map(|x| x.1),
                        leader: req.and_then(|r| r.string("leader")),
                        skill,
                    },
                );
            }
        }

        for (_, doc) in load_dir(&common.join("traits"), warnings) {
            let v = vars.with_local(&doc);
            for (key, raw) in definitions(&doc) {
                let class = raw
                    .block("leader_class")
                    .map(|c| c.items_str().contains(&"scientist"));
                let expanded;
                let b = if raw.has("inline_script") {
                    expanded = expand_inline(raw, &common);
                    &expanded
                } else {
                    raw
                };
                let mut t = TraitDef {
                    ship: numbers(b.block("modifier"), &v, matters),
                    own: numbers(b.block("self_modifier"), &v, matters),
                    council: numbers(b.block("councilor_modifier"), &v, matters),
                    tier: raw.string("leader_trait_type"),
                    replaces: raw
                        .block("replace_traits")
                        .map(|r| r.items_str().into_iter().map(String::from).collect())
                        .unwrap_or_default(),
                    scientist: class.unwrap_or(false),
                    offered: raw.has("selectable_weight"),
                    potential: raw.block("leader_potential_add").map(Cond::from_block),
                    not_with: raw
                        .block("opposites")
                        .map(|r| r.items_str().into_iter().map(String::from).collect())
                        .unwrap_or_default(),
                    immortal: raw.str("immortal_leaders") == Some("yes"),
                    when: Vec::new(),
                };
                for f in &b.fields {
                    let slot = match f.key.as_str() {
                        "triggered_modifier" => Slot::Ship,
                        "triggered_self_modifier" => Slot::Own,
                        "triggered_councilor_modifier" => Slot::Council,
                        _ => continue,
                    };
                    let Some(tb) = f.value.as_block() else {
                        continue;
                    };
                    let mut fields = numbers(Some(tb), &v, matters);
                    fields.extend(numbers(tb.block("modifier"), &v, matters));
                    if fields.is_empty() {
                        continue;
                    }
                    t.when.push((
                        slot,
                        Triggered {
                            potential: tb
                                .block("potential")
                                .map(Cond::from_block)
                                .unwrap_or(Cond::All(Vec::new())),
                            fields,
                            mult: tb.str("mult").and_then(|x| v.number(x)),
                            mult_script: tb
                                .str("mult")
                                .filter(|x| v.number(x).is_none())
                                .map(String::from),
                        },
                    ));
                }
                if !(t.ship.is_empty()
                    && t.own.is_empty()
                    && t.council.is_empty()
                    && t.when.is_empty())
                    || t.immortal
                    || t.tier.as_deref() == Some("subclass") && t.scientist
                    // the kind of every leader trait counts for what may be offered next
                    || key.starts_with("leader_trait_") && (t.tier.is_some() || !t.replaces.is_empty())
                {
                    s.traits.insert(key.to_string(), t);
                }
            }
        }

        for (_, doc) in load_dir(&common.join("strategic_resources"), warnings) {
            let v = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                if let Some(n) = b.str("max").and_then(|x| v.number(x)) {
                    s.room.insert(key.to_string(), n);
                }
            }
        }

        for (_, doc) in load_dir(&common.join("defines"), warnings) {
            for (_, b) in definitions(&doc) {
                if let Some(d) = b.block("SCIENCE_SHIP_ANOMALY_RESEARCH_DAYS") {
                    s.anomaly_days = d.items_f64();
                }
            }
        }
        s
    }

    /// Days to study an anomaly of `level` with a scientist of level `skill`, before bonuses.
    pub fn anomaly_time(&self, level: f64, skill: f64) -> Option<f64> {
        let n = self.anomaly_days.len();
        if n == 0 {
            return None;
        }
        let at = (n / 2) as f64 + (level - skill).round();
        self.anomaly_days
            .get(at.clamp(0.0, (n - 1) as f64) as usize)
            .copied()
    }
}
