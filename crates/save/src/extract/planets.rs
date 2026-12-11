//! Colonies: planet data, pops, jobs, districts/zones/buildings, construction.

use std::collections::BTreeMap;

use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::ids::*;
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::economy::resource_map;
use super::Ctx;
use crate::model::*;

/// Parses a database entry as a block (None for missing / `none`).
pub(crate) fn block_of(node: Option<Node>) -> Option<Block> {
    match node {
        Some(Node::Block(b)) => Some(b),
        _ => None,
    }
}

pub(crate) fn system_ref(ctx: &Ctx, id: Option<u64>) -> Result<Option<SystemRef>> {
    let Some(id) = id.map(SystemId).and_then(SystemId::some) else {
        return Ok(None);
    };
    let name = block_of(ctx.systems.get(id)?)
        .and_then(|b| b.get("name").and_then(NameTemplate::from_node));
    Ok(Some(SystemRef { id, name }))
}

pub fn planets(ctx: &Ctx, country: &Block) -> Result<Vec<Planet>> {
    let ids = country
        .block("owned_planets")
        .map(|b| b.items_u64())
        .unwrap_or_default();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let colony_id = ColonyId(id);
        let Some(col) = block_of(ctx.colonies.get(colony_id)?) else {
            ctx.note(format!(
                "colony {colony_id} listed in owned_planets but not found in `colony`"
            ));
            continue;
        };
        out.push(planet(ctx, colony_id, &col)?);
    }
    Ok(out)
}

fn planet(ctx: &Ctx, colony_id: ColonyId, col: &Block) -> Result<Planet> {
    let planet_id = match (
        col.path(&["carrier", "type"]).and_then(Node::as_str),
        col.path(&["carrier", "reference"]).and_then(Node::as_u64),
    ) {
        (Some("planet"), Some(r)) => Some(PlanetId(r)),
        _ => None,
    };
    let pl = match planet_id {
        Some(pid) => block_of(ctx.planets.get(pid)?),
        None => None,
    };

    // Pop groups
    let mut pop_groups = Vec::new();
    for gid in col
        .block("pop_groups")
        .map(|b| b.items_u64())
        .unwrap_or_default()
    {
        let gid = PopGroupId(gid);
        if let Some(g) = block_of(ctx.pop_groups.get(gid)?) {
            pop_groups.push(PopGroup {
                id: gid,
                species: g
                    .path(&["key", "species"])
                    .and_then(Node::as_u64)
                    .map(SpeciesRef),
                stratum: g
                    .path(&["key", "category"])
                    .and_then(Node::as_str)
                    .map(String::from),
                size: g.f64("size").unwrap_or(0.0),
                happiness: g.f64("happiness"),
                habitability: g.f64("habitability"),
            });
        }
    }

    // Species on planet: pops from species_information, habitability from pop groups.
    let mut species: Vec<SpeciesOnPlanet> = Vec::new();
    if let Some(info) = col.block("species_information") {
        for f in &info.fields {
            if let (Ok(r), Some(b)) = (f.key.parse::<u64>(), f.value.as_block()) {
                species.push(SpeciesOnPlanet {
                    species: SpeciesRef(r),
                    pops: b.f64("num_pops").unwrap_or(0.0),
                    habitability_min: None,
                    habitability_max: None,
                });
            }
        }
    }
    for g in &pop_groups {
        let Some(sp) = g.species else { continue };
        let entry = match species.iter_mut().find(|s| s.species == sp) {
            Some(e) => e,
            None => {
                species.push(SpeciesOnPlanet {
                    species: sp,
                    pops: 0.0,
                    habitability_min: None,
                    habitability_max: None,
                });
                species.last_mut().unwrap()
            }
        };
        if let Some(h) = g.habitability {
            entry.habitability_min = Some(entry.habitability_min.map_or(h, |m| m.min(h)));
            entry.habitability_max = Some(entry.habitability_max.map_or(h, |m| m.max(h)));
        }
    }

    // Jobs
    let mut jobs = Vec::new();
    let mut assigned_by_group: BTreeMap<u64, f64> = BTreeMap::new();
    let mut civilians = 0.0;
    let mut purging = 0.0;
    let mut in_unemployment = 0.0;
    for jid in col
        .block("pop_jobs")
        .map(|b| b.items_u64())
        .unwrap_or_default()
    {
        let jid = PopJobId(jid);
        let Some(j) = block_of(ctx.pop_jobs.get(jid)?) else {
            continue;
        };
        let neg = |v: Option<f64>| v.filter(|x| *x >= 0.0);
        let workforce_raw = j.f64("workforce");
        // Unlimited jobs (civilian etc.) have max_workforce=-1; workforce is -1 when empty, else the filled count.
        let unlimited = j.f64("max_workforce") == Some(-1.0);
        let mut assigned = 0.0;
        if let Some(pg) = j.block("pop_groups") {
            for a in pg.item_blocks() {
                let amt = a.f64("amount").unwrap_or(0.0);
                assigned += amt;
                if let Some(g) = a.u64("pop_group") {
                    *assigned_by_group.entry(g).or_insert(0.0) += amt;
                }
            }
        }
        let key = j.string("type").unwrap_or_default();
        if key == "purge" {
            purging += assigned;
        } else if key.ends_with("_unemployment") {
            in_unemployment += assigned;
        } else if unlimited {
            civilians += assigned;
        }
        jobs.push(Job {
            id: jid,
            job: key,
            workforce: neg(workforce_raw),
            max_workforce: neg(j.f64("max_workforce")),
            workforce_limit: neg(j.f64("workforce_limit")),
            bonus_workforce: j.f64("bonus_workforce"),
            assigned,
            unlimited,
        });
    }
    let total_size: f64 = pop_groups.iter().map(|g| g.size).sum();
    let total_assigned: f64 = pop_groups
        .iter()
        .map(|g| assigned_by_group.get(&g.id.0).copied().unwrap_or(0.0))
        .sum();
    let unemployed = (total_size - total_assigned).max(0.0) + in_unemployment;

    // Districts → zone slots → zones → buildings
    let mut districts = Vec::new();
    for did in col
        .block("districts")
        .map(|b| b.items_u64())
        .unwrap_or_default()
    {
        let did = DistrictId(did);
        let Some(d) = block_of(ctx.districts.get(did)?) else {
            continue;
        };
        let mut slots = Vec::new();
        for sid in d
            .block("zone_slots")
            .map(|b| b.items_u64())
            .unwrap_or_default()
        {
            let sid = ZoneSlotId(sid);
            let s = block_of(ctx.zone_slots.get(sid)?);
            let zone = match s
                .as_ref()
                .and_then(|s| s.u64("zone"))
                .map(ZoneId)
                .and_then(ZoneId::some)
            {
                Some(zid) => match block_of(ctx.zones.get(zid)?) {
                    Some(z) => Some(ZoneInfo {
                        id: zid,
                        zone: z.string("type").unwrap_or_default(),
                        buildings: building_types(ctx, z.block("buildings"))?,
                    }),
                    None => None,
                },
                None => None,
            };
            slots.push(ZoneSlotInfo {
                id: sid,
                slot: s.as_ref().and_then(|s| s.string("zone_slot")),
                zone,
            });
        }
        districts.push(District {
            id: did,
            district: d.string("type").unwrap_or_default(),
            level: d.i64("level"),
            slots,
        });
    }

    let buildings = building_types(ctx, col.block("buildings_cache"))?;

    // Construction queue of the planet
    let (construction, simultaneous) = match pl.as_ref().and_then(|p| p.u64("build_queue")) {
        Some(q) => construction_queue(ctx, ConstructionQueueId(q))?,
        None => (Vec::new(), None),
    };

    let system = system_ref(
        ctx,
        pl.as_ref()
            .and_then(|p| p.path(&["coordinate", "origin"]))
            .and_then(Node::as_u64),
    )?;

    Ok(Planet {
        colony_id,
        planet_id,
        name: pl
            .as_ref()
            .and_then(|p| p.get("name"))
            .and_then(NameTemplate::from_node),
        class: pl.as_ref().and_then(|p| p.string("planet_class")),
        size: pl.as_ref().and_then(|p| p.i64("planet_size")),
        designation: col.string("final_designation"),
        system,
        stability: col.f64("stability"),
        crime: col.f64("crime"),
        amenities: col.f64("amenities"),
        amenities_usage: col.f64("amenities_usage"),
        free_amenities: col.f64("free_amenities"),
        total_housing: col.f64("total_housing"),
        housing_usage: col.f64("housing_usage"),
        free_housing: col.f64("free_housing"),
        num_pops: col.f64("num_pops"),
        species,
        pop_groups,
        jobs,
        civilians,
        unemployed,
        purging,
        districts,
        buildings,
        construction,
        construction_simultaneous: simultaneous,
        produces: col.block("produces").map(resource_map),
        upkeep: col.block("upkeep").map(resource_map),
        profits: col.block("profits").map(resource_map),
        governor: col.u64("governor").map(LeaderId).and_then(LeaderId::some),
    })
}

