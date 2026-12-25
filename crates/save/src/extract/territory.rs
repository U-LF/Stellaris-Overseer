//! Every planet and star inside the player's borders (systems with one of the
//! player's starbases or outposts), with what the save records about it, and the
//! same for every other system in the galaxy (for megastructure sites).
//! Fields are documented in docs/save-format.md ("Planets inside the borders").

use std::collections::{BTreeMap, BTreeSet};

use stellaris_core::ids::PlanetId;
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::planets::{block_of, system_ref};
use super::Ctx;
use crate::gamestate::Gamestate;
use crate::model::{Body, MegastructureState, Starbase};

/// deposit id → type (`deposit.<id>.type`)
fn deposit_types(gs: &Gamestate, ctx: &Ctx) -> Result<BTreeMap<u64, String>> {
    let mut deposit_type: BTreeMap<u64, String> = BTreeMap::new();
    if let Ok(db) = gs.database(&["deposit"]) {
        for key in db.keys() {
            let Ok(id) = key.parse::<u64>() else { continue };
            if let Some(t) = block_of(db.get(key)?).and_then(|b| b.string("type")) {
                deposit_type.insert(id, t);
            }
        }
    } else {
        ctx.note("deposit block not found in save: planet features unavailable");
    }
    Ok(deposit_type)
}

/// planet id → the types of the megastructures on it (`megastructures.<id>.type` and `.planet`).
fn megastructure_types(gs: &Gamestate) -> Result<BTreeMap<u64, Vec<String>>> {
    let mut out: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    if let Ok(db) = gs.database(&["megastructures"]) {
        for key in db.keys() {
            let Some(b) = block_of(db.get(key)?) else {
                continue;
            };
            if let (Some(t), Some(p)) = (b.string("type"), b.u64("planet")) {
                out.entry(p).or_default().push(t);
            }
        }
    }
    Ok(out)
}

/// Whether a starbase of this `level` can stand in a system that belongs to someone else.
pub fn guest_station(level: Option<&str>) -> bool {
    level.is_some_and(|l| {
        ["enclave", "voidworm", "caravaneer"]
            .iter()
            .any(|k| l.contains(k))
    })
}

/// system id → owning country: the country whose fleets hold the system's starbase
/// (`galactic_object.<id>.starbases` → `starbase_mgr.starbases.<id>.station` (a ship) →
/// `ships.<id>.fleet` → the country listing that fleet in `fleets_manager.owned_fleets`).
/// Sectors are not used: they do not list every owned system. An enclave, voidworms or the
/// Caravaneers can have a station in an empire's system; the empire's own decides then.
fn system_owners(gs: &Gamestate, ctx: &Ctx) -> Result<BTreeMap<u64, u64>> {
    let mut fleet_owner: BTreeMap<u64, u64> = BTreeMap::new();
    if let Ok(db) = gs.database(&["country"]) {
        for key in db.keys() {
            let Ok(cid) = key.parse::<u64>() else {
                continue;
            };
            let Some(b) = block_of(db.get(key)?) else {
                continue;
            };
            for f in super::fleets::owned_fleet_ids(&b) {
                fleet_owner.insert(f.0, cid);
            }
        }
    }
    let mut out = BTreeMap::new();
    let mut guests = BTreeMap::new();
    for key in ctx.systems.keys() {
        let Ok(sys) = key.parse::<u64>() else {
            continue;
        };
        if !ctx
            .systems
            .raw(key)
            .is_some_and(|r| r.windows(9).any(|w| w == b"starbases"))
        {
            continue;
        }
        let Some(b) = block_of(ctx.systems.get(key)?) else {
            continue;
        };
        for sb in b
            .block("starbases")
            .map(|x| x.items_u64())
            .unwrap_or_default()
        {
            let Some(base) = block_of(ctx.starbases.get(sb)?) else {
                continue;
            };
            let Some(station) = base.u64("station") else {
                continue;
            };
            let Some(fleet) = block_of(ctx.ships.get(station)?).and_then(|s| s.u64("fleet")) else {
                continue;
            };
            if let Some(o) = fleet_owner.get(&fleet) {
                if guest_station(base.str("level")) {
                    guests.entry(sys).or_insert(*o);
                    continue;
                }
                out.insert(sys, *o);
                break;
            }
        }
    }
    for (sys, o) in guests {
        out.entry(sys).or_insert(o);
    }
    Ok(out)
}

struct Lookups {
    deposit_type: BTreeMap<u64, String>,
    mega_types: BTreeMap<u64, Vec<String>>,
}

