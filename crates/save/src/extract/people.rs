//! The player's people: species rights and factions.

use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::ids::SpeciesRef;
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::planets::block_of;
use crate::gamestate::Gamestate;
use crate::model::{Faction, People, SpeciesRights};

/// Rights from `modules.standard_species_rights_module`, factions from
/// `modules.standard_pop_factions_module` and the `pop_factions` database.
pub fn people(gs: &Gamestate, country: &Block) -> Result<People> {
    let mut out = People::default();
    if let Some(m) = country.path_block(&["modules", "standard_species_rights_module"]) {
        out.rights_default = m.block("default").map(rights);
        let mut add = |b: &Block| {
            if let Some(i) = b.u64("species_index") {
                out.rights.insert(SpeciesRef(i), rights(b));
            }
        };
        for key in ["primary", "built_species"] {
            if let Some(b) = m.block(key) {
                add(b);
            }
        }
        if let Some(list) = m.block("species_rights") {
            list.item_blocks().for_each(&mut add);
        }
    }
    let Some(f) = country.path_block(&["modules", "standard_pop_factions_module"]) else {
        return Ok(out);
    };
    out.potential_factions = f
        .get_all("potential")
        .filter_map(Node::as_block)
        .filter_map(|b| b.string("type"))
        .collect();
    out.last_faction_created = f.string("last_created");
    out.potential_members = f.f64("total_potential_members");
    let ids = f
        .block("pop_factions")
        .map(|b| b.items_u64())
        .unwrap_or_default();
    if let Some(db) = gs.optional_database(&["pop_factions"])? {
        for id in ids {
            let Some(b) = block_of(db.get(id)?) else {
                continue;
            };
            let Some(kind) = b.string("type") else {
                continue;
            };
            out.factions.push(Faction {
                id,
                kind,
                name: b.get("name").and_then(NameTemplate::from_node),
                support: b.f64("support_percent"),
                approval: b.f64("faction_approval"),
                members: b.f64("last_month_pops"),
                change: b.f64("pops_change"),
                power: b.f64("support_power"),
                suppressed: has_modifier(&b, "suppressed_faction"),
                modifiers: b
                    .path_block(&["timed_modifier", "items"])
                    .map(|items| {
                        items
                            .item_blocks()
                            .filter_map(|m| m.string("modifier"))
                            .collect()
                    })
                    .unwrap_or_default(),
                flags: b
                    .block("flags")
                    .map(|f| f.fields.iter().map(|x| x.key.clone()).collect())
                    .unwrap_or_default(),
                has_ideology: b.get("ideology").is_some(),
            });
        }
    }
    Ok(out)
}

fn rights(b: &Block) -> SpeciesRights {
    SpeciesRights {
        living_standard: b.string("living_standard"),
        citizenship: b.string("citizenship"),
        military_service: b.string("military_service"),
        slavery: b.string("slavery"),
        purge: b.string("purge"),
        population_control: b.string("population_control"),
        colonization_control: b.string("colonization_control"),
        migration_control: b.string("migration_control"),
    }
}

/// `timed_modifier = { items = { { modifier="x" days=-1 } ... } }` holds `key`.
fn has_modifier(b: &Block, key: &str) -> bool {
    b.path_block(&["timed_modifier", "items"])
        .is_some_and(|items| items.item_blocks().any(|m| m.str("modifier") == Some(key)))
}