fn building_types(ctx: &Ctx, list: Option<&Block>) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for bid in list.map(|b| b.items_u64()).unwrap_or_default() {
        if let Some(b) = block_of(ctx.buildings.get(BuildingId(bid))?) {
            if let Some(t) = b.string("type") {
                out.push(t);
            }
        }
    }
    Ok(out)
}

/// Items of a construction queue in order, plus its `simultaneous` value.
pub(crate) fn construction_queue(
    ctx: &Ctx,
    qid: ConstructionQueueId,
) -> Result<(Vec<ConstructionItem>, Option<i64>)> {
    if qid.is_none() {
        return Ok((Vec::new(), None));
    }
    let Some(q) = block_of(ctx.queues.get(qid)?) else {
        return Ok((Vec::new(), None));
    };
    let mut items = Vec::new();
    for (pos, iid) in q
        .block("items")
        .map(|b| b.items_u64())
        .unwrap_or_default()
        .into_iter()
        .enumerate()
    {
        let iid = ConstructionItemId(iid);
        let Some(it) = block_of(ctx.items.get(iid)?) else {
            continue;
        };
        let (kind, what) = it
            .fields
            .iter()
            .find(|f| f.key.starts_with("buildable_"))
            .map(|f| {
                let what = f.value.as_block().and_then(|b| {
                    [
                        "building",
                        "district",
                        "starbase_upgrade",
                        "starbase_module",
                        "starbase_building",
                        "army_type",
                        "megastructure",
                        "deposit",
                        "decision",
                    ]
                    .iter()
                    .find_map(|k| b.string(k))
                    .or_else(|| {
                        b.fields.iter().find_map(|f| {
                            if f.value.as_str().is_some_and(|s| s.parse::<f64>().is_err()) {
                                f.value.as_str().map(String::from)
                            } else {
                                None
                            }
                        })
                    })
                });
                (f.key.clone(), what.unwrap_or_default())
            })
            .unwrap_or_else(|| ("unknown".into(), String::new()));
        items.push(ConstructionItem {
            id: iid,
            kind,
            what,
            progress: it.f64("progress"),
            progress_needed: it.f64("progress_needed"),
            cost: it.block("resources").map(resource_map).unwrap_or_default(),
            position: pos,
        });
    }
    Ok((items, q.i64("simultaneous")))
}
