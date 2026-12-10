//! What each tech unlocks: definitions in other game folders whose
//! `prerequisites` name the tech.
//!
//! Only definitions that list a tech in `prerequisites` directly are found
//! (items defined through inline scripts are not expanded). Items hidden from
//! the game's own tech tooltip (`show_tech_unlock_if = { always = no }`) are
//! skipped; other `show_tech_unlock_if` conditions are kept so they can be
//! checked per empire.

use std::collections::BTreeMap;
use std::path::Path;

use stellaris_core::clausewitz::{Block, Node};

use crate::cond::Cond;
use crate::loc::Localisation;
use crate::script::load_dir;
use crate::tech::Unlock;

/// (folder under common/, kind label, how the item's key is found)
const SOURCES: &[(&str, &str, KeyFrom)] = &[
    ("buildings", "Building", KeyFrom::Top),
    ("districts", "District", KeyFrom::Top),
    ("component_templates", "Ship component", KeyFrom::KeyField),
    ("ship_sizes", "Ship type", KeyFrom::Top),
    ("megastructures", "Megastructure", KeyFrom::Top),
    ("edicts", "Edict", KeyFrom::Top),
    ("decisions", "Decision", KeyFrom::Top),
    ("armies", "Army", KeyFrom::Top),
    ("traits", "Trait", KeyFrom::Top),
    ("deposits", "Deposit / blocker", KeyFrom::Top),
    ("strategic_resources", "Strategic resource", KeyFrom::Top),
    ("bypass", "Bypass", KeyFrom::Top),
    ("policies", "Policy option", KeyFrom::PolicyOptions),
];

#[derive(Clone, Copy)]
enum KeyFrom {
    /// The definition's own key.
    Top,
    /// `xxx_template = { key = "NAME" ... }`.
    KeyField,
    /// `policy = { option = { name = "x" prerequisites = { ... } } }`.
    PolicyOptions,
}

/// Tech keys named in a `prerequisites` block (plain list or inside OR/AND).
fn prereq_techs(b: &Block) -> Vec<String> {
    let mut out: Vec<String> = b
        .items_str()
        .into_iter()
        .map(|s| s.trim_matches('"').to_string())
        .collect();
    for f in &b.fields {
        if let Node::Block(inner) = &f.value {
            out.extend(prereq_techs(inner));
        } else if let Some(s) = f.value.as_str() {
            // `has_technology = x` style entries
            if f.key == "has_technology" {
                out.push(s.trim_matches('"').to_string());
            }
        }
    }
    out.retain(|t| t.starts_with("tech_"));
    out
}

fn display(loc: &Localisation, kind: &str, key: &str) -> Option<String> {
    let candidates: Vec<String> = match kind {
        "Edict" => vec![format!("edict_{key}"), key.to_string()],
        _ => vec![key.to_string()],
    };
    candidates
        .iter()
        .find_map(|c| loc.text(c).filter(|t| !t.trim().is_empty()))
        .map(|t| t.trim().to_string())
}

fn push(
    map: &mut BTreeMap<String, Vec<Unlock>>,
    loc: &Localisation,
    kind: &str,
    key: &str,
    def: &Block,
    prereqs: &Block,
) {
    let show_if = def.block("show_tech_unlock_if").map(Cond::from_block);
    if matches!(&show_if, Some(Cond::All(v)) if v.len() == 1 && matches!(&v[0], Cond::Leaf { key, value, .. } if key == "always" && value == "no"))
    {
        return;
    }
    // Items without an English name are internal; leave them out.
    let Some(name) = display(loc, kind, key) else {
        return;
    };
    for tech in prereq_techs(prereqs) {
        let list = map.entry(tech).or_default();
        if !list.iter().any(|u| u.kind == kind && u.key == key) {
            list.push(Unlock {
                kind: kind.to_string(),
                key: key.to_string(),
                name: name.clone(),
                show_if: show_if.clone(),
            });
        }
    }
}

/// tech key → things it unlocks.
pub fn scan(
    game: &Path,
    loc: &Localisation,
    warnings: &mut Vec<String>,
) -> BTreeMap<String, Vec<Unlock>> {
    let mut map: BTreeMap<String, Vec<Unlock>> = BTreeMap::new();
    for (dir, kind, key_from) in SOURCES {
        for (_, doc) in load_dir(&game.join("common").join(dir), warnings) {
            for f in &doc.fields {
                let Node::Block(def) = &f.value else { continue };
                if f.key.starts_with('@') {
                    continue;
                }
                match key_from {
                    KeyFrom::Top => {
                        if let Some(p) = def.block("prerequisites") {
                            push(&mut map, loc, kind, &f.key, def, p);
                        }
                    }
                    KeyFrom::KeyField => {
                        if let (Some(k), Some(p)) = (def.string("key"), def.block("prerequisites"))
                        {
                            push(&mut map, loc, kind, &k, def, p);
                        }
                    }
                    KeyFrom::PolicyOptions => {
                        for opt in def.get_all("option").filter_map(Node::as_block) {
                            if let (Some(k), Some(p)) =
                                (opt.string("name"), opt.block("prerequisites"))
                            {
                                push(&mut map, loc, kind, &k, opt, p);
                            }
                        }
                    }
                }
            }
        }
    }
    for list in map.values_mut() {
        list.sort_by(|a, b| {
            (a.kind.as_str(), a.name.as_str()).cmp(&(b.kind.as_str(), b.name.as_str()))
        });
    }
    map
}
