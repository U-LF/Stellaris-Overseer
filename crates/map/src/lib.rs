//! The galaxy map: every system and lane, borders, what sits in each system, and the
//! plain verdicts the map shows (who to fortify against, where forts go, which wars and
//! megastructures are worth it, what the creatures are and how to fight them).
//!
//! Everything is worked out from the save and the game files of the run; no verdict is
//! written for a particular save.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_export::empires::EmpireCard;
use stellaris_export::Report;
use stellaris_gamedata::GameData;
use stellaris_save::extract::galaxy::{GStarbase, Galaxy};
use stellaris_save::extract::territory::guest_station;
use stellaris_save::Snapshot;

pub mod creatures;
pub mod fallen;
pub mod fog;
pub mod geometry;
pub mod graph;
pub mod megas;
pub mod politics;
pub mod science;
pub mod systems;
pub mod threat;

use graph::Graph;

/// Everything the map view draws, in the shape its script reads.
#[derive(Debug, Serialize)]
pub struct MapBrief {
    pub date: String,
    pub me_id: String,
    pub you: You,
    pub systems: Vec<MapSystem>,
    pub fills: Vec<Fill>,
    pub empires: BTreeMap<String, MapEmpire>,
    pub links: Vec<Link>,
    pub nebulae: Vec<Nebula>,
    pub board: Vec<threat::BoardCard>,
    pub moves: Vec<threat::Move>,
    pub forts: Vec<threat::FortRow>,
    pub events: Vec<threat::Event>,
    pub timeline: Vec<threat::TimelineRow>,
    pub colonies: Vec<ColonyDot>,
    pub sx: BTreeMap<String, systems::SystemInfo>,
    pub closed: Vec<String>,
    pub megas: Vec<megas::MegaRow>,
    pub pol: politics::Politics,
    pub def: Vec<threat::DefenceLine>,
    pub fortplan: threat::FortPlan,
    pub capital: BTreeMap<String, u64>,
    pub can: BTreeMap<String, Vec<String>>,
    pub techname: BTreeMap<String, String>,
    pub gates: politics::Gates,
    pub creatures: Vec<creatures::Creature>,
    /// Marauder clans: their fleets, what hurts them and what you can do with them.
    pub marauders: Vec<creatures::Creature>,
    /// Fallen and awakened empires you have met: how they behave, what sets them off, when
    /// they wake.
    pub fallen: Vec<fallen::FallenCard>,
    /// Digs, anomalies, rifts, projects and the plan for the scientists.
    pub sci: Option<science::Science>,
    pub res: Vec<ResName>,
    /// What one unit of each resource is worth today, in energy (research priced as energy):
    /// the map sorts a system's output by it.
    pub prices: BTreeMap<String, f64>,
    pub lore: serde_json::Value,
    pub me: creatures::MeFacts,
    pub names: BTreeMap<String, String>,
    /// What the map's empire doesn't know, when the map is limited to its intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fog: Option<FogOut>,
}

#[derive(Debug, Serialize)]
pub struct You {
    pub id: String,
    pub name: String,
    pub power: f64,
    pub colonies: usize,
    pub pops: f64,
    pub influence: f64,
    /// [used, cap]
    pub starbases: [f64; 2],
}

#[derive(Debug, Serialize)]
pub struct MapSystem {
    pub id: u64,
    pub n: String,
    pub x: f64,
    pub y: f64,
    /// Owner country id.
    pub o: Option<u64>,
    /// Lanes to other systems, and their lengths.
    pub l: Vec<u64>,
    pub ll: Vec<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell: Option<Vec<[f64; 2]>>,
}

#[derive(Debug, Serialize)]
pub struct Fill {
    pub o: u64,
    pub p: [[f64; 2]; 3],
}

#[derive(Debug, Serialize)]
pub struct MapEmpire {
    pub name: String,
    pub color: [u8; 3],
    pub kind: String,
    /// you, fortify, watch or ignore.
    pub level: String,
    /// The move that targets it, if any.
    pub opp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etype: Option<String>,
    /// With the map limited to your intel: whether you have met them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub met: Option<bool>,
    /// Your intel on them (0-100).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intel: Option<i64>,
    /// The game's word for their fleet against yours, or "Unknown", when the exact
    /// figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pw: Option<String>,
}

