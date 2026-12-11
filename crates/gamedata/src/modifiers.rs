//! What each empire-level source adds to the empire's modifiers, from the game
//! files: technologies, traditions, ascension perks, civics and origins,
//! ethics, authorities, policy options, edicts, council positions and the
//! leader traits that act while their leader sits on the council.
//!
//! Unconditional blocks (`modifier`, `country_modifier`, `councilor_modifier`)
//! always count. `triggered_*` blocks are kept with their `potential` in
//! [`ModifierDefs::triggered`]; callers count one only when its condition
//! holds for the empire.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stellaris_core::clausewitz::Block;

use crate::cond::Cond;
use crate::script::{definitions, load_dir, ScriptVars};

/// Numeric fields of one modifier block.
pub type Fields = Vec<(String, f64)>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModifierDefs {
    /// `common/technology`: every `modifier` block of a tech, summed. For a
    /// repeatable tech this is one level.
    pub techs: BTreeMap<String, Fields>,
    /// `common/traditions`: `modifier`.
    pub traditions: BTreeMap<String, Fields>,
    /// `common/ascension_perks`: `modifier`.
    pub perks: BTreeMap<String, Fields>,
    /// `common/governments/civics` (civics and origins): `modifier`.
    pub civics: BTreeMap<String, Fields>,
    /// `common/ethics`: `country_modifier`.
    pub ethics: BTreeMap<String, Fields>,
    /// `common/governments/authorities`: `country_modifier`.
    pub authorities: BTreeMap<String, Fields>,
    /// `common/policies`: `policy/option` → the option's `modifier`.
    pub policies: BTreeMap<String, Fields>,
    /// `common/edicts`: `modifier`.
    pub edicts: BTreeMap<String, Fields>,
    /// `common/governments/councilors`: a position's `modifier`, which the game
    /// multiplies by the seated leader's level.
    pub councilors: BTreeMap<String, Fields>,
    /// `common/traits`: a leader trait's `councilor_modifier`, which applies to
    /// the whole empire while that leader sits on the council.
    pub councilor_traits: BTreeMap<String, Fields>,
    /// `triggered_*modifier` blocks of each source, by source key: their
    /// `potential` and fields. A leader trait's blocks are written in the
    /// leader's scope (`owner = { ... }` is the empire).
    pub triggered: BTreeMap<String, Vec<Triggered>>,
}

/// One `triggered_*modifier` block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Triggered {
    pub potential: Cond,
    pub fields: Fields,
}

impl ModifierDefs {
    pub fn load(game: &Path, vars: &ScriptVars, warnings: &mut Vec<String>) -> Self {
        let common = game.join("common");
        let mut m = ModifierDefs::default();
        let mut cond: BTreeMap<String, Vec<Triggered>> = BTreeMap::new();
        read(
            &common.join("technology"),
            vars,
            warnings,
            &["modifier"],
            &mut m.techs,
            &mut cond,
            |k| k.starts_with("tech_"),
        );
        read(
            &common.join("traditions"),
            vars,
            warnings,
            &["modifier"],
            &mut m.traditions,
            &mut cond,
            |k| k.starts_with("tr_"),
        );
        read(
            &common.join("ascension_perks"),
            vars,
            warnings,
            &["modifier"],
            &mut m.perks,
            &mut cond,
            |k| k.starts_with("ap_"),
        );
        read(
            &common.join("governments/civics"),
            vars,
            warnings,
            &["modifier"],
            &mut m.civics,
            &mut cond,
            |_| true,
        );
        read(
            &common.join("ethics"),
            vars,
            warnings,
            &["country_modifier"],
            &mut m.ethics,
            &mut cond,
            |k| k.starts_with("ethic_"),
        );
        read(
            &common.join("governments/authorities"),
            vars,
            warnings,
            &["country_modifier"],
            &mut m.authorities,
            &mut cond,
            |k| k.starts_with("auth_"),
        );
        read(
            &common.join("edicts"),
            vars,
            warnings,
            &["modifier"],
            &mut m.edicts,
            &mut cond,
            |_| true,
        );
        read(
            &common.join("governments/councilors"),
            vars,
            warnings,
            &["modifier"],
            &mut m.councilors,
            &mut cond,
            |k| k.starts_with("councilor_"),
        );
        read(
            &common.join("traits"),
            vars,
            warnings,
            &["councilor_modifier"],
            &mut m.councilor_traits,
            &mut cond,
            |_| true,
        );
        // policies: name = { option = { name = "x" modifier = { ... } } ... }
        for (_, doc) in load_dir(&common.join("policies"), warnings) {
            let local = vars.with_local(&doc);
            for (key, b) in definitions(&doc) {
                for opt in b.get_all("option").filter_map(|n| n.as_block()) {
                    let Some(name) = opt.string("name") else {
                        continue;
                    };
                    let f = sum_blocks(opt, &["modifier"], &local);
                    if !f.is_empty() {
                        m.policies.insert(format!("{key}/{name}"), f);
                    }
                }
            }
        }
        m.councilor_traits.retain(|_, f| !f.is_empty());
        m.triggered = cond;
        m
    }
}

#[allow(clippy::too_many_arguments)]
fn read(
    dir: &Path,
    vars: &ScriptVars,
    warnings: &mut Vec<String>,
    blocks: &[&str],
    into: &mut BTreeMap<String, Fields>,
    cond: &mut BTreeMap<String, Vec<Triggered>>,
    keep: impl Fn(&str) -> bool,
) {
    for (_, doc) in load_dir(dir, warnings) {
        let local = vars.with_local(&doc);
        for (key, b) in definitions(&doc) {
            if !keep(key) {
                continue;
            }
            // later files override earlier ones, as in the game
            into.insert(key.to_string(), sum_blocks(b, blocks, &local));
            // traits: only councilor blocks matter; other kinds: any triggered modifier block
            let wanted = |k: &str| {
                if blocks == ["councilor_modifier"] {
                    k == "triggered_councilor_modifier"
                } else {
                    k.starts_with("triggered_")
                        && k.ends_with("modifier")
                        && !k.contains("planet")
                        && !k.contains("pop")
                        && !k.contains("species")
                }
            };
            let t: Vec<Triggered> = b
                .fields
                .iter()
                .filter(|f| wanted(&f.key))
                .filter_map(|f| f.value.as_block())
                .map(|tb| Triggered {
                    potential: tb
                        .block("potential")
                        .map(Cond::from_block)
                        .unwrap_or(Cond::All(Vec::new())),
                    fields: tb
                        .fields
                        .iter()
                        .filter(|g| g.key != "potential")
                        .filter_map(|g| {
                            g.value
                                .as_str()
                                .and_then(|x| local.number(x))
                                .map(|v| (g.key.clone(), v))
                        })
                        .collect(),
                })
                .filter(|t| !t.fields.is_empty())
                .collect();
            if t.is_empty() {
                cond.remove(key);
            } else {
                cond.insert(key.to_string(), t);
            }
        }
    }
}

/// Numeric fields of every direct child block named in `names`, summed.
fn sum_blocks(b: &Block, names: &[&str], local: &ScriptVars) -> Fields {
    let mut out: Fields = Vec::new();
    for f in b.fields.iter().filter(|f| names.contains(&f.key.as_str())) {
        let Some(m) = f.value.as_block() else {
            continue;
        };
        for g in &m.fields {
            let Some(v) = g.value.as_str().and_then(|x| local.number(x)) else {
                continue;
            };
            match out.iter_mut().find(|(k, _)| *k == g.key) {
                Some(e) => e.1 += v,
                None => out.push((g.key.clone(), v)),
            }
        }
    }
    out
}
