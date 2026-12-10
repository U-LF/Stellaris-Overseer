//! Megastructures owned by the player, and ones being built by construction
//! ships. Fields are documented in docs/save-format.md.

use stellaris_core::clausewitz::Block;
use stellaris_core::ids::{ConstructionQueueId, MegastructureId, PlanetId};
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::economy::resource_map;
use super::fleets::owned_fleet_ids;
use super::planets::{block_of, construction_queue, system_ref};
use super::Ctx;
use crate::gamestate::Gamestate;
use crate::model::{Megastructure, MegastructureBuild};

/// Name of the planet, but only if it really is in `system` (guards against
/// ids from another namespace, which some fleet orders carry).
fn planet_name(
    ctx: &Ctx,
    id: Option<PlanetId>,
    system: Option<u64>,
) -> Result<Option<NameTemplate>> {
    let Some(id) = id else { return Ok(None) };
    let Some(b) = block_of(ctx.planets.get(id)?) else {
        return Ok(None);
    };
    if system.is_some() && b.path(&["coordinate", "origin"]).and_then(|n| n.as_u64()) != system {
        return Ok(None);
    }
    Ok(b.get("name").and_then(NameTemplate::from_node))
}

fn planet_of(b: &Block) -> Option<PlanetId> {
    b.u64("planet").map(PlanetId).and_then(PlanetId::some)
}

/// `megastructures.<id>` entries whose `owner` is the player.
pub fn owned(gs: &Gamestate, ctx: &Ctx, country: u64) -> Result<Vec<Megastructure>> {
    let db = match gs.database(&["megastructures"]) {
        Ok(db) => db,
        Err(_) => {
            ctx.note("megastructures block not found in save");
            return Ok(Vec::new());
        }
    };
    let mut out = Vec::new();
    for key in db.keys() {
        let Ok(id) = key.parse::<u64>() else { continue };
        let Some(b) = block_of(db.get(key)?) else {
            continue;
        };
        if b.u64("owner") != Some(country) {
            continue;
        }
        let planet = planet_of(&b);
        let sys = b.path(&["coordinate", "origin"]).and_then(|n| n.as_u64());
        let construction = match b
            .u64("build_queue")
            .map(ConstructionQueueId)
            .and_then(ConstructionQueueId::some)
        {
            Some(q) => construction_queue(ctx, q)?.0,
            None => Vec::new(),
        };
        out.push(Megastructure {
            id: MegastructureId(id),
            kind: b.string("type").unwrap_or_default(),
            system: system_ref(ctx, sys)?,
            planet,
            planet_name: planet_name(ctx, planet, sys)?,
            construction,
        });
    }
    Ok(out)
}

/// `fleet.<id>.current_order.build_megastructure_fleet_order` on the player's fleets.
pub fn being_built(ctx: &Ctx, country: &Block) -> Result<Vec<MegastructureBuild>> {
    let mut out = Vec::new();
    for fid in owned_fleet_ids(country) {
        let Some(f) = block_of(ctx.fleets.get(fid)?) else {
            continue;
        };
        let Some(o) = f.path_block(&["current_order", "build_megastructure_fleet_order"]) else {
            continue;
        };
        let planet = planet_of(o);
        let sys = o.path(&["coordinate", "origin"]).and_then(|n| n.as_u64());
        out.push(MegastructureBuild {
            kind: o.string("type").unwrap_or_default(),
            fleet: fid,
            system: system_ref(ctx, sys)?,
            planet,
            planet_name: planet_name(ctx, planet, sys)?,
            progress: o.f64("progress"),
            in_progress: o.bool("in_progress"),
            cost: o.block("resources").map(resource_map).unwrap_or_default(),
        });
    }
    Ok(out)
}