/// What the map's empire doesn't know.
#[derive(Debug, Serialize)]
pub struct FogOut {
    /// all, intel or off.
    pub view: String,
    /// Stars it has no intel on: [x, y].
    pub unknown: Vec<[f64; 2]>,
    /// Lanes from a known system into unexplored space: [system, x, y of the far end].
    pub stubs: Vec<(u64, f64, f64)>,
}

#[derive(Debug, Serialize)]
pub struct Link {
    pub a: u64,
    pub b: u64,
    pub t: String,
    pub active: bool,
}

#[derive(Debug, Serialize)]
pub struct Nebula {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

#[derive(Debug, Serialize)]
pub struct ColonyDot {
    pub sys: u64,
    pub pops: f64,
}

#[derive(Debug, Serialize)]
pub struct ResName {
    pub key: String,
    pub name: String,
}

/// Shared lookups every part of the map works from.
pub struct Ctx<'a> {
    pub g: &'a Galaxy,
    pub snap: &'a Snapshot,
    pub report: &'a Report,
    pub game: &'a GameData,
    pub me: u64,
    pub graph: Graph,
    /// system id → owner.
    pub sys_owner: BTreeMap<u64, u64>,
    /// system id → name.
    pub sys_name: BTreeMap<u64, String>,
    /// Indices of the player's systems.
    pub mine: BTreeSet<usize>,
    /// Player colonies' pops by system index.
    pub pops: BTreeMap<usize, f64>,
    /// Player starbases above outpost level (they carry an FTL inhibitor), by index.
    pub forts: BTreeSet<usize>,
    /// Jumps from the player's space.
    pub border_dist: Vec<u32>,
    pub cards: BTreeMap<u64, &'a EmpireCard>,
    pub our_power: f64,
    pub prices: BTreeMap<String, f64>,
    /// Country names, for every country on the map.
    pub country_name: BTreeMap<u64, String>,
    pub year: f64,
    /// Set when the map is limited to what the empire knows.
    pub fog: Option<&'a fog::Fog>,
}

impl Ctx<'_> {
    pub fn name_of(&self, i: usize) -> String {
        self.sys_name
            .get(&self.graph.ids[i])
            .cloned()
            .unwrap_or_default()
    }
    pub fn ename(&self, o: Option<u64>) -> String {
        match o {
            None => "Unclaimed space".into(),
            Some(o) => self
                .country_name
                .get(&o)
                .cloned()
                .unwrap_or_else(|| format!("Country {o}")),
        }
    }
    /// The game's word for `c`'s fleet when the exact figure is beyond your intel.
    pub fn pword(&self, c: u64) -> Option<String> {
        self.fog.and_then(|f| f.word(c))
    }
    /// The same for a side whose fleets add up to `total`.
    pub fn side_word(&self, ids: &[u64], total: f64) -> Option<String> {
        self.fog.and_then(|f| f.side_word(ids, total))
    }
    /// "Fleet 12k: 140% of yours", or as far as your intel goes.
    /// Why a fleet is unknown: too little intel, or other empires hidden on purpose.
    pub fn unknown_why(&self) -> String {
        match self.fog.map(|f| f.view()) {
            Some(fog::View::Hidden) => "other empires are hidden".into(),
            _ => format!("needs intel {}", fog::NEED_WORD),
        }
    }
    pub fn fleet_text(&self, ids: &[u64], total: f64) -> String {
        let allies = if ids.len() > 1 { " with allies" } else { "" };
        match self.side_word(ids, total).as_deref() {
            None => format!(
                "Fleet {}{allies}: {}% of yours",
                k(total),
                pct(total, self.our_power)
            ),
            Some("Unknown") => format!("Fleet{allies} unknown: {}", self.unknown_why()),
            Some(w) => format!("Fleet{allies} {} ({w})", fog::meaning(w)),
        }
    }
    pub fn power_of(&self, c: u64) -> f64 {
        self.cards
            .get(&c)
            .and_then(|x| x.power)
            .or_else(|| self.g.countries.get(&c).and_then(|x| x.military_power))
            .unwrap_or(0.0)
    }
    pub fn systems_of(&self, o: u64) -> Vec<usize> {
        (0..self.graph.len())
            .filter(|&i| self.graph.owner[i] == Some(o))
            .collect()
    }
    pub fn is_colony(&self, i: usize) -> bool {
        self.pops.contains_key(&i)
    }
    pub fn colony_pops(&self, xs: impl IntoIterator<Item = usize>) -> f64 {
        // + 0.0: an empty float sum is -0.0
        xs.into_iter()
            .filter_map(|i| self.pops.get(&i))
            .sum::<f64>()
            + 0.0
    }
    /// What a unit of `r` is worth today (research is priced as energy).
    pub fn price(&self, r: &str) -> f64 {
        if r.ends_with("_research") {
            return self.prices.get("energy").copied().unwrap_or(1.0);
        }
        self.prices.get(r).copied().unwrap_or(0.0)
    }
    pub fn value(&self, m: &BTreeMap<String, f64>) -> f64 {
        m.iter().map(|(r, v)| self.price(r) * v).sum()
    }
    pub fn kind_of(&self, c: u64) -> &str {
        self.g
            .countries
            .get(&c)
            .map(|x| x.kind.as_str())
            .unwrap_or("")
    }
    pub fn has_tech(&self, c: u64, t: &str) -> bool {
        self.g
            .countries
            .get(&c)
            .is_some_and(|x| x.techs.iter().any(|y| y == t))
    }
    pub fn idx(&self, sys: u64) -> Option<usize> {
        self.graph.idx.get(&sys).copied()
    }
    pub fn resource_name(&self, r: &str) -> String {
        self.report
            .res_names
            .get(r)
            .cloned()
            .unwrap_or_else(|| self.game.loc.display(r))
    }
}

