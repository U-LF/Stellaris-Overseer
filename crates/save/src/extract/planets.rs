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
                ethics: pop_ethos(&g),
                attraction: g
                    .block("ethics_attraction")
                    .map(|b| b.items_f64())
                    .unwrap_or_default(),
                total_attraction: g.f64("total_attraction"),
                wanted_new: wanted_new_factions(&g),
                modifiers: g
                    .path_block(&["timed_modifier", "items"])
                    .map(|items| {
                        items
                            .item_blocks()
                            .filter_map(|m| m.string("modifier").map(|k| (k, m.f64("days"))))
                            .collect()
                    })
                    .unwrap_or_default(),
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

    // Districts → zones → buildings. From 4.6 a district lists zone slots, each
    // holding a zone (`zone_slots`); before that it lists its zones itself, with
    // 4294967295 for an empty slot.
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
        match &ctx.zone_slots {
            Some(zone_slots) => {
                for sid in d
                    .block("zone_slots")
                    .map(|b| b.items_u64())
                    .unwrap_or_default()
                {
                    let sid = ZoneSlotId(sid);
                    let s = block_of(zone_slots.get(sid)?);
                    slots.push(ZoneSlotInfo {
                        id: Some(sid),
                        slot: s.as_ref().and_then(|s| s.string("zone_slot")),
                        zone: zone_info(ctx, s.as_ref().and_then(|s| s.u64("zone")))?,
                    });
                }
            }
            None => {
                for zid in d.block("zones").map(|b| b.items_u64()).unwrap_or_default() {
                    slots.push(ZoneSlotInfo {
                        id: None,
                        slot: None,
                        zone: zone_info(ctx, Some(zid))?,
                    });
                }
            }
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
        num_pops: colony_pops(ctx, col),
        month_start_pops: col
            .path_block(&["last_month_growth_data", "growth_and_size"])
            .and_then(|b| b.f64("month_start_size")),
        growth_last_month: col
            .path_block(&["last_month_growth_data", "growth_and_size"])
            .and_then(|b| b.f64("growth")),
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

/// `ethos = { ethics = { "ethic_x" ... } pops = { n ... } }`: pops per ethic.
fn pop_ethos(g: &Block) -> Vec<(String, f64)> {
    let (Some(names), Some(pops)) = (
        g.path_block(&["ethos", "ethics"]),
        g.path_block(&["ethos", "pops"]),
    ) else {
        return Vec::new();
    };
    names
        .items_str()
        .into_iter()
        .map(String::from)
        .zip(pops.items_f64())
        .collect()
}

/// `wanted_factions = { wanted_factions = { { type="x" } { faction=60 } ... } pops = { n ... } }`:
/// the pops wanting a faction type the empire doesn't have yet (the `type` entries).
fn wanted_new_factions(g: &Block) -> Vec<(String, f64)> {
    let (Some(list), Some(pops)) = (
        g.path_block(&["wanted_factions", "wanted_factions"]),
        g.path_block(&["wanted_factions", "pops"]),
    ) else {
        return Vec::new();
    };
    list.item_blocks()
        .zip(pops.items_f64())
        .filter_map(|(w, n)| w.string("type").map(|t| (t, n)))
        .collect()
}

/// A colony's pops: `num_pops`. Saves from before 4.6 have no `num_pops` on
/// colonies or countries, so there it's the sum of
/// `species_information.<species>.num_pops`, which equals `num_pops` on every
/// colony of 4.6 saves. 4.6 saves are read as recorded.
pub(crate) fn colony_pops(ctx: &Ctx, col: &Block) -> Option<f64> {
    col.f64("num_pops").or_else(|| {
        if !ctx.before_4_6() {
            return None;
        }
        col.block("species_information").map(|info| {
            info.fields
                .iter()
                .filter_map(|f| f.value.as_block())
                .map(|b| b.f64("num_pops").unwrap_or(0.0))
                .sum()
        })
    })
}

/// The zone with id `id` (`zones.<id>`), or None for an empty slot.
fn zone_info(ctx: &Ctx, id: Option<u64>) -> Result<Option<ZoneInfo>> {
    let Some(zid) = id.map(ZoneId).and_then(ZoneId::some) else {
        return Ok(None);
    };
    Ok(match block_of(ctx.zones.get(zid)?) {
        Some(z) => Some(ZoneInfo {
            id: zid,
            zone: z.string("type").unwrap_or_default(),
            buildings: building_types(ctx, z.block("buildings"))?,
        }),
        None => None,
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
                    // A queued zone also names its district, by id: the zone is
                    // what gets built.
                    if f.key == "buildable_zone" {
                        if let Some(zone) = b.string("zone") {
                            return Some(zone);
                        }
                    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamestate::Gamestate;
    use crate::version::GameVersion;

    const V45: &str = "Cygnus v4.5.4";
    const V46: &str = "Corona Borealis v4.6.2";
    const NO_QUEUE: &str = "construction={ queue_mgr={ queues={ } } item_mgr={ items={ } } }";

    /// A one-colony save. `districts` and `extra` are spliced in, so one test can
    /// write districts the 4.5 way and another the 4.6 way.
    fn save(colony_pops: &str, districts: &str, extra: &str) -> Gamestate {
        save_with(colony_pops, districts, extra, "", NO_QUEUE)
    }

    /// [`save`] with the planet's own fields and the construction section given.
    fn save_with(
        colony_pops: &str,
        districts: &str,
        extra: &str,
        planet: &str,
        construction: &str,
    ) -> Gamestate {
        let src = format!(
            "colony={{ 5={{ carrier={{ type=planet reference=7 }} districts={{ 0 1 }} {colony_pops} species_information={{ 11={{ num_pops=300 }} 12={{ num_pops=50.5 }} }} }} }}\n\
             planets={{ planet={{ 7={{ name={{ key=\"NAME_Test\" }} planet_size=12 {planet} }} }} }}\n\
             pop_groups={{ }}\n\
             pop_jobs={{ }}\n\
             districts={{ {districts} }}\n\
             {extra}\n\
             zones={{ 0={{ type=\"zone_default\" buildings={{ 2 }} }} 1={{ type=\"zone_mining\" }} }}\n\
             buildings={{ 2={{ type=\"building_capital\" position=0 }} }}\n\
             {construction}\n\
             galactic_object={{ }}\n\
             fleet={{ }}\n\
             ships={{ }}\n\
             ship_design={{ }}\n\
             starbase_mgr={{ starbases={{ }} }}\n\
             species_db={{ }}\n\
             leaders={{ }}\n\
             country={{ 0={{ owned_planets={{ 5 }} }} }}\n"
        );
        Gamestate::new(src.into_bytes()).unwrap()
    }

    fn the_planet(gs: &Gamestate, version: &str) -> Planet {
        let ctx = Ctx::new(gs, GameVersion::parse(version)).unwrap();
        let country = gs.parse_path(&["country", "0"]).unwrap().unwrap();
        let mut ps = planets(&ctx, country.as_block().unwrap()).unwrap();
        assert_eq!(ps.len(), 1);
        ps.remove(0)
    }

    /// (district, zones filled, slots, zone types)
    fn districts_of(p: &Planet) -> Vec<(String, usize, usize, Vec<String>)> {
        p.districts
            .iter()
            .map(|d| {
                (
                    d.district.clone(),
                    d.slots.iter().filter(|s| s.zone.is_some()).count(),
                    d.slots.len(),
                    d.slots
                        .iter()
                        .filter_map(|s| s.zone.as_ref().map(|z| z.zone.clone()))
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn districts_before_4_6_list_their_zones() {
        // 4.5: no zone_slots anywhere; a district lists zones, 4294967295 for an empty slot
        let gs = save(
            "",
            "0={ zones={ 0 4294967295 } type=\"district_city\" level=3 } 1={ zones={ 1 } type=\"district_mining\" level=1 }",
            "",
        );
        let p = the_planet(&gs, V45);
        assert_eq!(
            districts_of(&p),
            [
                ("district_city".into(), 1, 2, vec!["zone_default".into()]),
                ("district_mining".into(), 1, 1, vec!["zone_mining".into()]),
            ]
        );
        let capital = p.districts[0].slots[0].zone.as_ref().unwrap();
        assert_eq!(capital.buildings, ["building_capital"]);
        assert!(p.districts[0]
            .slots
            .iter()
            .all(|s| s.id.is_none() && s.slot.is_none()));
        // no num_pops on the colony: the species' pops add up to it
        assert_eq!(p.num_pops, Some(350.5));
    }

    #[test]
    fn districts_from_4_6_go_through_zone_slots() {
        let gs = save(
            "num_pops=999",
            "0={ zone_slots={ 100 101 } type=\"district_city\" level=3 } 1={ zone_slots={ 102 } type=\"district_mining\" level=1 }",
            "zone_slots={ 100={ zone_slot=\"slot_city_government\" zone=0 } 101={ zone_slot=\"slot_city_x\" zone=4294967295 } 102={ zone_slot=\"slot_mining\" zone=1 } }",
        );
        let p = the_planet(&gs, V46);
        assert_eq!(
            districts_of(&p),
            [
                ("district_city".into(), 1, 2, vec!["zone_default".into()]),
                ("district_mining".into(), 1, 1, vec!["zone_mining".into()]),
            ]
        );
        let first = &p.districts[0].slots[0];
        assert_eq!(first.id, Some(ZoneSlotId(100)));
        assert_eq!(first.slot.as_deref(), Some("slot_city_government"));
        // the save's own num_pops wins when it's there
        assert_eq!(p.num_pops, Some(999.0));
    }

    #[test]
    fn pops_in_4_6_saves_are_as_recorded() {
        // a 4.6 save without num_pops on the colony: no sum stands in for it
        let gs = save(
            "",
            "0={ zone_slots={ 100 } type=\"district_city\" level=1 } 1={ zone_slots={ } type=\"district_mining\" level=1 }",
            "zone_slots={ 100={ zone_slot=\"slot_city_government\" zone=0 } }",
        );
        assert_eq!(the_planet(&gs, V46).num_pops, None);
    }

    #[test]
    fn without_a_version_number_the_save_itself_decides() {
        let old = save(
            "",
            "0={ zones={ 0 } type=\"district_city\" level=1 } 1={ zones={ 1 } type=\"district_mining\" level=1 }",
            "",
        );
        assert_eq!(the_planet(&old, "unknown").districts[0].slots.len(), 1);
        let new = save(
            "",
            "0={ zone_slots={ 100 } type=\"district_city\" level=1 } 1={ zone_slots={ } type=\"district_mining\" level=1 }",
            "zone_slots={ 100={ zone_slot=\"slot_city_government\" zone=0 } }",
        );
        let p = the_planet(&new, "unknown");
        assert_eq!(p.districts[0].slots[0].id, Some(ZoneSlotId(100)));
        // read as 4.6: no sum stands in for the missing num_pops
        assert_eq!(p.num_pops, None);
    }

    #[test]
    fn a_4_6_save_without_zone_slots_is_an_error_as_before() {
        let gs = save(
            "",
            "0={ zones={ 0 } type=\"district_city\" level=1 } 1={ zones={ 1 } type=\"district_mining\" level=1 }",
            "",
        );
        let e = Ctx::new(&gs, GameVersion::parse(V46))
            .err()
            .expect("an error");
        assert!(e.to_string().contains("zone_slots"), "{e}");
    }

    #[test]
    fn a_queued_zone_is_named_by_its_zone() {
        let queue = "construction={ queue_mgr={ queues={ 9={ items={ 20 21 } } } } item_mgr={ items={ \
            20={ queue=9 progress=10 progress_needed=360 resources={ minerals=650 } buildable_zone={ zone=\"zone_industrial\" planet=7 district=16777330 zone_slot=2 } } \
            21={ queue=9 progress=0 progress_needed=360 buildable_planet_building={ building=\"building_foundry_1\" planet=7 zone=0 } } } } }";
        for v in [V45, V46] {
            let districts = if v == V45 {
                "0={ zones={ 0 } type=\"district_city\" level=1 } 1={ zones={ 1 } type=\"district_mining\" level=1 }"
            } else {
                "0={ zone_slots={ 100 } type=\"district_city\" level=1 } 1={ zone_slots={ 101 } type=\"district_mining\" level=1 }"
            };
            let extra = if v == V45 {
                ""
            } else {
                "zone_slots={ 100={ zone_slot=\"a\" zone=0 } 101={ zone_slot=\"b\" zone=1 } }"
            };
            let gs = save_with("", districts, extra, "build_queue=9", queue);
            let p = the_planet(&gs, v);
            let built: Vec<(&str, &str)> = p
                .construction
                .iter()
                .map(|c| (c.kind.as_str(), c.what.as_str()))
                .collect();
            assert_eq!(
                built,
                [
                    ("buildable_zone", "zone_industrial"),
                    ("buildable_planet_building", "building_foundry_1"),
                ],
                "{v}"
            );
        }
    }
}
