//! Fleets, stations and starbases.

use std::collections::{BTreeMap, HashMap, HashSet};

use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::ids::*;
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::planets::{block_of, construction_queue, system_ref};
use super::Ctx;
use crate::model::*;

pub struct FleetsResult {
    pub fleets: Vec<Fleet>,
    pub stations: BTreeMap<String, usize>,
    pub starbases: Vec<Starbase>,
}

struct StationFleet {
    ship_class: String,
    ships: Vec<u64>,
    system: Option<u64>,
    military_power: f64,
}

pub fn owned_fleet_ids(country: &Block) -> Vec<FleetId> {
    country
        .path_block(&["fleets_manager", "owned_fleets"])
        .map(|b| {
            b.item_blocks()
                .filter_map(|x| x.u64("fleet"))
                .map(FleetId)
                .collect()
        })
        .unwrap_or_default()
}

fn order_of(f: &Block) -> Option<FleetOrder> {
    let co = f.block("current_order")?;
    let first = co.fields.first()?;
    let mut details = Vec::new();
    let mut sub_order = None;
    if let Some(b) = first.value.as_block() {
        for field in &b.fields {
            match (&field.value, field.key.as_str()) {
                (Node::Block(sb), "sub_order") => {
                    if let Some(s) = sb.fields.first() {
                        sub_order = Some(s.key.clone());
                    }
                }
                (Node::Scalar(s), k)
                    if matches!(
                        k,
                        "type"
                            | "target"
                            | "megastructure"
                            | "planet"
                            | "archaeological_site"
                            | "progress"
                            | "in_progress"
                    ) =>
                {
                    details.push((k.to_string(), s.text.clone()));
                }
                _ => {}
            }
        }
    }
    Some(FleetOrder {
        order: first.key.clone(),
        sub_order,
        details,
    })
}

pub fn fleets_and_starbases(ctx: &Ctx, country: &Block) -> Result<FleetsResult> {
    let mut fleets = Vec::new();
    let mut stations: BTreeMap<String, usize> = BTreeMap::new();
    let mut station_fleets: Vec<StationFleet> = Vec::new();
    let mut design_size: HashMap<u64, Vec<String>> = HashMap::new();

    for fid in owned_fleet_ids(country) {
        let Some(f) = block_of(ctx.fleets.get(fid)?) else {
            ctx.note(format!(
                "fleet {fid} listed in owned_fleets but not found in `fleet`"
            ));
            continue;
        };
        let ship_class = f.string("ship_class");
        let props = f.block("properties");
        let is_station = props.and_then(|p| p.bool("station")).unwrap_or(false);
        let is_civilian = props.and_then(|p| p.bool("civilian")).unwrap_or(false);
        let ship_ids = f.block("ships").map(|b| b.items_u64()).unwrap_or_default();
        let system = f
            .path(&["movement_manager", "coordinate", "origin"])
            .and_then(Node::as_u64);

        if is_station {
            let cls = ship_class.clone().unwrap_or_else(|| "unknown".into());
            *stations.entry(cls.clone()).or_insert(0) += 1;
            station_fleets.push(StationFleet {
                ship_class: cls,
                ships: ship_ids,
                system,
                military_power: f.f64("military_power").unwrap_or(0.0),
            });
            continue;
        }

        let mut ship_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut admiral = None;
        for sid in &ship_ids {
            let Some(s) = block_of(ctx.ships.get(ShipId(*sid))?) else {
                continue;
            };
            if admiral.is_none() {
                admiral = s.u64("leader").map(LeaderId).and_then(LeaderId::some);
            }
            // bio-ships grow: the ship's own growth_stage picks the design stage
            let stage = s
                .path(&["ship_design_implementation", "growth_stage"])
                .and_then(Node::as_u64)
                .unwrap_or(0) as usize;
            let size = match s
                .path(&["ship_design_implementation", "design"])
                .and_then(Node::as_u64)
            {
                Some(d) => {
                    if let std::collections::hash_map::Entry::Vacant(slot) = design_size.entry(d) {
                        let v = block_of(ctx.designs.get(ShipDesignId(d))?)
                            .and_then(|b| {
                                b.block("growth_stages").map(|g| {
                                    g.item_blocks()
                                        .map(|st| st.string("ship_size").unwrap_or_default())
                                        .collect()
                                })
                            })
                            .unwrap_or_default();
                        slot.insert(v);
                    }
                    let v = &design_size[&d];
                    v.get(stage)
                        .or_else(|| v.first())
                        .filter(|s| !s.is_empty())
                        .cloned()
                }
                None => None,
            };
            *ship_counts
                .entry(size.unwrap_or_else(|| "unknown".into()))
                .or_insert(0) += 1;
        }

        let location = system_ref(ctx, system)?;
        let destination = match location {
            Some(_) => None,
            None => system_ref(
                ctx,
                f.path(&["movement_manager", "target_coordinate", "origin"])
                    .and_then(Node::as_u64),
            )?,
        };
        fleets.push(Fleet {
            id: fid,
            name: f.get("name").and_then(NameTemplate::from_node),
            kind: if is_civilian {
                FleetKind::Civilian
            } else {
                FleetKind::Military
            },
            ship_class,
            location,
            destination,
            ship_count: ship_ids.len(),
            ship_counts,
            military_power: f.f64("military_power"),
            hit_points: f.f64("hit_points"),
            admiral,
            order: order_of(&f),
            stance: f.string("fleet_stance"),
        });
    }

    let starbases = starbases(ctx, &station_fleets)?;
    Ok(FleetsResult {
        fleets,
        stations,
        starbases,
    })
}

