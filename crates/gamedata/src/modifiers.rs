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
    /// `common/ethics`: ethic keys in the order the game defines them. The
    /// save's per-ethic number lists (a pop group's `ethics_attraction`, a
    /// country's `ethics_distribution`) follow this order.
    #[serde(default)]
    pub ethics_order: Vec<String>,
    /// `common/ethics`: an ethic's `category` (its axis, e.g. `xen`) and
    /// `category_value`. Values below the neutral point (`ETHIC_NEUTRAL_CATEGORY`
    /// in the defines) sit on one side of the axis, values above it on the other.
    #[serde(default)]
    pub ethic_axes: BTreeMap<String, (String, f64)>,
    /// `common/pop_faction_types`: each faction type's `guiding_ethic`.
    #[serde(default)]
    pub faction_ethics: BTreeMap<String, String>,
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
    /// What things an empire holds many of add to the whole empire, by
    /// `kind:key`: `job:` (`common/pop_jobs`, per job of 100 workforce),
    /// `starbase_module:`, `starbase_building:`, `building:` (planet buildings)
    /// and `megastructure:`. Their `country_modifier` and
    /// `triggered_country_modifier` blocks, with inline scripts expanded.
    #[serde(default)]
    pub held: BTreeMap<String, HeldMods>,
}

/// One `triggered_*modifier` block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Triggered {
    pub potential: Cond,
    pub fields: Fields,
    /// `mult = <number>`: every field is multiplied by it.
    #[serde(default)]
    pub mult: Option<f64>,
    /// `mult = value:...` or another script value that isn't a plain number:
    /// the size can't be known from the files, so the block can't be counted.
    #[serde(default)]
    pub mult_script: Option<String>,
}

/// The empire-wide modifiers of one held thing (see [`ModifierDefs::held`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HeldMods {
    pub fields: Fields,
    pub triggered: Vec<Triggered>,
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
        for (_, doc) in load_dir(&common.join("ethics"), warnings) {
            for (key, b) in definitions(&doc) {
                if !key.starts_with("ethic_") {
                    continue;
                }
                if !m.ethics_order.iter().any(|k| k == key) {
                    m.ethics_order.push(key.to_string());
                }
                if let (Some(c), Some(v)) = (b.string("category"), b.f64("category_value")) {
                    m.ethic_axes.insert(key.to_string(), (c, v));
                }
            }
        }
        for (_, doc) in load_dir(&common.join("pop_faction_types"), warnings) {
            for (key, b) in definitions(&doc) {
                if let Some(e) = b.string("guiding_ethic") {
                    m.faction_ethics.insert(key.to_string(), e);
                }
            }
        }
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
        for (dir, kind, blocks) in [
            ("pop_jobs", "job", &["country_modifier"][..]),
            (
                "starbase_modules",
                "starbase_module",
                &["country_modifier"][..],
            ),
            (
                "starbase_buildings",
                "starbase_building",
                &["country_modifier"][..],
            ),
            ("buildings", "building", &["country_modifier"][..]),
            ("megastructures", "megastructure", &["country_modifier"][..]),
            (
                "federation_perks",
                "federation_perk",
                &["members_modifier"][..],
            ),
            (
                "federation_perks",
                "federation_president_perk",
                &["leader_modifier"][..],
            ),
        ] {
            read_held(&common, dir, kind, blocks, vars, warnings, &mut m.held);
        }
        m
    }
}

/// See [`ModifierDefs::held`]: later files override earlier ones, as in the game.
fn read_held(
    common: &Path,
    dir: &str,
    kind: &str,
    blocks: &[&str],
    vars: &ScriptVars,
    warnings: &mut Vec<String>,
    into: &mut BTreeMap<String, HeldMods>,
) {
    for (_, doc) in load_dir(&common.join(dir), warnings) {
        let local = vars.with_local(&doc);
        for (key, raw) in definitions(&doc) {
            let has_inline = raw.fields.iter().any(|f| f.key == "inline_script");
            let expanded;
            let b = if has_inline {
                expanded = crate::script::expand_inline(raw, common);
                &expanded
            } else {
                raw
            };
            let fields = sum_blocks(b, blocks, &local);
            let triggered: Vec<Triggered> = b
                .fields
                .iter()
                .filter(|f| f.key == "triggered_country_modifier")
                .filter_map(|f| f.value.as_block())
                .filter_map(|tb| triggered_block(tb, &local))
                .collect();
            let k = format!("{kind}:{key}");
            if fields.is_empty() && triggered.is_empty() {
                into.remove(&k);
            } else {
                into.insert(k, HeldMods { fields, triggered });
            }
        }
    }
}

/// A `triggered_*modifier` block: its numbers (also those inside a nested
/// `modifier = { }`), its `potential` and its `mult`.
fn triggered_block(tb: &Block, local: &ScriptVars) -> Option<Triggered> {
    let mut fields: Fields = Vec::new();
    let mut put = |k: &str, v: f64| match fields.iter_mut().find(|(x, _)| x == k) {
        Some(e) => e.1 += v,
        None => fields.push((k.to_string(), v)),
    };
    let (mut mult, mut mult_script) = (None, None);
    for g in &tb.fields {
        match (g.key.as_str(), &g.value) {
            ("potential", _) => {}
            ("mult", v) => {
                let raw = v.as_str().unwrap_or("");
                match local.number(raw) {
                    Some(n) => mult = Some(n),
                    None => mult_script = Some(raw.to_string()),
                }
            }
            ("modifier", v) => {
                for h in v.as_block().map(|b| b.fields.as_slice()).unwrap_or(&[]) {
                    if let Some(n) = h.value.as_str().and_then(|x| local.number(x)) {
                        put(&h.key, n);
                    }
                }
            }
            (k, v) => {
                if let Some(n) = v.as_str().and_then(|x| local.number(x)) {
                    put(k, n);
                }
            }
        }
    }
    if fields.is_empty() {
        return None;
    }
    Some(Triggered {
        potential: tb
            .block("potential")
            .map(Cond::from_block)
            .unwrap_or(Cond::All(Vec::new())),
        fields,
        mult,
        mult_script,
    })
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
                    mult: None,
                    mult_script: None,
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
