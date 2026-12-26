//! What science ships can work on: dig sites, anomalies, astral rifts, special
//! projects and astral actions, and the scientists and ships that could do it.
//! Fields are documented in docs/save-format.md ("Science").

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_core::clausewitz::{Block, Node};
use stellaris_core::name::NameTemplate;
use stellaris_core::Result;

use super::galaxy::{GFleet, Galaxy};
use super::planets::block_of;
use super::Ctx;
use crate::gamestate::Gamestate;

const NONE_ID: u64 = u32::MAX as u64;

/// Everything about one country's science work, and the finds of the whole galaxy.
#[derive(Debug, Clone, Serialize, Default)]
pub struct GScience {
    pub sites: Vec<SSite>,
    /// planet id → anomaly category, for every anomaly nobody has finished.
    pub anomalies: BTreeMap<u64, SAnomaly>,
    pub rifts: Vec<SRift>,
    /// Studies of a rift that lead to the technology for entering them
    /// (`situation_a_rift_in_space`), of this country.
    pub studies: Vec<SStudy>,
    pub projects: Vec<SProject>,
    /// Astral action key → its state for this country.
    pub actions: BTreeMap<String, SAction>,
    /// Every scientist, and every leader on the council whatever their class.
    pub leaders: Vec<SLeader>,
    /// Science ships without a scientist: (fleet, system).
    pub empty_ships: Vec<(u64, u64)>,
    /// `flags` of this country.
    pub country_flags: BTreeSet<String>,
    /// `flags` of the galaxy.
    pub global_flags: BTreeSet<String>,
    /// country id → rifts it has explored to the end.
    pub rifts_done: BTreeMap<u64, usize>,
    /// Relic → a country other than this one that holds it.
    pub relics_held: BTreeMap<String, u64>,
    /// `galaxy.mid_game_start`: years from the start to the mid-game.
    pub mid_game: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SSite {
    pub id: u64,
    pub kind: String,
    pub planet: u64,
    /// Stages finished.
    pub index: usize,
    /// Clues gathered in the stage being dug.
    pub clues: i64,
    /// `difficulty` of the stage being dug, as the save has it.
    pub difficulty: Option<i64>,
    /// Days until the next roll.
    pub days_left: Option<f64>,
    /// Fleet digging now.
    pub excavator: Option<u64>,
    pub last_country: Option<u64>,
    /// Countries that can see it (`visible_to`).
    pub visible_to: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SAnomaly {
    pub kind: String,
    /// Countries whose `events.anomalies` list has it: only they can study it.
    pub listed: Vec<u64>,
    /// `surveyed_by`: somebody has surveyed the body.
    pub surveyed: bool,
    /// Other bodies of its system have been surveyed.
    pub partly: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SRift {
    pub id: u64,
    pub system: u64,
    /// `owner`, which the game doesn't keep up to date: the system's owner is what counts.
    pub owner: Option<u64>,
    /// `type`: which story it holds. Only set once somebody has gone in.
    pub kind: Option<String>,
    /// `waiting_for_explorer`, `in_progress` or `finished`.
    pub status: String,
    pub explorer: Option<u64>,
    pub leader: Option<u64>,
    pub fleet: Option<u64>,
    /// `explorable_by` has this country: it has the technology and the rift is in reach.
    pub mine_to_enter: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SStudy {
    pub rift: Option<u64>,
    pub progress: f64,
    pub per_month: f64,
    pub approach: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SProject {
    pub id: u64,
    pub key: String,
    pub system: Option<u64>,
    pub planet: Option<u64>,
    /// System of the planet or object it is about.
    pub place: Option<u64>,
    /// Days until it is gone, when it has a time limit.
    pub days_left: Option<f64>,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SAction {
    pub unlocked: bool,
    pub unlockable: bool,
    /// Uses left; None when it can be used any number of times.
    pub uses_left: Option<i64>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SLeader {
    pub id: u64,
    /// `class`: scientist, official, commander.
    pub class: String,
    pub name: Option<NameTemplate>,
    /// `gender`: male, female, indeterminable, not_set.
    pub gender: Option<String>,
    pub level: i64,
    /// `bonus_skill_level`
    pub bonus_level: i64,
    pub species: Option<u64>,
    pub experience: f64,
    /// `date` and `age`: how old they were that day. For most leaders it is their birthday.
    pub since: Option<String>,
    pub age: f64,
    pub traits: Vec<String>,
    /// Holds a council seat.
    pub council: bool,
    pub ruler: bool,
    /// The science ship they are on.
    pub fleet: Option<u64>,
    pub system: Option<u64>,
    /// Governs, or works somewhere other than a ship or the council.
    pub elsewhere: bool,
    pub order: Option<SOrder>,
}

/// What a science ship has been told to do.
#[derive(Debug, Clone, Serialize, Default)]
pub struct SOrder {
    /// The innermost order that says what the work is, without `_order`.
    pub kind: String,
    pub planet: Option<u64>,
    /// Set by the ship's own automation.
    pub automated: bool,
    /// How far the study is, in percent, once it has begun.
    pub progress: Option<f64>,
    /// The day it gets there, while under way.
    pub arrives: Option<String>,
    /// System it is heading for.
    pub to: Option<u64>,
}

/// Whether `raw` has `needle` in it, before the trouble of parsing it.
fn has(raw: &[u8], needle: &[u8]) -> bool {
    memchr::memmem::find(raw, needle).is_some()
}

fn some_id(v: Option<u64>) -> Option<u64> {
    v.filter(|&x| x != NONE_ID)
}

fn flags_of(b: Option<&Block>) -> BTreeSet<String> {
    b.map(|b| b.fields.iter().map(|f| f.key.clone()).collect())
        .unwrap_or_default()
}

/// The nested orders of a fleet, outermost first: `automate_fleet_order` →
/// `research_anomaly_order` → `orbit_planet_order` → ...
fn order_of(f: &Block) -> Option<SOrder> {
    let mut b = f.block("current_order")?;
    let mut o = SOrder::default();
    let mut depth = 0;
    loop {
        let field = b
            .fields
            .iter()
            .find(|x| x.key.ends_with("_order") && x.value.as_block().is_some())?;
        let inner = field.value.as_block()?;
        let name = field.key.trim_end_matches("_order");
        if name == "automate_fleet" {
            o.automated = true;
        } else {
            // the first order past the automation says what the work is; the rest is how to get there
            o.kind = name.to_string();
            o.planet = some_id(inner.u64("planet"))
                .or_else(|| inner.path(&["orbitable", "planet"]).and_then(Node::as_u64))
                .filter(|&x| x != NONE_ID);
            o.progress = inner.f64("progress").filter(|p| *p > 0.0);
            break;
        }
        b = inner.block("sub_order")?;
        depth += 1;
        if depth > 6 {
            return None;
        }
    }
    if let Some(p) = f.path_block(&["movement_manager", "path"]) {
        o.arrives = p.string("date").filter(|d| d != "0.01.01");
        o.to = p
            .get_all("node")
            .last()
            .and_then(Node::as_block)
            .and_then(|n| n.path(&["coordinate", "origin"]))
            .and_then(Node::as_u64)
            .filter(|&x| x != NONE_ID);
    }
    Some(o)
}

/// What the countries say about science, gathered while the galaxy reader has each of them
/// parsed anyway.
#[derive(Default)]
pub(super) struct Countries {
    s: GScience,
    /// (body, country that may study its anomaly)
    listed: Vec<(u64, u64)>,
    owned: Vec<u64>,
    ruler: Option<u64>,
    /// (project, the object in space it is about)
    objects: Vec<(usize, u64)>,
}

impl Countries {
    pub(super) fn add(
        &mut self,
        id: u64,
        c: &Block,
        player: u64,
        planet_system: &BTreeMap<u64, u64>,
    ) {
        let s = &mut self.s;
        let ev = c.block("events");
        for p in ev
            .and_then(|e| e.block("anomalies"))
            .map(|b| b.items_u64())
            .unwrap_or_default()
        {
            self.listed.push((p, id));
        }
        if id != player {
            for r in c.block("relics").map(|b| b.items_str()).unwrap_or_default() {
                s.relics_held.insert(r.to_string(), id);
            }
            return;
        }
        for p in ev
            .into_iter()
            .flat_map(|e| e.get_all("special_project"))
            .filter_map(Node::as_block)
        {
            let Some(key) = p.string("special_project") else {
                continue;
            };
            // a finished one can stay on the list for years
            if p.str("status") == Some("completed") {
                continue;
            }
            let planet = p
                .path(&["scope", "type"])
                .and_then(Node::as_str)
                .filter(|t| *t == "planet")
                .and_then(|_| p.path(&["scope", "id"]))
                .and_then(Node::as_u64);
            s.projects.push(SProject {
                id: p.u64("id").unwrap_or(0),
                key,
                system: some_id(p.path(&["coordinate", "origin"]).and_then(Node::as_u64))
                    .or_else(|| planet.and_then(|x| planet_system.get(&x).copied())),
                planet,
                days_left: p.f64("days_left").filter(|d| *d > 0.0),
                running: p.str("status") == Some("in_progress"),
                place: None,
            });
            // 1 is an object in space, 2 a planet; others are ships and wrecks
            let at = p.path(&["coordinate", "id"]).and_then(Node::as_u64);
            match (
                p.path(&["coordinate", "type"]).and_then(Node::as_u64),
                some_id(at),
            ) {
                (Some(1), Some(o)) => self.objects.push((s.projects.len() - 1, o)),
                (Some(2), Some(x)) => {
                    if let Some(l) = s.projects.last_mut() {
                        l.place = planet_system.get(&x).copied();
                    }
                }
                _ => {}
            }
        }
        if let Some(a) = c.block("astral_actions_usage_states_array") {
            for f in &a.fields {
                let Some(b) = f.value.as_block() else {
                    continue;
                };
                s.actions.insert(
                    f.key.clone(),
                    SAction {
                        unlocked: b.str("unlocked") == Some("yes"),
                        unlockable: b.str("unlockable") == Some("yes"),
                        uses_left: b.i64("usages").filter(|u| *u >= 0),
                        next: b.string("next_usable_date"),
                    },
                );
            }
        }
        s.country_flags = flags_of(c.block("flags"));
        self.owned = c
            .block("owned_leaders")
            .map(|b| b.items_u64())
            .unwrap_or_default();
        self.ruler = some_id(c.u64("ruler"));
    }
}

/// Reads the science work of `player`; `g` has the systems and fleets already.
pub(super) fn science(
    gs: &Gamestate,
    ctx: &Ctx,
    g: &Galaxy,
    player: u64,
    countries: Countries,
) -> Result<GScience> {
    let Countries {
        mut s,
        listed,
        owned,
        ruler,
        objects,
    } = countries;
    if !objects.is_empty() {
        if let Some(db) = gs.optional_database(&["ambient_object"])? {
            for (i, o) in objects {
                s.projects[i].place = block_of(db.get(o)?)
                    .and_then(|b| b.path(&["coordinate", "origin"]).and_then(Node::as_u64))
                    .and_then(|x| some_id(Some(x)));
            }
        }
    }

    if let Some(db) = gs.optional_database(&["archaeological_sites", "sites"])? {
        for id in db.keys().iter().filter_map(|k| k.parse::<u64>().ok()) {
            let Some(a) = block_of(db.get(id)?) else {
                continue;
            };
            let Some(planet) = a.path(&["location", "id"]).and_then(Node::as_u64) else {
                continue;
            };
            s.sites.push(SSite {
                id,
                kind: a.string("type").unwrap_or_default(),
                planet,
                index: a.u64("index").unwrap_or(0) as usize,
                clues: a.i64("clues").unwrap_or(0),
                difficulty: a.i64("difficulty"),
                days_left: a.f64("days_left"),
                excavator: some_id(a.u64("excavator_fleet")),
                last_country: some_id(a.u64("last_excavator_country")),
                visible_to: a
                    .block("visible_to")
                    .map(|b| b.items_u64())
                    .unwrap_or_default(),
            });
        }
    }

    // ---- anomalies: the category sits on the body, who may study it on the country
    for id in ctx
        .planets
        .keys()
        .iter()
        .filter_map(|k| k.parse::<u64>().ok())
    {
        let key = id.to_string();
        let Some(raw) = ctx.planets.raw(&key) else {
            continue;
        };
        if !has(raw, b"anomaly=") {
            continue;
        }
        let Some(p) = block_of(ctx.planets.get(id)?) else {
            continue;
        };
        if let Some(kind) = p.string("anomaly").filter(|k| !k.is_empty()) {
            s.anomalies.insert(
                id,
                SAnomaly {
                    kind,
                    listed: Vec::new(),
                    surveyed: some_id(p.u64("surveyed_by")).is_some(),
                    partly: false,
                },
            );
        }
    }

    let by_id: BTreeMap<u64, &super::galaxy::GSystem> =
        g.systems.iter().map(|x| (x.id, x)).collect();
    let known: Vec<u64> = s.anomalies.keys().copied().collect();
    for id in known {
        let partly = g
            .planet_system
            .get(&id)
            .and_then(|sys| by_id.get(sys))
            .is_some_and(|x| {
                x.planets.iter().any(|p| {
                    (ctx.planets.raw(&p.to_string())).is_some_and(|r| has(r, b"surveyed_by="))
                })
            });
        if let Some(a) = s.anomalies.get_mut(&id) {
            a.partly = partly;
        }
    }

    for (planet, country) in listed {
        if let Some(a) = s.anomalies.get_mut(&planet) {
            a.listed.push(country);
        }
    }
    s.global_flags = gs
        .parse_top("flags")?
        .as_ref()
        .and_then(Node::as_block)
        .map(|b| flags_of(Some(b)))
        .unwrap_or_default();

    s.mid_game = gs
        .parse_top("galaxy")?
        .as_ref()
        .and_then(Node::as_block)
        .and_then(|b| b.f64("mid_game_start"));

    // ---- rifts and the studies that open them
    if let Some(db) = gs.optional_database(&["astral_rifts", "rifts"])? {
        for id in db.keys().iter().filter_map(|k| k.parse::<u64>().ok()) {
            let Some(r) = block_of(db.get(id)?) else {
                continue;
            };
            let Some(system) = some_id(r.path(&["coordinate", "origin"]).and_then(Node::as_u64))
            else {
                continue;
            };
            let status = r.string("status").unwrap_or_default();
            let explorer = some_id(r.u64("explorer"));
            if status == "finished" {
                if let Some(e) = explorer {
                    *s.rifts_done.entry(e).or_default() += 1;
                }
            }
            s.rifts.push(SRift {
                id,
                system,
                owner: some_id(r.u64("owner")),
                kind: r.string("type").filter(|t| !t.is_empty()),
                status,
                explorer,
                leader: some_id(r.u64("leader")),
                fleet: some_id(r.u64("explorer_fleet")),
                mine_to_enter: r
                    .block("explorable_by")
                    .is_some_and(|b| b.items_u64().contains(&player)),
            });
        }
    }
    if let Some(db) = gs.optional_database(&["situations", "situations"])? {
        for id in db.keys().iter().filter_map(|k| k.parse::<u64>().ok()) {
            let raw = db.raw(&id.to_string()).unwrap_or_default();
            if !has(raw, b"situation_a_rift_in_space") {
                continue;
            }
            let Some(b) = block_of(db.get(id)?) else {
                continue;
            };
            if b.str("type") != Some("situation_a_rift_in_space")
                || b.u64("country") != Some(player)
            {
                continue;
            }
            s.studies.push(SStudy {
                rift: some_id(b.path(&["target", "id"]).and_then(Node::as_u64)),
                progress: b.f64("progress").unwrap_or(0.0),
                per_month: b.f64("last_month_progress").unwrap_or(0.0),
                approach: b.string("approach"),
            });
        }
    }

    // ---- scientists, their ships and the ships without one
    let mut ship_at: BTreeMap<u64, &GFleet> = BTreeMap::new();
    for f in g.fleets.iter().filter(|f| {
        f.owner == Some(player) && f.ship_class.as_deref() == Some("shipclass_science_ship")
    }) {
        for &sh in &f.ships {
            ship_at.insert(sh, f);
        }
    }
    let mut crewed: BTreeSet<u64> = BTreeSet::new();
    for id in owned {
        let Some(l) = block_of(ctx.leaders.get(id)?) else {
            continue;
        };
        let class = l.string("class").unwrap_or_default();
        if class != "scientist" && !l.has("council_location") && ruler != Some(id) {
            continue;
        }
        let place = l.path(&["location", "type"]).and_then(Node::as_str);
        let ship = l.path(&["location", "id"]).and_then(Node::as_u64);
        let fleet = (place == Some("ship"))
            .then(|| ship.and_then(|x| ship_at.get(&x).copied()))
            .flatten();
        if let Some(f) = fleet {
            crewed.insert(f.id);
        }
        let order = match fleet {
            Some(f) => block_of(ctx.fleets.get(f.id)?).as_ref().and_then(order_of),
            None => None,
        };
        s.leaders.push(SLeader {
            id,
            class,
            name: l.get("name").and_then(NameTemplate::from_node),
            gender: l.string("gender"),
            level: l.i64("level").unwrap_or(1),
            bonus_level: l.i64("bonus_skill_level").unwrap_or(0),
            species: some_id(l.u64("species")),
            experience: l.f64("experience").unwrap_or(0.0),
            since: l.string("date"),
            age: l.f64("age").unwrap_or(0.0),
            traits: l
                .get_all("traits")
                .filter_map(|n| n.as_str().map(String::from))
                .collect(),
            council: l.has("council_location"),
            ruler: ruler == Some(id),
            fleet: fleet.map(|f| f.id),
            system: fleet.and_then(|f| f.system),
            elsewhere: place.is_some() && fleet.is_none(),
            order,
        });
    }
    s.leaders.sort_by_key(|x| x.id);
    for f in ship_at.values() {
        if crewed.contains(&f.id) || s.empty_ships.iter().any(|(x, _)| *x == f.id) {
            continue;
        }
        if let Some(sys) = f.system {
            s.empty_ships.push((f.id, sys));
        }
    }
    s.empty_ships.sort();
    Ok(s)
}