fn starbases(ctx: &Ctx, station_fleets: &[StationFleet]) -> Result<Vec<Starbase>> {
    let owned_station_ships: HashSet<u64> = station_fleets
        .iter()
        .filter(|s| s.ship_class == "shipclass_starbase")
        .flat_map(|s| s.ships.iter().copied())
        .collect();
    if owned_station_ships.is_empty() {
        return Ok(Vec::new());
    }

    // Platforms per system.
    let mut platforms: HashMap<u64, (usize, f64)> = HashMap::new();
    for s in station_fleets
        .iter()
        .filter(|s| s.ship_class == "shipclass_military_station")
    {
        if let Some(sys) = s.system {
            let e = platforms.entry(sys).or_insert((0, 0.0));
            e.0 += s.ships.len();
            e.1 += s.military_power;
        }
    }

    // starbase id -> system id, from galactic_object.<id>.starbases.
    let mut starbase_system: HashMap<u64, u64> = HashMap::new();
    for key in ctx.systems.keys() {
        let Some(raw) = ctx.systems.raw(key) else {
            continue;
        };
        if !contains(raw, b"starbases") {
            continue;
        }
        if let (Ok(sys), Some(b)) = (key.parse::<u64>(), block_of(ctx.systems.get(key)?)) {
            for sb in b
                .block("starbases")
                .map(|x| x.items_u64())
                .unwrap_or_default()
            {
                starbase_system.insert(sb, sys);
            }
        }
    }

    let mut out = Vec::new();
    for key in ctx.starbases.keys() {
        let Some(b) = block_of(ctx.starbases.get(key)?) else {
            continue;
        };
        let Some(station) = b.u64("station") else {
            continue;
        };
        if !owned_station_ships.contains(&station) {
            continue;
        }
        let id: u64 = key.parse().unwrap_or(0);
        let system_id = starbase_system.get(&id).copied();
        let slot_values = |k: &str| -> Vec<String> {
            b.block(k)
                .map(|m| {
                    m.fields
                        .iter()
                        .filter_map(|f| f.value.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let (plat_count, plat_power) = system_id
            .and_then(|s| platforms.get(&s).copied())
            .unwrap_or((0, 0.0));
        let (construction, _) = match b.u64("build_queue") {
            Some(q) => construction_queue(ctx, ConstructionQueueId(q))?,
            None => (Vec::new(), None),
        };
        out.push(Starbase {
            id: StarbaseId(id),
            system: system_ref(ctx, system_id)?,
            level: b.string("level"),
            starbase_type: b.string("type"),
            modules: slot_values("modules"),
            buildings: slot_values("buildings"),
            station_ship: Some(ShipId(station)),
            defense_platforms: plat_count,
            defense_platform_power: plat_power,
            construction,
        });
    }
    Ok(out)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamestate::Gamestate;
    use crate::version::GameVersion;

    /// Fleet 1 is between systems on its way to system 5; fleet 2 sits in system 5
    /// with a target set, and must not get a destination.
    const SAVE: &str = "colony={ }\n\
        planets={ planet={ } }\n\
        pop_groups={ }\n\
        pop_jobs={ }\n\
        districts={ }\n\
        zone_slots={ }\n\
        zones={ }\n\
        buildings={ }\n\
        construction={ queue_mgr={ queues={ } } item_mgr={ items={ } } }\n\
        galactic_object={ 5={ name={ key=\"NAME_Sol\" } } 6={ name={ key=\"NAME_Vega\" } } }\n\
        fleet={\n\
          1={ name={ key=\"Scout\" } movement_manager={ coordinate={ x=-266.3 y=-87.0 origin=4294967295 } target_coordinate={ x=19.9 y=-21.9 origin=5 } state=move_galaxy } }\n\
          2={ name={ key=\"Home\" } movement_manager={ coordinate={ x=1 y=2 origin=5 } target_coordinate={ x=3 y=4 origin=6 } state=move_idle } }\n\
        }\n\
        ships={ }\n\
        ship_design={ }\n\
        starbase_mgr={ starbases={ } }\n\
        species_db={ }\n\
        leaders={ }\n\
        country={ 0={ fleets_manager={ owned_fleets={ { fleet=1 } { fleet=2 } } } } }\n";

    #[test]
    fn a_fleet_between_systems_shows_where_it_is_going() {
        let gs = Gamestate::new(SAVE.as_bytes().to_vec()).unwrap();
        let ctx = Ctx::new(&gs, GameVersion::parse("Corona Borealis v4.6.2")).unwrap();
        let country = gs.parse_path(&["country", "0"]).unwrap().unwrap();
        let r = fleets_and_starbases(&ctx, country.as_block().unwrap()).unwrap();
        let by_id = |id| r.fleets.iter().find(|f| f.id == FleetId(id)).unwrap();

        let moving = by_id(1);
        assert!(moving.location.is_none());
        let d = moving.destination.as_ref().unwrap();
        assert_eq!(d.id, SystemId(5));
        assert_eq!(d.name.as_ref().unwrap().key, "NAME_Sol");

        let home = by_id(2);
        assert_eq!(home.location.as_ref().unwrap().id, SystemId(5));
        assert!(
            home.destination.is_none(),
            "a fleet in a system has no destination"
        );
    }
}
