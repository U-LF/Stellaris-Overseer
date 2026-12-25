//! One save → its figures ([`Point`]) and the game's event log.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context as _, Result};
use stellaris_core::name::NameTemplate;
use stellaris_gamedata::GameData;
use stellaris_save::extract::timeline::{self, CountryLog, Place};
use stellaris_save::{LoadedSave, Snapshot};

use crate::{
    Amounts, Colony, Empire, Event, Faction, Federation, Fleet, Leader, Mega, Own, Person, Point,
    Thing, War,
};

/// Species kept per empire.
const SPECIES: usize = 5;

/// The resources kept for every empire.
const MAIN: [&str; 11] = [
    "energy",
    "minerals",
    "food",
    "consumer_goods",
    "alloys",
    "influence",
    "unity",
    "trade",
    "physics_research",
    "society_research",
    "engineering_research",
];

/// Everything [`Store`](crate::Store) keeps of one save.
#[derive(Debug, Clone, Default)]
pub struct Capture {
    /// The galaxy's own id: which campaign the save belongs to.
    pub campaign: Option<String>,
    pub save_name: String,
    pub point: Point,
    /// Every country's log, oldest entry first. Ids are not set yet: they
    /// depend on what the store already has.
    pub logs: BTreeMap<u64, Vec<Event>>,
}

/// Two decimals are plenty for a chart, and keep the file small.
fn r(v: f64) -> f64 {
    let v = (v * 100.0).round() / 100.0;
    // JSON has no word for a number that isn't one
    if v == 0.0 || !v.is_finite() {
        0.0
    } else {
        v
    }
}

/// A share of one, kept to a hundredth of a percent.
fn share(v: f64) -> f64 {
    let v = (v * 10_000.0).round() / 10_000.0;
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn amounts(m: &BTreeMap<String, f64>) -> Amounts {
    m.iter()
        .map(|(k, v)| (k.clone(), r(*v)))
        .filter(|(_, v)| *v != 0.0)
        .collect()
}

fn main_amounts(m: &BTreeMap<String, f64>) -> Amounts {
    let mut out = amounts(m);
    out.retain(|k, _| MAIN.contains(&k.as_str()));
    out
}

fn budget(lines: &[(String, BTreeMap<String, f64>)]) -> BTreeMap<String, Amounts> {
    let mut out: BTreeMap<String, Amounts> = BTreeMap::new();
    for (k, m) in lines {
        for (res, v) in amounts(m) {
            *out.entry(k.clone()).or_default().entry(res).or_default() += v;
        }
    }
    out
}

struct Reader<'a> {
    save: &'a LoadedSave,
    game: &'a GameData,
}