/// "1.2k" for thousands, plain otherwise.
pub fn k(v: f64) -> String {
    if v >= 1000.0 {
        let s = format!("{:.1}k", v / 1000.0);
        s.replace(".0k", "k")
    } else {
        format!("{}", v.round() as i64)
    }
}

pub fn pct(a: f64, b: f64) -> i64 {
    if b > 0.0 {
        (100.0 * a / b).round() as i64
    } else {
        0
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// "2313.01.24" → (2313, 1, 24).
pub fn ymd(d: &str) -> Option<(i64, usize, i64)> {
    let mut it = d.split('.');
    let y = it.next()?.parse().ok()?;
    let m: usize = it.next()?.parse().ok()?;
    let day = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
    (1..=12).contains(&m).then_some((y, m, day))
}

/// "2313.01.24" → "24 Jan 2313".
pub fn day_text(d: &str) -> String {
    ymd(d)
        .map(|(y, m, day)| format!("{day} {} {y}", MONTHS[m - 1]))
        .unwrap_or_else(|| d.to_string())
}

/// "2313.01.24" → "Jan 2313".
pub fn month_text(d: &str) -> String {
    ymd(d)
        .map(|(y, m, _)| format!("{} {y}", MONTHS[m - 1]))
        .unwrap_or_else(|| d.to_string())
}

/// "2313.01.24" → 2313.04 (years with a fraction).
pub fn year_of(d: &str) -> Option<f64> {
    ymd(d).map(|(y, m, day)| y as f64 + (m as f64 - 1.0) / 12.0 + (day as f64 - 1.0) / 365.0)
}

/// The colour the map prints an empire's first flag colour in.
pub fn rgb_of(game: &GameData, name: &str) -> Option<[u8; 3]> {
    game.map_colors
        .get(name)
        .or_else(|| game.flag_colors.get(name))
        .copied()
}

/// A star, for maps of other times than the save's own.
#[derive(Debug, Clone, PartialEq)]
pub struct Star {
    pub id: u64,
    pub name: String,
    pub x: f64,
    pub y: f64,
}

/// Every star of the galaxy. They don't move, so one save's do for the whole campaign.
pub fn stars(galaxy: &Galaxy, game: &GameData) -> Vec<Star> {
    let name = |s: &stellaris_save::extract::galaxy::GSystem| {
        s.name
            .as_ref()
            .map(|n| game.loc.name(n))
            .unwrap_or_else(|| format!("System {}", s.id))
    };
    galaxy
        .systems
        .iter()
        .map(|s| Star {
            id: s.id,
            name: name(s),
            x: s.x,
            y: s.y,
        })
        .collect()
}

/// Territory shapes for systems that change hands: the border cell of every system
/// anyone ever held, and the triangles that close the gaps between three of them
/// while they have one owner.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shapes {
    pub cells: BTreeMap<u64, Vec<[f64; 2]>>,
    pub gaps: BTreeSet<[u64; 3]>,
}

/// `held` says who holds which system, once for every date.
pub fn shapes(stars: &[Star], held: &[BTreeMap<u64, u64>]) -> Shapes {
    let points: Vec<(f64, f64)> = stars.iter().map(|s| (s.x, s.y)).collect();
    let ever: Vec<bool> = stars
        .iter()
        .map(|s| held.iter().any(|h| h.contains_key(&s.id)))
        .collect();
    let cells = geometry::cells(&points, &ever);
    let mut out = Shapes::default();
    for h in held {
        let mine: Vec<usize> = (0..stars.len())
            .filter(|&i| cells[i].is_some() && h.contains_key(&stars[i].id))
            .collect();
        let tris = geometry::gaps(
            &mine.iter().map(|&i| points[i]).collect::<Vec<_>>(),
            &mine.iter().map(|&i| h[&stars[i].id]).collect::<Vec<_>>(),
        );
        out.gaps
            .extend(tris.into_iter().map(|t| t.map(|k| stars[mine[k]].id)));
    }
    out.cells = stars
        .iter()
        .zip(cells)
        .filter_map(|(s, c)| Some((s.id, c?)))
        .collect();
    out
}

/// Builds the map for `galaxy` (read from the same save as `snap` and `report`).
pub fn build(galaxy: &Galaxy, snap: &Snapshot, report: &Report, game: &GameData) -> MapBrief {
    build_from(galaxy, snap, report, game, None)
}

/// The map as `view` lets the shown empire know the galaxy, as JSON: the names of empires
/// it hasn't met are kept out of every sentence.
pub fn view_json(
    view: fog::View,
    galaxy: &Galaxy,
    snap: &Snapshot,
    report: &Report,
    game: &GameData,
) -> serde_json::Result<String> {
    match fog::limit(view, galaxy, snap, report) {
        None => serde_json::to_string(&build(galaxy, snap, report, game)),
        Some((g, s, r, f)) => {
            let mut v = serde_json::to_value(build_from(&g, &s, &r, game, Some(&f)))?;
            f.scrub(&mut v);
            serde_json::to_string(&v)
        }
    }
}

fn build_from(
    galaxy: &Galaxy,
    snap: &Snapshot,
    report: &Report,
    game: &GameData,
    fog: Option<&fog::Fog>,
) -> MapBrief {
    let me = snap.player.country.0;
    // system owners: the country holding each system's starbase. An enclave or voidworms with
    // a station in an empire's system don't own it
    let guest = |sb: &&GStarbase| guest_station(sb.level.as_deref());
    let mut sys_owner: BTreeMap<u64, u64> = BTreeMap::new();
    for sb in (galaxy.starbases.iter().filter(|sb| !guest(sb)))
        .chain(galaxy.starbases.iter().filter(guest))
    {
        if let (Some(s), Some(o)) = (sb.system, sb.owner) {
            sys_owner.entry(s).or_insert(o);
        }
    }
    let graph = Graph::new(galaxy, &sys_owner);
    let sys_name: BTreeMap<u64, String> = galaxy
        .systems
        .iter()
        .map(|s| {
            (
                s.id,
                s.name
                    .as_ref()
                    .map(|n| game.loc.name(n))
                    .unwrap_or_else(|| format!("System {}", s.id)),
            )
        })
        .collect();
    let mine: BTreeSet<usize> = (0..graph.len())
        .filter(|&i| graph.owner[i] == Some(me))
        .collect();
    let mut pops: BTreeMap<usize, f64> = BTreeMap::new();
    for (planet, c) in &galaxy.colonies {
        if c.owner != Some(me) {
            continue;
        }
        if let Some(i) = galaxy
            .planet_system
            .get(planet)
            .and_then(|s| graph.idx.get(s))
        {
            *pops.entry(*i).or_default() += c.pops.unwrap_or(0.0);
        }
    }
    let forts: BTreeSet<usize> = galaxy
        .starbases
        .iter()
        .filter(|b| b.owner == Some(me) && b.level.as_deref() != Some("starbase_level_outpost"))
        .filter_map(|b| b.system.and_then(|s| graph.idx.get(&s).copied()))
        .collect();
    let border_dist = graph.distance_from(&mine);
    let cards: BTreeMap<u64, &EmpireCard> = report
        .empires
        .as_ref()
        .map(|e| {
            std::iter::once(&e.you)
                .chain(e.groups.iter().flat_map(|g| g.empires.iter()))
                .map(|c| (c.id, c))
                .collect()
        })
        .unwrap_or_default();
    let our_power = cards
        .get(&me)
        .and_then(|c| c.power)
        .or_else(|| galaxy.countries.get(&me).and_then(|c| c.military_power))
        .unwrap_or(1.0)
        .max(1.0);
    let prices = stellaris_export::world::market_prices(snap, game);
    let mut country_name: BTreeMap<u64, String> = BTreeMap::new();
    for (id, c) in &galaxy.countries {
        let n = cards
            .get(id)
            .map(|c| c.name.clone())
            .or_else(|| c.name.as_ref().map(|n| game.loc.name(n)))
            .unwrap_or_default();
        country_name.insert(*id, n);
    }
    let year = year_of(&snap.save.date).unwrap_or(2200.0);
    let cx = Ctx {
        g: galaxy,
        snap,
        report,
        game,
        me,
        graph,
        sys_owner,
        sys_name,
        mine,
        pops,
        forts,
        border_dist,
        cards,
        our_power,
        prices,
        country_name,
        year,
        fog,
    };

    let sx = systems::system_info(&cx);
    let megas = megas::mega_rows(&cx, &sx);
    let pol = politics::politics(&cx);
    let capital = politics::capitals(&cx);
    let th = threat::threats(&cx, &sx, &megas);

    // ---- map geometry
    let points: Vec<(f64, f64)> = galaxy.systems.iter().map(|s| (s.x, s.y)).collect();
    let owned: Vec<bool> = galaxy
        .systems
        .iter()
        .map(|s| cx.sys_owner.contains_key(&s.id))
        .collect();
    // stars you have no intel on still bound the borders, as they do in the game
    let (mut points, mut owned) = (points, owned);
    let known = points.len();
    if let Some(f) = fog {
        points.extend(f.unknown.iter().map(|p| (p[0], p[1])));
        owned.resize(points.len(), false);
    }
    let mut cells = geometry::cells(&points, &owned);
    cells.truncate(known);
    points.truncate(known);
    let shown: Vec<usize> = (0..points.len()).filter(|&i| cells[i].is_some()).collect();
    let fills = geometry::fills(
        &shown.iter().map(|&i| points[i]).collect::<Vec<_>>(),
        &shown
            .iter()
            .map(|&i| cx.sys_owner[&galaxy.systems[i].id])
            .collect::<Vec<_>>(),
    )
    .into_iter()
    .map(|(o, p)| Fill { o, p })
    .collect();
    let systems: Vec<MapSystem> = galaxy
        .systems
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut l: Vec<(u64, f64)> = s.lanes.clone();
            l.sort_by_key(|x| x.0);
            l.dedup_by_key(|x| x.0);
            MapSystem {
                id: s.id,
                n: cx.sys_name[&s.id].clone(),
                x: (s.x * 100.0).round() / 100.0,
                y: (s.y * 100.0).round() / 100.0,
                o: cx.sys_owner.get(&s.id).copied(),
                l: l.iter().map(|x| x.0).collect(),
                ll: l.iter().map(|x| x.1.round() as u64).collect(),
                cell: cells[i].take(),
            }
        })
        .collect();

    // ---- empires on the map
    let mut empires = BTreeMap::new();
    for &o in cx.sys_owner.values().collect::<BTreeSet<_>>() {
        let c = galaxy.countries.get(&o);
        let color = c
            .and_then(|c| c.colors.first())
            .and_then(|n| rgb_of(game, n))
            .unwrap_or([128, 128, 128]);
        empires.insert(
            o.to_string(),
            MapEmpire {
                name: cx.ename(Some(o)),
                color,
                kind: c.map(|c| c.kind.clone()).unwrap_or_default(),
                level: if o == me {
                    "you".into()
                } else {
                    th.level_of
                        .get(&o)
                        .cloned()
                        .unwrap_or_else(|| "ignore".into())
                },
                opp: th.opp_of.get(&o).cloned(),
                etype: if fog.is_some_and(|f| !f.met(o)) {
                    None
                } else {
                    politics::etype(c)
                },
                met: fog.filter(|f| f.rules(o)).map(|f| f.met(o)),
                intel: fog.and_then(|f| f.intel(o)),
                pw: cx.pword(o),
            },
        );
    }

    // ---- wormholes
    let by_id: BTreeMap<u64, &stellaris_save::extract::galaxy::GBypass> =
        galaxy.bypasses.iter().map(|b| (b.id, b)).collect();
    let mut links = Vec::new();
    let mut seen = BTreeSet::new();
    for b in galaxy.bypasses.iter().filter(|b| b.kind == "wormhole") {
        let (Some(a), Some(o)) = (
            b.system,
            b.linked_to
                .and_then(|l| by_id.get(&l))
                .and_then(|o| o.system),
        ) else {
            continue;
        };
        if a != o && seen.insert((a.min(o), a.max(o))) {
            links.push(Link {
                a,
                b: o,
                t: "wormhole".into(),
                active: b.active,
            });
        }
    }

    let nebulae = galaxy
        .nebulae
        .iter()
        .map(|n| Nebula {
            name: n
                .name
                .as_ref()
                .map(|t| game.loc.name(t))
                .unwrap_or_default(),
            x: (n.x * 100.0).round() / 100.0,
            y: (n.y * 100.0).round() / 100.0,
            r: n.radius,
        })
        .collect();
    let gates = politics::gates(&cx, &sx, &megas);
    let (can, techname) = politics::mega_techs(&cx);
    let creatures::Creatures {
        creatures,
        marauders,
        fallen,
        lore,
        me: mefacts,
        names,
    } = creatures::creatures(&cx);
    let fallen = fallen::cards(&cx, fallen);

    let closed_to_me: BTreeSet<u64> = galaxy
        .relations
        .closed
        .iter()
        .filter(|(o, to)| {
            *to == me
                && galaxy.countries.get(o).is_some_and(|c| {
                    matches!(
                        c.kind.as_str(),
                        "default"
                            | "fallen_empire"
                            | "awakened_fallen_empire"
                            | "dormant_marauders"
                            | "awakened_marauders"
                    )
                })
        })
        .map(|(o, _)| *o)
        .collect();
    let sci = science::science(&cx, &sx, &closed_to_me);

    let econ = report.economy.as_ref();
    let influence = econ
        .and_then(|e| e.resources.iter().find(|r| r.key == "influence"))
        .and_then(|r| r.stockpile)
        .unwrap_or(0.0);
    let used = econ.and_then(|e| e.starbase_capacity_used).unwrap_or(0.0);
    let cap = econ.and_then(|e| e.starbase_capacity_max).unwrap_or(0.0);
    let you = You {
        id: me.to_string(),
        name: report.header.empire_name.clone(),
        power: cx.our_power.round(),
        colonies: cx.pops.len(),
        pops: cx.pops.values().sum::<f64>().round(),
        influence: influence.round(),
        starbases: [used, cap],
    };
    let colonies = cx
        .pops
        .iter()
        .map(|(&i, &p)| ColonyDot {
            sys: cx.graph.ids[i],
            pops: p.round(),
        })
        .collect();
    let res = systems::RES
        .iter()
        .map(|&(k, n)| ResName {
            key: k.into(),
            name: report
                .res_names
                .get(k)
                .cloned()
                .unwrap_or_else(|| n.to_string()),
        })
        .collect();
    let prices = systems::RES
        .iter()
        .map(|&(k, _)| (k.to_string(), (cx.price(k) * 1000.0).round() / 1000.0))
        .collect();
    // in the order of their names as text, as before
    let closed = closed_to_me
        .iter()
        .map(u64::to_string)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    MapBrief {
        date: snap.save.date.clone(),
        me_id: me.to_string(),
        you,
        systems,
        fills,
        empires,
        links,
        nebulae,
        board: th.board,
        moves: th.moves,
        forts: th.forts,
        events: th.events,
        timeline: th.timeline,
        colonies,
        sx: sx.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        closed,
        megas,
        pol,
        def: th.def,
        fortplan: th.fortplan,
        capital: capital
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        can,
        techname,
        gates,
        creatures,
        marauders,
        fallen,
        sci,
        res,
        prices,
        lore,
        me: mefacts,
        names,
        fog: fog.map(|f| FogOut {
            view: f.view.key().into(),
            unknown: f.unknown.clone(),
            stubs: f
                .stubs
                .iter()
                .map(|(s, p)| {
                    (
                        *s,
                        (p[0] * 100.0).round() / 100.0,
                        (p[1] * 100.0).round() / 100.0,
                    )
                })
                .collect(),
        }),
    }
}
