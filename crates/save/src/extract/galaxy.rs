//! The whole galaxy for the map: every system with its lanes, claims and
//! shortcuts, nebulae, every fleet, starbase, colony, megastructure and dig
//! site, and what each country is (type, name, colours, capital, war plans).
//! Fields are documented in docs/save-format.md ("The galaxy map").

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::planets::{block_of, colony_pops};
use super::Ctx;
use crate::gamestate::Gamestate;
use crate::loader::LoadedSave;

/// `4294967295`: the save's "none" id.
const NONE_ID: u64 = u32::MAX as u64;

fn some_id(v: Option<u64>) -> Option<u64> {
    v.filter(|&x| x != NONE_ID)
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Galaxy {
    pub systems: Vec<GSystem>,
    pub nebulae: Vec<GNebula>,
    pub bypasses: Vec<GBypass>,
    pub countries: BTreeMap<u64, GCountry>,
    pub fleets: Vec<GFleet>,
    pub starbases: Vec<GStarbase>,
    /// planet id → its colony.
    pub colonies: BTreeMap<u64, GColony>,
    pub megastructures: Vec<GMega>,
    pub sites: Vec<GSite>,
    /// planet id → system id, for every planet a system lists.
    pub planet_system: BTreeMap<u64, u64>,
    /// `galactic_community.members`
    pub community: Vec<u64>,
    /// The player's own facts that creature options depend on.
    pub player: GPlayer,
    /// Who closed borders to whom, who rivals whom, alliances.
    pub relations: GRelations,
    /// Ships of the countries that are not empires (space creatures, guardians...), and of
    /// the marauder clans and fallen empires.
    pub creature_ships: BTreeMap<u64, GShip>,
    /// Their ship designs.
    pub creature_designs: BTreeMap<u64, GDesign>,
    /// What the map's country knows of the galaxy: its fog of war.
    pub sight: GSight,
    /// The hive fragment that would wake (`saved_event_target` named `strongest_fragment`).
    pub strongest_fragment: Option<u64>,
    /// Fleets left guarding Last Thought, the system between the hive fragments (those of the
    /// country `saved_event_target` names `fallen_empire_hive_forgotten`).
    pub last_thought_guards: Option<usize>,
    /// Digs, anomalies, rifts, projects and the scientists for them.
    pub science: super::science::GScience,
}

/// What the map's country knows of the galaxy, as the game keeps it on that country.
#[derive(Debug, Clone, Serialize, Default)]
pub struct GSight {
    /// The save had the fields (every save tried does; false keeps the whole galaxy in view).
    pub read: bool,
    /// `terra_incognita.systems`: the systems out of its terra incognita, explored or charted.
    pub charted: Vec<u64>,
    /// `highest_intel_level`, by system id: the best intel it ever had on each system
    /// (0 unexplored, 1 low: how many planets, 2 medium: planet types, 3 high: fleet
    /// movement, 4 full).
    pub best: Vec<u8>,
    /// `intel_level`, by system id: its intel on each system now.
    pub now: Vec<u8>,
    /// `sensor_range_fleets`: the fleets its sensors see now, its own included.
    pub fleets: Vec<u64>,
    /// `intel[]`: hostile fleets it last saw, by system.
    pub hostiles: Vec<GSeen>,
}

/// A hostile fleet as it was last seen (`intel[].hostile[]`).
#[derive(Debug, Clone, Serialize, Default)]
pub struct GSeen {
    /// `intel[].object`
    pub system: u64,
    pub owner: u64,
    /// `military_power` when last seen.
    pub power: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GRelations {
    /// (owner, country): `owner` keeps its borders closed to `country`.
    pub closed: Vec<(u64, u64)>,
    /// (owner, country, date): a truce keeps `owner`'s borders open to `country` until then.
    pub held_open: Vec<(u64, u64, String)>,
    /// (owner, country): `owner` rivals `country`.
    pub rivals: Vec<(u64, u64)>,
    /// Pairs in an alliance (lower id first).
    pub alliances: Vec<(u64, u64)>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GShip {
    pub design: Option<u64>,
    pub hull: f64,
    pub armor: f64,
    pub shield: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GDesign {
    pub size: Option<String>,
    /// Component templates in its sections plus its required components.
    pub components: Vec<String>,
}

/// Country types that are empires or their stand-ins, not space creatures.
pub const EMPIRE_TYPES: &[&str] = &[
    "default",
    "fallen_empire",
    "awakened_fallen_empire",
    "primitive",
    "enclave",
    "caravaneer_fleet",
    "caravaneer_home",
    "enclave_mercenary",
    "mindwarden_enclave",
    "global_event",
    "shroud",
    "mirrored_country",
    "neutral_faction",
    "faction",
    "lured_fauna_faction",
    "drone_faction",
    "enigmatic_cache",
    "dormant_marauders",
    "ruined_marauders",
    "awakened_marauders",
    "marauder_raiders",
];

#[derive(Debug, Clone, Serialize, Default)]
pub struct GSystem {
    pub id: u64,
    pub name: Option<NameTemplate>,
    /// Map position: `coordinate.x` negated (the game draws x mirrored), `coordinate.y`.
    pub x: f64,
    pub y: f64,
    pub star_class: Option<String>,
    /// `hyperlane`: (to, length).
    pub lanes: Vec<(u64, f64)>,
    pub bypasses: Vec<u64>,
    pub planets: Vec<u64>,
    pub starbases: Vec<u64>,
    /// `flags` keys.
    pub flags: Vec<String>,
    pub claims: Vec<GClaim>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GClaim {
    pub owner: u64,
    /// How many times it has been claimed.
    pub claims: f64,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GNebula {
    pub name: Option<NameTemplate>,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub systems: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GBypass {
    pub id: u64,
    /// `type`: wormhole, gateway, lgate, relay_bypass, shroud_tunnel...
    pub kind: String,
    pub system: Option<u64>,
    pub linked_to: Option<u64>,
    /// `active`: false only when the save says `active=no`.
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GCountry {
    pub id: u64,
    /// `type`: default, fallen_empire, dormant_marauders, a creature type...
    pub kind: String,
    pub name: Option<NameTemplate>,
    pub personality: Option<String>,
    /// The planet its capital colony is on (`capital` is a colony id from 4.6 on).
    pub capital_planet: Option<u64>,
    pub starting_system: Option<u64>,
    /// `flag.colors`
    pub colors: Vec<String>,
    pub fleets: Vec<u64>,
    /// `ai.prepare_war=yes`: the war it is getting ready for.
    pub war_plan: Option<WarPlan>,
    /// `tech_status.technology` (regular, fallen and awakened empires only).
    pub techs: Vec<String>,
    /// `military_power`
    pub military_power: Option<f64>,
    /// Fallen and awakened empires only: their ways, and their dealings with the map's country.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallen: Option<GFallen>,
}

/// What the save records about a fallen or awakened empire beyond any other country.
#[derive(Debug, Clone, Serialize, Default)]
pub struct GFallen {
    /// `flags` keys (which hive fragment it is, the machine's roll at game start...).
    pub flags: Vec<String>,
    /// Pops on its colonies (`species_information.<species>.num_pops`), when the save has them.
    pub pops: Option<f64>,
    /// Those that are enslaved (`species_information.<species>.num_enslaved`).
    pub enslaved: f64,
    /// Its opinion modifiers of the map's country (`relation.modifier[]`).
    pub opinions: Vec<GOpinion>,
    /// Awake ones: `last_changed_country_type`, the day it woke.
    pub woke: Option<String>,
}

/// One lasting opinion modifier a country holds towards another.
#[derive(Debug, Clone, Serialize, Default)]
pub struct GOpinion {
    pub modifier: String,
    /// `start_date`
    pub date: Option<String>,
    /// `value`: what is left of it today.
    pub value: Option<f64>,
}

/// Country types of the fallen empires, asleep and awake.
pub fn is_fallen(kind: &str) -> bool {
    matches!(kind, "fallen_empire" | "awakened_fallen_empire")
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct WarPlan {
    /// `ai.target`
    pub target: u64,
    /// `ai.prepare_war_date`: when it means to be ready.
    pub date: Option<String>,
    /// `ai.prepare_war_date_start`
    pub since: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GFleet {
    pub id: u64,
    pub owner: Option<u64>,
    pub ship_class: Option<String>,
    pub power: f64,
    /// `movement_manager.coordinate.origin`
    pub system: Option<u64>,
    /// `movement_manager.orbit.orbitable.planet`
    pub orbit_planet: Option<u64>,
    pub ships: Vec<u64>,
    pub name: Option<NameTemplate>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GStarbase {
    pub id: u64,
    pub system: Option<u64>,
    pub owner: Option<u64>,
    pub level: Option<String>,
    pub modules: Vec<String>,
    pub buildings: Vec<String>,
    /// Military power of the starbase's own fleet (the station alone).
    pub power: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GColony {
    pub id: u64,
    pub owner: Option<u64>,
    pub pops: Option<f64>,
    /// `produces`: what it makes a month, before upkeep.
    pub produces: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GMega {
    pub id: u64,
    pub kind: String,
    pub owner: Option<u64>,
    pub system: Option<u64>,
    pub planet: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GSite {
    pub kind: String,
    pub planet: u64,
    /// Stages finished; the site is done when that is all its type has.
    pub index: usize,
    /// Fully excavated, as far as the save alone can tell.
    pub done: bool,
}

/// What the player's country records that creature options are checked against.
#[derive(Debug, Clone, Serialize, Default)]
pub struct GPlayer {
    /// `ascension_perks`
    pub perks: Vec<String>,
    /// `relics`
    pub relics: Vec<String>,
    /// `menace_perks`
    pub menace: Vec<String>,
    /// Special projects still open (`events.special_project`).
    pub projects: Vec<String>,
    /// Founder species class (`species_db.<founder_species_ref>.class`).
    pub founder_class: Option<String>,
    /// country id → first-contact status (`first_contacts.contacts`).
    pub first_contacts: BTreeMap<u64, String>,
    /// country id → the player's relation facts that matter for creatures.
    pub relations: BTreeMap<u64, GRelation>,
    /// How many empires the player rivals.
    pub rivals: usize,
    /// `timed_modifier.items.modifier` keys.
    pub timed_modifiers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GRelation {
    pub contact: bool,
    /// `hostile`: only written for some countries; None when absent.
    pub hostile: Option<bool>,
    pub killed_ships: f64,
}

fn yes(b: &Block, k: &str) -> bool {
    b.str(k) == Some("yes")
}

fn keys_of(b: Option<&Block>) -> Vec<String> {
    b.map(|b| b.fields.iter().map(|f| f.key.clone()).collect())
        .unwrap_or_default()
}

fn strings_of(b: Option<&Block>) -> Vec<String> {
    b.map(|b| b.items_str().into_iter().map(String::from).collect())
        .unwrap_or_default()
}

/// Every value written under `key` inside `b`, both `key=x` fields and plain list items.
fn field_strings(b: &Block, key: &str) -> Vec<String> {
    b.get_all(key)
        .filter_map(|n| n.as_str().map(String::from))
        .collect()
}

/// The (key, value) pairs of a block of numbers (`produces = { energy=5 ... }`).
fn number_map(b: Option<&Block>) -> BTreeMap<String, f64> {
    b.map(|b| b.number_fields().into_iter().collect())
        .unwrap_or_default()
}

fn ids(db: &crate::gamestate::Database) -> Vec<u64> {
    db.keys().iter().filter_map(|k| k.parse().ok()).collect()
}

/// Reads the galaxy from a loaded save. `player` is the country the map is drawn for.
pub fn galaxy(save: &LoadedSave, player: u64) -> Result<Galaxy> {
    let gs = &save.gamestate;
    let ctx = Ctx::new(gs, save.meta.game_version())?;
    read(gs, &ctx, player)
}

fn read(gs: &Gamestate, ctx: &Ctx, player: u64) -> Result<Galaxy> {
    let mut g = Galaxy::default();

    // ---- systems
    for id in ids(&ctx.systems) {
        let Some(s) = block_of(ctx.systems.get(id)?) else {
            continue;
        };
        let (x, y) = s
            .block("coordinate")
            .map(|c| (-c.f64("x").unwrap_or(0.0), c.f64("y").unwrap_or(0.0)))
            .unwrap_or((0.0, 0.0));
        let lanes = s
            .block("hyperlane")
            .map(|h| {
                h.item_blocks()
                    .filter_map(|l| Some((l.u64("to")?, l.f64("length").unwrap_or(0.0))))
                    .collect()
            })
            .unwrap_or_default();
        let claims = s
            .block("claims")
            .map(|c| {
                c.item_blocks()
                    .filter_map(|x| {
                        Some(GClaim {
                            owner: x.u64("owner")?,
                            claims: x.f64("claims").unwrap_or(1.0),
                            date: x.string("date"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let planets: Vec<u64> = s.get_all("planet").filter_map(|n| n.as_u64()).collect();
        for &p in &planets {
            g.planet_system.insert(p, id);
        }
        g.systems.push(GSystem {
            id,
            name: s.get("name").and_then(NameTemplate::from_node),
            x,
            y,
            star_class: s.string("star_class"),
            lanes,
            bypasses: s
                .block("bypasses")
                .map(|b| b.items_u64())
                .unwrap_or_default(),
            planets,
            starbases: s
                .block("starbases")
                .map(|b| b.items_u64())
                .unwrap_or_default()
                .into_iter()
                .filter(|&x| x != NONE_ID)
                .collect(),
            flags: keys_of(s.block("flags")),
            claims,
        });
    }

    // ---- nebulae (one top-level `nebula` per cloud)
    for n in gs.parse_top_all("nebula")? {
        let Some(b) = n.as_block() else { continue };
        let (x, y) = b
            .block("coordinate")
            .map(|c| (-c.f64("x").unwrap_or(0.0), c.f64("y").unwrap_or(0.0)))
            .unwrap_or((0.0, 0.0));
        g.nebulae.push(GNebula {
            name: b.get("name").and_then(NameTemplate::from_node),
            x,
            y,
            radius: b.f64("radius").unwrap_or(0.0),
            systems: b
                .get_all("galactic_object")
                .filter_map(|v| v.as_u64())
                .collect(),
        });
    }

    // ---- bypasses: wormholes, gateways, L-gates, relays
    let mut bypass_system: BTreeMap<u64, u64> = BTreeMap::new();
    for s in &g.systems {
        for &b in &s.bypasses {
            bypass_system.insert(b, s.id);
        }
    }
    if let Some(db) = gs.optional_database(&["bypasses"])? {
        for id in ids(&db) {
            let Some(b) = block_of(db.get(id)?) else {
                continue;
            };
            g.bypasses.push(GBypass {
                id,
                kind: b.string("type").unwrap_or_default(),
                system: bypass_system.get(&id).copied(),
                linked_to: some_id(b.u64("linked_to")),
                active: b.str("active") != Some("no"),
            });
        }
    }

    // ---- countries
    let country_db = gs.database(&["country"])?;
    let mut fleet_owner: BTreeMap<u64, u64> = BTreeMap::new();
    let mut player_block: Option<Block> = None;
    let mut sci = super::science::Countries::default();
    for id in ids(&country_db) {
        let Some(c) = block_of(country_db.get(id)?) else {
            continue;
        };
        sci.add(id, &c, player, &g.planet_system);
        let kind = c.string("type").unwrap_or_default();
        let fleets: Vec<u64> = super::fleets::owned_fleet_ids(&c)
            .into_iter()
            .map(|f| f.0)
            .collect();
        for &f in &fleets {
            fleet_owner.insert(f, id);
        }
        let capital_planet = some_id(c.u64("capital")).and_then(|col| {
            let b = block_of(ctx.colonies.get(col).ok().flatten())?;
            match (
                b.path(&["carrier", "type"]).and_then(Node::as_str),
                b.path(&["carrier", "reference"]).and_then(Node::as_u64),
            ) {
                (Some("planet"), Some(p)) => Some(p),
                _ => None,
            }
        });
        let war_plan = c.block("ai").and_then(|ai| {
            if !yes(ai, "prepare_war") {
                return None;
            }
            Some(WarPlan {
                target: some_id(ai.u64("target"))?,
                date: ai.string("prepare_war_date"),
                since: ai.string("prepare_war_date_start"),
            })
        });
        let techs = if matches!(
            kind.as_str(),
            "default" | "fallen_empire" | "awakened_fallen_empire"
        ) {
            c.block("tech_status")
                .map(|t| field_strings(t, "technology"))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let fallen = is_fallen(&kind).then(|| fallen_facts(&c, player));
        g.countries.insert(
            id,
            GCountry {
                id,
                kind,
                name: c.get("name").and_then(NameTemplate::from_node),
                personality: c.string("personality"),
                capital_planet,
                starting_system: some_id(c.u64("starting_system")),
                colors: strings_of(c.path_block(&["flag", "colors"])),
                fleets,
                war_plan,
                techs,
                military_power: c.f64("military_power"),
                fallen,
            },
        );
        if let Some(rm) = c.block("relations_manager") {
            for r in rm.get_all("relation").filter_map(|n| n.as_block()) {
                let Some(other) = r.u64("country") else {
                    continue;
                };
                if yes(r, "closed_borders") {
                    g.relations.closed.push((id, other));
                }
                if let Some(d) = r.string("forced_open_borders") {
                    g.relations.held_open.push((id, other, d));
                }
                if yes(r, "is_rival") {
                    g.relations.rivals.push((id, other));
                }
                if yes(r, "alliance") && id < other {
                    g.relations.alliances.push((id, other));
                }
            }
        }
        if id == player {
            player_block = Some(c);
        }
    }

    // ---- fleets
    for id in ids(&ctx.fleets) {
        let Some(f) = block_of(ctx.fleets.get(id)?) else {
            continue;
        };
        let mm = f.block("movement_manager");
        g.fleets.push(GFleet {
            id,
            owner: fleet_owner.get(&id).copied(),
            ship_class: f.string("ship_class"),
            power: f.f64("military_power").unwrap_or(0.0),
            system: mm
                .and_then(|m| some_id(m.path(&["coordinate", "origin"]).and_then(Node::as_u64))),
            orbit_planet: mm.and_then(|m| {
                some_id(
                    m.path(&["orbit", "orbitable", "planet"])
                        .and_then(Node::as_u64),
                )
            }),
            ships: f.block("ships").map(|b| b.items_u64()).unwrap_or_default(),
            name: f.get("name").and_then(NameTemplate::from_node),
        });
    }
    let fleet_by_id: BTreeMap<u64, usize> = g
        .fleets
        .iter()
        .enumerate()
        .map(|(i, f)| (f.id, i))
        .collect();

    // ---- starbases: station ship → its fleet → owner and system
    let mut sb_system: BTreeMap<u64, u64> = BTreeMap::new();
    for s in &g.systems {
        for &sb in &s.starbases {
            sb_system.insert(sb, s.id);
        }
    }
    for id in ids(&ctx.starbases) {
        let Some(sb) = block_of(ctx.starbases.get(id)?) else {
            continue;
        };
        let fleet = sb
            .u64("station")
            .and_then(|st| block_of(ctx.ships.get(st).ok().flatten()))
            .and_then(|ship| ship.u64("fleet"))
            .and_then(|f| fleet_by_id.get(&f).map(|&i| &g.fleets[i]));
        g.starbases.push(GStarbase {
            id,
            system: sb_system.get(&id).copied().or(fleet.and_then(|f| f.system)),
            owner: fleet.and_then(|f| f.owner),
            level: sb.string("level"),
            modules: sb
                .block("modules")
                .map(|m| {
                    m.fields
                        .iter()
                        .filter_map(|f| f.value.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            buildings: sb
                .block("buildings")
                .map(|m| {
                    m.fields
                        .iter()
                        .filter_map(|f| f.value.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            power: fleet.map(|f| f.power).unwrap_or(0.0),
        });
    }

    // ---- colonies, by the planet they are on
    for id in ids(&ctx.colonies) {
        let Some(col) = block_of(ctx.colonies.get(id)?) else {
            continue;
        };
        let planet = match (
            col.path(&["carrier", "type"]).and_then(Node::as_str),
            col.path(&["carrier", "reference"]).and_then(Node::as_u64),
        ) {
            (Some("planet"), Some(p)) => p,
            _ => continue,
        };
        // the colony entry has no owner: the planet it sits on records it
        let owner =
            block_of(ctx.planets.get(planet).ok().flatten()).and_then(|p| some_id(p.u64("owner")));
        if let Some(f) = owner
            .and_then(|o| g.countries.get_mut(&o))
            .and_then(|c| c.fallen.as_mut())
        {
            for sp in col
                .block("species_information")
                .into_iter()
                .flat_map(|i| i.fields.iter())
                .filter_map(|x| x.value.as_block())
            {
                *f.pops.get_or_insert(0.0) += sp.f64("num_pops").unwrap_or(0.0);
                f.enslaved += sp.f64("num_enslaved").unwrap_or(0.0);
            }
        }
        g.colonies.insert(
            planet,
            GColony {
                id,
                owner,
                pops: colony_pops(ctx, &col),
                produces: number_map(col.block("produces")),
            },
        );
    }

    // ---- megastructures
    if let Some(db) = gs.optional_database(&["megastructures"])? {
        for id in ids(&db) {
            let Some(m) = block_of(db.get(id)?) else {
                continue;
            };
            g.megastructures.push(GMega {
                id,
                kind: m.string("type").unwrap_or_default(),
                owner: some_id(m.u64("owner")),
                system: some_id(m.path(&["coordinate", "origin"]).and_then(Node::as_u64)),
                planet: some_id(m.u64("planet")),
            });
        }
    }

    // ---- dig sites
    if let Some(db) = gs.optional_database(&["archaeological_sites", "sites"])? {
        for id in ids(&db) {
            let Some(a) = block_of(db.get(id)?) else {
                continue;
            };
            let Some(planet) = a.path(&["location", "id"]).and_then(Node::as_u64) else {
                continue;
            };
            g.sites.push(GSite {
                kind: a.string("type").unwrap_or_default(),
                planet,
                index: a.u64("index").unwrap_or(0) as usize,
                done: a.has("last_excavator_country") && !a.has("index"),
            });
        }
    }

    // ---- creature ships and their designs, and the marauder clans' and fallen empires': the
    // map shows what their fleets are made of and what hurts them the same way
    let creature_owner: std::collections::BTreeSet<u64> = g
        .countries
        .values()
        .filter(|c| {
            !EMPIRE_TYPES.contains(&c.kind.as_str())
                || c.kind == "dormant_marauders"
                || is_fallen(&c.kind)
        })
        .map(|c| c.id)
        .collect();
    let design_db = gs.optional_database(&["ship_design"])?;
    for f in g
        .fleets
        .iter()
        .filter(|f| f.owner.is_some_and(|o| creature_owner.contains(&o)))
    {
        for &sid in &f.ships {
            let Some(sh) = block_of(ctx.ships.get(sid)?) else {
                continue;
            };
            let design = sh
                .path(&["ship_design_implementation", "design"])
                .and_then(Node::as_u64);
            g.creature_ships.insert(
                sid,
                GShip {
                    design,
                    hull: sh.f64("max_hitpoints").unwrap_or(0.0),
                    armor: sh.f64("max_armor_hitpoints").unwrap_or(0.0),
                    shield: sh.f64("max_shield_hitpoints").unwrap_or(0.0),
                },
            );
            let (Some(did), Some(db)) = (design, design_db.as_ref()) else {
                continue;
            };
            if g.creature_designs.contains_key(&did) {
                continue;
            }
            let Some(d) = block_of(db.get(did)?) else {
                continue;
            };
            // a design with growth stages keeps its parts in the first stage
            let grown = d
                .block("growth_stages")
                .and_then(|gs| gs.item_blocks().next().cloned());
            let staged = grown.is_some();
            let stage = grown.unwrap_or_else(|| d.clone());
            let mut components = Vec::new();
            for sec in stage.get_all("section").filter_map(|n| n.as_block()) {
                for c in sec.get_all("component").filter_map(|n| n.as_block()) {
                    if let Some(t) = c.string("template") {
                        components.push(t);
                    }
                }
            }
            components.extend(field_strings(&stage, "required_component"));
            if staged {
                components.extend(field_strings(&d, "required_component"));
            }
            g.creature_designs.insert(
                did,
                GDesign {
                    size: stage.string("ship_size").or_else(|| d.string("ship_size")),
                    components,
                },
            );
        }
    }

    // ---- the hive fragment that would wake for the three of them
    let mut hive_guards = None;
    for n in gs.parse_top_all("saved_event_target")? {
        let Some(b) = n.as_block() else { continue };
        if b.str("name") == Some("strongest_fragment") && b.str("type") == Some("country") {
            g.strongest_fragment = b.u64("id");
        }
        if b.str("name") == Some("fallen_empire_hive_forgotten") {
            hive_guards = b.u64("id");
        }
    }
    g.last_thought_guards = hive_guards
        .and_then(|id| g.countries.get(&id))
        .map(|c| c.fleets.len());

    // ---- galactic community
    if let Some(Node::Block(b)) = gs.parse_path(&["galactic_community", "members"])? {
        g.community = b.items_u64();
    }

    // ---- the player's own facts
    if let Some(c) = player_block {
        let mut p = GPlayer {
            perks: strings_of(c.block("ascension_perks")),
            relics: strings_of(c.block("relics")),
            menace: strings_of(c.block("menace_perks")),
            ..Default::default()
        };
        if let Some(tm) = c.block("timed_modifier") {
            for items in tm.get_all("items").filter_map(|n| n.as_block()) {
                for it in items.item_blocks() {
                    if let Some(m) = it.string("modifier") {
                        if !p.timed_modifiers.contains(&m) {
                            p.timed_modifiers.push(m);
                        }
                    }
                }
            }
        }
        if let Some(ev) = c.block("events") {
            for sp in ev.get_all("special_project").filter_map(|n| n.as_block()) {
                if let Some(k) = sp.string("special_project") {
                    if !p.projects.contains(&k) {
                        p.projects.push(k);
                    }
                }
            }
            p.projects.sort();
        }
        if let Some(rm) = c.block("relations_manager") {
            for r in rm.get_all("relation").filter_map(|n| n.as_block()) {
                let Some(other) = r.u64("country") else {
                    continue;
                };
                if yes(r, "is_rival") {
                    p.rivals += 1;
                }
                p.relations.insert(
                    other,
                    GRelation {
                        contact: yes(r, "contact"),
                        hostile: r.str("hostile").map(|v| v == "yes"),
                        killed_ships: r.f64("killed_ships").unwrap_or(0.0),
                    },
                );
            }
        }
        if let Some(sp) = c.u64("founder_species_ref") {
            p.founder_class = block_of(ctx.species.get(sp)?).and_then(|s| s.string("class"));
        }
        // first contacts: the player's list of contact ids → status of each
        let mine: Vec<u64> = c
            .path_block(&["first_contact", "contacts"])
            .map(|b| b.items_u64())
            .unwrap_or_default();
        if !mine.is_empty() {
            if let Some(db) = gs.optional_database(&["first_contacts", "contacts"])? {
                for id in mine {
                    if let Some(fc) = block_of(db.get(id)?) {
                        if let (Some(country), Some(status)) =
                            (fc.u64("country"), fc.string("status"))
                        {
                            p.first_contacts.insert(country, status);
                        }
                    }
                }
            }
        }
        g.player = p;
        g.sight = sight(&c);
    }
    g.science = super::science::science(gs, ctx, &g, player, sci)?;
    Ok(g)
}

/// A fallen empire's flags and opinion modifiers of `player`; its pops are added as
/// its colonies are read.
fn fallen_facts(c: &Block, player: u64) -> GFallen {
    let mut f = GFallen {
        flags: keys_of(c.block("flags")),
        woke: c
            .string("last_changed_country_type")
            .filter(|_| c.str("type") == Some("awakened_fallen_empire")),
        ..Default::default()
    };
    let of_player = c.block("relations_manager").and_then(|rm| {
        rm.get_all("relation")
            .filter_map(|n| n.as_block())
            .find(|r| r.u64("country") == Some(player))
    });
    if let Some(r) = of_player {
        for m in r.get_all("modifier").filter_map(|n| n.as_block()) {
            if let Some(k) = m.string("modifier") {
                f.opinions.push(GOpinion {
                    modifier: k,
                    date: m.string("start_date"),
                    value: m.f64("value"),
                });
            }
        }
    }
    f
}

/// The fog of war the game keeps on a country.
pub(crate) fn sight(c: &Block) -> GSight {
    let levels = |k: &str| -> Vec<u8> {
        c.block(k)
            .map(|b| b.items_u64().into_iter().map(|v| v.min(4) as u8).collect())
            .unwrap_or_default()
    };
    let charted = c.path_block(&["terra_incognita", "systems"]);
    let mut s = GSight {
        read: charted.is_some() && c.block("highest_intel_level").is_some(),
        charted: charted.map(|b| b.items_u64()).unwrap_or_default(),
        best: levels("highest_intel_level"),
        now: levels("intel_level"),
        fleets: c
            .block("sensor_range_fleets")
            .map(|b| b.items_u64())
            .unwrap_or_default(),
        hostiles: Vec::new(),
    };
    if let Some(intel) = c.block("intel") {
        for sys in intel.item_blocks() {
            let Some(system) = sys.u64("object") else {
                continue;
            };
            for h in sys.get_all("hostile").filter_map(|n| n.as_block()) {
                for f in h.item_blocks() {
                    if let Some(owner) = f.u64("owner") {
                        s.hostiles.push(GSeen {
                            system,
                            owner,
                            power: f.f64("military_power").unwrap_or(0.0),
                        });
                    }
                }
            }
        }
    }
    s
}