impl Reader<'_> {
    fn name(&self, t: &Option<NameTemplate>) -> String {
        t.as_ref()
            .map(|t| self.game.loc.name(t))
            .unwrap_or_default()
    }

    fn empires(&self, snap: &Snapshot, logs: &BTreeMap<u64, CountryLog>) -> BTreeMap<u64, Empire> {
        let mut out = BTreeMap::new();
        for e in &snap.diplomacy.empires {
            let id = e.header.country.0;
            let log = logs.get(&id);
            out.insert(
                id,
                Empire {
                    name: self.name(&e.header.name),
                    kind: e.country_type.clone(),
                    kind_since: log.and_then(|l| l.type_changed.clone()),
                    colors: e
                        .header
                        .flag
                        .as_ref()
                        .map(|f| f.colors.iter().filter(|c| *c != "null").cloned().collect())
                        .unwrap_or_default(),
                    ruler: log.and_then(|l| l.ruler.as_ref()).map(|(id, name)| Person {
                        id: *id,
                        name: self.name(name),
                    }),
                    ethics: e.header.ethics.clone(),
                    government: e.header.government.clone(),
                    capital: e.header.capital.map(|c| c.0),
                    fleet_power: e.military_power.map(r),
                    station_power: r(e.station_power),
                    economy: e.economy_power.map(r),
                    tech: e.tech_power.map(r),
                    rank: e.victory_rank,
                    score: log.and_then(|l| l.victory_score).map(r),
                    size: e.empire_size.map(r),
                    pops: e.num_pops.map(r),
                    naval: e.naval_used.map(r),
                    colonies: e.colonies.len(),
                    techs: e.research.len(),
                    traditions: e.traditions.picks.len(),
                    perks: e.traditions.ascension_perks.clone(),
                    hulls: e.hulls.clone(),
                    stock: e
                        .stockpile
                        .as_ref()
                        .map(main_amounts)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(k, v)| (k, v.round() as i64))
                        .collect(),
                    net: main_amounts(&e.net),
                    species: e
                        .species_pops
                        .iter()
                        .take(SPECIES)
                        .map(|(s, p)| {
                            let sp = snap.diplomacy.species.get(s);
                            (self.name(&sp.and_then(|x| x.name.clone())), r(*p))
                        })
                        .collect(),
                    overlord: e.overlord.map(|o| o.0),
                },
            );
        }
        out
    }

    fn own(&self, snap: &Snapshot) -> Result<Own> {
        let eco = &snap.economy;
        let planets: Vec<u64> = snap
            .planets
            .iter()
            .filter_map(|p| p.planet_id.map(|i| i.0))
            .collect();
        let founded = timeline::founded(&self.save.gamestate, &planets)?;
        let megas = stellaris_export::world::megastructures(snap, self.game);
        let mega_system: BTreeMap<u64, u64> = snap
            .megastructures
            .iter()
            .filter_map(|m| Some((m.id.0, m.system.as_ref()?.id.0)))
            .collect();
        let techs = |l: i64, k: &str| {
            if l > 1 {
                format!("{k}*{l}")
            } else {
                k.to_string()
            }
        };
        Ok(Own {
            stock: eco.stockpile.as_ref().map(amounts).unwrap_or_default(),
            income: budget(&eco.income_by_category),
            expenses: budget(&eco.expenses_by_category),
            naval_used: eco.naval_capacity_used.map(r),
            naval_max: Some(r(stellaris_techtree::naval::naval_capacity(
                snap, self.game,
            )
            .max)),
            starbases_used: eco.starbase_capacity_used.map(r),
            starbases_max: eco.starbase_capacity_max.map(r),
            outposts: snap
                .starbases
                .iter()
                .filter(|s| s.level.as_deref() == Some("starbase_level_outpost"))
                .count(),
            stations: snap.stations.clone(),
            colonies: snap
                .planets
                .iter()
                .map(|p| Colony {
                    id: p.colony_id.0,
                    planet: p.planet_id.map(|i| i.0),
                    name: self.name(&p.name),
                    system: p.system.as_ref().map(|s| s.id.0),
                    founded: p.planet_id.and_then(|i| founded.get(&i.0).cloned()),
                    role: p.designation.clone(),
                    pops: p.num_pops.map(r),
                    stability: p.stability.map(r),
                    crime: p.crime.map(r),
                    housing: (
                        r(p.housing_usage.unwrap_or(0.0)),
                        r(p.total_housing.unwrap_or(0.0)),
                    ),
                    amenities: (
                        r(p.amenities_usage.unwrap_or(0.0)),
                        r(p.amenities.unwrap_or(0.0)),
                    ),
                    jobs: p
                        .jobs
                        .iter()
                        .filter(|j| !j.unlimited)
                        .fold((0.0, 0.0), |(a, b), j| {
                            (
                                r(a + j.workforce.unwrap_or(0.0)),
                                r(b + j.max_workforce.unwrap_or(0.0)),
                            )
                        }),
                    unemployed: r(p.unemployed),
                    net: p.profits.as_ref().map(amounts).unwrap_or_default(),
                })
                .collect(),
            fleets: snap
                .fleets
                .iter()
                .filter(|f| f.kind == stellaris_save::model::FleetKind::Military)
                .map(|f| Fleet {
                    id: f.id.0,
                    name: self.name(&f.name),
                    power: f.military_power.map(r),
                    ships: f.ship_count,
                })
                .collect(),
            megastructures: megas
                .owned
                .iter()
                .map(|m| {
                    let mut makes = m.produces.clone();
                    for (k, v) in &m.deposit_output {
                        *makes.entry(k.clone()).or_default() += v;
                    }
                    Mega {
                        id: m.id,
                        kind: m.kind.key.clone(),
                        system: mega_system.get(&m.id).copied(),
                        makes: amounts(&makes),
                        upkeep: amounts(&m.upkeep),
                    }
                })
                .collect(),
            factions: snap
                .people
                .factions
                .iter()
                .map(|f| Faction {
                    id: f.id,
                    kind: f.kind.clone(),
                    name: self.name(&f.name),
                    support: f.support.map(share),
                    approval: f.approval.map(share),
                    members: f.members.map(r),
                })
                .collect(),
            leaders: snap
                .leaders
                .iter()
                .filter(|(id, l)| l.owned || snap.ruler == Some(**id))
                .map(|(id, l)| Leader {
                    id: id.0,
                    name: self.name(&l.name),
                    class: l.class.clone(),
                    level: l.level,
                    seat: snap
                        .council
                        .iter()
                        .find(|s| s.leader == Some(*id))
                        .map(|s| s.position.clone()),
                })
                .collect(),
            techs: snap
                .research
                .researched
                .iter()
                .map(|t| techs(t.level, &t.tech))
                .collect(),
            traditions: snap.traditions.picks.clone(),
            policies: snap
                .policies
                .iter()
                .map(|p| (p.policy.clone(), p.selected.clone()))
                .collect(),
            edicts: snap.edicts.iter().map(|e| e.edict.clone()).collect(),
            met: snap
                .diplomacy
                .empires
                .iter()
                .filter(|e| {
                    e.player_view
                        .as_ref()
                        .is_some_and(|v| v.contact || v.communications)
                })
                .map(|e| e.header.country.0)
                .collect(),
            intel: snap
                .diplomacy
                .empires
                .iter()
                .filter_map(|e| Some((e.header.country.0, e.intel?)))
                .collect(),
        })
    }

    /// The logs as events, with the names of what they are about.
    fn events(&self, logs: &BTreeMap<u64, CountryLog>) -> Result<BTreeMap<u64, Vec<Event>>> {
        let about: BTreeSet<(String, u64)> = logs
            .values()
            .flat_map(|l| l.entries.iter().flat_map(|e| e.about.iter().cloned()))
            .collect();
        let places = timeline::places(&self.save.gamestate, &about)?;
        let thing = |kind: &str, id: u64| {
            let none = Place::default();
            let p = places.get(&(kind.to_string(), id)).unwrap_or(&none);
            Thing {
                kind: kind.to_string(),
                id,
                name: p
                    .kind
                    .clone()
                    .or_else(|| p.name.as_ref().map(|t| self.game.loc.name(t))),
                system: p.system,
            }
        };
        Ok(logs
            .iter()
            .map(|(c, l)| {
                let events = l.entries.iter().map(|e| Event {
                    country: *c,
                    date: e.date.clone(),
                    what: e.what.clone(),
                    about: e.about.iter().map(|(k, i)| thing(k, *i)).collect(),
                    ..Default::default()
                });
                (*c, events.collect())
            })
            .collect())
    }
}

