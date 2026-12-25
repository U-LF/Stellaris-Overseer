//! What a campaign's saves and the game's event log add up to: every empire's life,
//! the wars and how they ended, what else happened, and who held which system when.
//! Facts only: the page writes the sentences.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::{day, Event, Point};

/// Days in a game year.
const YEAR: i64 = 360;
/// A save this close to a war's start or end says what the war changed.
const NEAR: i64 = 3 * YEAR;
/// Two entries about the same war can be a few weeks apart (allies join later).
const SAME_WAR: i64 = 40;
/// Deficits with no longer pause between them are one story.
const BROKE_PAUSE: i64 = 8 * YEAR;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Story {
    /// The saves it is made from. Every series below has one value for each.
    pub dates: Vec<String>,
    pub empires: BTreeMap<u64, Life>,
    pub events: Vec<Happening>,
    pub wars: Vec<Fight>,
    /// System → who held it from which save on; a save where nobody did is `None`.
    pub systems: BTreeMap<u64, Vec<(usize, Option<u64>)>>,
}

type Series = Vec<Option<f64>>;

/// One empire from its first save to its last.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Life {
    pub name: String,
    /// `country.type` when last seen.
    pub kind: String,
    pub colors: Vec<String>,
    /// When it came to be; nothing when it was there from the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub born: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<String>,
    /// Whether the viewer has met it, and its intel on it at each save.
    pub met: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub intel: Vec<Option<i64>>,
    pub pops: Series,
    pub power: Series,
    pub econ: Series,
    pub tech: Series,
    pub systems: Series,
    pub colonies: Series,
    pub size: Series,
    pub score: Series,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Happening {
    pub d: String,
    /// `war`, `warend`, `rebellion`, `broke`, `vassal`...
    pub k: &'static str,
    /// 1 a headline, 2 worth a line.
    pub lv: u8,
    /// The empires it is about, the one that did it first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub who: Vec<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sys: Option<u64>,
    /// What exactly: a crisis, an ascension, a megastructure's type, a federation's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// How often, and until when, for things that repeat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// The first of its kind in the galaxy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
    /// Index into [`Story::wars`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub war: Option<usize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    Won,
    /// A treaty that nobody won.
    Peace,
    /// Still going on in the last save.
    On,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Fight {
    pub s: Option<String>,
    pub e: Option<String>,
    /// Attackers and defenders, whoever started it and its first target leading.
    pub a: Vec<u64>,
    pub d: Vec<u64>,
    pub res: End,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub win: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<u64>,
    /// The loser became the winner's subject, or was gone with the war.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub subject: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fell: bool,
    /// The last save it was seen in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<String>,
    /// Systems that changed hands between the two sides, when saves from around the end say so.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gains: Vec<Gain>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Gain {
    pub to: u64,
    pub from: u64,
    pub systems: usize,
    /// The colonies in them by name, the largest first (known for played empires).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colonies: Vec<String>,
}

/// Crises: every empire logs them, and they carry nothing but their name.
const CRISES: [&str; 13] = [
    "great_khan",
    "gray_tempest",
    "formless",
    "voidworm_plague",
    "unbidden",
    "kaleidoscope",
    "become_the_crisis",
    "prethoryn_sourge",
    "contingency",
    "cetana",
    "war_in_heaven",
    "heirs_khan_ascendant",
    "nexus_storm",
];

const ASCENSIONS: [&str; 9] = [
    "synthesization_regular",
    "cyberization_regular",
    "cyberization_assimilator",
    "psionic_regular",
    "biomorphosis_regular",
    "modularity",
    "nanotech",
    "virtuality",
    "evopred_absorb",
];

/// Other entries that say one thing about the empire that logged them.
const SINGLE: [(&str, &str, u8); 10] = [
    ("first_custodian_appointment", "custodian", 1),
    ("first_galactic_appointment", "emperor", 1),
    ("won_war_in_heaven", "heaven_won", 1),
    ("destroyed_galaxy", "galaxy_destroyed", 1),
    ("end_of_the_cycle", "end_of_the_cycle", 1),
    ("doomsday_homeworld_destroyed", "homeworld_lost", 1),
    ("breached_the_shroud", "shroud", 2),
    ("enclave_destroyed", "enclave", 2),
    ("lost_colony_found_homeworld_sender", "homeworld", 2),
    ("first_pop_purged", "purge", 2),
];

/// The megastructures people talk about. Gateways, relays and habitats are everyday work.
const WONDERS: [&str; 13] = [
    "dyson",
    "ring_world",
    "arc_furnace",
    "spy_orb",
    "think_tank",
    "matter_decompressor",
    "mega_art",
    "strategic_coordination",
    "interstellar_assembly",
    "mega_shipyard",
    "quantum_catapult",
    "grand_archive",
    "behemoth",
];

fn days(d: &str) -> i64 {
    day(d).unwrap_or(0)
}

/// The countries an entry names, in the game's order.
fn named(e: &Event) -> Vec<u64> {
    e.about
        .iter()
        .filter(|t| t.kind == "country")
        .map(|t| t.id)
        .collect()
}

fn place(e: &Event) -> Option<u64> {
    e.about.iter().find_map(|t| t.system)
}

/// Countries with a turn of their own: the regular empires and fallen ones that woke up.
fn regular(kind: &str) -> bool {
    matches!(kind, "default" | "awakened_fallen_empire")
}

struct Teller<'a> {
    me: u64,
    points: &'a [Point],
    log: BTreeMap<&'a str, Vec<&'a Event>>,
    /// Who held each system, by save.
    held: Vec<BTreeMap<u64, u64>>,
    story: Story,
}

