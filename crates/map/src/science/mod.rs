//! The Science layer: what science ships can do, who should do it, and when.
//!
//! [`finds`] says what is open, what it still needs and what it pays; [`crew`] who could do
//! it; [`sim`] how long that takes and the best order. Everything the page says comes from
//! here, so the list, a find's card and the plan can't disagree.

pub mod crew;
pub mod facts;
pub mod finds;
pub mod sim;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_save::extract::science::SLeader;

use crate::systems::SystemInfo;
use crate::Ctx;
use crew::Crew;
use facts::{commas, facts, inside, per};
use finds::{Find, Look};
use sim::{Boost, Job, Outcome, Person, Rules, Work, World};

/// Months a science ship needs for one jump, measured on real routes in saves.
const JUMP: f64 = 1.6;
/// Jumps assumed to a place the game hasn't chosen yet (the next part of a story).
const SOMEWHERE: f64 = 8.0;
const TRIES: usize = 400;
const SEED: u64 = 4_620_226;
/// The best jobs are tried in every order; the rest find their place in between.
const CORE: usize = 14;
const JOBS: usize = 40;
const EACH: usize = 12;

#[derive(Debug, Clone, Serialize)]
pub struct Science {
    /// Today, in years with a fraction; every time below is months from here.
    pub t0: f64,
    pub finds: Vec<Find>,
    pub crew: Vec<Crew>,
    /// The plan as things stand, and with the best traits taken on the way.
    pub plan: Vec<Plan>,
    pub prizes: Vec<PrizeRow>,
    pub rift: Option<RiftStory>,
    /// What counts for everybody: bold start and the rest.
    pub remember: Vec<(String, String)>,
    pub shorter: Vec<Shorter>,
    /// The empire holds a relic it can use, or may soon.
    pub relics: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Plan {
    pub lanes: Vec<Lane>,
    /// Per find: who could go, and when it would be done.
    pub who: BTreeMap<String, Who>,
    /// What a story does after the plan.
    pub on: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lane {
    pub c: usize,
    /// What to do right now, and more about it.
    pub now: (String, String),
    pub s: Vec<Step>,
    /// (level, month it is reached)
    pub ups: Vec<(i64, f64)>,
    /// Month they turn the age they can die at, and the month they likely do.
    pub old: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    /// The find, when it is on the map already.
    pub f: Option<String>,
    pub n: String,
    pub img: Option<String>,
    pub a: f64,
    pub b: f64,
    /// "starts it", "finishes it"
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    pub pay: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Who {
    pub rows: Vec<WhoRow>,
    /// Who can't, and why.
    pub cant: Vec<(String, String)>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fast: Vec<Fast>,
    /// The line in the list: who, after what, done when.
    pub lead: String,
    /// Year it is done in the plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WhoRow {
    pub c: usize,
    pub j: u32,
    /// The way there, for the map.
    pub path: Vec<u64>,
    pub go: f64,
    /// Trip and work together; None for a rift, where nobody can say.
    pub all: Option<f64>,
    /// "Send now", "After the Library"
    #[serde(skip_serializing_if = "String::is_empty")]
    pub chip: String,
}

/// One way to get a dig done, and when that would be.
#[derive(Debug, Clone, Serialize)]
pub struct Fast {
    /// base, y (better), n (worse)
    pub k: &'static str,
    pub n: String,
    pub s: String,
    pub v: f64,
    pub y: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrizeRow {
    pub f: String,
    /// The name of the prize, when it isn't the find's own.
    pub n: String,
    pub g: String,
    /// As you are, and with the best picks.
    pub when: [String; 2],
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct RiftStory {
    pub tech: String,
    pub known: bool,
    /// A study is under way: per cent done, months left, and the faster approach.
    pub study: Option<Study>,
    /// Months of physics research the technology takes after that.
    pub lab: Option<f64>,
    /// Rifts the empire could go into, nearest first.
    pub doors: Vec<String>,
    pub more: usize,
    pub note: String,
    pub done: usize,
    /// Rifts explored → the actions that opens.
    pub rungs: Vec<(i64, Vec<String>)>,
    pub split: Option<String>,
    pub throne: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Study {
    pub pct: f64,
    pub left: f64,
    /// (name of the approach, months left with it, what it costs meanwhile)
    pub fast: Option<(String, f64, String)>,
    /// Share of the technology the study gives.
    pub gives: f64,
}

/// Something that makes every dig shorter.
#[derive(Debug, Clone, Serialize)]
pub struct Shorter {
    pub n: String,
    /// Per cent off a dig; None for what the empire has already.
    pub cut: Option<i64>,
    pub s: String,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The Science layer, or None when the game files or the save say nothing about it.
pub fn science(
    cx: &Ctx,
    sx: &BTreeMap<u64, SystemInfo>,
    closed: &BTreeSet<u64>,
) -> Option<Science> {
    let defs = &cx.game.science;
    if defs.sites.is_empty() && defs.anomalies.is_empty() {
        return None;
    }
    let mods = stellaris_techtree::mods::empire_modifiers(cx.snap, cx.game);
    let rules = Rules::new(&cx.game.world.defines, &defs.anomaly_days);
    let econ = cx.report.economy.as_ref();
    let rows = econ.map(|e| e.resources.as_slice()).unwrap_or(&[]);
    let mut guards: BTreeMap<usize, (f64, usize, String)> = BTreeMap::new();
    for (sys, x) in sx {
        let Some(i) = cx.idx(*sys) else { continue };
        // creatures, and the guards of special places, which belong to countries of their own
        let mut foes: Vec<(u64, f64)> = x
            .mon
            .iter()
            .filter(|m| m.3 == 1 && m.2 > 0.0)
            .map(|m| (m.0, m.2))
            .collect();
        foes.extend(x.fl.iter().filter_map(|f| {
            let o = f.0.as_ref()?.parse::<u64>().ok()?;
            // empires keep to closed borders and wars instead
            let empire = matches!(
                cx.kind_of(o),
                "default"
                    | "primitive"
                    | "fallen_empire"
                    | "awakened_fallen_empire"
                    | "dormant_marauders"
                    | "awakened_marauders"
                    | "marauder_raiders"
            );
            (!empire && crate::systems::creature_hostile(cx, o)).then_some((o, f.1))
        }));
        if let Some(top) = foes.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            guards.insert(
                i,
                (
                    foes.iter().map(|m| m.1).sum(),
                    foes.len(),
                    cx.ename(Some(top.0)),
                ),
            );
        }
    }
    let look = Look {
        cx,
        sx,
        mods: &mods,
        month: rows
            .iter()
            .filter_map(|r| Some((r.key.clone(), r.income.or(r.net)?)))
            .collect(),
        stock: rows
            .iter()
            .filter_map(|r| Some((r.key.clone(), r.stockpile?)))
            .collect(),
        closed: closed.clone(),
        guards,
        worm: cx.has_tech(cx.me, "tech_wormhole_stabilization"),
    };

    // ---- what there is
    let mut all = look.digs();
    all.extend(look.anomalies());
    all.extend(look.rifts());
    all.extend(look.projects());
    all.extend(look.actions());
    let special = look.specials(&all);
    all.extend(special);
    for i in 0..all.len() {
        let r = look.road(&all[i], &all);
        all[i].road = Some(r);
    }

    let team = Team::new(&look, &rules);
    let sums = Sums::new(&look, &rules, &team, &all);
    let mut crew = team.crew.clone();
    for (c, t) in crew.iter_mut().zip(&sums.takes) {
        c.take = t.clone();
    }
    let plan: Vec<Plan> = (0..2).map(|m| sums.plan(&look, &team, &all, m)).collect();
    let prizes = prizes(cx, &look, &sums, &all, &plan);
    let rift = rift_story(cx, &look, &all);
    let remember = remember(&team, &sums, &all, &plan[0], cx.year);
    let shorter = sums.shorter(cx, &team);
    let relics = cx.g.player.relics.len();
    Some(Science {
        t0: cx.year,
        finds: all,
        crew,
        plan,
        prizes,
        rift,
        remember,
        shorter,
        relics,
    })
}

// -------------------------------------------------------------------------- the people

struct Team {
    crew: Vec<Crew>,
    people: Vec<Person>,
    /// Where each starts, as an index into the galaxy.
    at: Vec<usize>,
    leaders: Vec<SLeader>,
    givers: Vec<(u64, sim::Giver)>,
    /// Names of the givers, and whether they rule.
    given: Vec<(String, bool)>,
}

impl Team {
    fn new(look: &Look, rules: &Rules) -> Team {
        let cx = look.cx;
        let sc = &cx.g.science;
        let all = crew::boost_of_mods(cx, look.mods);
        let mut who: Vec<&SLeader> = sc
            .leaders
            .iter()
            .filter(|l| l.class == "scientist" && !l.ruler)
            .collect();
        // those with a ship first, then the most experienced
        who.sort_by_key(|l| (l.fleet.is_none(), std::cmp::Reverse(l.level), l.id));
        let full: Vec<String> = who
            .iter()
            .map(|l| {
                l.name
                    .as_ref()
                    .map(|n| cx.game.loc.name(n))
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| "A scientist".into())
            })
            .collect();
        let first = |n: &str| n.split_whitespace().next().unwrap_or(n).to_string();
        let mut ships: Vec<usize> = sc
            .empty_ships
            .iter()
            .filter_map(|(_, s)| cx.idx(*s))
            .collect();
        let home = home(cx);
        let mut t = Team {
            crew: Vec::new(),
            people: Vec::new(),
            at: Vec::new(),
            leaders: Vec::new(),
            givers: Vec::new(),
            given: Vec::new(),
        };
        for (k, l) in who.iter().enumerate() {
            let n = full[k].clone();
            let s = first(&n);
            // two people with the same first name go by the whole one
            let s = if s.chars().count() > 1 && full.iter().filter(|x| first(x) == s).count() == 1 {
                s
            } else {
                n.clone()
            };
            let sysname = |i: usize| cx.name_of(i);
            let mut pin = format!("{s}’s ship");
            // a ship between two systems counts as where it is going
            let to = l.order.as_ref().and_then(|o| o.to).and_then(|x| cx.idx(x));
            let here = l.system.and_then(|x| cx.idx(x));
            let here = here.or_else(|| l.fleet.and(to.or(home)));
            let (at, ship) = match here {
                Some(i) if l.system.is_none() => (
                    i,
                    match (to, l.order.as_ref().and_then(|o| o.arrives.as_ref())) {
                        (Some(d), Some(a)) => (
                            format!("Flying to {}", sysname(d)),
                            format!("Gets there in {}", crate::month_text(a)),
                        ),
                        (Some(d), None) => {
                            (format!("Flying to {}", sysname(d)), "On the way now".into())
                        }
                        _ => ("Between two systems".into(), "On the way now".into()),
                    },
                ),
                Some(i) => {
                    let o = l.order.as_ref();
                    let to = o
                        .and_then(|o| o.to)
                        .and_then(|x| cx.idx(x))
                        .filter(|x| *x != i);
                    let ship = match (to, o) {
                        (Some(d), Some(o)) => (
                            format!("Flying to {}", sysname(d)),
                            match (&o.arrives, o.automated) {
                                (Some(a), true) => format!(
                                    "Gets there in {}. Switch the automation off, or the ship may leave again",
                                    crate::month_text(a)
                                ),
                                (Some(a), false) => format!("Gets there in {}", crate::month_text(a)),
                                (None, true) => {
                                    "Switch the automation off, or the ship may leave again".into()
                                }
                                (None, false) => format!("In {} now", sysname(i)),
                            },
                        ),
                        (None, Some(o)) if o.automated => (
                            format!("In {}", sysname(i)),
                            "Switch the automation off, or the ship may leave again".into(),
                        ),
                        _ => (format!("In {}", sysname(i)), "Ready to go".into()),
                    };
                    (i, ship)
                }
                None if !ships.is_empty() => {
                    let i = ships.remove(0);
                    pin = "The empty ship".into();
                    (
                        i,
                        (
                            format!("Board the empty ship in {}", sysname(i)),
                            "Nobody is on it".into(),
                        ),
                    )
                }
                None => {
                    pin = "Your capital".into();
                    let i = home.unwrap_or(0);
                    (
                        i,
                        (
                            "Needs a science ship".to_string(),
                            "Build one: none of yours is free".to_string(),
                        ),
                    )
                }
            };
            let own = crew::own(cx, l, look.mods, rules);
            let age = crew::age(cx, l);
            let mut no = Vec::new();
            if l.council {
                no.push((
                    "Can’t enter rifts".to_string(),
                    format!("Council members aren’t allowed in. {s} keeps the seat while digging"),
                ));
            }
            t.crew.push(Crew {
                id: l.id,
                n,
                s,
                l: l.level,
                xp: l.experience.round(),
                // nothing comes after the last level
                need: if l.level < rules.max_level {
                    rules.need(l.level)
                } else {
                    0.0
                },
                age: age.floor() as i64,
                old: own
                    .old_from
                    .is_finite()
                    .then(|| own.old_from.round() as i64),
                council: l.council,
                sys: Some(cx.graph.ids[at]),
                ship,
                pin,
                no,
                take: Vec::new(),
            });
            t.people.push(Person {
                me: k,
                level: l.level,
                bonus_level: l.bonus_level,
                xp: l.experience,
                monthly: rules.post + if l.council { rules.seat } else { 0.0 },
                boost: all.plus(own.boost),
                anomaly_speed: look.mods.get(stellaris_gamedata::science::ANOMALY_SPEED)
                    + own.anomaly,
                age,
                old_from: own.old_from,
                at: 0,
                picks: Vec::new(),
            });
            t.at.push(at);
            t.leaders.push((*l).clone());
        }
        let ids: Vec<u64> = t.leaders.iter().map(|l| l.id).collect();
        t.givers = crew::givers(cx, look.mods, rules, &sc.leaders, &|id| {
            ids.iter().position(|x| *x == id)
        });
        t.given = t
            .givers
            .iter()
            .map(|(id, _)| {
                let l = sc.leaders.iter().find(|l| l.id == *id);
                (
                    l.and_then(|l| l.name.as_ref())
                        .map(|n| cx.game.loc.name(n))
                        .unwrap_or_else(|| "A councilor".into()),
                    l.is_some_and(|l| l.ruler),
                )
            })
            .collect();
        t
    }
}

fn home(cx: &Ctx) -> Option<usize> {
    cx.g.countries
        .get(&cx.me)
        .and_then(|c| c.capital_planet)
        .and_then(|p| cx.g.planet_system.get(&p))
        .and_then(|s| cx.idx(*s))
        .or_else(|| cx.mine.iter().next().copied())
}

// -------------------------------------------------------------------------- the sums

/// A job of the plan: a find, or the next part of a story that isn't on the map yet.
#[derive(Clone)]
struct Task {
    find: Option<usize>,
    kind: String,
    name: String,
    img: Option<String>,
    pay: String,
}

struct Sums {
    world: World,
    tasks: Vec<Task>,
    /// Find → its job.
    job: BTreeMap<usize, usize>,
    order: Vec<Vec<usize>>,
    takes: Vec<Vec<crew::Take>>,
    /// People as they are, and with the picks.
    people: [Vec<Person>; 2],
    out: [Outcome; 2],
}

impl Sums {
    fn new(look: &Look, rules: &Rules, team: &Team, all: &[Find]) -> Sums {
        let cx = look.cx;
        let n = team.people.len();
        // ---- the work that is open today, the most worthwhile first
        let mut open: Vec<usize> = (0..all.len())
            .filter(|&i| {
                let f = &all[i];
                // a project the save gives no place for can't be planned a trip to
                f.st == "now" && f.ship && f.sys.is_some() && f.work.is_some() && f.w > 0
            })
            .collect();
        open.sort_by_key(|&i| (std::cmp::Reverse(all[i].w), all[i].j.unwrap_or(0), i));
        open.truncate(JOBS);
        let core = open.len().min(CORE);
        let mut tasks: Vec<Task> = Vec::new();
        let mut jobs: Vec<Job> = Vec::new();
        let mut spots: Vec<Option<usize>> = Vec::new();
        let mut job = BTreeMap::new();
        for &i in &open {
            let f = &all[i];
            job.insert(i, tasks.len());
            tasks.push(Task {
                find: Some(i),
                kind: f.key.clone(),
                name: f.n.clone(),
                img: f.img.clone(),
                pay: f.pays.first().map(|p| p.t.clone()).unwrap_or_default(),
            });
            spots.push(f.sys.and_then(|s| cx.idx(s)));
            jobs.push(Job {
                work: f.work.clone().unwrap_or(Work::Stay {
                    months: 1.0,
                    skill: 0,
                }),
                at: 0,
                // the prize of a story comes with its last part
                value: if f.next.is_some() && f.k == "dig" {
                    worth(2)
                } else {
                    worth(f.w)
                },
                until: f.until,
                timed: f.k == "proj",
                begun: f.left.and_then(|left| {
                    let i = (team.leaders.iter()).position(|l| l.fleet == f.busy)?;
                    Some((i, left))
                }),
                after: None,
                not: Vec::new(),
            });
        }
        // ---- the later parts of a story, wherever the game will put them
        for k in 0..open.len() {
            let mut from = k;
            let mut next = all[open[k]].next.clone();
            while let Some(key) = next {
                let Some(def) = cx.game.science.sites.get(&key) else {
                    break;
                };
                if tasks.iter().any(|t| t.kind == key)
                    || cx.g.science.sites.iter().any(|s| s.kind == key)
                {
                    break;
                }
                let fact = facts().digs.get(&key);
                tasks.push(Task {
                    find: None,
                    kind: key.clone(),
                    name: look.named(&key),
                    img: look.picture(def.picture.as_ref()),
                    pay: fact
                        .map(|f| look.pays(f))
                        .and_then(|p| p.into_iter().next())
                        .map(|p| p.t)
                        .unwrap_or_default(),
                });
                spots.push(None);
                jobs.push(Job {
                    work: Work::Dig {
                        stages: def.stages.clone(),
                        clues: 0.0,
                    },
                    at: 0,
                    value: match fact {
                        Some(f) if f.next.is_some() => worth(2),
                        Some(f) => worth(f.w),
                        None => worth(2),
                    },
                    until: None,
                    timed: false,
                    begun: None,
                    after: Some(from),
                    not: Vec::new(),
                });
                from = tasks.len() - 1;
                next = fact.and_then(|f| f.next.clone());
            }
        }

        // ---- places: where people are, where the work is, home
        let home = home(cx).unwrap_or(0);
        let mut places: Vec<Option<usize>> = team.at.iter().map(|&i| Some(i)).collect();
        places.push(Some(home));
        for (j, s) in jobs.iter_mut().zip(&spots) {
            j.at = places.len();
            places.push(*s);
        }
        let jumps: Vec<Vec<Option<f64>>> = places
            .iter()
            .map(|a| {
                let Some(a) = a else {
                    return vec![Some(SOMEWHERE); places.len()];
                };
                let (safe, _) = look.spread(&[*a], true, true);
                let (any, _) = look.spread(&[*a], true, false);
                places
                    .iter()
                    .map(|b| match b {
                        None => Some(SOMEWHERE),
                        Some(b) if safe[*b] != u32::MAX => Some(safe[*b] as f64),
                        Some(b) if any[*b] != u32::MAX => Some(any[*b] as f64),
                        Some(_) => None,
                    })
                    .collect()
            })
            .collect();
        // who can't get to a place at all; parts of a story nobody can place yet are no
        // bridge to it
        for (j, s) in jobs.iter_mut().zip(&spots) {
            if s.is_some() {
                j.not = (0..n).filter(|&i| jumps[i][j.at].is_none()).collect();
            }
        }
        let mut people = team.people.clone();
        for (i, p) in people.iter_mut().enumerate() {
            p.at = i;
        }
        let plain = crew::boost_of_mods(cx, look.mods);
        let mut world = World {
            rules: rules.clone(),
            people: people.clone(),
            givers: team.givers.iter().map(|x| x.1.clone()).collect(),
            jobs,
            jumps,
            months_per_jump: JUMP,
            home: n,
            plain,
            plain_anomaly: look.mods.get(stellaris_gamedata::science::ANOMALY_SPEED),
            plain_old: crew::lifespan(cx, look.mods, rules, 0.0, 0.0),
            seen: Default::default(),
        };
        // what somebody is at already
        let stay: Vec<Option<usize>> = team
            .leaders
            .iter()
            .map(|l| {
                let i = (all.iter()).position(|f| f.busy.is_some() && f.busy == l.fleet)?;
                job.get(&i).copied()
            })
            .collect();
        // the later parts of a story go with the best ones they follow
        let core = if tasks.len() <= CORE + 4 {
            tasks.len()
        } else {
            core
        };
        let order = world.best(EACH, core, &stay);
        let now = world.play(&order, TRIES, SEED);

        // ---- the traits worth taking, for the digs each of them would do
        let every: Vec<Work> = world
            .jobs
            .iter()
            .map(|j| j.work.clone())
            .filter(|w| matches!(w, Work::Dig { .. }))
            .take(4)
            .collect();
        let takes: Vec<Vec<crew::Take>> = (0..n)
            .map(|i| {
                let own: Vec<Work> = order[i]
                    .iter()
                    .map(|&j| world.jobs[j].work.clone())
                    .filter(|w| matches!(w, Work::Dig { .. }))
                    .take(4)
                    .collect();
                let digs = if own.is_empty() { &every } else { &own };
                crew::takes(cx, &team.leaders[i], &world, &people[i], digs, rules)
            })
            .collect();
        let mut picked = people.clone();
        for (p, t) in picked.iter_mut().zip(&takes) {
            p.picks = crew::picks(t);
        }
        world.people = picked.clone();
        let best = world.play(&order, TRIES, SEED);
        world.people = people.clone();
        Sums {
            world,
            tasks,
            job,
            order,
            takes,
            people: [people, picked],
            out: [now, best],
        }
    }

    fn world_year(&self, t0: f64, m: f64) -> i64 {
        (t0 + m / 12.0).floor() as i64
    }

    fn year(&self, cx: &Ctx, m: f64) -> i64 {
        (cx.year + m / 12.0).floor() as i64
    }

    /// When a step ends, as far as that can be known: a year, or that it takes people who
    /// aren't here yet.
    fn far(&self, cx: &Ctx, s: &sim::Step) -> String {
        if s.by >= self.people[0].len() {
            "decades from now, by somebody you hire later".into()
        } else {
            format!("around {}", self.year(cx, s.end.mid))
        }
    }

    /// Who has a job, and how many come before it.
    fn place(&self, j: usize) -> Option<(usize, usize)> {
        self.order
            .iter()
            .enumerate()
            .find_map(|(i, l)| l.iter().position(|x| *x == j).map(|k| (i, k)))
    }

    /// Months until `i` alone would have finished job `j`, going today, and whether they
    /// likely live to see it.
    fn direct(&self, i: usize, j: usize, mode: usize) -> (f64, bool) {
        // never sooner than the trip, however the story goes on without them
        let from = self.people[mode][i].at;
        let go = self.world.jumps[from][self.world.jobs[j].at].unwrap_or(0.0) * JUMP;
        let end = |s: &sim::Step| (s.end.mid.max(go), s.own >= 0.5);
        if self.order[i].first() == Some(&j) {
            return end(&self.out[mode].steps[&j]);
        }
        let mut w = self.world.clone();
        w.people = self.people[mode].clone();
        w.jobs[j].after = None;
        let mut plan = vec![Vec::new(); w.people.len()];
        plan[i].push(j);
        end(&w.play(&plan, TRIES / 2, SEED).steps[&j])
    }

    fn plan(&self, look: &Look, team: &Team, all: &[Find], mode: usize) -> Plan {
        let cx = look.cx;
        let out = &self.out[mode];
        let n = team.crew.len();
        let mut lanes: Vec<Lane> = (0..n)
            .map(|c| {
                let p = &team.people[c];
                let last = self.order[c]
                    .iter()
                    .filter_map(|j| out.steps.get(j))
                    .map(|s| s.end.mid)
                    .fold(0.0, f64::max);
                Lane {
                    c,
                    now: self.first(look, team, all, c),
                    s: Vec::new(),
                    ups: out.ups[c]
                        .iter()
                        .filter(|(_, m)| **m <= last)
                        .map(|(l, m)| (*l, round1(*m)))
                        .collect(),
                    old: self
                        .world
                        .likely_death(p.age, p.old_from)
                        .map(|d| (round1((p.old_from - p.age).max(0.0) * 12.0), round1(d))),
                }
            })
            .collect();
        let step = |j: usize, a: f64, b: f64, part: &str| Step {
            f: self.tasks[j].find.map(|i| all[i].id.clone()),
            n: self.tasks[j].name.clone(),
            img: self.tasks[j].img.clone(),
            a: round1(a),
            b: round1(b),
            part: part.into(),
            pay: self.tasks[j].pay.clone(),
        };
        let mut on: Vec<String> = Vec::new();
        for (i, list) in self.order.iter().enumerate() {
            for &j in list {
                let Some(s) = out.steps.get(&j) else { continue };
                // the parts of a story that nobody can place yet are told, not drawn
                if s.own >= 0.5 {
                    lanes[i].s.push(step(j, s.start.mid, s.end.mid, ""));
                } else {
                    let dies = out.dies[i].unwrap_or(s.end.mid).min(s.end.mid);
                    if s.start.mid < dies - 6.0 {
                        lanes[i].s.push(step(j, s.start.mid, dies, "starts it"));
                        if s.by < n {
                            lanes[s.by]
                                .s
                                .push(step(j, s.took.mid, s.end.mid, "finishes it"));
                        }
                    } else if s.by < n {
                        lanes[s.by].s.push(step(j, s.took.mid, s.end.mid, ""));
                    }
                }
            }
        }
        for l in &mut lanes {
            l.s.sort_by(|a, b| a.a.total_cmp(&b.a));
            let mut low = 0.0;
            for s in &mut l.s {
                s.a = s.a.max(low);
                s.b = s.b.max(s.a + 1.0);
                low = s.b;
            }
        }
        // the cards name the same person and year as the timeline
        let ends: BTreeMap<String, (usize, f64)> = lanes
            .iter()
            .flat_map(|l| l.s.iter().map(|s| (l.c, s)))
            .filter(|(_, s)| s.part != "starts it")
            .filter_map(|(c, s)| Some((s.f.clone()?, (c, s.b))))
            .collect();
        for (k, f) in all.iter().enumerate() {
            let Some(&j) = self.job.get(&k) else { continue };
            let story = look.story(&f.key);
            if f.k != "dig" || story.len() < 2 || self.place(j).is_none() {
                continue;
            }
            let at = story.iter().position(|x| *x == f.key).unwrap_or(0);
            let Some(end) = story.last().and_then(|l| {
                self.tasks
                    .iter()
                    .position(|t| t.kind == *l)
                    .and_then(|t| out.steps.get(&t))
            }) else {
                continue;
            };
            let prize = f.road.as_ref().map(|r| r.n.clone()).unwrap_or_default();
            let when = self.far(cx, end);
            on.push(if at + 1 == story.len() {
                format!(
                    "{} is the last part of its story. Its prize, {prize}, comes {when}.",
                    f.n
                )
            } else {
                format!(
                    "{} is part {} of {}. The prize, {prize}, comes with the last part, {when}.",
                    f.n,
                    at + 1,
                    story.len()
                )
            });
        }

        let mut who = BTreeMap::new();
        for (k, f) in all.iter().enumerate() {
            if f.st == "now" {
                who.insert(f.id.clone(), self.who(look, team, all, k, mode, &ends));
            } else if let Some(w) = self.later(team, f, mode) {
                who.insert(f.id.clone(), w);
            }
        }
        Plan { lanes, who, on }
    }

    /// The next thing to do for one scientist: board a ship, turn back, or just go on.
    fn first(&self, look: &Look, team: &Team, all: &[Find], c: usize) -> (String, String) {
        let (k, l) = (&team.crew[c], &team.leaders[c]);
        let f = self.order[c]
            .first()
            .and_then(|&j| self.tasks[j].find)
            .map(|i| &all[i]);
        let Some((f, to)) = f.and_then(|f| Some((f, look.cx.idx(f.sys?)?))) else {
            return k.ship.clone();
        };
        let (at, for_it) = (look.cx.name_of(to), inside(&f.n));
        if l.fleet.is_none() {
            return (k.ship.0.clone(), format!("Then fly to {at} for {for_it}"));
        }
        if f.busy == l.fleet {
            return ("Stay on it".into(), format!("Already at {for_it}"));
        }
        let auto = l.order.as_ref().is_some_and(|o| o.automated);
        let hint = if auto {
            ". Switch the automation off, or the ship may leave again"
        } else {
            ""
        };
        // at a dig they can never finish: worth saying first
        if let Some(x) = all.iter().find(|x| x.busy.is_some() && x.busy == l.fleet) {
            let p = &self.people[0][c];
            let is = |f: &dyn Fn(&World, &Person, &Work) -> bool| {
                x.work.as_ref().is_none_or(|w| f(&self.world, p, w))
            };
            return (
                format!("Leave {}, go to {at}", inside(&x.n)),
                match x.k {
                    "dig" if !is(&|w, p, x| w.moves(p, x)) => {
                        format!("Their level is too low for that dig. Start {for_it} instead{hint}")
                    }
                    "dig" if !is(&|w, p, x| w.able(p, x)) => format!(
                        "Their level is too low for its later stages. Start {for_it} instead{hint}"
                    ),
                    "dig" => format!("{} is better first: finished stages stay{hint}", f.n),
                    "anom" => format!("{} is better first. The study starts over{hint}", f.n),
                    _ => format!("{} is better first{hint}", f.n),
                },
            );
        }
        let to_now = l.order.as_ref().and_then(|o| o.to);
        if l.system == f.sys {
            (
                "Stay where you are".into(),
                format!("{} is here{hint}", f.n),
            )
        } else if to_now == f.sys {
            (format!("Fly on to {at}"), format!("For {for_it}{hint}"))
        } else if to_now.is_some() && to_now != l.system {
            (format!("Turn back to {at}"), format!("For {for_it}{hint}"))
        } else {
            (format!("Go to {at}"), format!("For {for_it}{hint}"))
        }
    }

    /// Who could do a find that is open now, and when it would be done.
    fn who(
        &self,
        look: &Look,
        team: &Team,
        all: &[Find],
        k: usize,
        mode: usize,
        ends: &BTreeMap<String, (usize, f64)>,
    ) -> Who {
        let cx = look.cx;
        let f = &all[k];
        let out = &self.out[mode];
        let mut w = Who::default();
        if !f.ship {
            w.lead = match (f.k, f.lab, &f.cost) {
                _ if f.on && f.by.is_some() => "Under way".into(),
                _ if f.by.is_some() => format!("Needs {}", f.by.map_or("", |b| b.0)),
                ("proj", Some(_), _) if f.on => "Your labs are on it now".into(),
                ("proj", Some(m), _) => format!("Your labs · {}", per(m)),
                ("act", _, Some((_, c))) => format!("{} threads, at once", commas(*c)),
                _ => "No ship needed".into(),
            };
            return w;
        }
        let Some(to) = f.sys.and_then(|s| cx.idx(s)) else {
            w.lead = "Needs a science ship".into();
            return w;
        };
        let name = |c: usize| team.crew[c].s.clone();
        let j = self.job.get(&k).copied();
        let place = j.and_then(|j| self.place(j));
        let before = place
            .filter(|(_, at)| *at > 0)
            .map(|(i, at)| self.order[i][at - 1]);
        // who finishes it: somebody else, when the one it goes to first won't live that long
        let doer = ends.get(&f.id).map(|x| x.0).or(place.map(|x| x.0));
        let done = ends.get(&f.id).map(|x| x.1).or_else(|| {
            j.filter(|_| place.is_some())
                .and_then(|j| out.steps.get(&j))
                .map(|s| s.end.mid)
        });
        for c in 0..team.crew.len() {
            let (d, prev) = look.spread(&[team.at[c]], true, true);
            let (d, prev) = if d[to] == u32::MAX {
                look.spread(&[team.at[c]], true, false)
            } else {
                (d, prev)
            };
            if d[to] == u32::MAX {
                w.cant.push((
                    name(c),
                    "No open way leads there from where the ship is.".into(),
                ));
                continue;
            }
            if f.k == "rift" && team.crew[c].council {
                w.cant
                    .push((name(c), "Council members aren’t allowed into rifts.".into()));
                continue;
            }
            let p = &self.people[mode][c];
            if let Some(x) = &f.work {
                if !self.world.able(p, x) {
                    let mut s = self.too_low(cx, team, c, x, mode);
                    if let (true, Some(m)) = (doer == Some(c), done) {
                        s += &format!(" The plan waits for that: done {}.", self.year(cx, m));
                    }
                    w.cant.push((name(c), s));
                    continue;
                }
            }
            let go = d[to] as f64 * JUMP;
            let first = place.is_some_and(|x| x.0 == c);
            let mine = first || doer == Some(c);
            let all_in = match (j, &f.work) {
                (Some(j), Some(_)) => {
                    let (m, lives) = self.direct(c, j, mode);
                    if !lives && !mine {
                        w.cant.push((
                            name(c),
                            "They would likely die of old age before it is done.".into(),
                        ));
                        continue;
                    }
                    Some(m)
                }
                (None, Some(x)) => self.world.alone(p, x, 200, SEED).map(|m| m + go),
                _ => None,
            };
            if let ("proj", false, Some(u), Some(m)) = (f.k, mine, f.until, all_in) {
                if m > u {
                    w.cant
                        .push((name(c), "It would be gone before the work is done.".into()));
                    continue;
                }
            }
            w.rows.push(WhoRow {
                c,
                j: d[to],
                path: crate::graph::Graph::path(&prev, to)
                    .into_iter()
                    .map(|i| cx.graph.ids[i])
                    .collect(),
                go: round1(go),
                all: all_in.map(round1),
                chip: if !mine {
                    String::new()
                } else if doer.is_some_and(|d| d != c) {
                    "Starts it".into()
                } else if !first {
                    "Finishes it".into()
                } else if f.busy.is_some() {
                    "On it now".into()
                } else {
                    match before {
                        Some(b) => format!("After {}", inside(&self.tasks[b].name)),
                        None => "Send now".into(),
                    }
                },
            });
        }
        w.rows.sort_by(|a, b| {
            a.chip
                .is_empty()
                .cmp(&b.chip.is_empty())
                .then(a.all.unwrap_or(a.go).total_cmp(&b.all.unwrap_or(b.go)))
        });
        w.done = done.map(|m| self.year(cx, m));

        // ---- in a sentence: where it stands in the plan, and why not the faster one
        let mut why: Vec<String> = Vec::new();
        // a dig's table says this too
        let table = matches!((j, &f.work), (Some(_), Some(Work::Dig { .. })));
        if let (Some(b), Some(y), false) = (before, w.done, table) {
            why.push(format!(
                "In the plan this comes after {}, and is done around {y}.",
                inside(&self.tasks[b].name)
            ));
        }
        let quick = w
            .rows
            .iter()
            .filter(|r| r.all.is_some())
            .min_by(|a, b| a.all.unwrap().total_cmp(&b.all.unwrap()));
        if let (Some((i, _)), Some(q)) = (place, quick) {
            if q.c != i && !self.order[q.c].is_empty() {
                let list: Vec<String> = self.order[q.c]
                    .iter()
                    .take(2)
                    .map(|&x| inside(&self.tasks[x].name))
                    .collect();
                why.push(format!(
                    "{} would be faster, but has {} to do.",
                    name(q.c),
                    list.join(" and ")
                ));
            }
        }
        if f.k != "rift" && f.work.is_some() && place.is_none() && !w.rows.is_empty() {
            why.push(if f.w == 0 {
                "It isn’t in the plan: better left alone.".into()
            } else if f.until.is_some() {
                "It isn’t in the plan: nobody can be there in time.".into()
            } else {
                "It isn’t in the plan: everybody has work for years.".into()
            });
        }
        if let Some((i, 0)) = place {
            let l = &team.leaders[i];
            let elsewhere = l
                .order
                .as_ref()
                .and_then(|o| o.to)
                .filter(|t| Some(*t) != f.sys && Some(*t) != l.system)
                .and_then(|t| cx.idx(t));
            if let Some(t) = elsewhere {
                why.push(format!(
                    "{} is flying to {} now. Send the new order instead.",
                    name(i),
                    cx.name_of(t)
                ));
            }
        }
        w.why = why.join(" ");
        let at_it = f
            .busy
            .and_then(|b| team.leaders.iter().position(|l| l.fleet == Some(b)));
        let stuck = at_it.is_some_and(|c| {
            (f.work.as_ref()).is_some_and(|x| !self.world.moves(&self.people[mode][c], x))
        });
        w.lead = if let (Some(l), None) =
            (f.work.as_ref().and_then(|x| self.short_of(x, mode)), place)
        {
            match at_it.filter(|_| stuck) {
                Some(c) => format!("{} is stuck on it: needs level {l}", name(c)),
                None => format!("Needs a level {l} scientist"),
            }
        } else if let Some(c) = at_it {
            let is = format!(
                "{} is {}",
                name(c),
                if stuck { "stuck on it" } else { "on it now" }
            );
            match (place, doer, w.done) {
                (Some((i, _)), Some(d), Some(y)) if d != i => {
                    format!("{is}. {} finishes it, done {y}", name(d))
                }
                (Some((i, 0)), _, Some(y)) if c == i => format!("{is}, done {y}"),
                (Some((i, _)), _, Some(y)) if c == i => format!("{is}. Better later, done {y}"),
                (Some((i, _)), _, Some(y)) => format!("{is}. Better for {}, done {y}", name(i)),
                _ => is,
            }
        } else if f.busy.is_some() {
            "Under way".into()
        } else if let (Some(d), Some((i, _)), Some(y)) = (doer, place, w.done) {
            match before {
                _ if d != i => format!("{} · done {y}", name(d)),
                Some(b) => format!(
                    "{} · after {}, done {y}",
                    name(i),
                    inside(&self.tasks[b].name)
                ),
                None => format!("{} · first, done {y}", name(i)),
            }
        } else if let Some(r) = w.rows.first() {
            match r.all {
                Some(m) => format!("{} · {}", name(r.c), per(m)),
                None => format!("{} could go", name(r.c)),
            }
        } else {
            "Nobody can go yet".into()
        };
        if let (Some(j), Some(Work::Dig { .. })) = (j, &f.work) {
            let c = place.map(|x| x.0).or_else(|| w.rows.first().map(|r| r.c));
            if let Some(c) = c.filter(|c| w.rows.iter().any(|r| r.c == *c)) {
                w.fast = self.fast(cx, team, c, j, before, mode, done);
            }
        }
        w
    }

    /// The lowest level that would do when nobody can do a dig yet.
    fn short_of(&self, work: &Work, mode: usize) -> Option<i64> {
        let all = &self.people[mode];
        if all.is_empty() || all.iter().any(|p| self.world.able(p, work)) {
            return None;
        }
        all.iter().filter_map(|p| self.world.need(p, work)).min()
    }

    /// Why somebody's level is too low, and when that changes.
    fn too_low(&self, cx: &Ctx, team: &Team, c: usize, work: &Work, mode: usize) -> String {
        let p = &self.people[mode][c];
        let what = if matches!(work, Work::Dig { .. }) {
            "dig"
        } else {
            "project"
        };
        let Some(need) = self.world.need(p, work) else {
            return format!("This {what} is too hard at any level, with the help there is today.");
        };
        let mut s = if self.world.moves(p, work) {
            format!(
                "{} can start it at level {}, but the later stages need level {need} from the start.",
                team.crew[c].s, p.level
            )
        } else {
            format!(
                "This {what} needs level {need}, and {} is level {}.",
                team.crew[c].s, p.level
            )
        };
        if let Some(m) = self.out[mode].ups[c].get(&need) {
            s += &format!(" That comes around {}.", self.year(cx, *m));
        }
        // the ruler's help is part of that, and goes with them
        for (k, (_, g)) in team.givers.iter().enumerate() {
            if g.boost.clues >= 1.0 && what == "dig" {
                if let Some(d) = self.world.likely_death(g.age, g.old_from) {
                    s += &format!(
                        " When {} dies, likely around {}, it needs level {}.",
                        team.given[k].0,
                        self.year(cx, d),
                        need + g.boost.clues.round() as i64
                    );
                    break;
                }
            }
        }
        s
    }

    /// For one dig: going today, waiting for the plan, taking the right traits, or training
    /// first. All of them with the same arithmetic, so they can be compared.
    #[allow(clippy::too_many_arguments)]
    fn fast(
        &self,
        cx: &Ctx,
        team: &Team,
        c: usize,
        j: usize,
        before: Option<usize>,
        mode: usize,
        done: Option<f64>,
    ) -> Vec<Fast> {
        let name = &team.crew[c].s;
        let mut out = Vec::new();
        let row = |k: &'static str, n: String, s: String, v: f64, end: f64| Fast {
            k,
            n,
            s,
            v: round1(v),
            y: self.year(cx, end),
        };
        let (today, lives) = self.direct(c, j, mode);
        let picks = !self.takes[c].is_empty();
        out.push(row(
            "base",
            format!("If {name} goes today"),
            match (mode, picks) {
                _ if !lives => format!("{name} may be gone by then, and somebody else finishes it"),
                (_, false) => "The trip and the digging".into(),
                (1, _) => "With the best traits taken on the way".into(),
                _ => "Without any new traits".into(),
            },
            today,
            today,
        ));
        if let (Some(b), Some(s)) = (before, self.out[mode].steps.get(&j)) {
            let from = self.out[mode].steps.get(&b).map_or(0.0, |x| x.end.mid);
            let v = s.end.mid - from;
            let n = inside(&self.tasks[b].name);
            // a shorter trip is part of what is saved
            let trip = |from: usize| self.world.jumps[from][self.world.jobs[j].at].unwrap_or(0.0);
            let near = trip(self.world.jobs[b].at) + 0.5 < trip(self.people[mode][c].at);
            out.push(row(
                "base",
                format!("After {n}, as in the plan"),
                if s.own < 0.5 {
                    format!("{name} may be gone by then, and somebody else finishes it")
                } else if v < today - 1.0 && near {
                    format!(
                        "{name} is closer by then and knows more, so it takes {} less",
                        per(today - v)
                    )
                } else if v < today - 1.0 {
                    format!(
                        "{name} knows more by then, so it takes {} less",
                        per(today - v)
                    )
                } else if self.world.jobs[b].until.is_some() {
                    format!("{} can’t wait", self.tasks[b].name)
                } else {
                    "This order pays the most overall".into()
                },
                v,
                done.unwrap_or(s.end.mid),
            ));
        }
        if mode == 0 && picks {
            let (best, _) = self.direct(c, j, 1);
            if best < today * 0.97 {
                let t: Vec<String> = self.takes[c].iter().map(|t| t.n.clone()).collect();
                let t = match t.as_slice() {
                    [a, b, c] => format!("{a}, {b} and {c}"),
                    x => x.join(" and "),
                };
                out.push(row(
                    "y",
                    "With the best traits".into(),
                    format!(
                        "{t}, if the game offers {}",
                        if self.takes[c].len() == 1 {
                            "it"
                        } else {
                            "them"
                        }
                    ),
                    best,
                    best,
                ));
            }
        }
        let p = &self.people[mode][c];
        let go = self.world.jumps[p.at][self.world.jobs[j].at].unwrap_or(0.0) * JUMP;
        if let Some((train, whole)) = self.world.trained(p, &self.world.jobs[j].work, 200, SEED) {
            let v = whole + go;
            let better = v < today - 1.0;
            out.push(row(
                if better { "y" } else { "n" },
                format!("Train to level {} first", p.level + 1),
                if better {
                    format!(
                        "{} of surveying, and still sooner than going today",
                        per(train)
                    )
                } else {
                    format!("{} of surveying first. Later than going today", per(train))
                },
                v,
                v,
            ));
        }
        out
    }

    /// For something not open yet: how long the work itself would take.
    fn later(&self, team: &Team, f: &Find, mode: usize) -> Option<Who> {
        if f.st != "unlock" || f.k == "rift" {
            return None;
        }
        let work = f.work.as_ref()?;
        let mut v: Vec<(i64, f64)> = Vec::new();
        for (c, p) in self.people[mode].iter().enumerate() {
            if v.iter().any(|x| x.0 == p.level) || !self.world.able(p, work) {
                continue;
            }
            if let Some(m) = self.world.alone(p, work, 200, SEED) {
                v.push((team.crew[c].l, m));
            }
        }
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        let lead = f.miss.iter().find(|m| !m.ok).map(|m| m.t.clone())?;
        let mut why = v
            .iter()
            .take(2)
            .map(|(l, m)| format!("{} at level {l}", per(*m)))
            .collect::<Vec<_>>();
        // the same time at both levels is said once
        if v.len() > 1 && per(v[0].1) == per(v[1].1) {
            why = vec![per(v[0].1)];
        }
        let least = (self.people[mode].iter())
            .filter_map(|p| self.world.need(p, work))
            .min();
        let short = (self.people[mode].iter()).any(|p| !self.world.able(p, work));
        let level = match least {
            Some(l) if short => format!("It needs a level {l} scientist. "),
            _ => String::new(),
        };
        Some(Who {
            lead,
            why: if why.is_empty() {
                level.trim().to_string()
            } else {
                format!(
                    "{level}The work takes about {}. The trip comes on top.",
                    why.join(", or ")
                )
            },
            ..Default::default()
        })
    }

    /// Things that make every dig shorter: who already does, and what could be added.
    fn shorter(&self, cx: &Ctx, team: &Team) -> Vec<Shorter> {
        let mut out = Vec::new();
        for (k, (_, g)) in team.givers.iter().enumerate() {
            if g.boost.clues <= 0.0 && g.boost.speed <= 0.0 {
                continue;
            }
            let (n, rules) = &team.given[k];
            out.push(Shorter {
                n: format!(
                    "{n}, {}",
                    if *rules {
                        "your ruler"
                    } else {
                        "on your council"
                    }
                ),
                cut: None,
                s: match self.world.likely_death(g.age, g.old_from) {
                    Some(d) => format!(
                        "Until they die, likely around {}. The years count that in",
                        self.year(cx, d)
                    ),
                    None => "For as long as they sit there".into(),
                },
            });
        }
        // measured on a dig somebody here would really do
        let Some((p, work)) = self.order.iter().enumerate().find_map(|(i, l)| {
            l.iter()
                .map(|&j| &self.world.jobs[j].work)
                .find(|w| matches!(w, Work::Dig { .. }) && self.world.able(&self.people[0][i], w))
                .map(|w| (&self.people[0][i], w))
        }) else {
            return out;
        };
        let Some(base) = self.world.alone(p, work, 300, SEED) else {
            return out;
        };
        let m = &cx.game.modifiers;
        let mut more: Vec<(i64, Shorter)> = Vec::new();
        let have =
            |k: &str| cx.has_tech(cx.me, k) || cx.snap.traditions.picks.iter().any(|t| t == k);
        for (list, tradition) in [(&m.traditions, true), (&m.techs, false)] {
            for (k, f) in list.iter().filter(|(k, _)| !have(k)) {
                let b: Boost = crew::boost_of(f);
                if b.clues <= 0.0 && b.speed <= 0.0 {
                    continue;
                }
                let mut q = p.clone();
                q.boost = q.boost.plus(b);
                let Some(t) = self.world.alone(&q, work, 300, SEED) else {
                    continue;
                };
                let cut = (100.0 * (base - t) / base).round() as i64;
                if cut < 3 {
                    continue;
                }
                more.push((
                    cut,
                    Shorter {
                        n: cx.game.loc.display(k),
                        cut: Some(cut),
                        s: if tradition {
                            "A tradition you haven’t taken".into()
                        } else if k == "tech_archeology_lab_ancrel" {
                            "A technology only the Curators sell".into()
                        } else {
                            "A technology you don’t have yet".into()
                        },
                    },
                ));
            }
        }
        more.sort_by_key(|x| std::cmp::Reverse(x.0));
        out.extend(more.into_iter().take(3).map(|x| x.1));
        out
    }
}

/// What a find of each rank counts for in the plan.
fn worth(w: u8) -> f64 {
    [0.0, 1.0, 3.0, 7.0, 16.0][w.min(4) as usize]
}

// -------------------------------------------------------------------------- the prizes

fn prizes(cx: &Ctx, look: &Look, sums: &Sums, all: &[Find], plan: &[Plan]) -> Vec<PrizeRow> {
    let mut out: Vec<(i64, PrizeRow)> = Vec::new();
    let mut rift = false;
    for (k, f) in all.iter().enumerate() {
        let great = f.w == 4 || (f.k == "rift" && f.st != "no") || f.id.starts_with("m:");
        if !great || f.trap.as_ref().is_some_and(|t| t.skip) {
            continue;
        }
        if f.k == "rift" && !f.id.starts_with("m:") {
            if rift {
                continue;
            }
            rift = true;
        }
        let road = f.road.as_ref();
        let left = road.map_or(0, |r| r.s.iter().filter(|s| s.st == 0 || s.st == 1).count());
        // a story is finished with its last part
        let last = if f.k == "dig" {
            look.story(&f.key).last().cloned()
        } else {
            None
        };
        let own = last.as_ref().is_none_or(|l| *l == f.key);
        let end = last
            .and_then(|l| sums.tasks.iter().position(|t| t.kind == l))
            .or_else(|| sums.job.get(&k).copied());
        let ends = |mode: usize| end.and_then(|j| sums.out[mode].steps.get(&j));
        let mut both = None;
        let (rank, when) = match (f.st, f.id.as_str()) {
            ("no", _) => (9_000, f.why.clone().unwrap_or_default()),
            (_, "m:zarqlan") => (
                5_000,
                f.miss
                    .iter()
                    .find(|m| m.t.starts_with("Wait for 2") || m.t.starts_with("Wait for the"))
                    .map(|m| match m.t.strip_prefix("Wait for 2") {
                        Some(y) => format!("From 2{y}, about 1 chance in 20 a year"),
                        None => "About 1 chance in 20 a year".into(),
                    })
                    .unwrap_or_default(),
            ),
            (_, "m:throne") => (4_900, "One empire gets the chance".into()),
            (_, "m:herald") => (5_100, "A long shot when you survey".into()),
            ("now", _) if ends(0).is_some() => {
                let say = |mode: usize| match ends(mode) {
                    Some(s) if s.by >= sums.people[0].len() => {
                        "Decades away, a job for several scientists".to_string()
                    }
                    Some(s) => format!(
                        "Around {}",
                        (plan[mode].who.get(&f.id).and_then(|w| w.done))
                            .filter(|_| own)
                            .unwrap_or_else(|| sums.year(cx, s.end.mid))
                    ),
                    None => String::new(),
                };
                both = Some([say(0), say(1)]);
                (
                    ends(0).map_or(0, |s| sums.year(cx, s.end.mid)),
                    String::new(),
                )
            }
            ("now", _) if f.k == "rift" => (3_000, "A rift you can enter now".into()),
            ("now", _) => match f.work.as_ref().and_then(|w| sums.short_of(w, 0)) {
                Some(l) => (4_100, format!("Needs a level {l} scientist")),
                None if f.k == "proj" || f.k == "act" => (2_200, "Start today".into()),
                None => (4_200, "Open now".into()),
            },
            (_, _) if f.k == "rift" => (4_000, "Needs the technology to go in".into()),
            _ => (
                4_500 + left as i64,
                format!("{left} {} to go", if left == 1 { "step" } else { "steps" }),
            ),
        };
        let (n, g) = if f.k == "rift" && !f.id.starts_with("m:") {
            (
                "A rift relic".to_string(),
                f.pays.first().map(|p| p.s.clone()).unwrap_or_default(),
            )
        } else {
            let r = road.filter(|r| r.ri.is_some());
            (
                r.map(|r| r.n.clone()).unwrap_or_else(|| f.n.clone()),
                r.map(|r| r.g.clone())
                    .or_else(|| f.pays.first().map(|p| p.t.clone()))
                    .unwrap_or_default(),
            )
        };
        out.push((
            rank,
            PrizeRow {
                f: f.id.clone(),
                n,
                g,
                when: both.unwrap_or_else(|| [when.clone(), when]),
            },
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.f.cmp(&b.1.f)));
    // what is gone is only worth a few lines
    let gone = out.iter().position(|x| x.0 >= 9_000).unwrap_or(out.len());
    out.truncate(gone + 4);
    out.into_iter().map(|x| x.1).collect()
}

// -------------------------------------------------------------------------- the rifts

fn rift_story(cx: &Ctx, look: &Look, all: &[Find]) -> Option<RiftStory> {
    let sc = &cx.g.science;
    let known = look.has_rift_tech();
    let open: Vec<&Find> = all
        .iter()
        .filter(|f| f.k == "rift" && f.st != "no" && !f.id.starts_with("m:"))
        .collect();
    let done = sc.rifts_done.get(&cx.me).copied().unwrap_or(0);
    if open.is_empty() && sc.studies.is_empty() && !known && done == 0 {
        return None;
    }
    let acts: Vec<&Find> = all.iter().filter(|f| f.k == "act").collect();
    let mut rungs: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    for f in &acts {
        if let Some(r) = f.rifts {
            rungs.entry(r).or_default().push(f.id.clone());
        }
    }
    let study = sc.studies.first().map(|s| {
        let left = (100.0 - s.progress).max(0.0);
        let rate = if s.per_month > 0.0 { s.per_month } else { 0.5 };
        // the standard approach moves half a point a month, the other two 1.2
        let slow = s.approach.as_deref() == Some("situation_a_rift_in_space_standard");
        Study {
            pct: s.progress.round(),
            left: round1(left / rate),
            fast: slow.then(|| {
                (
                    cx.game.loc.display("situation_a_rift_in_space_send_probes"),
                    round1(left / 1.2),
                    if s.progress >= 50.0 {
                        "Meanwhile you make half the alloys, 10% more physics and 25% more unity".to_string()
                    } else {
                        "Meanwhile you make a quarter fewer alloys, 10% more physics and 25% more unity".to_string()
                    },
                )
            }),
            gives: 25.0,
        }
    });
    let key = "tech_rift_sphere";
    let mult = cx
        .report
        .research
        .as_ref()
        .and_then(|r| r.cost_mult)
        .unwrap_or(1.0);
    let lab = (!known)
        .then(|| cx.game.techs.get(key).and_then(|t| t.cost))
        .flatten()
        .zip(look.month.get("physics_research").filter(|m| **m > 0.0))
        .map(|(c, m)| c * mult * if study.is_some() { 0.75 } else { 1.0 } / m);
    let rivals =
        cx.g.countries
            .values()
            .filter(|c| {
                c.id != cx.me
                    && c.kind == "default"
                    && cx.fog.is_none_or(|f| f.met(c.id))
                    && c.techs.iter().any(|t| t == key)
            })
            .count();
    let free = open
        .iter()
        .filter(|f| {
            f.sys
                .and_then(|s| cx.idx(s))
                .is_some_and(|i| cx.graph.owner[i].is_none())
        })
        .count();
    let mut note = vec!["Each can be explored once.".to_string()];
    if let Some(t) = open.iter().find_map(|f| f.trap.as_ref()) {
        note.push(t.w.clone());
    }
    note.push("Council members aren’t allowed in.".into());
    if free > 0 && rivals > 0 {
        note.push(format!(
            "Unclaimed ones go to whoever is first, and {rivals} other {} already enter.",
            if rivals == 1 {
                "empire can"
            } else {
                "empires can"
            }
        ));
    }
    Some(RiftStory {
        tech: cx.game.loc.display(key),
        known,
        study,
        lab: lab.map(round1),
        doors: open.iter().take(4).map(|f| f.id.clone()).collect(),
        more: open.len().saturating_sub(4),
        note: note.join(" "),
        done,
        rungs: rungs.into_iter().collect(),
        split: acts
            .iter()
            .find(|f| f.key == "action_astral_splitting")
            .map(|f| f.id.clone()),
        throne: all
            .iter()
            .find(|f| f.id == "m:throne" && f.st != "no")
            .map(|f| f.id.clone()),
    })
}

// -------------------------------------------------------------------------- to remember

fn remember(
    team: &Team,
    sums: &Sums,
    all: &[Find],
    plan: &Plan,
    all_t0: f64,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let planned = |f: &Find| {
        all.iter()
            .position(|x| x.id == f.id)
            .and_then(|k| sums.job.get(&k))
            .and_then(|j| sums.place(*j))
    };
    for f in all.iter().filter(|f| f.st == "now") {
        if let (Some(s), Some((_, 0))) = (&f.soon, planned(f)) {
            out.push((format!("{} can’t wait.", f.n), s.clone()));
        }
    }
    let rifts = (all.iter())
        .any(|f| f.k == "rift" && f.st != "no" && !f.id.starts_with("m:") && f.busy.is_none());
    let free = team
        .crew
        .iter()
        .enumerate()
        .any(|(i, c)| !c.council && sums.order[i].is_empty());
    let open = all
        .iter()
        .any(|f| f.k == "rift" && f.st == "now" && f.busy.is_none());
    let could: Vec<&str> = (team.crew.iter())
        .filter(|c| !c.council)
        .map(|c| c.s.as_str())
        .collect();
    if open {
        out.push((
            "A rift is open.".into(),
            format!(
                "The plan leaves rifts out, because nobody can say how long one takes.{}",
                match could.as_slice() {
                    [] => " Hire somebody for it: council members aren’t allowed in.".to_string(),
                    [a] => format!(" {a} could go."),
                    [a, b, ..] => format!(" {a} or {b} could go."),
                }
            ),
        ));
    } else if rifts && !free && !team.crew.is_empty() {
        out.push((
            "Hire another scientist before the rifts open.".into(),
            "Everybody you have is busy, or not allowed in.".into(),
        ));
    }
    // somebody left alone with years of work
    let last = |c: usize| plan.lanes[c].s.last().map_or(0.0, |s| s.b);
    let dies = |c: usize| plan.lanes[c].old.map_or(f64::INFINITY, |o| o.1);
    if team.crew.len() > 1 {
        let mut by: Vec<usize> = (0..team.crew.len()).collect();
        by.sort_by(|a, b| dies(*a).total_cmp(&dies(*b)));
        let (one, rest) = (by[by.len() - 1], by[by.len() - 2]);
        if last(one) > dies(rest) + 60.0 {
            out.push((
                format!(
                    "Hire somebody before {}.",
                    sums.world_year(all_t0, dies(rest))
                ),
                format!("After that {} likely digs alone.", team.crew[one].s),
            ));
        }
    }
    let rows: Vec<&Fast> = plan
        .who
        .values()
        .flat_map(|w| &w.fast)
        .filter(|f| f.n.starts_with("Train to"))
        .collect();
    if !rows.is_empty() && rows.iter().all(|f| f.k == "n") {
        out.push((
            "Don’t train only to dig faster.".into(),
            "It costs more time than it saves.".into(),
        ));
    }
    if !team.crew.is_empty() {
        out.push((
            "Anomalies close by and easy digs teach the most.".into(),
            "A roll that finds nothing teaches little.".into(),
        ));
    }
    out
}
