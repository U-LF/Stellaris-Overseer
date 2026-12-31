//! Fleets, stations and starbases.

use std::collections::{BTreeMap, HashMap, HashSet};

use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::ids::*;
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::economy::resource_map;
use super::empires::DesignInfo;
use super::planets::{block_of, construction_queue, system_ref};
use super::Ctx;
use crate::gamestate::Gamestate;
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
    let mut designs: HashMap<u64, DesignInfo> = HashMap::new();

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
        let mut loadouts: Vec<ShipLoadout> = Vec::new();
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
            let design = s
                .path(&["ship_design_implementation", "design"])
                .and_then(Node::as_u64);
            let (name, stage) = match design {
                Some(d) => {
                    if let std::collections::hash_map::Entry::Vacant(slot) = designs.entry(d) {
                        slot.insert(DesignInfo::read(ctx, ShipDesignId(d))?);
                    }
                    (designs[&d].name.clone(), designs[&d].stage(stage))
                }
                None => (None, DesignInfo::default().stage(stage)),
            };
            *ship_counts.entry(stage.size.clone()).or_insert(0) += 1;
            let ship = s.get("name").and_then(NameTemplate::from_node);
            // two saved designs that are the same in every way are one to the player;
            // the same name with other parts (an older version) is a row of its own
            match loadouts.iter_mut().find(|l| {
                l.name == name && l.size == stage.size && l.components == stage.components
            }) {
                Some(l) => l.ships.push(ship),
                None => loadouts.push(ShipLoadout {
                    name,
                    size: stage.size,
                    components: stage.components,
                    ships: vec![ship],
                }),
            }
        }
        // most ships first, ties in the order the fleet lists them
        loadouts.sort_by_key(|l| std::cmp::Reverse(l.ships.len()));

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
            loadouts,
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
        let level = b.string("level");
        let waystation = level.as_deref().is_some_and(|l| l.contains("waystation"));
        // an arkship moves, so no system lists it: it is where its ship is
        let nomad = super::territory::nomad_station(level.as_deref());
        let ship = match nomad {
            true => block_of(ctx.ships.get(station)?),
            false => None,
        };
        let system_id = system_id.or_else(|| {
            let origin = ship.as_ref()?.path(&["coordinate", "origin"])?.as_u64()?;
            (origin != u64::from(u32::MAX)).then_some(origin)
        });
        let star_class = match system_id.filter(|_| waystation) {
            Some(sys) => {
                block_of(ctx.systems.get(sys.to_string())?).and_then(|s| s.string("star_class"))
            }
            None => None,
        };
        out.push(Starbase {
            id: StarbaseId(id),
            system: system_ref(ctx, system_id)?,
            level,
            starbase_type: b.string("type"),
            modules: slot_values("modules"),
            buildings: slot_values("buildings"),
            station_ship: Some(ShipId(station)),
            defense_platforms: plat_count,
            defense_platform_power: plat_power,
            construction,
            stock: ship
                .as_ref()
                .filter(|_| waystation)
                .and_then(|s| s.block("resources"))
                .map(resource_map)
                .unwrap_or_default(),
            fill: waystation
                .then(|| {
                    b.path(&["variables", "waystation_collection_fill"])?
                        .as_f64()
                })
                .flatten(),
            // the networks are a list of their own: see `waylines`
            network: None,
            star_class,
        });
    }
    Ok(out)
}

