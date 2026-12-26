//! Threats and moves: who can reach your colonies and is worth fortifying against, the
//! fewest forts that keep them out (with a fallback line), border wars and megastructures
//! worth taking, and the events worth knowing about. All of it is worked out from the save.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::graph::{min_cut, Graph};
use crate::megas::{split_stage, MegaRow};
use crate::systems::SystemInfo;
use crate::{day_text, k, month_text, pct, year_of, Ctx};

// ------------------------------------------------------------------ output shapes

#[derive(Debug, Serialize, Clone)]
pub struct BoardCard {
    pub id: String,
    pub name: String,
    pub power: f64,
    pub jumps: Option<u32>,
    pub systems: usize,
    pub level: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<f64>,
    /// The game's word for `side` (or `power`) when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pw: Option<String>,
    pub why: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub act: Option<String>,
    #[serde(rename = "move")]
    pub mv: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<BoardMap>,
    pub kind: String,
    pub color: [u8; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    pub far: bool,
}

#[derive(Debug, Serialize, Clone, Default)]
pub struct BoardMap {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub door: Vec<[u64; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub forts: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nogo: Vec<u64>,
}

#[derive(Debug, Serialize, Clone, Default)]
pub struct Move {
    pub id: String,
    pub when: String,
    /// defend, war or skip
    pub kind: String,
    /// do, consider or skip
    pub verdict: String,
    pub title: String,
    pub one: String,
    pub facts: Vec<String>,
    pub map: MoveMap,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbers: Option<FortNumbers>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pins: Option<Vec<Pin>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enemy: Option<Vec<NamePower>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enemy_power: Option<f64>,
    /// The game's word for `enemy_power` when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ew: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub you: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take_ids: Option<Vec<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colonies: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claimed: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim_cost: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_claims: Option<Vec<NewClaim>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lanes: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<Route>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<Vec<Gain>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<SkipRow>>,
}

#[derive(Debug, Serialize, Clone, Default)]
pub struct MoveMap {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub focus: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plan: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub door: Vec<[u64; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tint: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub take: Vec<u64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct FortNumbers {
    pub open_before: f64,
    pub open_after: f64,
    pub colonies: usize,
    pub colonies_after: usize,
    /// Who the forts keep out, for the labels.
    pub vs: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct Pin {
    pub sys: u64,
    pub label: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct NamePower {
    pub name: String,
    pub power: f64,
    /// The game's word for it when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct NewClaim {
    pub name: String,
    pub cost: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct Route {
    pub to: Vec<u64>,
    pub war: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Gain {
    pub name: String,
    pub value: f64,
    pub makes: BTreeMap<String, f64>,
    pub upkeep: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<f64>,
    pub sys: u64,
}

#[derive(Debug, Serialize, Clone)]
pub struct SkipRow {
    pub name: String,
    pub owner: String,
    pub jumps: u32,
    pub why: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct FortRow {
    pub sys: u64,
    pub name: String,
    pub level: String,
    pub yard: bool,
    /// holds (keeps out someone worth watching), quiet (faces only weak neighbours) or none.
    pub job: String,
    pub vs: Vec<String>,
}

#[derive(Debug, Serialize, Clone, Default)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub level: String,
    pub when: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub odds: Option<String>,
    pub r#where: Vec<u64>,
    pub jumps: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Other>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power: Option<f64>,
    /// The game's word for `power` when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pw: Option<String>,
    pub facts: Vec<String>,
    pub r#do: Vec<String>,
    pub spots: Vec<Spot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_go: Vec<NoGo>,
    /// Countries to colour when the event is picked.
    pub tint: Vec<String>,
    /// Lines to draw (a wormhole from your space to where it starts).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<[u64; 2]>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Other {
    pub sys: u64,
    pub name: String,
    pub owner: String,
    pub jumps: Option<u32>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Spot {
    pub sys: u64,
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct NoGo {
    pub sys: u64,
    pub name: String,
    pub jumps: Option<u32>,
}

#[derive(Debug, Serialize, Clone)]
pub struct TimelineRow {
    pub date: String,
    pub y: f64,
    pub title: String,
    /// do, news or event
    pub kind: String,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Clone, Copy, Default)]
pub struct Sum {
    pub systems: usize,
    pub colonies: usize,
    pub pops: f64,
    pub worth: f64,
}

#[derive(Debug, Serialize, Clone)]
pub struct DefenceLine {
    pub id: String,
    pub name: String,
    pub short: String,
    pub rating: String,
    pub now: Sum,
    pub stoppers: Vec<u64>,
    pub line1: Vec<u64>,
    pub backup: Vec<u64>,
    pub between: Vec<u64>,
    pub between_sum: Sum,
    pub given_up: Vec<u64>,
    pub given_up_sum: Sum,
    pub heavy: Vec<u64>,
    pub doors: Vec<[u64; 2]>,
    pub backup_saves: Sum,
    pub paths: Vec<Vec<u64>>,
}

#[derive(Debug, Serialize, Clone, Default)]
pub struct FortPlan {
    pub sites: Vec<FortSite>,
    pub hold: Vec<Hold>,
    pub free: i64,
    pub used: f64,
    pub cap: f64,
}

#[derive(Debug, Serialize, Clone)]
pub struct FortSite {
    pub sys: u64,
    pub score: f64,
    pub roles: Vec<SiteRole>,
    /// now (against an empire) or event
    pub when: String,
    pub heavy: bool,
    pub colony: bool,
    pub val: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct SiteRole {
    pub t: String,
    pub role: String,
    pub pops: f64,
    pub colonies: usize,
    pub with: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct Hold {
    pub sys: u64,
    pub holds: Vec<String>,
    pub heavy: bool,
    pub colony: bool,
}

pub struct Threats {
    pub board: Vec<BoardCard>,
    pub moves: Vec<Move>,
    pub forts: Vec<FortRow>,
    pub events: Vec<Event>,
    pub timeline: Vec<TimelineRow>,
    pub def: Vec<DefenceLine>,
    pub fortplan: FortPlan,
    pub level_of: BTreeMap<u64, String>,
    pub opp_of: BTreeMap<u64, String>,
}

// ------------------------------------------------------------------ the model

/// One attacker and who fights beside it.
#[derive(Clone)]
struct Actor {
    id: u64,
    name: String,
    side: Vec<(u64, String)>,
    side_power: f64,
    ratio: f64,
    near: u32,
    truce: Option<String>,
    overlord: Option<u64>,
    rival: bool,
    claims_on_us: usize,
    plans_war: Option<String>,
    worm: bool,
    route: bool,
    /// No forts are planned against it: a friend, or an awakened empire too far off to come soon.
    no_forts: bool,
    rating: String,
    reason: String,
    motive: Vec<String>,
}

/// Something that can come at you: an empire's side, or an event that starts somewhere.
struct Threat {
    id: String,
    name: String,
    /// fortify, watch or event
    rating: String,
    /// (attacker, allies) for empires.
    atts: Vec<(u64, Vec<u64>)>,
    worm: bool,
    /// Event sources (ignore borders).
    src: Vec<usize>,
}

#[derive(Default)]
struct Plan {
    now: BTreeMap<usize, u32>,
    stoppers: Vec<usize>,
    hold_core: Vec<usize>,
    given_up: Vec<usize>,
    backup: Vec<usize>,
    between: Vec<usize>,
    heavy: Vec<usize>,
    doors: Vec<Vec<usize>>,
    backup_saves: Sum,
}

struct Model<'a, 'b> {
    cx: &'a Ctx<'b>,
    sx: &'a BTreeMap<u64, SystemInfo>,
    mine: BTreeSet<usize>,
    colonies: BTreeSet<usize>,
    val: BTreeMap<usize, &'static str>,
    exist: BTreeSet<usize>,
    /// Countries whose closed borders stop others (empires, fallen empires, marauders).
    borders: BTreeSet<u64>,
}

impl Model<'_, '_> {
    fn g(&self) -> &Graph {
        &self.cx.graph
    }

    fn passable(&self, att: u64, allies: &[u64], i: usize) -> bool {
        match self.g().owner[i] {
            None => true,
            Some(o) if o == self.cx.me || o == att || allies.contains(&o) => true,
            // closed borders only bind empires: creatures and guardians hold no borders
            Some(o) => !(self.borders.contains(&o) && self.g().closed.contains(&(o, att))),
        }
    }

    fn ok(&self, t: &Threat, i: usize) -> bool {
        t.atts.is_empty() || t.atts.iter().any(|(a, al)| self.passable(*a, al, i))
    }

    fn sources(&self, t: &Threat) -> Vec<usize> {
        if !t.src.is_empty() {
            return t.src.clone();
        }
        let ids: BTreeSet<u64> = t
            .atts
            .iter()
            .flat_map(|(a, al)| std::iter::once(*a).chain(al.iter().copied()))
            .collect();
        (0..self.g().len())
            .filter(|&i| self.g().owner[i].is_some_and(|o| ids.contains(&o)))
            .collect()
    }

    fn reached(
        &self,
        t: &Threat,
        blockers: &BTreeSet<usize>,
    ) -> (BTreeMap<usize, u32>, Vec<usize>) {
        let (dist, prev) = self
            .g()
            .bfs(&self.sources(t), &|i| self.ok(t, i), t.worm, &|i| {
                blockers.contains(&i)
            });
        (
            self.mine
                .iter()
                .filter(|&&i| dist[i] != u32::MAX)
                .map(|&i| (i, dist[i]))
                .collect(),
            prev,
        )
    }

    fn cut(
        &self,
        t: &Threat,
        targets: &BTreeSet<usize>,
        blockers: &BTreeSet<usize>,
        fixed: &BTreeSet<usize>,
    ) -> Option<Vec<usize>> {
        let tg: Vec<usize> = targets.iter().copied().collect();
        min_cut(
            self.g(),
            &self.sources(t),
            &tg,
            &|i| self.ok(t, i),
            t.worm,
            &|i| blockers.contains(&i),
            &|i| {
                if !self.mine.contains(&i) || fixed.contains(&i) {
                    None
                } else if self.exist.contains(&i) {
                    Some(95)
                } else {
                    Some(100)
                }
            },
        )
    }

    /// Your systems a threat reaches without passing a system you could still fortify.
    fn unprotectable(
        &self,
        t: &Threat,
        fixed: &BTreeSet<usize>,
        blockers: &BTreeSet<usize>,
    ) -> BTreeSet<usize> {
        let (dist, _) = self.g().bfs(
            &self.sources(t),
            &|i| self.ok(t, i) && (!self.mine.contains(&i) || fixed.contains(&i)),
            t.worm,
            &|i| blockers.contains(&i),
        );
        let mut hit = BTreeSet::new();
        for u in (0..self.g().len()).filter(|&u| dist[u] != u32::MAX) {
            if self.mine.contains(&u) {
                hit.insert(u);
            }
            for v in self.g().neighbours(u, t.worm) {
                if self.mine.contains(&v)
                    && fixed.contains(&v)
                    && self.ok(t, v)
                    && !blockers.contains(&v)
                {
                    hit.insert(v);
                }
            }
        }
        hit
    }

    fn sum(&self, xs: impl IntoIterator<Item = usize>) -> Sum {
        let xs: BTreeSet<usize> = xs.into_iter().collect();
        let cols: Vec<usize> = xs
            .iter()
            .copied()
            .filter(|i| self.colonies.contains(i))
            .collect();
        Sum {
            systems: xs.len(),
            colonies: cols.len(),
            pops: self.cx.colony_pops(cols.iter().copied()).round(),
            worth: xs
                .iter()
                .map(|&i| self.sx.get(&self.g().ids[i]).map(|x| x.w).unwrap_or(0.0))
                .sum::<f64>()
                .round(),
        }
    }

    fn plan(&self, t: &Threat) -> Option<Plan> {
        let (now, prev) = self.reached(t, &self.exist);
        if now.is_empty() {
            return None;
        }
        let stoppers: Vec<usize> = self
            .exist
            .iter()
            .copied()
            .filter(|f| now.contains_key(f))
            .collect();
        let none = BTreeSet::new();
        let hold_all = self
            .cut(t, &self.mine, &self.exist, &none)
            .unwrap_or_default();
        let core: BTreeSet<usize> = self
            .mine
            .iter()
            .copied()
            .filter(|i| self.val.contains_key(i))
            .collect();
        let mut hold_core = self.cut(t, &core, &self.exist, &none).unwrap_or_default();
        let with_core: BTreeSet<usize> =
            self.exist.iter().chain(hold_core.iter()).copied().collect();
        let (after_core, _) = self.reached(t, &with_core);
        let mut line1: BTreeSet<usize> = hold_core.iter().chain(stoppers.iter()).copied().collect();
        let mut given_up: BTreeSet<usize> = after_core
            .keys()
            .copied()
            .filter(|i| !line1.contains(i))
            .collect();
        if hold_core.len() >= hold_all.len() {
            // giving ground only counts if it saves a fort
            hold_core = hold_all;
            given_up.clear();
            line1 = hold_core.iter().chain(stoppers.iter()).copied().collect();
        }
        let rest: BTreeSet<usize> = self.exist.difference(&line1).copied().collect();
        let (backup, between) = if line1.is_empty() {
            (Vec::new(), BTreeSet::new())
        } else {
            let lost = self.unprotectable(t, &line1, &rest);
            let targets: BTreeSet<usize> = self
                .colonies
                .iter()
                .copied()
                .filter(|c| !line1.contains(c) && !lost.contains(c))
                .collect();
            let backup = self.cut(t, &targets, &rest, &line1).unwrap_or_default();
            let mut between = BTreeSet::new();
            if !backup.is_empty() {
                let bl: BTreeSet<usize> = rest.iter().chain(backup.iter()).copied().collect();
                let (r2, _) = self.reached(t, &bl);
                between = r2.keys().copied().filter(|i| !backup.contains(i)).collect();
            }
            (backup, between)
        };
        let mut heavy = Vec::new();
        for &f in &line1 {
            let behind = self.g().lanes[f]
                .iter()
                .any(|j| self.colonies.contains(j) && !now.contains_key(j))
                || self.colonies.contains(&f);
            if (behind && backup.is_empty()) || self.colonies.contains(&f) {
                heavy.push(f);
            }
        }
        let backup_saves = if line1.is_empty() {
            Sum::default()
        } else {
            let (fallen, _) = self.reached(t, &rest);
            self.sum(
                fallen
                    .keys()
                    .copied()
                    .filter(|i| !between.contains(i) && !backup.contains(i)),
            )
        };
        let doors: Vec<Vec<usize>> = (if hold_core.is_empty() {
            &stoppers
        } else {
            &hold_core
        })
        .iter()
        .take(4)
        .filter(|&&f| prev[f] != crate::graph::NONE || self.sources(t).contains(&f))
        .map(|&f| Graph::path(&prev, f))
        .collect();
        Some(Plan {
            now,
            stoppers,
            hold_core,
            given_up: given_up.into_iter().collect(),
            backup,
            between: between.into_iter().collect(),
            heavy,
            doors,
            backup_saves,
        })
    }

    /// Colonies the given attackers reach past `blockers`.
    fn exposure(&self, ts: &[&Threat], blockers: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        for t in ts {
            let (r, _) = self.reached(t, blockers);
            out.extend(r.keys().copied().filter(|i| self.colonies.contains(i)));
        }
        out
    }
}

fn level_order(l: &str) -> u8 {
    match l {
        "fortify" => 0,
        "watch" => 1,
        _ => 2,
    }
}

/// Common words that make empire names long ("United", "Coalition"…), for labels.
pub fn short_name(n: &str) -> String {
    const PRE: &[&str] = &[
        "Great",
        "United",
        "Galactic",
        "Democratic",
        "Federated",
        "Cybernetic",
        "Immutable",
        "Timeless",
        "Forgotten",
        "Holy",
        "Divine",
        "Sacred",
        "Grand",
        "Free",
        "Allied",
    ];
    const POST: &[&str] = &[
        "Coalition",
        "Consciousness",
        "Foundation",
        "State",
        "Accord",
        "Suzerainty",
        "Concord",
        "Autocracy",
        "Hegemony",
        "Alliance",
        "Consumer Products",
        "Confederation",
        "Bloodletters",
        "Conglomerate",
        "Kingdom",
        "Nations",
        "Company",
        "Union",
        "Empire",
        "Republic",
        "Federation",
        "Directorate",
        "Commonwealth",
        "Collective",
        "Assembly",
        "Dominion",
        "Imperium",
        "League",
        "Compact",
        "Combine",
    ];
    let mut s = n.trim().to_string();
    for p in PRE {
        if let Some(r) = s.strip_prefix(&format!("{p} ")) {
            s = r.to_string();
        }
    }
    for p in POST {
        if let Some(r) = s.strip_suffix(&format!(" {p}")) {
            s = r.to_string();
        }
    }
    // "United Nations of Earth" stays whole: only shorten to a single name
    if s.is_empty() || s.contains(' ') {
        n.to_string()
    } else {
        s
    }
}

/// "Kazam Freebooters'" / "Xanid's".
fn poss(n: &str) -> String {
    if n.ends_with('s') {
        format!("{n}'")
    } else {
        format!("{n}'s")
    }
}

/// "9 jumps away", or no route when the lanes you know don't reach it.
fn away(near: u32) -> String {
    if near == u32::MAX {
        "No lane you know leads there".into()
    } else {
        format!("{near} jumps away")
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn joined(xs: &[String]) -> String {
    match xs.len() {
        0 => String::new(),
        1 => xs[0].clone(),
        2 => format!("{} and {}", xs[0], xs[1]),
        _ => format!("{} and {}", xs[..xs.len() - 1].join(", "), xs[xs.len() - 1]),
    }
}

/// Monthly influence for one claim, by the game's defines and your modifiers.
struct Claims {
    base: f64,
    starbase: f64,
    colony: f64,
    distance: f64,
    max: f64,
    rival: f64,
    mult: f64,
}

impl Claims {
    fn new(cx: &Ctx) -> Self {
        let d = &cx.game.world.defines;
        let get = |k: &str, v: f64| d.get(k).copied().unwrap_or(v);
        // every claim discount the empire has: ethics, civics, origin, perks and
        // policies, and also techs, traditions, edicts, council and timed modifiers
        let sum = stellaris_export::mods::empire_modifiers(cx.snap, cx.game)
            .get("country_claim_influence_cost_mult");
        Claims {
            base: get("CLAIM_COST_BASE", 50.0),
            starbase: get("CLAIM_COST_STARBASE", 25.0),
            colony: get("CLAIM_COST_COLONY", 25.0),
            distance: get("CLAIM_COST_DISTANCE", 25.0),
            max: get("CLAIM_COST_MAX", 1000.0),
            rival: get("CLAIM_COST_RIVAL_DISCOUNT", -0.2),
            mult: (1.0 + sum).max(0.0),
        }
    }

    fn cost(&self, upgraded: bool, colony: bool, jumps: u32, rival: bool) -> i64 {
        let raw = self.base
            + if upgraded { self.starbase } else { 0.0 }
            + if colony { self.colony } else { 0.0 }
            + self.distance * jumps.max(1) as f64;
        let v = raw * self.mult * if rival { 1.0 + self.rival } else { 1.0 };
        v.min(self.max).round() as i64
    }
}

pub fn threats(cx: &Ctx, sx: &BTreeMap<u64, SystemInfo>, megas: &[MegaRow]) -> Threats {
    let g = &cx.graph;
    let me = cx.me;
    let mine = cx.mine.clone();
    let colonies: BTreeSet<usize> = cx.pops.keys().copied().collect();
    let exist = cx.forts.clone();
    // rifts nobody has finished: whoever owns the system may go in
    let rifts: BTreeSet<u64> = (cx.g.science.rifts.iter())
        .filter(|r| r.status != "finished")
        .map(|r| r.system)
        .collect();
    let mut val: BTreeMap<usize, &'static str> = BTreeMap::new();
    for &i in &mine {
        let x = sx.get(&g.ids[i]);
        let v = if colonies.contains(&i) {
            Some("colony")
        } else if exist.contains(&i) {
            Some("fort")
        } else if x.is_some_and(|x| !x.mg.is_empty()) {
            Some("megastructure")
        } else if x.is_some_and(|x| x.sites_open > 0) {
            Some("dig site")
        } else if rifts.contains(&g.ids[i]) {
            Some("astral rift")
        } else if x.is_some_and(|x| x.w >= 12.0) {
            Some("stations")
        } else {
            None
        };
        if let Some(v) = v {
            val.insert(i, v);
        }
    }
    let m = Model {
        cx,
        sx,
        mine: mine.clone(),
        colonies: colonies.clone(),
        val,
        exist: exist.clone(),
        borders: cx
            .g
            .countries
            .iter()
            .filter(|(_, c)| {
                matches!(
                    c.kind.as_str(),
                    "default"
                        | "fallen_empire"
                        | "awakened_fallen_empire"
                        | "dormant_marauders"
                        | "awakened_marauders"
                )
            })
            .map(|(id, _)| *id)
            .collect(),
    };
    let bd = &cx.border_dist;
    let near_of = |o: u64| -> u32 {
        cx.systems_of(o)
            .iter()
            .map(|&i| bd[i])
            .min()
            .unwrap_or(u32::MAX)
    };
    let jumps_opt = |d: u32| (d != u32::MAX).then_some(d);
    let our = cx.our_power;
    let card = |c: u64| cx.cards.get(&c).copied();
    let ties = |c: u64| card(c).map(|x| x.ties.clone()).unwrap_or_default();
    let truce_end = |c: u64| {
        ties(c)
            .iter()
            .find_map(|t| t.strip_prefix("Truce until ").map(|s| s.to_string()))
    };
    let rival = |c: u64| {
        ties(c)
            .iter()
            .any(|t| t == "Rivals you" || t == "Your rival")
    };
    let dip = &cx.snap.diplomacy;
    let overlord_of = |c: u64| {
        dip.subjects
            .iter()
            .find(|s| s.subject.0 == c)
            .map(|s| s.overlord.0)
    };
    let fed_of: BTreeMap<u64, (u64, bool)> = cx
        .report
        .empires
        .iter()
        .flat_map(|e| e.federations.iter())
        .flat_map(|f| {
            f.members
                .iter()
                .map(move |r| (r.id, (f.id, true)))
                .chain(f.associates.iter().map(move |r| (r.id, (f.id, false))))
        })
        .collect();
    let claims_on: BTreeMap<u64, usize> = {
        let mut out: BTreeMap<u64, usize> = BTreeMap::new();
        for s in &cx.g.systems {
            if !cx.idx(s.id).is_some_and(|i| mine.contains(&i)) {
                continue;
            }
            for c in &s.claims {
                *out.entry(c.owner).or_default() += 1;
            }
        }
        out
    };

    // ---------------------------------------------------------- rate every empire
    let mut actors: Vec<Actor> = Vec::new();
    for (&id, c) in &cx.g.countries {
        if id == me || !(c.kind == "default" || c.kind == "awakened_fallen_empire") {
            continue;
        }
        if cx.systems_of(id).is_empty() {
            continue;
        }
        let name = cx.ename(Some(id));
        let mut side = vec![(id, name.clone())];
        if let Some(&(fid, true)) = fed_of.get(&id) {
            for (&o, &(f2, full)) in &fed_of {
                if o != id && f2 == fid && full && o != me {
                    side.push((o, cx.ename(Some(o))));
                }
            }
        }
        for s in &dip.subjects {
            if s.overlord.0 == id
                && s.joins_overlord_wars.as_deref() == Some("all")
                && s.subject.0 != me
            {
                side.push((s.subject.0, cx.ename(Some(s.subject.0))));
            }
        }
        let side_power: f64 = side.iter().map(|(o, _)| cx.power_of(*o)).sum();
        let worm = cx.has_tech(id, "tech_wormhole_stabilization");
        let allies: Vec<u64> = side[1..].iter().map(|x| x.0).collect();
        let t = Threat {
            id: id.to_string(),
            name: name.clone(),
            rating: String::new(),
            atts: vec![(id, allies)],
            worm,
            src: Vec::new(),
        };
        let route = !m.reached(&t, &BTreeSet::new()).0.is_empty();
        let plans_war = c.war_plan.as_ref().filter(|w| w.target == me).map(|w| {
            w.date
                .as_deref()
                .map(month_text)
                .unwrap_or_else(|| "soon".into())
        });
        actors.push(Actor {
            id,
            name,
            side,
            side_power,
            ratio: side_power / our,
            near: near_of(id),
            truce: truce_end(id),
            overlord: overlord_of(id),
            rival: rival(id),
            claims_on_us: claims_on.get(&id).copied().unwrap_or(0),
            plans_war,
            worm,
            route,
            no_forts: false,
            rating: String::new(),
            reason: String::new(),
            motive: Vec::new(),
        });
    }
    for a in &mut actors {
        let mut motive = Vec::new();
        if let Some(d) = &a.plans_war {
            motive.push(format!("Preparing a war on you, ready by {d}"));
        }
        if a.rival {
            motive.push("Rivals you".to_string());
        }
        if a.claims_on_us > 0 {
            motive.push(format!(
                "Claims {} of yours",
                plural(a.claims_on_us, "system", "systems")
            ));
        }
        let ids: Vec<u64> = a.side.iter().map(|x| x.0).collect();
        let p = cx.fleet_text(&ids, a.side_power);
        // a fallen empire that has woken is never one to ignore, however far or quiet it is
        let woken =
            cx.g.countries
                .get(&a.id)
                .filter(|c| c.kind == "awakened_fallen_empire")
                .filter(|_| cx.fog.is_none_or(|f| f.met(a.id)))
                .map(crate::fallen::awake_stance);
        let (r, why) = if let Some((stance, hostile)) = woken {
            let ours = dip
                .subjects
                .iter()
                .any(|s| s.overlord.0 == a.id && s.subject.0 == me);
            a.no_forts = ours || !hostile || a.near > 8;
            if ours {
                ("watch", "Awake. You are their subject".to_string())
            } else if !hostile {
                ("watch", stance.to_string())
            } else if let Some(t) = &a.truce {
                (
                    "watch",
                    format!("Awake, but a truce holds until {}", month_text_long(t)),
                )
            } else if a.near > 8 {
                ("watch", format!("{stance}. {}", away(a.near)))
            } else if !a.route {
                ("watch", format!("{stance}. No way into your space yet"))
            } else {
                (
                    "fortify",
                    format!("{stance}. They have {}", crate::fallen::fleet(cx, a.id).2),
                )
            }
        } else if a.near > 8 {
            ("ignore", away(a.near))
        } else if !a.route {
            ("ignore", "Has no way into your space".to_string())
        } else if a.ratio < 0.15 {
            (
                "ignore",
                if a.side_power < 1.0 {
                    "No fleet".to_string()
                } else if cx.side_word(&ids, a.side_power).is_none() {
                    format!(
                        "Fleet {}, {}% of yours",
                        k(a.side_power),
                        pct(a.side_power, our)
                    )
                } else {
                    cx.fleet_text(&ids, a.side_power)
                },
            )
        } else if a.overlord.is_some() {
            (
                "watch",
                format!(
                    "{} vassal: it can only declare war on its overlord",
                    poss(&cx.ename(a.overlord))
                ),
            )
        } else if let Some(t) = &a.truce {
            if motive.is_empty() {
                (
                    "ignore",
                    format!("Truce with you until {}", month_text_long(t)),
                )
            } else {
                (
                    "watch",
                    format!(
                        "{}, but a truce holds until {}",
                        motive[0],
                        month_text_long(t)
                    ),
                )
            }
        } else if a.plans_war.is_some() || (!motive.is_empty() && a.ratio >= 0.4) {
            ("fortify", format!("{}. {p}", motive.join(", ")))
        } else if !motive.is_empty() {
            ("watch", format!("{}. {p}", motive.join(", ")))
        } else {
            ("ignore", format!("No claims on you and not a rival. {p}"))
        };
        a.rating = r.into();
        a.reason = why;
        a.motive = motive;
    }
    // an empire that fights beside a stronger-rated one is counted there
    let sides: Vec<(u64, String, String)> = actors
        .iter()
        .filter(|a| a.rating != "ignore")
        .flat_map(|a| {
            a.side[1..]
                .iter()
                .map(move |x| (x.0, a.name.clone(), a.rating.clone()))
        })
        .collect();
    for a in actors
        .iter_mut()
        .filter(|a| a.rating == "ignore" && a.route && a.near <= 8)
    {
        if let Some((_, with, _)) = sides.iter().find(|x| x.0 == a.id) {
            a.reason = format!("Fights beside {}: counted with them", short_name(with));
        }
    }
    actors.sort_by(|a, b| {
        level_order(&a.rating)
            .cmp(&level_order(&b.rating))
            .then(a.near.cmp(&b.near))
            .then(b.side_power.total_cmp(&a.side_power))
    });

    // ---------------------------------------------------------- threats to plan forts against
    let mut ts: Vec<Threat> = Vec::new();
    for a in actors
        .iter()
        .filter(|a| a.rating != "ignore" && !a.no_forts)
    {
        ts.push(Threat {
            id: a.id.to_string(),
            name: if a.side.len() > 1 {
                a.side
                    .iter()
                    .map(|x| short_name(&x.1))
                    .collect::<Vec<_>>()
                    .join(" + ")
            } else {
                a.name.clone()
            },
            rating: a.rating.clone(),
            atts: vec![(a.id, a.side[1..].iter().map(|x| x.0).collect())],
            worm: a.worm,
            src: Vec::new(),
        });
    }
    // events: where they would start
    let capitals = crate::politics::capitals(cx);
    let marauders: Vec<u64> =
        cx.g.countries
            .iter()
            .filter(|(_, c)| c.kind == "dormant_marauders")
            .map(|(id, _)| *id)
            .collect();
    let khan_risen =
        cx.g.countries
            .values()
            .any(|c| c.kind == "awakened_marauders");
    // the galaxy marks each clan's home with a `marauder_capital_N` system flag
    let flagged = |pre: &str| -> Vec<usize> {
        cx.g.systems
            .iter()
            .filter(|s| s.flags.iter().any(|f| f.starts_with(pre)))
            .filter_map(|s| cx.idx(s.id))
            .collect()
    };
    let mut mar_caps: Vec<(u32, u64, usize)> = marauders
        .iter()
        .filter_map(|o| {
            flagged("marauder_capital_")
                .into_iter()
                .find(|&i| g.owner[i] == Some(*o))
                .or_else(|| capitals.get(o).and_then(|&s| cx.idx(s)))
                .map(|i| (bd[i], *o, i))
        })
        .collect();
    mar_caps.sort();
    if let (false, Some(&(_, mo, mi))) = (khan_risen, mar_caps.first()) {
        ts.push(Threat {
            id: "khan".into(),
            name: format!(
                "Great Khan (if it rises at {})",
                short_name(&cx.ename(Some(mo)))
            ),
            rating: "event".into(),
            atts: Vec::new(),
            worm: false,
            src: vec![mi],
        });
    }
    let worm_home = voidworm_home(cx, &flagged("voidworms_system"));
    if let Some((_, wi, _)) = worm_home {
        ts.push(Threat {
            id: "worms".into(),
            name: "Voidworm Plague (if it fires)".into(),
            rating: "event".into(),
            atts: Vec::new(),
            worm: true,
            src: vec![wi],
        });
    }
    let plans: Vec<(usize, Option<Plan>)> =
        ts.iter().enumerate().map(|(n, t)| (n, m.plan(t))).collect();

    // ---------------------------------------------------------- fort sites, ranked
    let weight = |r: &str| match r {
        "fortify" => 1.0,
        "watch" => 0.5,
        _ => 0.12,
    };
    let mut sites: BTreeMap<usize, Vec<SiteRole>> = BTreeMap::new();
    for (n, p) in &plans {
        let Some(p) = p else { continue };
        let t = &ts[*n];
        let now = m.sum(p.now.keys().copied());
        for &f in &p.hold_core {
            sites.entry(f).or_default().push(SiteRole {
                t: t.id.clone(),
                role: "front".into(),
                pops: now.pops,
                colonies: now.colonies,
                with: p.hold_core.len(),
            });
        }
        for &f in &p.backup {
            sites.entry(f).or_default().push(SiteRole {
                t: t.id.clone(),
                role: "backup".into(),
                pops: p.backup_saves.pops,
                colonies: p.backup_saves.colonies,
                with: p.backup.len(),
            });
        }
    }
    let rating_of: BTreeMap<String, String> = ts
        .iter()
        .map(|t| (t.id.clone(), t.rating.clone()))
        .collect();
    let heavy_in = |f: usize, tid: &str| {
        ts.iter()
            .position(|t| t.id == tid)
            .and_then(|n| plans[n].1.as_ref())
            .is_some_and(|p| p.heavy.contains(&f))
    };
    let mut fp: Vec<FortSite> = sites
        .into_iter()
        .map(|(f, roles)| {
            let score: f64 = roles
                .iter()
                .map(|r| {
                    let rt = rating_of[&r.t].as_str();
                    weight(rt) * r.pops * if r.role == "front" { 1.0 } else { 0.5 }
                        / if rt == "event" { r.with as f64 } else { 1.0 }
                })
                .sum();
            let active = roles.iter().any(|r| rating_of[&r.t] != "event");
            FortSite {
                sys: g.ids[f],
                score: score.round(),
                when: if active { "now".into() } else { "event".into() },
                heavy: roles.iter().any(|r| heavy_in(f, &r.t)),
                colony: colonies.contains(&f),
                val: m.val.get(&f).map(|v| v.to_string()),
                roles,
                slot: None,
            }
        })
        .collect();
    fp.sort_by(|a, b| {
        (a.when != "now")
            .cmp(&(b.when != "now"))
            .then(b.score.total_cmp(&a.score))
    });
    let econ = cx.report.economy.as_ref();
    let used = econ.and_then(|e| e.starbase_capacity_used).unwrap_or(0.0);
    let cap = econ.and_then(|e| e.starbase_capacity_max).unwrap_or(0.0);
    let free = (cap - used).max(0.0) as i64;
    for (n, x) in fp.iter_mut().filter(|x| x.when == "now").enumerate() {
        x.slot = Some(if (n as i64) < free {
            "free".into()
        } else {
            "over".into()
        });
    }
    let mut hold = Vec::new();
    for &f in &exist {
        let who: Vec<String> = plans
            .iter()
            .filter(|(_, p)| p.as_ref().is_some_and(|p| p.stoppers.contains(&f)))
            .map(|(n, _)| ts[*n].id.clone())
            .collect();
        if !who.is_empty() {
            hold.push(Hold {
                sys: g.ids[f],
                heavy: who.iter().any(|w| heavy_in(f, w)),
                holds: who,
                colony: colonies.contains(&f),
            });
        }
    }

    // ---------------------------------------------------------- defence lines
    let ids = |xs: &[usize]| xs.iter().map(|&i| g.ids[i]).collect::<Vec<_>>();
    let mut def = Vec::new();
    for (n, p) in &plans {
        let Some(p) = p else { continue };
        let t = &ts[*n];
        def.push(DefenceLine {
            id: t.id.clone(),
            name: t.name.clone(),
            short: t.name.split(" (").next().unwrap_or(&t.name).to_string(),
            rating: t.rating.clone(),
            now: m.sum(p.now.keys().copied()),
            stoppers: ids(&p.stoppers),
            line1: ids(&p.hold_core),
            backup: ids(&p.backup),
            between: ids(&p.between),
            between_sum: m.sum(p.between.iter().copied()),
            given_up: ids(&p.given_up),
            given_up_sum: m.sum(p.given_up.iter().copied()),
            heavy: ids(&p.heavy),
            doors: p
                .doors
                .iter()
                .filter(|d| d.len() >= 2)
                .map(|d| [g.ids[d[d.len() - 2]], g.ids[d[d.len() - 1]]])
                .collect(),
            backup_saves: p.backup_saves,
            paths: p.doors.iter().map(|d| ids(d)).collect(),
        });
    }

    // ---------------------------------------------------------- what each of your forts is for
    let actor_threats: Vec<(usize, Threat)> = actors
        .iter()
        .enumerate()
        .filter(|(_, a)| a.near <= 8 && a.route)
        .map(|(n, a)| {
            (
                n,
                Threat {
                    id: a.id.to_string(),
                    name: a.name.clone(),
                    rating: a.rating.clone(),
                    atts: vec![(a.id, a.side[1..].iter().map(|x| x.0).collect())],
                    worm: a.worm,
                    src: Vec::new(),
                },
            )
        })
        .collect();
    let mut forts = Vec::new();
    for &f in &exist {
        let without: BTreeSet<usize> = exist.iter().copied().filter(|x| *x != f).collect();
        let mut vs: Vec<(u8, String)> = Vec::new();
        for (n, t) in &actor_threats {
            let a = m.exposure(&[t], &exist);
            let b = m.exposure(&[t], &without);
            if b.len() > a.len() {
                vs.push((level_order(&actors[*n].rating), actors[*n].name.clone()));
            }
        }
        vs.sort();
        let top = vs.first().map(|x| x.0).unwrap_or(3);
        let sid = g.ids[f];
        let sb = sx.get(&sid).and_then(|x| x.sb.as_ref());
        forts.push(FortRow {
            sys: sid,
            name: cx.name_of(f),
            level: sb.map(|s| s.lvl.clone()).unwrap_or_default(),
            yard: sb.is_some_and(|s| s.mods.iter().any(|m| m[0].contains("shipyard"))),
            job: match top {
                0 | 1 => "holds".into(),
                2 => "quiet".into(),
                _ => "none".into(),
            },
            vs: vs.into_iter().map(|x| x.1).collect(),
        });
    }

    // ---------------------------------------------------------- moves
    let claims = Claims::new(cx);
    let claimed_by_us = |s: u64| {
        cx.g.systems
            .iter()
            .find(|x| x.id == s)
            .is_some_and(|x| x.claims.iter().any(|c| c.owner == me))
    };
    let sys_upgraded = |s: u64| {
        sx.get(&s)
            .and_then(|x| x.sb.as_ref())
            .is_some_and(|b| b.level_key != "starbase_level_outpost")
    };
    let sys_colony = |s: u64| {
        cx.g.colonies
            .iter()
            .any(|(p, c)| c.pops.unwrap_or(0.0) > 0.0 && cx.g.planet_system.get(p) == Some(&s))
    };
    let frontier = |set: &BTreeSet<usize>| -> (usize, usize) {
        let mut lanes = 0;
        let mut touch = BTreeSet::new();
        for &a in set {
            for &b in &g.lanes[a] {
                if !set.contains(&b) {
                    lanes += 1;
                    touch.insert(a);
                }
            }
        }
        (lanes, touch.len())
    };
    let (lanes0, edge0) = frontier(&mine);
    let mut moves: Vec<Move> = Vec::new();
    let mut opp_of: BTreeMap<u64, String> = BTreeMap::new();

    // 1. fortify: the top fort sites against empires, in free slots first
    let fortify_ts: Vec<&Threat> = ts.iter().filter(|t| t.rating == "fortify").collect();
    let now_sites: Vec<&FortSite> = fp
        .iter()
        .filter(|x| {
            x.when == "now"
                && x.roles
                    .iter()
                    .any(|r| rating_of[&r.t] == "fortify" && r.role == "front")
        })
        .collect();
    if !fortify_ts.is_empty() && !now_sites.is_empty() {
        let pick: Vec<&FortSite> = now_sites
            .iter()
            .copied()
            .take(free.max(1) as usize)
            .collect();
        let before = m.exposure(&fortify_ts, &exist);
        let with: BTreeSet<usize> = exist
            .iter()
            .copied()
            .chain(pick.iter().filter_map(|x| cx.idx(x.sys)))
            .collect();
        let after = m.exposure(&fortify_ts, &with);
        let vs = joined(
            &fortify_ts
                .iter()
                .map(|t| t.name.clone())
                .collect::<Vec<_>>(),
        );
        let names: Vec<String> = pick.iter().map(|x| cx.sys_name[&x.sys].clone()).collect();
        let mut facts = Vec::new();
        let mut door: Vec<[u64; 2]> = Vec::new();
        for t in &fortify_ts {
            if let Some(Some(p)) = ts
                .iter()
                .position(|x| x.id == t.id)
                .map(|n| plans[n].1.as_ref())
            {
                for d in p.doors.iter().filter(|d| d.len() >= 2) {
                    door.push([g.ids[d[d.len() - 2]], g.ids[d[d.len() - 1]]]);
                }
                let c = m.exposure(&[t], &exist).len();
                if c > 0 {
                    let ds: Vec<String> = p
                        .doors
                        .iter()
                        .filter(|d| d.len() >= 2)
                        .map(|d| {
                            format!(
                                "{} → {}",
                                cx.name_of(d[d.len() - 2]),
                                cx.name_of(d[d.len() - 1])
                            )
                        })
                        .collect();
                    facts.push(format!(
                        "{} can reach {} through {}",
                        t.name,
                        plural(c, "of your colonies", "of your colonies"),
                        if ds.len() == 1 {
                            format!("a single lane, {}", ds[0])
                        } else {
                            joined(&ds)
                        }
                    ));
                }
            }
        }
        for x in &pick {
            let lvl = sx
                .get(&x.sys)
                .and_then(|s| s.sb.as_ref())
                .map(|b| b.level_key.as_str())
                .unwrap_or("");
            if lvl == "starbase_level_outpost" || lvl.is_empty() {
                facts.push(format!(
                    "Upgrade the {} outpost to a Starport: its FTL inhibitor stops them there",
                    cx.sys_name[&x.sys]
                ));
            }
        }
        let n = pick.len() as i64;
        facts.push(if free > 0 {
            format!(
                "Uses {} of your {} free starbase slots ({} of {} after)",
                n.min(free),
                free,
                used as i64 + n,
                cap as i64
            )
        } else {
            format!(
                "You have no free starbase slots: each new one costs extra upkeep ({} of {} used)",
                used as i64, cap as i64
            )
        });
        let pops_b = cx.colony_pops(before.iter().copied()).round();
        let pops_a = cx.colony_pops(after.iter().copied()).round();
        moves.push(Move {
            id: "fort".into(),
            when: "Now".into(),
            kind: "defend".into(),
            verdict: "do".into(),
            title: format!("Fortify {}", joined(&names)),
            one: if after.is_empty() {
                format!(
                    "{} {} every way {} can reach your colonies.",
                    if pick.len() == 1 {
                        "One fort closes"
                    } else {
                        "These forts close"
                    },
                    "",
                    vs
                )
                .replace("  ", " ")
            } else {
                format!(
                    "Cuts the colonies {} can reach from {} to {}.",
                    vs,
                    before.len(),
                    after.len()
                )
            },
            facts,
            map: MoveMap {
                focus: pick
                    .iter()
                    .map(|x| x.sys)
                    .chain(door.iter().flat_map(|d| d.iter().copied()))
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                plan: pick.iter().map(|x| x.sys).collect(),
                door,
                tint: fortify_ts
                    .iter()
                    .flat_map(|t| {
                        t.atts
                            .iter()
                            .flat_map(|(a, al)| std::iter::once(*a).chain(al.iter().copied()))
                    })
                    .map(|x| x.to_string())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                take: Vec::new(),
            },
            numbers: Some(FortNumbers {
                open_before: pops_b,
                open_after: pops_a,
                colonies: before.len(),
                colonies_after: after.len(),
                vs: short_name(&fortify_ts[0].name),
            }),
            pins: Some(
                pick.iter()
                    .map(|x| Pin {
                        sys: x.sys,
                        label: "New fort".into(),
                    })
                    .collect(),
            ),
            ..Default::default()
        });
    }

    // 2. border wars: neighbours' systems that poke into your space
    let mut cands: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for i in 0..g.len() {
        let Some(o) = g.owner[i] else { continue };
        if o == me || cx.kind_of(o) != "default" {
            continue;
        }
        let into = g.lanes[i].iter().filter(|j| mine.contains(j)).count();
        if into == 0 {
            continue;
        }
        let out = g.lanes[i].len() - into;
        if into >= out {
            cands.entry(o).or_default().push(i);
        }
    }
    let war_card = |o: u64| card(o).and_then(|c| c.war.clone());
    let mut wars: Vec<(i64, Move)> = Vec::new();
    for (o, take) in &cands {
        let Some(w) = war_card(*o) else { continue };
        let mut after = mine.clone();
        after.extend(take.iter().copied());
        let (lanes1, edge1) = frontier(&after);
        let take_ids: Vec<u64> = take.iter().map(|&i| g.ids[i]).collect();
        let is_rival = rival(*o);
        let new_claims: Vec<NewClaim> = take_ids
            .iter()
            .filter(|s| !claimed_by_us(**s))
            .map(|&s| NewClaim {
                name: cx.sys_name[&s].clone(),
                cost: claims.cost(
                    sys_upgraded(s),
                    sys_colony(s),
                    cx.idx(s).map(|i| bd[i]).unwrap_or(1),
                    is_rival,
                ),
            })
            .collect();
        let claim_cost: i64 = new_claims.iter().map(|c| c.cost).sum();
        let enemy: Vec<NamePower> = w
            .enemies
            .iter()
            .map(|e| NamePower {
                name: e.name.clone(),
                power: e.power.round(),
                w: cx.pword(e.id),
            })
            .collect();
        let you = w.ally_power.max(our).round();
        let ep = w.enemy_power.round();
        let truce = truce_end(*o);
        let blocked_other: Vec<&String> = w
            .blocked
            .iter()
            .filter(|b| !b.starts_with("Truce"))
            .collect();
        if !blocked_other.is_empty() {
            continue;
        }
        let shorter = lanes1 < lanes0;
        let verdict = if ep < 0.8 * you && shorter {
            "do"
        } else if ep < you && lanes1 <= lanes0 {
            "consider"
        } else {
            "skip"
        };
        let cols: Vec<String> = take_ids
            .iter()
            .filter(|s| sys_colony(**s))
            .map(|s| cx.sys_name[s].clone())
            .collect();
        let claimed: Vec<String> = take_ids
            .iter()
            .filter(|s| claimed_by_us(**s))
            .map(|s| cx.sys_name[s].clone())
            .collect();
        let name = cx.ename(Some(*o));
        let mut facts = Vec::new();
        let joiners: Vec<String> = w
            .enemies
            .iter()
            .skip(1)
            .map(|e| format!("{} ({})", e.name, e.reason.to_lowercase()))
            .collect();
        facts.push(if joiners.is_empty() {
            format!("Declare on {name}. Nobody is bound to defend it")
        } else {
            format!(
                "Declare on {name}. These must defend it: {}",
                joined(&joiners)
            )
        });
        for s in &w.stays_out {
            facts.push(format!("{} stays out: {}", s.name, s.reason.to_lowercase()));
        }
        facts.push(format!("Border lanes go from {lanes0} to {lanes1}"));
        if !cols.is_empty() {
            facts.push(format!(
                "Comes with {}: {}",
                plural(cols.len(), "colony", "colonies"),
                joined(&cols)
            ));
        }
        for mg in megas.iter().filter(|x| take_ids.contains(&x.sys)) {
            if let Some(net) = mg.net {
                facts.push(format!(
                    "{} has a {} that {} about {} a month at market prices",
                    cx.sys_name[&mg.sys],
                    mg.name,
                    if net >= 0.0 { "makes" } else { "costs you" },
                    net.abs().round()
                ));
            }
        }
        if claim_cost > 0 {
            facts.push("Make claims before declaring: they cost double during a war".into());
        }
        let id = format!("border_{o}");
        let tint: Vec<String> = w.enemies.iter().map(|e| e.id.to_string()).collect();
        let mv = Move {
            id: id.clone(),
            when: truce
                .as_deref()
                .map(|t| day_text(&from_long(t)))
                .unwrap_or_else(|| "Any time".into()),
            kind: "war".into(),
            verdict: verdict.into(),
            title: format!("Clean up the border with {}", short_name(&name)),
            one: format!(
                "Take {} that {} into your space.{}",
                plural(take_ids.len(), "system", "systems"),
                if take_ids.len() == 1 { "pokes" } else { "poke" },
                match &truce {
                    Some(t) => format!(" The truce ends {}.", month_text_long(t)),
                    None => String::new(),
                }
            ),
            facts,
            map: MoveMap {
                focus: take_ids.clone(),
                tint: tint.clone(),
                take: take_ids.clone(),
                ..Default::default()
            },
            enemy: Some(enemy),
            enemy_power: Some(ep),
            ew: cx.side_word(&w.enemies.iter().map(|e| e.id).collect::<Vec<_>>(), ep),
            you: Some(you),
            take: Some(take_ids.iter().map(|s| cx.sys_name[s].clone()).collect()),
            take_ids: Some(take_ids.clone()),
            colonies: Some(cols),
            claimed: Some(claimed),
            claim_cost: Some(claim_cost),
            new_claims: Some(new_claims),
            lanes: Some([lanes0, lanes1]),
            edge: Some([edge0, edge1]),
            route: Some(Route {
                to: take_ids.clone(),
                war: tint,
            }),
            ..Default::default()
        };
        let rank = (lanes1 as i64 - lanes0 as i64) * 10 + if verdict == "do" { -1000 } else { 0 };
        wars.push((rank, mv));
    }
    wars.sort_by_key(|x| x.0);
    for (_, mv) in wars.into_iter().filter(|x| x.1.verdict != "skip").take(3) {
        for t in mv.map.tint.iter().take(1) {
            if let Ok(o) = t.parse() {
                opp_of.entry(o).or_insert(mv.id.clone());
            }
        }
        moves.push(mv);
    }

    // 3. megastructures within reach worth a war
    let (dist_any, prev_any) = g.bfs(
        &mine.iter().copied().collect::<Vec<_>>(),
        &|_| true,
        false,
        &|_| false,
    );
    let mut grabs: BTreeMap<u64, Vec<(&MegaRow, f64, u32)>> = BTreeMap::new();
    let mut skips: Vec<SkipRow> = Vec::new();
    for mg in megas {
        let Some(i) = cx.idx(mg.sys) else { continue };
        let Some(o) = g.owner[i] else { continue };
        if o == me || cx.kind_of(o) != "default" {
            continue;
        }
        let d = dist_any[i];
        if d == u32::MAX || d > 8 {
            continue;
        }
        let name = format!("{} {}", cx.name_of(i), mg.name);
        let owner = cx.ename(Some(o));
        if mg.verdict == "ruined" {
            skips.push(SkipRow {
                name,
                owner,
                jumps: d,
                why: "ruined".into(),
            });
            continue;
        }
        let best = mg
            .ladder
            .iter()
            .map(|s| s.net)
            .fold(mg.net.unwrap_or(f64::MIN), f64::max);
        let Some(w) = war_card(o) else {
            skips.push(SkipRow {
                name,
                owner,
                jumps: d,
                why: "you can't declare war on them".into(),
            });
            continue;
        };
        if !w.blocked.iter().all(|b| b.starts_with("Truce")) {
            skips.push(SkipRow {
                name,
                owner,
                jumps: d,
                why: w
                    .blocked
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .to_lowercase(),
            });
            continue;
        }
        if best <= 0.0 || mg.net.is_none() {
            skips.push(SkipRow {
                name,
                owner,
                jumps: d,
                why: match mg.net {
                    Some(n) if n < 0.0 => format!("costs {} a month", (-n).round()),
                    _ => "makes nothing worth a war".into(),
                },
            });
            continue;
        }
        if w.enemy_power >= w.ally_power.max(our) {
            skips.push(SkipRow {
                name,
                owner,
                jumps: d,
                why: {
                    let ids: Vec<u64> = w.enemies.iter().map(|e| e.id).collect();
                    match cx.side_word(&ids, w.enemy_power).as_deref() {
                        None => format!(
                            "its side is stronger than yours ({} against {})",
                            k(w.enemy_power),
                            k(w.ally_power.max(our))
                        ),
                        Some("Unknown") => {
                            format!("its side's fleets are unknown ({})", cx.unknown_why())
                        }
                        Some(wd) => {
                            format!("its side's fleet is {} ({wd})", crate::fog::meaning(wd))
                        }
                    }
                },
            });
            continue;
        }
        grabs.entry(o).or_default().push((mg, best, d));
    }
    let mut grab_moves: Vec<(f64, Move)> = Vec::new();
    for (o, list) in &grabs {
        let Some(w) = war_card(*o) else { continue };
        let owner = cx.ename(Some(*o));
        let to: Vec<u64> = list.iter().map(|x| x.0.sys).collect();
        // whoever owns the systems on the way, other than you and them
        let mut path_owners: BTreeSet<u64> = BTreeSet::new();
        for &s in &to {
            if let Some(i) = cx.idx(s) {
                for j in Graph::path(&prev_any, i) {
                    if let Some(po) = g.owner[j] {
                        if po != me && po != *o && cx.kind_of(po) == "default" {
                            path_owners.insert(po);
                        }
                    }
                }
            }
        }
        let is_rival = rival(*o);
        let new_claims: Vec<NewClaim> = to
            .iter()
            .filter(|s| !claimed_by_us(**s))
            .map(|&s| NewClaim {
                name: cx.sys_name[&s].clone(),
                cost: claims.cost(
                    sys_upgraded(s),
                    sys_colony(s),
                    cx.idx(s).map(|i| bd[i]).unwrap_or(1),
                    is_rival,
                ),
            })
            .collect();
        let gain: Vec<Gain> = list
            .iter()
            .map(|(mg, best, _)| {
                let (_, st) = split_stage(&mg.kind);
                let up = mg.ladder.last().map(|s| s.stage);
                Gain {
                    name: format!(
                        "{} {}{}",
                        cx.sys_name[&mg.sys],
                        mg.name,
                        match (st, up) {
                            (Some(s), Some(u)) if s < u => format!(" (stage {s}, upgrade to {u})"),
                            (Some(s), _) => format!(" (stage {s})"),
                            _ => String::new(),
                        }
                    ),
                    value: best.round(),
                    makes: mg.makes.clone(),
                    upkeep: mg.upkeep.clone(),
                    now: mg.net.filter(|n| (n - best).abs() >= 1.0),
                    sys: mg.sys,
                }
            })
            .collect();
        let total: f64 = gain.iter().map(|x| x.value).sum();
        let you = w.ally_power.max(our).round();
        let ep = w.enemy_power.round();
        let fam_name = |n: &str| n.split(':').next().unwrap_or(n).trim().to_string();
        let kinds: BTreeSet<String> = list.iter().map(|x| fam_name(&x.0.name)).collect();
        let mut facts = Vec::new();
        if !path_owners.is_empty() {
            let names: Vec<String> = path_owners.iter().map(|p| cx.ename(Some(*p))).collect();
            facts.push(format!(
                "The way there crosses {}: you may need a war on them too",
                joined(&names)
            ));
        }
        if list.iter().any(|x| x.0.fam == "orbital_arc_furnace") {
            facts.push("A captured Arc Furnace does not count toward your own build limit".into());
        }
        let cc: i64 = new_claims.iter().map(|c| c.cost).sum();
        if cc > 0 {
            facts.push("Make claims before declaring: they cost double during a war".into());
        }
        let mut war: Vec<String> = w.enemies.iter().map(|e| e.id.to_string()).collect();
        war.extend(path_owners.iter().map(|p| p.to_string()));
        let id = format!("mega_{o}");
        let truce = truce_end(*o);
        let mv = Move {
            id: id.clone(),
            when: truce
                .as_deref()
                .map(|t| day_text(&from_long(t)))
                .unwrap_or_else(|| "Any time".into()),
            kind: "war".into(),
            verdict: if ep < 0.5 * you && path_owners.is_empty() {
                "do".into()
            } else {
                "consider".into()
            },
            title: format!(
                "Take {} {}",
                poss(&short_name(&owner)),
                joined(
                    &kinds
                        .iter()
                        .map(|x| format!(
                            "{x}{}",
                            if list.iter().filter(|y| &fam_name(&y.0.name) == x).count() > 1 {
                                "s"
                            } else {
                                ""
                            }
                        ))
                        .collect::<Vec<_>>()
                )
            ),
            one: format!(
                "Worth about {} a month at market prices once {}.",
                total.round(),
                if gain.iter().any(|x| x.now.is_some()) {
                    "upgraded"
                } else {
                    "taken"
                }
            ),
            facts,
            map: MoveMap {
                focus: to.clone(),
                tint: war.clone(),
                take: to.clone(),
                ..Default::default()
            },
            enemy: Some(
                w.enemies
                    .iter()
                    .map(|e| NamePower {
                        name: e.name.clone(),
                        power: e.power.round(),
                        w: cx.pword(e.id),
                    })
                    .collect(),
            ),
            enemy_power: Some(ep),
            ew: cx.side_word(&w.enemies.iter().map(|e| e.id).collect::<Vec<_>>(), ep),
            you: Some(you),
            take: Some(to.iter().map(|s| cx.sys_name[s].clone()).collect()),
            take_ids: Some(to.clone()),
            claimed: Some(
                to.iter()
                    .filter(|s| claimed_by_us(**s))
                    .map(|s| cx.sys_name[s].clone())
                    .collect(),
            ),
            claim_cost: Some(cc),
            new_claims: Some(new_claims),
            route: Some(Route {
                to: to.clone(),
                war,
            }),
            gain: Some(gain),
            pins: Some(
                list.iter()
                    .map(|(mg, best, _)| Pin {
                        sys: mg.sys,
                        label: format!("{} · +{} a month", mg.name, best.round()),
                    })
                    .collect(),
            ),
            ..Default::default()
        };
        grab_moves.push((total, mv));
    }
    grab_moves.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, mv) in grab_moves.into_iter().take(3) {
        if let Some(o) = mv.id.strip_prefix("mega_").and_then(|x| x.parse().ok()) {
            opp_of.entry(o).or_insert(mv.id.clone());
        }
        moves.push(mv);
    }
    if !skips.is_empty() {
        skips.sort_by_key(|x| x.jumps);
        skips.truncate(12);
        moves.push(Move {
            id: "skip_megas".into(),
            when: "—".into(),
            kind: "skip".into(),
            verdict: "skip".into(),
            title: "Not worth a war".into(),
            one: "The other megastructures within 8 jumps lose you money or are out of reach."
                .into(),
            map: MoveMap {
                focus: megas
                    .iter()
                    .filter(|x| {
                        skips
                            .iter()
                            .any(|s| s.name.starts_with(&cx.sys_name[&x.sys]))
                    })
                    .map(|x| x.sys)
                    .collect(),
                ..Default::default()
            },
            rows: Some(skips),
            ..Default::default()
        });
    }

    // ---------------------------------------------------------- events
    let start_year = cx
        .game
        .world
        .defines
        .get("START_YEAR")
        .copied()
        .unwrap_or(2200.0);
    let year_setting = |k: &str| -> Option<f64> {
        let start = start_year;
        cx.snap
            .galaxy
            .iter()
            .find(|(key, _)| key == k)
            .and_then(|(_, v)| v.parse::<f64>().ok())
            .map(|v| start + v)
    };
    let mid = year_setting("mid_game_start");
    let end = year_setting("end_game_start");
    let crises_off = cx
        .snap
        .galaxy
        .iter()
        .any(|(k, v)| k == "crises" && v.parse::<f64>().ok() == Some(0.0));
    let flags = &cx.snap.gating.global_flags;
    let mut events: Vec<Event> = Vec::new();
    let ename_s = |o: u64| cx.ename(Some(o));
    // events/marauder_events.txt marauder.500 and grand_archive.2300 both wait 3 years into the mid-game
    let first = mid.map(|m| m + 3.0);
    let window = |first: Option<f64>| match (first, end) {
        (Some(a), Some(b)) if cx.year < a => format!("Between {} and {}", a as i64, b as i64),
        (_, Some(b)) => format!("Any year from now to {}", b as i64),
        _ => "Mid-game onward".into(),
    };
    if let (false, Some(&(d0, mo, mi))) = (khan_risen, mar_caps.first()) {
        let when = window(first);
        let mut facts = vec![format!(
            "Rises from one of the {} marauder clans",
            plural(mar_caps.len(), "", "").trim()
        )];
        facts[0] = if mar_caps.len() == 1 {
            "Rises from the galaxy's one marauder clan".into()
        } else {
            format!(
                "Rises from one of the {} marauder clans, each equally likely",
                mar_caps.len()
            )
        };
        facts.push(format!(
            "{} home {} is {} from you{}",
            poss(&ename_s(mo)),
            cx.name_of(mi),
            if d0 == u32::MAX {
                "no lane you know away".to_string()
            } else {
                plural(d0 as usize, "jump", "jumps")
            },
            if d0 <= 5 {
                ": inside the 5 jumps the horde attacks first"
            } else {
                ""
            }
        ));
        facts.push("It destroys starbases, so forts slow it down but do not stop it".into());
        let civ: Vec<&str> = cx
            .report
            .header
            .civics
            .iter()
            .map(|c| c.key.as_str())
            .collect();
        let homicidal = civ.iter().any(|c| {
            matches!(
                *c,
                "civic_fanatic_purifiers"
                    | "civic_hive_devouring_swarm"
                    | "civic_machine_terminator"
            )
        });
        facts.push(if homicidal {
            "Your civics rule out becoming its satrapy: it is war".into()
        } else {
            "You may become its satrapy instead of fighting it".into()
        });
        let heirs = cx
            .report
            .header
            .origin
            .as_ref()
            .is_some_and(|o| o.key == "origin_heirs_of_the_khan");
        let odds = khan_odds(
            mar_caps.len(),
            marauders.len(),
            mid.map(|m| cx.year - m).unwrap_or(0.0),
            heirs,
        );
        let odds = if mar_caps.len() > 1 {
            format!(
                "{odds}; 1 in {} of those at {}",
                mar_caps.len(),
                short_name(&ename_s(mo))
            )
        } else {
            odds
        };
        events.push(Event {
            id: "khan".into(),
            title: "The Great Khan".into(),
            level: if d0 <= 5 {
                "watch".into()
            } else {
                "ignore".into()
            },
            when,
            odds: Some(odds),
            r#where: vec![g.ids[mi]],
            jumps: jumps_opt(d0),
            others: mar_caps[1..]
                .iter()
                .map(|&(d, o, i)| Other {
                    sys: g.ids[i],
                    name: cx.name_of(i),
                    owner: ename_s(o),
                    jumps: jumps_opt(d),
                })
                .collect(),
            power: Some(cx.power_of(mo).round()),
            pw: cx.pword(mo),
            facts,
            r#do: vec![format!(
                "Leave {} Void Dwellings alone: destroying one can wake the Khan at once",
                poss(&short_name(&ename_s(mo)))
            )],
            spots: std::iter::once(Spot {
                sys: g.ids[mi],
                kind: "khan".into(),
                label: format!("{}: the Khan could rise here", ename_s(mo)),
            })
            .chain(mar_caps[1..].iter().map(|&(_, o, i)| Spot {
                sys: g.ids[i],
                kind: "khan_far".into(),
                label: format!("{}: another marauder clan", ename_s(o)),
            }))
            .collect(),
            tint: mar_caps.iter().map(|x| x.1.to_string()).collect(),
            ..Default::default()
        });
        // raids
        let minerals = econ
            .and_then(|e| e.resources.iter().find(|r| r.key == "minerals"))
            .and_then(|r| r.income)
            .unwrap_or(0.0);
        let tribute = [
            (50.0, 250),
            (100.0, 500),
            (150.0, 1000),
            (200.0, 1500),
            (250.0, 2000),
        ]
        .iter()
        .find(|(lim, _)| minerals <= *lim)
        .map(|x| x.1)
        .unwrap_or(2500);
        events.push(Event {
            id: "raids".into(),
            title: "Marauder raids".into(),
            level: "watch".into(),
            // marauder.100 on the yearly pulse: from year 25, a 30 in 90 roll
            when: if cx.year < start_year + 25.0 {
                format!("From {}", (start_year + 25.0) as i64)
            } else {
                "Any year".into()
            },
            odds: Some("One raid a year somewhere about 1 year in 3, on a random empire the clans know".into()),
            r#where: vec![g.ids[mi]],
            jumps: jumps_opt(d0),
            facts: vec![
                format!(
                    "Paying them off costs {} energy, minerals or food (set by your mineral income); it doubles once the raid starts",
                    thousands(tribute)
                ),
                "Distance does not matter: any empire in contact can be picked".into(),
            ],
            r#do: vec![format!("Keep {} of one resource in stock so you can pay instead of fighting", thousands(tribute))],
            spots: vec![Spot {
                sys: g.ids[mi],
                kind: "khan".into(),
                label: format!("{}: raids come from here", ename_s(mo)),
            }],
            tint: mar_caps.iter().map(|x| x.1.to_string()).collect(),
            ..Default::default()
        });
    }
    if let Some((wc, wi, n)) = worm_home {
        let odds = voidworm_odds(cx, wc).map(|o| match first {
            Some(a) if cx.year < a && o.starts_with("About ") => {
                let rest = &o["About ".len()..];
                match rest.split_once(" (") {
                    Some((head, tail)) => {
                        format!("Once it can start: about {head} at today's numbers ({tail}")
                    }
                    None => format!("Once it can start: about {rest} at today's numbers"),
                }
            }
            _ => o,
        });
        let mut facts = vec![format!(
            "If it fires, the voidworms become a crisis at {}, where {} of them live",
            cx.name_of(wi),
            n
        )];
        let mut links = Vec::new();
        let mut spots = vec![Spot {
            sys: g.ids[wi],
            kind: "worm".into(),
            label: "Voidworm home".into(),
        }];
        let mut act = Vec::new();
        for &j in &g.worms[wi] {
            if mine.contains(&j) {
                facts.push(format!(
                    "{} is the far end of your {} wormhole: wormholes ignore borders",
                    cx.name_of(wi),
                    cx.name_of(j)
                ));
                facts.push(if exist.contains(&j) {
                    format!("{} has a fort", cx.name_of(j))
                } else {
                    format!("{} has no fort today", cx.name_of(j))
                });
                if !exist.contains(&j) {
                    act.push(format!(
                        "A fort at {} would hold the wormhole if this ever fires",
                        cx.name_of(j)
                    ));
                }
                links.push([g.ids[j], g.ids[wi]]);
                spots.push(Spot {
                    sys: g.ids[j],
                    kind: "worm_door".into(),
                    label: "Your end of the wormhole".into(),
                });
            }
        }
        events.push(Event {
            id: "voidworms".into(),
            title: "Voidworm Plague".into(),
            level: "watch".into(),
            when: window(first),
            odds,
            r#where: vec![g.ids[wi]],
            jumps: jumps_opt(bd[wi]),
            facts,
            r#do: act,
            spots,
            tint: vec![wc.to_string()],
            links,
            ..Default::default()
        });
    }
    // sleeping xenophobe fallen empires near you
    let mut fe_board: BTreeMap<u64, (String, Vec<u64>, bool, Option<String>)> = BTreeMap::new();
    for (&id, c) in &cx.g.countries {
        if c.kind != "fallen_empire" || c.personality.as_deref() != Some("fallen_empire_xenophobe")
        {
            continue;
        }
        let theirs: BTreeSet<usize> = cx.systems_of(id).into_iter().collect();
        let near = near_of(id);
        if theirs.is_empty() || near > 6 {
            continue;
        }
        let touching_us: Vec<usize> = mine
            .iter()
            .copied()
            .filter(|&i| g.lanes[i].iter().any(|j| theirs.contains(j)))
            .collect();
        let mut nogo: Vec<usize> = (0..g.len())
            .filter(|&i| {
                g.owner[i].is_none() && g.lanes[i].iter().any(|j| theirs.contains(j)) && bd[i] <= 4
            })
            .collect();
        nogo.sort_by_key(|&i| bd[i]);
        let name = cx.ename(Some(id));
        let touching = joined(
            &touching_us
                .iter()
                .map(|&i| cx.name_of(i))
                .collect::<Vec<_>>(),
        );
        let facts = vec![
            match cx.pword(id).as_deref() {
                None => format!("Their fleet is {}", k(cx.power_of(id))),
                Some("Unknown") => format!("Their fleet is unknown ({})", cx.unknown_why()),
                Some(w) => format!("Their fleet is {} ({w})", crate::fog::meaning(w)),
            },
            if touching_us.is_empty() {
                "You hold no system next to them".into()
            } else {
                format!(
                    "{touching} {} right next to them",
                    if touching_us.len() == 1 {
                        "sits"
                    } else {
                        "sit"
                    }
                )
            },
            "Claim one, even with an outpost, and they order you out. Refuse, and they may attack"
                .into(),
        ];
        let eid = format!("fe_{id}");
        let act = if !touching_us.is_empty() {
            Some(format!("Leave {touching}, or expect an order any month"))
        } else {
            let all: Vec<String> = nogo.iter().map(|&i| cx.name_of(i)).collect();
            (!all.is_empty()).then(|| format!("Never claim {}", joined(&all)))
        };
        fe_board.insert(
            id,
            (
                eid.clone(),
                nogo.iter().map(|&i| g.ids[i]).collect(),
                !touching_us.is_empty(),
                act.clone(),
            ),
        );
        events.push(Event {
            id: eid,
            title: format!("{} turns on you", short_name(&name)),
            level: "watch".into(),
            when: if touching_us.is_empty() {
                "Any time you claim a system next to them".into()
            } else {
                "Any month now: you hold a system next to them".into()
            },
            r#where: capitals.get(&id).copied().into_iter().collect(),
            jumps: jumps_opt(near),
            power: Some(cx.power_of(id).round()),
            pw: cx.pword(id),
            facts,
            r#do: act.into_iter().collect(),
            spots: nogo
                .iter()
                .map(|&i| Spot {
                    sys: g.ids[i],
                    kind: "nogo".into(),
                    label: format!("Never claim: next to {}", short_name(&name)),
                })
                .collect(),
            no_go: nogo
                .iter()
                .map(|&i| NoGo {
                    sys: g.ids[i],
                    name: cx.name_of(i),
                    jumps: jumps_opt(bd[i]),
                })
                .collect(),
            tint: vec![id.to_string()],
            ..Default::default()
        });
    }
    let fes: Vec<u64> =
        cx.g.countries
            .iter()
            .filter(|(_, c)| c.kind == "fallen_empire")
            .map(|(id, _)| *id)
            .collect();
    let awake =
        cx.g.countries
            .values()
            .any(|c| c.kind == "awakened_fallen_empire");
    if !fes.is_empty() {
        let mut facts = vec![format!(
            "{} sleep in this galaxy",
            plural(fes.len(), "fallen empire", "fallen empires")
        )];
        if awake {
            facts.push("At least one has already woken".into());
        }
        if let Some(e) = end {
            facts.push(if e > cx.year {
                format!(
                    "By themselves they can wake from {}, the end-game year",
                    e as i64
                )
            } else {
                "By themselves they can wake any year now".into()
            });
            facts.push(
                "A crisis, or someone ruining a Holy World, can wake some of them sooner".into(),
            );
        }
        events.push(Event {
            id: "fe_wake".into(),
            title: "Fallen empires waking".into(),
            level: if awake {
                "watch".into()
            } else {
                "ignore".into()
            },
            when: end
                .map(|e| {
                    if e > cx.year {
                        format!("By themselves, from {}", e as i64)
                    } else {
                        "Any year now".to_string()
                    }
                })
                .unwrap_or_default(),
            facts,
            tint: fes.iter().map(|x| x.to_string()).collect(),
            ..Default::default()
        });
    }
    if !crises_off {
        if let Some(e) = end {
            let crisis_type =
                cx.snap
                    .galaxy
                    .iter()
                    .find(|(k, _)| k == "crisis_type")
                    .map(|(_, v)| {
                        cx.game
                            .loc
                            .text(v.trim_matches('"'))
                            .unwrap_or_else(|| v.trim_matches('"').replace('_', " "))
                    });
            let mut facts = Vec::new();
            if let Some(t) = crisis_type {
                facts.push(format!("Crisis setting: {t}"));
            }
            if flags.iter().any(|f| f == "galactic_crisis_happened") {
                facts.push("A galactic crisis has already happened in this game".into());
            }
            events.push(Event {
                id: "endgame".into(),
                title: "End-game crisis".into(),
                level: "ignore".into(),
                when: format!(
                    "From {} at the earliest ({} normally)",
                    e as i64 + 25,
                    e as i64 + 50
                ),
                facts,
                ..Default::default()
            });
        }
    }
    let lg: Vec<usize> =
        cx.g.bypasses
            .iter()
            .filter(|b| b.kind == "lgate")
            .filter_map(|b| b.system.and_then(|s| cx.idx(s)))
            .collect();
    if !lg.is_empty() {
        let near = lg.iter().copied().min_by_key(|&i| bd[i]).unwrap();
        let opened = flags.iter().any(|f| f == "l_cluster_opened");
        events.push(Event {
            id: "lgates".into(),
            title: "L-Gates".into(),
            level: "ignore".into(),
            when: if opened {
                "Open".into()
            } else {
                "Sealed".into()
            },
            facts: vec![
                format!("{} in this galaxy", plural(lg.len(), "L-Gate", "L-Gates")),
                if bd[near] == u32::MAX {
                    format!(
                        "Nearest: {}, no lane you know leads there",
                        cx.name_of(near)
                    )
                } else {
                    format!(
                        "Nearest: {}, {}",
                        cx.name_of(near),
                        plural(bd[near] as usize, "jump", "jumps")
                    )
                },
                if opened {
                    "They have been opened: whatever was behind them is out".into()
                } else {
                    "Nothing can come through until someone opens them".into()
                },
            ],
            spots: lg
                .iter()
                .map(|&i| Spot {
                    sys: g.ids[i],
                    kind: "lgate".into(),
                    label: "L-Gate".into(),
                })
                .collect(),
            ..Default::default()
        });
    }

    // ---------------------------------------------------------- the board
    let color_of = |o: u64| {
        cx.g.countries
            .get(&o)
            .and_then(|c| c.colors.first())
            .and_then(|n| {
                cx.game
                    .map_colors
                    .get(n)
                    .or_else(|| cx.game.flag_colors.get(n))
                    .copied()
            })
            .unwrap_or([128, 128, 128])
    };
    let mut board = Vec::new();
    let mut level_of: BTreeMap<u64, String> = BTreeMap::new();
    for a in &actors {
        let tn = ts.iter().position(|t| t.id == a.id.to_string());
        let plan = tn.and_then(|n| plans[n].1.as_ref());
        let side_ids: Vec<u64> = a.side.iter().map(|x| x.0).collect();
        let fleet = if cx.side_word(&side_ids, a.side_power).is_none() {
            format!(
                "{} {}: {}% of yours",
                if a.side.len() > 1 {
                    "Their side's fleet"
                } else {
                    "Fleet"
                },
                k(a.side_power),
                pct(a.side_power, our)
            )
        } else {
            cx.fleet_text(&side_ids, a.side_power).replacen(
                "Fleet with allies",
                "Their side's fleet",
                1,
            )
        };
        let mut facts = vec![fleet];
        if a.side.len() > 1 {
            facts.push(format!(
                "Fights with {}",
                joined(&a.side[1..].iter().map(|x| x.1.clone()).collect::<Vec<_>>())
            ));
        }
        facts.extend(a.motive.iter().cloned());
        if let Some(t) = &a.truce {
            facts.push(format!("Truce with you until {}", month_text_long(t)));
        }
        // said once: when being a vassal is the reason for the rating, the reason already says it
        if let Some(o) = a
            .overlord
            .filter(|_| !a.reason.ends_with("only declare war on its overlord"))
        {
            facts.push(format!(
                "Vassal of {}: vassals can only declare war on their overlord",
                cx.ename(Some(o))
            ));
        }
        let mut act = None;
        let mut map = BoardMap::default();
        if let Some(p) = plan {
            let reach_now = p.now.keys().filter(|i| colonies.contains(i)).count();
            for d in p.doors.iter().filter(|d| d.len() >= 2) {
                map.door
                    .push([g.ids[d[d.len() - 2]], g.ids[d[d.len() - 1]]]);
            }
            map.plan = ids(&p.hold_core);
            map.forts = ids(&p.stoppers);
            if reach_now > 0 && !p.doors.is_empty() {
                let d = &p.doors[0];
                facts.push(format!(
                    "{} → {} leads to {} with no fort in the way",
                    cx.name_of(d[d.len().saturating_sub(2)]),
                    cx.name_of(d[d.len() - 1]),
                    plural(reach_now, "of your colonies", "of your colonies")
                ));
            } else if !p.stoppers.is_empty() {
                facts.push(format!(
                    "{} already {} every way in",
                    joined(
                        &p.stoppers
                            .iter()
                            .map(|&i| format!("{} fort", poss(&cx.name_of(i))))
                            .collect::<Vec<_>>()
                    ),
                    if p.stoppers.len() == 1 {
                        "holds"
                    } else {
                        "hold"
                    }
                ));
            }
            if a.rating == "fortify" && !p.hold_core.is_empty() {
                act = Some(format!(
                    "Fortify {}",
                    joined(
                        &p.hold_core
                            .iter()
                            .map(|&i| cx.name_of(i))
                            .collect::<Vec<_>>()
                    )
                ));
            } else if !p.stoppers.is_empty() {
                act = Some(format!(
                    "Keep {}",
                    joined(
                        &p.stoppers
                            .iter()
                            .map(|&i| format!("{} fort", poss(&cx.name_of(i))))
                            .collect::<Vec<_>>()
                    )
                ));
            }
        }
        if a.rating == "fortify" && a.plans_war.is_none() && !a.motive.is_empty() {
            facts.push("Not preparing a war on you yet".into());
        }
        let group =
            (a.side.len() > 1).then(|| a.side.iter().map(|x| x.0.to_string()).collect::<Vec<_>>());
        level_of.insert(a.id, a.rating.clone());
        board.push(BoardCard {
            id: a.id.to_string(),
            name: a.name.clone(),
            power: cx.power_of(a.id).round(),
            jumps: jumps_opt(a.near),
            systems: cx.systems_of(a.id).len(),
            level: a.rating.clone(),
            label: group.as_ref().map(|_| {
                a.side
                    .iter()
                    .map(|x| short_name(&x.1))
                    .collect::<Vec<_>>()
                    .join(" + ")
            }),
            group,
            side: (a.side.len() > 1).then_some(a.side_power.round()),
            pw: cx.side_word(&side_ids, a.side_power),
            why: a.reason.clone(),
            facts: if a.rating == "ignore" && a.near > 8 {
                Vec::new()
            } else {
                facts
            },
            act,
            mv: opp_of.get(&a.id).cloned(),
            map: (map.door.len() + map.plan.len() + map.forts.len() > 0).then_some(map),
            kind: "empire".into(),
            color: color_of(a.id),
            event: None,
            far: a.near > 8,
        });
    }
    for (&id, c) in &cx.g.countries {
        let systems = cx.systems_of(id).len();
        if systems == 0 {
            continue;
        }
        let near = near_of(id);
        let (kind, level, why, event, facts, act, map) = match c.kind.as_str() {
            "fallen_empire" => {
                if let Some((eid, nogo, broken, act)) = fe_board.get(&id) {
                    (
                        "fallen",
                        "watch".to_string(),
                        if *broken {
                            "Asleep, but angry: you hold a system next to them"
                        } else {
                            "Asleep. Never claim a system next to them"
                        }
                        .to_string(),
                        Some(eid.clone()),
                        events
                            .iter()
                            .find(|e| &e.id == eid)
                            .map(|e| e.facts.clone())
                            .unwrap_or_default(),
                        act.clone(),
                        Some(BoardMap {
                            nogo: nogo.clone(),
                            ..Default::default()
                        }),
                    )
                } else {
                    (
                        "fallen",
                        "ignore".to_string(),
                        format!("Asleep, {}", away(near).to_lowercase()),
                        Some("fe_wake".to_string())
                            .filter(|_| events.iter().any(|e| e.id == "fe_wake")),
                        Vec::new(),
                        None,
                        None,
                    )
                }
            }
            "dormant_marauders" => {
                let first = mar_caps.first().is_some_and(|x| x.1 == id) && !khan_risen;
                if first && near <= 5 {
                    (
                        "marauders",
                        "watch".to_string(),
                        format!("The Great Khan could rise here, {} from you", plural(near as usize, "jump", "jumps")),
                        Some("khan".to_string()),
                        vec![
                            "The horde attacks everyone within 5 jumps first and destroys starbases".to_string(),
                            "Destroying its Void Dwellings can wake the Khan at once".to_string(),
                        ],
                        Some("Leave its Void Dwellings alone".to_string()),
                        None,
                    )
                } else {
                    (
                        "marauders",
                        "ignore".to_string(),
                        if near == u32::MAX {
                            "Marauders: no lane you know leads there. Raids can still reach you"
                                .to_string()
                        } else {
                            format!(
                                "Marauders {} away. Raids can still reach you",
                                plural(near as usize, "jump", "jumps")
                            )
                        },
                        Some("raids".to_string())
                            .filter(|_| events.iter().any(|e| e.id == "raids")),
                        Vec::new(),
                        None,
                        None,
                    )
                }
            }
            "awakened_marauders" => (
                "marauders",
                if near <= 8 {
                    "fortify".to_string()
                } else {
                    "watch".to_string()
                },
                if near == u32::MAX {
                    "The Great Khan has risen; no lane you know leads there".to_string()
                } else {
                    format!(
                        "The Great Khan has risen, {} from you",
                        plural(near as usize, "jump", "jumps")
                    )
                },
                None,
                vec!["It destroys starbases, so forts slow it down but do not stop it".to_string()],
                None,
                None,
            ),
            _ => continue,
        };
        level_of.insert(id, level.clone());
        board.push(BoardCard {
            id: id.to_string(),
            name: cx.ename(Some(id)),
            power: cx.power_of(id).round(),
            jumps: jumps_opt(near),
            systems,
            level,
            group: None,
            label: None,
            side: None,
            pw: cx.pword(id),
            why,
            facts,
            act,
            mv: None,
            map,
            kind: kind.into(),
            color: color_of(id),
            event,
            far: near > 8,
        });
    }
    board.sort_by(|a, b| {
        level_order(&a.level)
            .cmp(&level_order(&b.level))
            .then(a.far.cmp(&b.far))
            .then(
                a.jumps
                    .unwrap_or(u32::MAX)
                    .cmp(&b.jumps.unwrap_or(u32::MAX)),
            )
    });

    // ---------------------------------------------------------- timeline
    let mut timeline = Vec::new();
    for mv in moves.iter().filter(|m| m.verdict == "do") {
        let (date, y) = if mv.when == "Now" || mv.when == "Any time" {
            ("Now".to_string(), cx.year)
        } else {
            let raw = from_day_text(&mv.when);
            (month_text(&raw), year_of(&raw).unwrap_or(cx.year))
        };
        timeline.push(TimelineRow {
            date,
            y: (y * 10.0).round() / 10.0,
            title: mv.title.clone(),
            kind: "do".into(),
            r#ref: Some(mv.id.clone()),
            note: None,
        });
    }
    for (id, c) in &cx.g.countries {
        let Some(w) = &c.war_plan else { continue };
        let Some(d) = w.date.as_deref() else { continue };
        let near = near_of(*id).min(near_of(w.target));
        if w.target != me && near > 8 {
            continue;
        }
        timeline.push(TimelineRow {
            date: month_text(d),
            y: (year_of(d).unwrap_or(cx.year) * 10.0).round() / 10.0,
            title: format!(
                "{} plans war on {}",
                short_name(&cx.ename(Some(*id))),
                if w.target == me {
                    "you".into()
                } else {
                    short_name(&cx.ename(Some(w.target)))
                }
            ),
            kind: "news".into(),
            r#ref: None,
            note: Some(if w.target == me {
                "Get your forts ready before this date".into()
            } else {
                "A war near you between others".into()
            }),
        });
    }
    if let Some(e) = end {
        if e > cx.year && !fes.is_empty() {
            timeline.push(TimelineRow {
                date: format!("{}", e as i64),
                y: e,
                title: "End-game year: fallen empires can wake".into(),
                kind: "event".into(),
                r#ref: Some("fe_wake".into()),
                note: None,
            });
        }
        if !crises_off {
            timeline.push(TimelineRow {
                date: format!("{}+", e as i64 + 25),
                y: e + 25.0,
                title: "Earliest end-game crisis".into(),
                kind: "event".into(),
                r#ref: Some("endgame".into()),
                note: None,
            });
        }
    }
    timeline.sort_by(|a, b| a.y.total_cmp(&b.y));

    Threats {
        board,
        moves,
        forts,
        events,
        timeline,
        def,
        fortplan: FortPlan {
            sites: fp,
            hold,
            free,
            used,
            cap,
        },
        level_of,
        opp_of,
    }
}

/// The voidworms' country, their home system and how many live there. The home is the
/// system the galaxy flags `voidworms_system`; with several, or none, the one most of
/// them sit in.
fn voidworm_home(cx: &Ctx, flagged: &[usize]) -> Option<(u64, usize, usize)> {
    let worm =
        cx.g.countries
            .iter()
            .find(|(_, c)| c.kind == "voidworms")
            .or_else(|| {
                cx.g.countries
                    .iter()
                    .find(|(_, c)| c.kind.contains("voidworm"))
            })
            .map(|(id, _)| *id)?;
    let mut by: BTreeMap<usize, usize> = BTreeMap::new();
    for f in cx.g.fleets.iter().filter(|f| f.owner == Some(worm)) {
        if let Some(i) = f.system.and_then(|s| cx.idx(s)) {
            *by.entry(i).or_default() += f.ships.len();
        }
    }
    let count = |i: usize| by.get(&i).copied().unwrap_or(0);
    let home = flagged
        .iter()
        .copied()
        .max_by_key(|&i| (count(i), std::cmp::Reverse(i)))
        .or_else(|| by.iter().max_by_key(|x| x.1).map(|x| *x.0))?;
    Some((worm, home, count(home)))
}

/// "About 1 in 10 that a Khan rises somewhere in the next 10 years", from marauder.500: each
/// clan still holding its home rolls with a mean time of 100 years, doubled when the galaxy has
/// more than two clans, times 0.66 after 50 mid-game years and 0.02 for a Heirs of the Khan player.
fn khan_odds(eligible: usize, clans: usize, mid_passed: f64, heirs: bool) -> String {
    let mut mtth = 100.0;
    if mid_passed >= 50.0 {
        mtth *= 0.66;
    }
    if clans > 2 {
        mtth *= 2.0;
    }
    if heirs {
        mtth *= 0.02;
    }
    // a mean time to happen is the time by which it has fired half the time
    let p = 1.0 - 0.5f64.powf(10.0 * eligible as f64 / mtth);
    if p >= 0.95 {
        return "Almost certain within 10 years".into();
    }
    format!(
        "About 1 in {} that a Khan rises somewhere in the next 10 years",
        (1.0 / p).round().max(2.0) as i64
    )
}

/// The plague's yearly roll (grand_archive.2300 against `voidworm_crisis_start_chance`): the
/// galaxy's voidworm setting, plus half of every worm past the nest minimum (titans count 3),
/// at most 50 in 100.
fn voidworm_odds(cx: &Ctx, worm: u64) -> Option<String> {
    let setting = |k: &str| {
        cx.snap
            .galaxy
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.trim_matches('"'))
    };
    let scaling = setting("voidworms_scaling")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(1.0);
    if scaling <= 0.0 {
        return Some("Switched off in this galaxy's settings".into());
    }
    let base = match setting("template")? {
        "tiny" => 16.0,
        "small" => 32.0,
        "medium" => 48.0,
        "large" => 64.0,
        "huge" => 80.0,
        _ => return None,
    };
    let minimum = (base * scaling).round();
    // voidworm_ships_owned counts ship_category = voidworm: every voidworms_* hull, titans three
    // times. Nests are another category, but the plague needs at least one (voidworm_nest_owned).
    let (mut owned, mut nests) = (0.0f64, 0usize);
    for s in
        cx.g.fleets
            .iter()
            .filter(|f| f.owner == Some(worm))
            .flat_map(|f| f.ships.iter())
    {
        let size =
            cx.g.creature_ships
                .get(s)
                .and_then(|sh| sh.design)
                .and_then(|d| cx.g.creature_designs.get(&d))
                .and_then(|d| d.size.as_deref());
        match size {
            Some("voidworm_nest") => nests += 1,
            Some("voidworms_titan") => owned += 3.0,
            Some(z) if z.starts_with("voidworms_") => owned += 1.0,
            _ => {}
        }
    }
    if nests == 0 {
        return Some("Cannot start: the worms hold no nest".into());
    }
    let chance = (scaling + (owned - minimum).max(0.0) * 0.5).min(50.0);
    let pct = if chance < 1.0 {
        format!("{chance:.1}")
    } else {
        format!("{chance:.0}")
    };
    Some(if owned > minimum {
        format!(
            "About {pct}% a year ({owned} worms, past the {minimum} where the odds start climbing)"
        )
    } else {
        format!("About {pct}% a year ({owned} worms; the odds only climb past {minimum})")
    })
}

fn thousands(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "2313.01.24" (as the empire card writes truces) → "Jan 2313".
fn month_text_long(d: &str) -> String {
    month_text(&from_long(d))
}

/// Truce dates come as "2313.01.24"; anything else is passed through.
fn from_long(d: &str) -> String {
    d.trim().to_string()
}

/// "24 Jan 2313" → "2313.01.24".
fn from_day_text(d: &str) -> String {
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let p: Vec<&str> = d.split_whitespace().collect();
    if p.len() == 3 {
        if let Some(m) = M.iter().position(|x| *x == p[1]) {
            return format!(
                "{}.{:02}.{:02}",
                p[2],
                m + 1,
                p[0].parse::<u32>().unwrap_or(1)
            );
        }
    }
    d.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn khan_odds_follow_the_mean_time() {
        // three clans, early mid-game: each clan's 200-year mean time over 10 years
        assert_eq!(
            khan_odds(3, 3, 3.0, false),
            "About 1 in 10 that a Khan rises somewhere in the next 10 years"
        );
        // 50 years into the mid-game the mean time drops by a third
        assert_eq!(
            khan_odds(3, 3, 60.0, false),
            "About 1 in 7 that a Khan rises somewhere in the next 10 years"
        );
        assert_eq!(khan_odds(3, 3, 3.0, true), "Almost certain within 10 years");
    }

    #[test]
    fn short_names_drop_common_words() {
        assert_eq!(short_name("Great Uva-Xavani Coalition"), "Uva-Xavani");
        assert_eq!(short_name("Rukkari Consciousness"), "Rukkari");
        assert_eq!(short_name("Empire"), "Empire");
    }

    #[test]
    fn day_text_round_trips() {
        assert_eq!(from_day_text("24 Jan 2313"), "2313.01.24");
        assert_eq!(thousands(2500), "2,500");
    }
}