/// The bodies of one system, as the save records them.
fn system_bodies(
    ctx: &Ctx,
    lk: &Lookups,
    sys: u64,
    country: u64,
    system_owner: Option<u64>,
    out: &mut Vec<Body>,
) -> Result<()> {
    let Some(sb) = block_of(ctx.systems.get(sys)?) else {
        return Ok(());
    };
    let system = system_ref(ctx, Some(sys))?;
    // planets are repeated `planet=<id>` keys in the system block
    for pid in sb.get_all("planet").filter_map(|n| n.as_u64()) {
        let Some(p) = block_of(ctx.planets.get(pid)?) else {
            continue;
        };
        let owner = p.u64("owner");
        let mut modifiers: Vec<String> = p
            .get_all("planet_modifier")
            .filter_map(|n| n.as_str().map(String::from))
            .collect();
        // timed_modifier = { items = { { modifier="dyson_swarm_3_mod" days=-1 } ... } }
        if let Some(items) = p.path_block(&["timed_modifier", "items"]) {
            let blocks = items
                .items
                .iter()
                .filter_map(|n| n.as_block())
                .chain(items.fields.iter().filter_map(|f| f.value.as_block()));
            for b in blocks {
                if let Some(m) = b.string("modifier") {
                    if !modifiers.contains(&m) {
                        modifiers.push(m);
                    }
                }
            }
        }
        let deposits = p
            .block("deposits")
            .map(|b| {
                b.items_u64()
                    .into_iter()
                    .filter_map(|d| lk.deposit_type.get(&d).cloned())
                    .collect()
            })
            .unwrap_or_default();
        let flags = p
            .block("flags")
            .map(|b| b.fields.iter().map(|f| f.key.clone()).collect())
            .unwrap_or_default();
        out.push(Body {
            id: PlanetId(pid),
            name: p.get("name").and_then(NameTemplate::from_node),
            class: p.string("planet_class"),
            size: p.f64("planet_size").map(|v| v as i64),
            system: system.clone(),
            owner,
            owned_by_player: owner == Some(country),
            deposits,
            modifiers,
            flags,
            has_station: p.u64("shipclass_orbital_station").is_some(),
            controller: p.u64("controller"),
            megastructure: p
                .block("megastructures")
                .is_some_and(|b| !b.items_u64().is_empty()),
            mega_kinds: lk.mega_types.get(&pid).cloned().unwrap_or_default(),
            system_owner,
            terraformed_by: p.u64("terraformed_by"),
            moon_of: p.u64("moon_of").map(PlanetId),
        });
    }
    Ok(())
}

/// The bodies of every system the player holds, in system order, and those of every
/// other system in the galaxy with its owner.
pub fn bodies(
    gs: &Gamestate,
    ctx: &Ctx,
    country: u64,
    starbases: &[Starbase],
) -> Result<(Vec<Body>, Vec<Body>)> {
    let lk = Lookups {
        deposit_type: deposit_types(gs, ctx)?,
        mega_types: megastructure_types(gs)?,
    };
    let owners = system_owners(gs, ctx)?;
    let mut systems: Vec<u64> = starbases
        .iter()
        .filter_map(|s| s.system.as_ref().map(|r| r.id.0))
        .collect();
    systems.sort_unstable();
    systems.dedup();
    let mine: BTreeSet<u64> = systems.iter().copied().collect();
    let mut out = Vec::new();
    for sys in systems {
        system_bodies(ctx, &lk, sys, country, Some(country), &mut out)?;
    }
    let mut rest = Vec::new();
    let mut others: Vec<u64> = ctx
        .systems
        .keys()
        .iter()
        .filter_map(|k| k.parse::<u64>().ok())
        .filter(|s| !mine.contains(s))
        .collect();
    others.sort_unstable();
    for sys in others {
        system_bodies(ctx, &lk, sys, country, owners.get(&sys).copied(), &mut rest)?;
    }
    Ok((out, rest))
}

/// `megastructures.<id>.upgrade` and `.overclock_type` for the player's megastructures.
pub fn megastructure_state(
    gs: &Gamestate,
    ids: &[u64],
) -> Result<BTreeMap<u64, MegastructureState>> {
    let mut out = BTreeMap::new();
    let Ok(db) = gs.database(&["megastructures"]) else {
        return Ok(out);
    };
    for &id in ids {
        let Some(b) = block_of(db.get(id)?) else {
            continue;
        };
        let up = b.block("upgrade");
        out.insert(
            id,
            MegastructureState {
                upgrade_to: up.and_then(|u| u.string("upgrade_to")),
                upgrade_progress: up.and_then(|u| u.f64("progress")),
                upgrade_halted: up.and_then(|u| u.u64("halted")).map(|h| h != 0),
                overclock: b.string("overclock_type"),
            },
        );
    }
    Ok(out)
}