/// Which wayline each waystation is on: `waystation_networks.<id>.waystations` lists them.
pub fn waylines(gs: &Gamestate, starbases: &mut [Starbase]) -> Result<()> {
    let nomad = |s: &Starbase| super::territory::nomad_station(s.level.as_deref());
    if !starbases.iter().any(nomad) {
        return Ok(());
    }
    let Some(db) = gs.optional_database(&["waystation_networks"])? else {
        return Ok(());
    };
    for key in db.keys() {
        let (Ok(id), Some(b)) = (key.parse::<u64>(), block_of(db.get(key)?)) else {
            continue;
        };
        let on: Vec<u64> = (b.block("waystations").map(|w| w.items_u64())).unwrap_or_default();
        for s in starbases.iter_mut().filter(|s| on.contains(&s.id.0)) {
            s.network = Some(id);
        }
    }
    Ok(())
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// Country 3 is a nomad: a waystation in system 5 beside country 1's outpost, one alone in
    /// system 6, and an arkship passing through system 7.
    const NOMAD: &str = "colony={ }\n\
        planets={ planet={ } }\n\
        pop_groups={ }\n\
        pop_jobs={ }\n\
        districts={ }\n\
        zone_slots={ }\n\
        zones={ }\n\
        buildings={ }\n\
        construction={ queue_mgr={ queues={ } } item_mgr={ items={ } } }\n\
        galactic_object={ 5={ name={ key=\"A\" } starbases={ 90 40 } } 6={ name={ key=\"B\" } starbases={ 41 } } 7={ name={ key=\"C\" } } }\n\
        fleet={ 1={ ship_class=shipclass_starbase properties={ station=yes } ships={ 11 } } 2={ ship_class=shipclass_starbase properties={ station=yes } ships={ 12 } } 3={ ship_class=shipclass_starbase properties={ station=yes } ships={ 13 } } 4={ ship_class=shipclass_starbase properties={ station=yes } ships={ 14 } } }\n\
        ships={ 11={ fleet=1 } 12={ fleet=2 coordinate={ x=0 y=0 origin=5 } resources={ minerals=1000 alloys=505.5 } } 13={ fleet=3 coordinate={ x=0 y=0 origin=6 } } 14={ fleet=4 coordinate={ x=0 y=0 origin=7 } resources={ energy=9 } } }\n\
        ship_design={ }\n\
        starbase_mgr={ starbases={ 90={ level=\"starbase_level_outpost\" station=11 } 40={ level=\"starbase_level_waystation_1\" station=12 modules={ 0=waystation_mining_module } variables={ waystation_collection_fill=1 } } 41={ level=\"starbase_level_waystation_2\" station=13 } 42={ level=\"starbase_level_civilian_arkship_1\" station=14 } } }\n\
        species_db={ }\n\
        leaders={ }\n\
        waystation_networks={ 0={ waystations={ 40 41 } } }\n\
        country={ 1={ fleets_manager={ owned_fleets={ { fleet=1 } } } } 3={ is_nomadic=yes fleets_manager={ owned_fleets={ { fleet=2 } { fleet=3 } { fleet=4 } } } } }\n";

    #[test]
    fn waystations_hold_what_they_collect() {
        let gs = Gamestate::new(NOMAD.as_bytes().to_vec()).unwrap();
        let ctx = Ctx::new(&gs, GameVersion::parse("Corona Borealis v4.6.2")).unwrap();
        let country = gs.parse_path(&["country", "3"]).unwrap().unwrap();
        let mut r = fleets_and_starbases(&ctx, country.as_block().unwrap()).unwrap();
        waylines(&gs, &mut r.starbases).unwrap();
        let by_id = |id| r.starbases.iter().find(|s| s.id == StarbaseId(id)).unwrap();
        let system = |id| by_id(id).system.as_ref().map(|s| s.id.0);

        let way = by_id(40);
        assert_eq!(way.stock["minerals"], 1000.0);
        assert_eq!(way.stock["alloys"], 505.5);
        assert_eq!((way.fill, way.network), (Some(1.0), Some(0)));
        assert_eq!(system(40), Some(5));
        assert!(by_id(41).stock.is_empty() && by_id(41).network == Some(0));
        // an arkship isn't in any system's list: its ship says where it is, and what that
        // carries is no waystation's stockpile
        assert_eq!(system(42), Some(7));
        assert!(by_id(42).stock.is_empty() && by_id(42).fill.is_none());
    }

    #[test]
    fn nomads_never_own_a_system() {
        use super::super::territory::{bodies, nomad_station, owners_for_tests};
        assert!(nomad_station(Some("starbase_level_waystation_1")));
        assert!(nomad_station(Some("starbase_level_civilian_arkship_1")));
        assert!(!nomad_station(Some("starbase_level_outpost")) && !nomad_station(None));
        let gs = Gamestate::new(NOMAD.as_bytes().to_vec()).unwrap();
        let ctx = Ctx::new(&gs, GameVersion::parse("Corona Borealis v4.6.2")).unwrap();
        // 5 is the outpost's, although the waystation has the lower id; 6 and 7 are nobody's
        assert_eq!(
            owners_for_tests(&gs, &ctx).unwrap(),
            BTreeMap::from([(5u64, 1u64)])
        );
        let country = gs.parse_path(&["country", "3"]).unwrap().unwrap();
        let r = fleets_and_starbases(&ctx, country.as_block().unwrap()).unwrap();
        assert_eq!(r.starbases.len(), 3);
        let (mine, _, sites) = bodies(&gs, &ctx, 3, &r.starbases).unwrap();
        assert!(mine.is_empty(), "a nomad has no territory");
        assert!(sites.iter().all(|s| s.owner == 3) && !sites.is_empty());
    }

    /// Ships 1 and 2 fly one design saved twice, 3 an older version under the same name, 4 is a
    /// bio-ship grown to its second stage, and the design of 5 is gone.
    #[test]
    fn a_fleet_groups_its_ships_by_what_they_carry() {
        const SAVE: &str = r#"
            colony={ } planets={ planet={ } } pop_groups={ } pop_jobs={ } districts={ } zone_slots={ }
            zones={ } buildings={ } construction={ queue_mgr={ queues={ } } item_mgr={ items={ } } }
            galactic_object={ } starbase_mgr={ starbases={ } } species_db={ } leaders={ }
            ships={
                1={ name={ key="One" } ship_design_implementation={ design=10 growth_stage=0 } }
                2={ name={ key="Two" } ship_design_implementation={ design=11 growth_stage=0 } }
                3={ name={ key="Three" } ship_design_implementation={ design=12 growth_stage=0 } }
                4={ name={ key="Four" } ship_design_implementation={ design=13 growth_stage=1 } }
                5={ name={ key="Five" } ship_design_implementation={ design=99 growth_stage=0 } }
            }
            ship_design={
                10={ name={ key="Lance" } growth_stages={ { ship_size="corvette"
                    section={ template="A" component={ slot="G1" template="LASER_2" } } required_component="DRIVE" } } }
                11={ name={ key="Lance" } growth_stages={ { ship_size="corvette"
                    section={ template="A" component={ slot="G1" template="LASER_2" } } required_component="DRIVE" } } }
                12={ name={ key="Lance" } growth_stages={ { ship_size="corvette"
                    section={ template="A" component={ slot="G1" template="LASER_1" } } required_component="DRIVE" } } }
                13={ name={ key="Maw" } growth_stages={
                    { ship_size="mauler_stage_1" required_component="SMALL" }
                    { ship_size="mauler_stage_2" required_component="BIG" } } }
            }
            fleet={ 7={ ships={ 3 1 2 4 5 } ship_class="shipclass_military" } }
            country={ 0={ type="default" fleets_manager={ owned_fleets={ { fleet=7 } } } } }"#;
        let gs = Gamestate::new(SAVE.as_bytes().to_vec()).unwrap();
        let ctx = Ctx::new(&gs, GameVersion::parse("Corona Borealis v4.6.2")).unwrap();
        let country = gs.parse_path(&["country", "0"]).unwrap().unwrap();
        let r = fleets_and_starbases(&ctx, country.as_block().unwrap()).unwrap();
        let rows: Vec<_> = (r.fleets[0].loadouts.iter())
            .map(|l| {
                let name = l.name.as_ref().map_or("", |n| n.key.as_str());
                (name, l.size.as_str(), l.components.join(" "), l.ships.len())
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("Lance", "corvette", "LASER_2 DRIVE".to_string(), 2),
                ("Lance", "corvette", "LASER_1 DRIVE".to_string(), 1),
                ("Maw", "mauler_stage_2", "BIG".to_string(), 1),
                ("", "unknown", String::new(), 1),
            ]
        );
    }
}