/// Reads one save. `country` is the empire to keep in detail when the save has
/// no player of its own (an observer game).
pub fn capture(save: &LoadedSave, game: &GameData, country: Option<u64>) -> Result<Capture> {
    let gs = &save.gamestate;
    let rd = Reader { save, game };
    let players: Vec<u64> = stellaris_save::extract::list_players(gs)?
        .into_iter()
        .map(|p| p.country.0)
        .collect();
    // everyone who plays: in multiplayer you may not be the first in the save
    let mut detail: Vec<u64> = players.clone();
    detail.extend(country);
    detail.sort_unstable();
    detail.dedup();
    anyhow::ensure!(!detail.is_empty(), "this save has no player");

    let logs = timeline::logs(gs).context("reading the event log")?;
    let mut point = Point {
        date: save.meta.date.clone(),
        game: save
            .meta
            .version_number()
            .trim_start_matches('v')
            .to_string(),
        players,
        ..Default::default()
    };
    for (i, c) in detail.iter().enumerate() {
        let snap = match stellaris_save::snapshot(save, Some(*c)) {
            Ok(s) => s,
            // one player whose empire is gone must not cost the others their history
            Err(e) if i + 1 < detail.len() || !point.own.is_empty() => {
                tracing::debug!("country {c} could not be read: {e}");
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        if point.empires.is_empty() {
            point.empires = rd.empires(&snap, &logs);
            let mut systems: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
            for b in snap.territory.iter().chain(&snap.galaxy_bodies) {
                if let (Some(s), Some(o)) = (&b.system, b.system_owner) {
                    systems.entry(o).or_default().insert(s.id.0);
                }
            }
            point.systems = systems
                .into_iter()
                .map(|(o, s)| (o, s.into_iter().collect()))
                .collect();
            let d = &snap.diplomacy;
            point.wars = d
                .wars
                .iter()
                .map(|w| War {
                    id: w.id,
                    name: rd.name(&w.name),
                    since: w.start_date.clone(),
                    attackers: w.attackers.iter().map(|p| p.country.0).collect(),
                    defenders: w.defenders.iter().map(|p| p.country.0).collect(),
                    attacker_goal: w.attacker_goal.clone(),
                    defender_goal: w.defender_goal.clone(),
                    attacker_tired: w.attacker_exhaustion,
                    defender_tired: w.defender_exhaustion,
                })
                .collect();
            point.federations = d
                .federations
                .iter()
                .map(|f| Federation {
                    id: f.id,
                    name: rd.name(&f.name),
                    leader: f.leader.map(|l| l.0),
                    members: f.members.iter().map(|m| m.0).collect(),
                })
                .collect();
            point.truces = timeline::truces(gs)?
                .into_iter()
                .map(|t| (t.since, t.who))
                .collect();
            point.pacts = d.defensive_pacts.iter().map(|(a, b)| (a.0, b.0)).collect();
        }
        point.own.insert(*c, rd.own(&snap)?);
    }
    Ok(Capture {
        campaign: timeline::galaxy_id(gs)?,
        save_name: save.meta.name.clone(),
        logs: rd.events(&logs)?,
        point,
    })
}