/// Tells the story of `points` (oldest first) and `events` from the side of `me`.
pub fn story(me: u64, points: &[Point], events: &[&Event]) -> Story {
    let mut log: BTreeMap<&str, Vec<&Event>> = BTreeMap::new();
    for e in events {
        log.entry(e.what.as_str()).or_default().push(e);
    }
    let held = points
        .iter()
        .map(|p| {
            p.systems
                .iter()
                .filter(|(c, _)| p.empires.contains_key(c))
                .flat_map(|(c, l)| l.iter().map(|s| (*s, *c)))
                .collect()
        })
        .collect();
    let mut t = Teller {
        me,
        points,
        log,
        held,
        story: Story {
            dates: points.iter().map(|p| p.date.clone()).collect(),
            ..Default::default()
        },
    };
    t.lives(events);
    t.wars();
    t.ends_of_lives();
    t.events();
    t.owners();
    t.story
}

impl Teller<'_> {
    fn of(&self, what: &str) -> &[&Event] {
        self.log.get(what).map_or(&[], |v| v)
    }

    fn all(&self, whats: &[&str]) -> Vec<&Event> {
        let mut v: Vec<&Event> = whats.iter().flat_map(|w| self.of(w)).copied().collect();
        v.sort_by_key(|e| (days(&e.date), e.country));
        v
    }

    fn lives(&mut self, events: &[&Event]) {
        let n = self.points.len();
        let mut lives: BTreeMap<u64, Life> = BTreeMap::new();
        for (i, p) in self.points.iter().enumerate() {
            for (c, e) in &p.empires {
                let l = lives.entry(*c).or_insert_with(|| Life {
                    pops: vec![None; n],
                    power: vec![None; n],
                    econ: vec![None; n],
                    tech: vec![None; n],
                    systems: vec![None; n],
                    colonies: vec![None; n],
                    size: vec![None; n],
                    score: vec![None; n],
                    ..Default::default()
                });
                l.name = e.name.clone();
                l.kind = e.kind.clone();
                if !e.colors.is_empty() {
                    l.colors = e.colors.clone();
                }
                let whole = |v: Option<f64>| v.map(f64::round);
                l.pops[i] = whole(e.pops);
                l.power[i] = whole(e.fleet_power);
                l.econ[i] = whole(e.economy);
                l.tech[i] = whole(e.tech);
                l.size[i] = whole(e.size);
                l.score[i] = whole(e.score);
                l.colonies[i] = Some(e.colonies as f64);
                l.systems[i] = Some(self.held[i].values().filter(|o| *o == c).count() as f64);
            }
        }
        // an empire that was there from the start logged its origin on the first day
        let mut first: BTreeMap<u64, i64> = BTreeMap::new();
        for e in events {
            let d = days(&e.date);
            first
                .entry(e.country)
                .and_modify(|x| *x = d.min(*x))
                .or_insert(d);
        }
        let start = events.iter().map(|e| days(&e.date)).min();
        for (c, l) in lives.iter_mut() {
            let seen = l.colonies.iter().position(Option::is_some).unwrap_or(0);
            let known = first.get(c).copied();
            let from = match (known, start) {
                (Some(d), Some(s)) if d > s + 30 => Some(d),
                (Some(_), _) => None,
                // nothing in its log: the first save that has it, if there is one without it
                (None, _) => (seen > 0).then(|| days(&self.points[seen].date)),
            };
            // whatever its log says, it can't be younger than a save that has it
            l.born = from
                .filter(|_| regular(&l.kind))
                .map(|d| d.min(days(&self.points[seen].date)))
                .map(crate::date::date);
        }
        let mine: Vec<_> = self.points.iter().map(|p| p.own.get(&self.me)).collect();
        if let Some(now) = mine.iter().rev().flatten().next() {
            for (c, l) in lives.iter_mut() {
                l.met = *c == self.me || now.met.contains(c);
                l.intel = mine
                    .iter()
                    .map(|o| {
                        o.filter(|o| o.met.contains(c))
                            .and_then(|o| o.intel.get(c).copied())
                    })
                    .collect();
            }
        }
        self.story.empires = lives;
    }

    fn wars(&mut self) {
        // what the log says about beginnings: one entry for every pair
        let mut wars: Vec<Fight> = Vec::new();
        let mut starts: BTreeSet<(i64, &str, u64, u64)> = BTreeSet::new();
        let begun = [
            "first_war_declared",
            "war_declared_attacker",
            "war_declared_defender",
        ];
        for e in self.all(&begun) {
            if let [a, d, ..] = named(e)[..] {
                if a != d {
                    starts.insert((days(&e.date), &e.date, a, d));
                }
            }
        }
        for (_, date, a, d) in starts {
            let same = wars
                .iter_mut()
                .find(|w| w.s.as_deref() == Some(date) && w.a == [a]);
            match same {
                Some(w) => w.d.push(d),
                None => wars.push(Fight {
                    s: Some(date.to_string()),
                    a: vec![a],
                    d: vec![d],
                    ..Default::default()
                }),
            }
        }

        // the saves know everyone who takes part
        let last = self.points.len().saturating_sub(1);
        for (i, p) in self.points.iter().enumerate() {
            for w in &p.wars {
                let (Some(since), false, false) =
                    (&w.since, w.attackers.is_empty(), w.defenders.is_empty())
                else {
                    continue;
                };
                let s = days(since);
                let meets = |x: &[u64], y: &[u64]| x.iter().any(|c| y.contains(c));
                let known = wars.iter().position(|q| {
                    q.s.as_deref()
                        .is_some_and(|d| (days(d) - s).abs() < SAME_WAR)
                        && meets(&q.a, &w.attackers)
                        && meets(&q.d, &w.defenders)
                });
                let at = known.unwrap_or_else(|| {
                    wars.push(Fight {
                        s: Some(since.clone()),
                        ..Default::default()
                    });
                    wars.len() - 1
                });
                let q = &mut wars[at];
                q.a = w.attackers.clone();
                q.d = w.defenders.clone();
                q.seen = Some(p.date.clone());
                q.res = if i == last { End::On } else { End::Unknown };
                // others who logged the start of the same war are in it by now
                let (a, d) = (w.attackers.clone(), w.defenders.clone());
                let mut n = 0;
                wars.retain(|q| {
                    n += 1;
                    let twin = q.seen.is_none()
                        && q.s
                            .as_deref()
                            .is_some_and(|x| (days(x) - s).abs() < SAME_WAR)
                        && q.a.iter().all(|c| a.contains(c))
                        && q.d.iter().all(|c| d.contains(c));
                    n - 1 == at || !twin
                });
            }
        }

        // victories: winner and loser both log them, and so do their allies
        let mut ends: BTreeSet<(i64, &str, u64, u64)> = BTreeSet::new();
        for (whats, won) in [
            (["first_war_won", "war_won"], true),
            (["first_war_lost", "war_lost"], false),
        ] {
            for e in self.all(&whats) {
                let c = e.country;
                let Some(other) = named(e).into_iter().find(|x| *x != c) else {
                    continue;
                };
                let (w, l) = if won { (c, other) } else { (other, c) };
                ends.insert((days(&e.date), &e.date, w, l));
            }
        }
        for (d, date, win, lost) in ends {
            let best = wars
                .iter_mut()
                .filter(|w| w.res != End::On)
                .filter(|w| {
                    w.e.as_deref().is_none_or(|e| e == date)
                        && w.s.as_deref().is_some_and(|s| days(s) <= d)
                        && w.seen.as_deref().is_none_or(|s| days(s) <= d)
                        && (w.a.contains(&win) && w.d.contains(&lost)
                            || w.d.contains(&win) && w.a.contains(&lost))
                })
                .max_by_key(|w| w.s.as_deref().map(days));
            match best {
                Some(w) => {
                    let side = if w.a.contains(&win) { w.a[0] } else { w.d[0] };
                    w.win = Some(side);
                    w.e = Some(date.to_string());
                    w.res = End::Won;
                    if !w.lost.contains(&lost) {
                        w.lost.push(lost);
                    }
                }
                None => wars.push(Fight {
                    e: Some(date.to_string()),
                    a: vec![win],
                    d: vec![lost],
                    res: End::Won,
                    win: Some(win),
                    lost: vec![lost],
                    ..Default::default()
                }),
            }
        }

        // a treaty without a winner is in no log, but it leaves a truce: between the two
        // sides of the last war they had before it
        let truces: BTreeSet<(i64, &str, &[u64])> = self
            .points
            .iter()
            .flat_map(|p| p.truces.iter())
            .map(|(d, who)| (days(d), d.as_str(), who.as_slice()))
            .collect();
        for (d, date, who) in truces {
            let kept = |side: &[u64]| side.iter().any(|c| who.contains(c));
            let fought = wars
                .iter_mut()
                .filter(|w| w.s.as_deref().is_some_and(|s| days(s) <= d))
                .filter(|w| kept(&w.a) && kept(&w.d))
                .max_by_key(|w| w.s.as_deref().map(days));
            if let Some(w) = fought {
                let over = w.seen.as_deref().is_none_or(|s| days(s) <= d);
                if w.e.is_none() && w.res != End::On && over {
                    w.e = Some(date.to_string());
                    w.res = End::Peace;
                }
            }
        }

        // the log names empires that were gone before the first save: nothing is known of them
        for w in &mut wars {
            for side in [&mut w.a, &mut w.d, &mut w.lost] {
                side.retain(|c| self.story.empires.contains_key(c));
            }
        }
        wars.retain(|w| !w.a.is_empty() && !w.d.is_empty());
        for w in &mut wars {
            if let Some(m) = w.win {
                // the winner is the first of its side that is still known
                let side = if w.lost.iter().any(|l| w.a.contains(l)) {
                    &w.d
                } else {
                    &w.a
                };
                w.win = Some(if side.contains(&m) { m } else { side[0] });
            }
        }

        let taken = self.subjects();
        for w in &mut wars {
            let Some(e) = w.e.as_deref() else { continue };
            w.subject = w.win.is_some_and(|m| {
                w.lost
                    .iter()
                    .any(|l| taken.iter().any(|(d, a, b)| *d == e && *a == m && b == l))
            });
            w.gains = self.gains(w, days(e));
        }
        wars.sort_by_key(|w| w.s.as_deref().or(w.e.as_deref()).map(days));
        self.story.wars = wars;
    }

    /// (date, master, subject), each once.
    fn subjects(&self) -> BTreeSet<(&str, u64, u64)> {
        self.all(&["vassalized", "new_vassal", "first_vassal"])
            .into_iter()
            .filter_map(|e| match named(e)[..] {
                [a, b, ..] if a != b => Some((e.date.as_str(), a, b)),
                _ => None,
            })
            .collect()
    }

    /// What changed hands between the two sides when the war ended.
    fn gains(&self, w: &Fight, end: i64) -> Vec<Gain> {
        let at = |i: &usize| days(&self.points[*i].date);
        let before = (0..self.points.len()).rev().find(|i| at(i) < end);
        let after = (0..self.points.len()).find(|i| at(i) >= end);
        let (Some(b), Some(a)) = (before, after) else {
            return Vec::new();
        };
        if end - at(&b) > NEAR || at(&a) - end > NEAR {
            return Vec::new();
        }
        let foes = |x: u64, y: u64| {
            w.a.contains(&x) && w.d.contains(&y) || w.d.contains(&x) && w.a.contains(&y)
        };
        let mut moved: BTreeMap<(u64, u64), BTreeSet<u64>> = BTreeMap::new();
        for (sys, from) in &self.held[b] {
            if let Some(to) = self.held[a].get(sys).filter(|to| foes(**to, *from)) {
                moved.entry((*to, *from)).or_default().insert(*sys);
            }
        }
        let mut out: Vec<Gain> = moved
            .into_iter()
            .map(|((to, from), systems)| {
                // the winner's own list names what it got, the loser's what it lost
                let own = self.points[a]
                    .own
                    .get(&to)
                    .or_else(|| self.points[b].own.get(&from));
                let mut col: Vec<_> = own
                    .iter()
                    .flat_map(|o| &o.colonies)
                    .filter(|c| c.system.is_some_and(|s| systems.contains(&s)))
                    .collect();
                col.sort_by(|x, y| {
                    y.pops
                        .partial_cmp(&x.pops)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                Gain {
                    to,
                    from,
                    systems: systems.len(),
                    colonies: col.iter().map(|c| c.name.clone()).collect(),
                }
            })
            .collect();
        out.sort_by_key(|g| std::cmp::Reverse(g.systems));
        out
    }

    /// Empires that are in no later save: gone with a war they lost, or some time in between.
    fn ends_of_lives(&mut self) {
        let mut falls = Vec::new();
        for (c, l) in self.story.empires.iter_mut() {
            let Some(last) = l.colonies.iter().rposition(Option::is_some) else {
                continue;
            };
            if last + 1 >= self.points.len() {
                continue;
            }
            let (seen, missing) = (&self.points[last].date, &self.points[last + 1].date);
            let end = self.story.wars.iter_mut().rev().find(|w| {
                w.lost.contains(c)
                    && w.e
                        .as_deref()
                        .is_some_and(|e| days(e) >= days(seen) - 60 && days(e) <= days(missing))
            });
            match end {
                Some(w) => {
                    w.fell = true;
                    l.gone = w.e.clone();
                }
                None => {
                    l.gone = Some(missing.clone());
                    if regular(&l.kind) {
                        falls.push(Happening {
                            d: missing.clone(),
                            k: "fall",
                            lv: 1,
                            who: vec![*c],
                            // last seen
                            until: Some(seen.clone()),
                            ..Default::default()
                        });
                    }
                }
            }
        }
        self.story.events.extend(falls);
    }

    fn events(&mut self) {
        let mut out = std::mem::take(&mut self.story.events);
        let me = self.me;
        let lv = |who: &[u64]| if who.contains(&me) { 1 } else { 2 };

        for (i, w) in self.story.wars.iter().enumerate() {
            let who = |win: Option<u64>| match win {
                Some(x) if w.d.contains(&x) => vec![w.d[0], *w.lost.first().unwrap_or(&w.a[0])],
                Some(_) => vec![w.a[0], *w.lost.first().unwrap_or(&w.d[0])],
                None => vec![w.a[0], w.d[0]],
            };
            let all: Vec<u64> = w.a.iter().chain(&w.d).copied().collect();
            if let Some(s) = &w.s {
                out.push(Happening {
                    d: s.clone(),
                    k: "war",
                    lv: lv(&all),
                    who: who(None),
                    war: Some(i),
                    ..Default::default()
                });
            }
            if let Some(e) = &w.e {
                out.push(Happening {
                    d: e.clone(),
                    k: "warend",
                    lv: if w.res == End::Won { 1 } else { lv(&all) },
                    who: who(w.win),
                    war: Some(i),
                    ..Default::default()
                });
            }
        }

        // a revolt: the parent logs it, and the new empire's origin has the same date
        let born: BTreeMap<&str, u64> = self
            .of("origin_separatists")
            .iter()
            .map(|e| (e.date.as_str(), e.country))
            .collect();
        for e in self.all(&["first_rebellion", "rebellion"]) {
            let new = born.get(e.date.as_str()).filter(|c| **c != e.country);
            out.push(Happening {
                d: e.date.clone(),
                k: "rebellion",
                lv: 1,
                who: std::iter::once(e.country).chain(new.copied()).collect(),
                sys: place(e),
                ..Default::default()
            });
        }
        for (c, l) in &self.story.empires {
            if let Some(d) = l.born.as_ref().filter(|_| !born.values().any(|b| b == c)) {
                if l.kind == "default" {
                    out.push(Happening {
                        d: d.clone(),
                        k: "birth",
                        lv: 2,
                        who: vec![*c],
                        ..Default::default()
                    });
                }
            }
        }
        // a fallen empire that wakes up logs nothing; the save dates the change
        let mut awake = BTreeSet::new();
        for p in self.points {
            for (c, e) in &p.empires {
                if e.kind == "awakened_fallen_empire" && awake.insert(*c) {
                    out.push(Happening {
                        d: e.kind_since.clone().unwrap_or_else(|| p.date.clone()),
                        k: "awakening",
                        lv: 1,
                        who: vec![*c],
                        ..Default::default()
                    });
                }
            }
        }

        self.money(&mut out);
        let peace: BTreeSet<(&str, u64)> = self
            .story
            .wars
            .iter()
            .filter(|w| w.subject)
            .flat_map(|w| w.lost.iter().map(|l| (w.e.as_deref().unwrap_or(""), *l)))
            .collect();
        for (d, a, b) in self.subjects() {
            if !peace.contains(&(d, b)) {
                out.push(Happening {
                    d: d.to_string(),
                    k: "vassal",
                    lv: 1,
                    who: vec![a, b],
                    ..Default::default()
                });
            }
        }
        self.federations(&mut out);
        self.wonders(&mut out);

        for what in CRISES {
            if let Some(e) = self.of(what).iter().min_by_key(|e| days(&e.date)) {
                out.push(Happening {
                    d: e.date.clone(),
                    k: "crisis",
                    lv: if what == "nexus_storm" { 2 } else { 1 },
                    what: Some(what.to_string()),
                    ..Default::default()
                });
            }
        }
        for (what, k) in [
            ("galactic_community", "community"),
            ("galactic_market", "market"),
        ] {
            if let Some(e) = self.of(what).iter().min_by_key(|e| days(&e.date)) {
                out.push(Happening {
                    d: e.date.clone(),
                    k,
                    lv: if k == "market" { 2 } else { 1 },
                    ..Default::default()
                });
            }
        }
        for what in ASCENSIONS {
            for e in self.of(what) {
                out.push(Happening {
                    d: e.date.clone(),
                    k: "ascension",
                    lv: 1,
                    who: vec![e.country],
                    what: Some(what.to_string()),
                    ..Default::default()
                });
            }
        }
        for (what, k, lv) in SINGLE {
            for e in self.of(what) {
                out.push(Happening {
                    d: e.date.clone(),
                    k,
                    lv,
                    who: vec![e.country],
                    sys: place(e),
                    ..Default::default()
                });
            }
        }
        for e in self.all(&["first_destroyed_planet", "destroyed_planet"]) {
            out.push(Happening {
                d: e.date.clone(),
                k: "planet_destroyed",
                lv: 1,
                who: vec![e.country],
                sys: place(e),
                what: e
                    .about
                    .iter()
                    .find(|t| t.kind == "planet")
                    .and_then(|t| t.name.clone()),
                ..Default::default()
            });
        }

        // guardians: one line for each hunter
        let mut kills: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
        for e in self.all(&["destroyed_leviathan"]) {
            kills.entry(e.country).or_default().push(&e.date);
        }
        for (c, d) in kills {
            out.push(Happening {
                d: d[0].to_string(),
                k: "leviathan",
                lv: 2,
                who: vec![c],
                n: Some(d.len()),
                until: (d.len() > 1).then(|| d[d.len() - 1].to_string()),
                ..Default::default()
            });
        }

        // only what is about empires these saves know
        out.retain(|e| e.who.iter().all(|c| self.story.empires.contains_key(c)));
        out.sort_by(|a, b| (days(&a.d), a.lv, a.k, &a.who).cmp(&(days(&b.d), b.lv, b.k, &b.who)));
        self.story.events = out;
    }

    /// Deficits: a single slip is worth a line the first time, a run of them is a story.
    fn money(&self, out: &mut Vec<Happening>) {
        let mut slips: BTreeMap<u64, BTreeSet<(i64, &str)>> = BTreeMap::new();
        for e in self.all(&["first_deficit", "deficit"]) {
            slips
                .entry(e.country)
                .or_default()
                .insert((days(&e.date), &e.date));
        }
        for (c, all) in slips {
            let mut runs: Vec<Vec<(i64, &str)>> = Vec::new();
            for s in all {
                match runs.last_mut() {
                    Some(r) if s.0 - r[r.len() - 1].0 <= BROKE_PAUSE => r.push(s),
                    _ => runs.push(vec![s]),
                }
            }
            for (i, r) in runs.iter().enumerate() {
                let lv = match r.len() {
                    3.. => 1,
                    2 => 2,
                    _ if i == 0 => 2,
                    _ => continue,
                };
                out.push(Happening {
                    d: r[0].1.to_string(),
                    k: "broke",
                    lv,
                    who: vec![c],
                    n: Some(r.len()),
                    until: (r.len() > 1).then(|| r[r.len() - 1].1.to_string()),
                    ..Default::default()
                });
            }
        }
    }

    /// Everyone who joined on the day a federation was made founded it.
    fn federations(&self, out: &mut Vec<Happening>) {
        let mut days_of: BTreeMap<&str, BTreeSet<u64>> = BTreeMap::new();
        let made = self.of("first_federation_formed").iter();
        for e in made.clone() {
            days_of.entry(&e.date).or_default().insert(e.country);
        }
        for e in self.of("joined_federation") {
            if let Some(who) = days_of.get_mut(e.date.as_str()) {
                who.insert(e.country);
            }
        }
        for (d, who) in days_of {
            let name = self
                .points
                .iter()
                .filter(|p| days(&p.date) >= days(d))
                .flat_map(|p| &p.federations)
                .find(|f| who.iter().all(|c| f.members.contains(c)))
                .map(|f| f.name.clone());
            out.push(Happening {
                d: d.to_string(),
                k: "federation",
                lv: 1,
                who: who.into_iter().collect(),
                what: name.filter(|n| !n.is_empty()),
                ..Default::default()
            });
        }
    }

    fn wonders(&self, out: &mut Vec<Happening>) {
        let (mut seen, mut built) = (BTreeSet::new(), BTreeSet::new());
        for e in self.all(&["first_megastructure", "megastructure"]) {
            let Some(it) = e.about.iter().find(|t| t.kind == "megastructure") else {
                continue;
            };
            let Some(kind) = it.name.as_deref() else {
                continue;
            };
            let Some(w) = WONDERS.iter().find(|w| kind.contains(**w)) else {
                continue;
            };
            // each of its stages is logged
            if !built.insert(it.id) {
                continue;
            }
            let first = seen.insert(*w);
            out.push(Happening {
                d: e.date.clone(),
                k: "mega",
                lv: if first { 1 } else { 2 },
                who: vec![e.country],
                sys: place(e),
                what: Some(kind.to_string()),
                first,
                ..Default::default()
            });
        }
    }

    fn owners(&mut self) {
        let mut out: BTreeMap<u64, Vec<(usize, Option<u64>)>> = BTreeMap::new();
        for (i, held) in self.held.iter().enumerate() {
            for (sys, l) in out.iter_mut() {
                let now = held.get(sys).copied();
                if l.last().is_some_and(|(_, was)| *was != now) {
                    l.push((i, now));
                }
            }
            for (sys, c) in held {
                out.entry(*sys).or_insert_with(|| vec![(i, Some(*c))]);
            }
        }
        self.story.systems = out;
    }
}

#[cfg(test)]
mod tests;
