//! Every dig, anomaly, rift, project and astral action: whether the empire can do it now,
//! what it still needs, what it pays, and why not when it can't.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_techtree::mods::EmpireMods;

use super::facts::{about, between, chance, commas, facts, first_up, per, Fact, Prize, Years};
use super::sim::Work;
use crate::systems::SystemInfo;
use crate::Ctx;

/// One line of what a find pays: picture, title, more about it, whether it's the main prize.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Pay {
    /// A resource key, or relic, tech, buff, other.
    pub i: String,
    pub t: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub s: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub big: bool,
    /// One of several outcomes: the game rolls, or an answer decides.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub o: bool,
}

/// One thing a find needs, and whether that's done.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Need {
    pub t: String,
    pub s: String,
    pub ok: bool,
    /// way, claim, survey, guard, rift, tech, threads, wait: picks the picture on the road.
    pub k: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trap {
    pub t: String,
    pub w: String,
    /// Better left alone altogether.
    pub skip: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoadStep {
    pub n: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub s: String,
    /// 2 done, 1 next, 0 later, -1 out of reach
    pub st: i8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub img: Option<String>,
    /// The find this step is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub me: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Road {
    pub n: String,
    /// The relic at the end, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ri: Option<String>,
    pub i: String,
    pub g: String,
    pub s: Vec<RoadStep>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Find {
    pub id: String,
    /// dig, anom, rift, proj, act, relic
    pub k: &'static str,
    pub n: String,
    /// now, unlock, no
    pub st: &'static str,
    /// 4 must have, 3 great, 2 good, 1 small, 0 trap
    pub w: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sys: Option<u64>,
    /// Jumps from the empire's border.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub j: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub img: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ri: Option<String>,
    pub line: String,
    pub pays: Vec<Pay>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pick: Vec<(String, String, bool)>,
    /// Why it can't be done, for `no`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// found, missed, or empty: how the list groups what can't be done.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub grp: &'static str,
    /// The first thing it needs: way, claim, survey, guard, rift, wait.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub need: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub miss: Vec<Need>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trap: Option<Trap>,
    /// What it costs, for projects and actions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<(String, f64)>,
    /// Months of the empire's research a project takes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lab: Option<f64>,
    /// What is worth saying about the price or the timing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub road: Option<Road>,
    /// Rifts to explore before this action opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rifts: Option<i64>,
    /// "Do this first": the way there may close.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soon: Option<String>,
    /// Stages left and in all, for a dig.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stages: Option<(usize, usize)>,

    #[serde(skip)]
    pub key: String,
    #[serde(skip)]
    pub work: Option<Work>,
    /// The fleet at it now.
    #[serde(skip)]
    pub busy: Option<u64>,
    /// Months from now after which the way there may close.
    #[serde(skip)]
    pub until: Option<f64>,
    /// Next dig of the story.
    #[serde(skip)]
    pub next: Option<String>,
    /// A science ship has to go there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ship: bool,
    /// Another ship it needs, and the months that one stays: a construction ship, an army.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<(&'static str, Option<f64>)>,
    /// Being worked on already.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// The share of a study that is still to do, when somebody is at it.
    #[serde(skip)]
    pub left: Option<f64>,
}

/// What the finds are judged with.
pub struct Look<'a, 'b> {
    pub cx: &'a Ctx<'b>,
    pub sx: &'a BTreeMap<u64, SystemInfo>,
    pub mods: &'a EmpireMods,
    /// Monthly income by resource.
    pub month: BTreeMap<String, f64>,
    pub stock: BTreeMap<String, f64>,
    /// Empires that keep their borders closed to this one.
    pub closed: BTreeSet<u64>,
    /// Systems with hostile creatures: (power, fleets, name of the strongest).
    pub guards: BTreeMap<usize, (f64, usize, String)>,
    pub worm: bool,
}

const FULL: &str = "Your store is full today: spend some first";
/// What a deposit in somebody's or nobody's space needs on top of a station.
const STATION: &str = "Build a station there to collect it";

/// A way from the empire to a system.
pub struct Way {
    pub jumps: u32,
    /// Empire whose closed borders block every way.
    pub shut: Option<u64>,
    /// Somebody hostile sits on every way: (system, who).
    pub danger: Option<(usize, String)>,
    /// (owner, months from now) a truce that keeps the only way open.
    pub until: Option<(u64, f64, String)>,
}

impl Look<'_, '_> {
    pub fn res(&self, r: &str) -> String {
        match r {
            "physics_research" => "physics".into(),
            "society_research" => "society".into(),
            "engineering_research" => "engineering".into(),
            "minor_artifacts" => "artifacts".into(),
            "astral_threads" => "threads".into(),
            "consumer_goods" => "consumer goods".into(),
            "energy" => "energy".into(),
            _ => self.cx.resource_name(r).to_lowercase(),
        }
    }

    /// A find's name; some in the game's files end in a space, or a colon for a part that is missing.
    pub fn named(&self, key: &str) -> String {
        let n = self.cx.game.loc.display(key);
        // names with a blank left open in the middle keep two spaces there
        let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
        n.trim_end_matches(':').trim_end().to_string()
    }

    /// The name of an event picture's file, from its sprite.
    pub fn picture(&self, sprite: Option<&String>) -> Option<String> {
        let s = sprite?;
        let file = self.cx.game.sprites.get(s)?.replace('\\', "/");
        let (dir, name) = file.rsplit_once('/')?;
        dir.ends_with("event_pictures")
            .then(|| name.trim_end_matches(".dds").to_string())
    }

    pub fn has_relic(&self, r: &str) -> bool {
        self.cx.g.player.relics.iter().any(|x| x == r)
    }

    /// Hostile fleets that would stop a science ship at `i`.
    fn guard(&self, i: usize) -> Option<&(f64, usize, String)> {
        self.guards.get(&i)
    }

    fn open(&self, i: usize, held: bool) -> bool {
        match self.cx.graph.owner[i] {
            Some(o) if o != self.cx.me => {
                !self.closed.contains(&o)
                    && (held
                        || !self
                            .cx
                            .g
                            .relations
                            .held_open
                            .iter()
                            .any(|(a, b, _)| *a == o && *b == self.cx.me))
            }
            _ => true,
        }
    }

    /// Distances from `from` for a science ship: around hostile creatures when possible.
    pub fn spread(&self, from: &[usize], held: bool, safe: bool) -> (Vec<u32>, Vec<usize>) {
        self.cx
            .graph
            .bfs(from, &|i| self.open(i, held), self.worm, &|i| {
                safe && self.guards.contains_key(&i)
            })
    }

    /// How a science ship gets from any of `from` to `to`. None: no known lane leads there.
    pub fn way(&self, from: &[usize], to: usize) -> Option<Way> {
        let none = u32::MAX;
        let (d, _) = self.spread(from, true, true);
        if d[to] != none {
            // would it still work once truces have run out?
            let until = if self.spread(from, false, true).0[to] != none {
                None
            } else {
                let (_, prev) = self.spread(from, true, true);
                crate::graph::Graph::path(&prev, to)
                    .into_iter()
                    .filter_map(|i| {
                        let o = self.cx.graph.owner[i]?;
                        let (_, _, date) = self
                            .cx
                            .g
                            .relations
                            .held_open
                            .iter()
                            .find(|(a, b, _)| *a == o && *b == self.cx.me)?;
                        let m = (crate::year_of(date)? - self.cx.year) * 12.0;
                        Some((o, m, date.clone()))
                    })
                    .filter(|x| x.1 > 0.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            };
            return Some(Way {
                jumps: d[to],
                shut: None,
                danger: None,
                until,
            });
        }
        let (d, prev) = self.spread(from, true, false);
        if d[to] != none {
            let path = crate::graph::Graph::path(&prev, to);
            let danger = path
                .iter()
                .filter(|&&i| i != to)
                .find_map(|&i| self.guard(i).map(|g| (i, g.2.clone())));
            return Some(Way {
                jumps: d[to],
                shut: None,
                danger,
                until: None,
            });
        }
        // the shortest way if nobody closed their borders, and who is in it
        let (d, prev) = self.cx.graph.bfs(from, &|_| true, self.worm, &|_| false);
        if d[to] == none {
            return None;
        }
        let shut = crate::graph::Graph::path(&prev, to)
            .into_iter()
            .filter_map(|i| self.cx.graph.owner[i])
            .find(|o| self.closed.contains(o));
        Some(Way {
            jumps: d[to],
            shut,
            danger: None,
            until: None,
        })
    }

    // ------------------------------------------------------------------ what it pays

    fn years(y: &Option<Years>) -> String {
        match y {
            None => "For good".into(),
            Some(Years::One(a)) => format!("For {} years", commas(*a)),
            Some(Years::Range([a, b])) => format!("For {} years", between(*a, *b, commas)),
        }
    }

    fn pay(&self, p: &Prize) -> Pay {
        let mut o = Pay::default();
        let mut more: Vec<String> = Vec::new();
        match p.t.as_str() {
            "lump" => {
                let [a, b] = p.months.unwrap_or([0.0, 0.0]);
                let m = self.month.get(&p.r).copied().unwrap_or(0.0).max(0.0);
                let min = p.min.unwrap_or(0.0);
                let what = if p.r.ends_with("_research") {
                    format!("{} research", self.res(&p.r))
                } else {
                    self.res(&p.r)
                };
                o.i = p.r.clone();
                if b * m <= min && min >= 1.0 {
                    o.t = format!("At least {} {what}", commas(min));
                } else if b * m >= 1.0 {
                    o.t = format!(
                        "About {} {what}",
                        between((a * m).max(min), (b * m).max(min), about)
                    );
                    more.push(format!("What you make in {} months", between(a, b, commas)));
                } else {
                    o.t = format!("{} months of your {what}", between(a, b, commas));
                }
                self.full(&p.r, &mut more);
            }
            "amount" => {
                let [a, b] = p.n.unwrap_or([0.0, 0.0]);
                o.i = p.r.clone();
                o.t = format!("{} {}", between(a, b, commas), self.res(&p.r));
                self.full(&p.r, &mut more);
            }
            "month" => {
                let [a, b] = p.n.unwrap_or([0.0, 0.0]);
                o.i = p.r.clone();
                let one = |r: String| match (b == 1.0, r.as_str()) {
                    (true, "rare crystals") => "rare crystal".to_string(),
                    (true, "exotic gases") => "exotic gas".into(),
                    (true, "volatile motes") => "volatile mote".into(),
                    _ => r,
                };
                o.t = if a == b {
                    format!("+{} {} a month", commas(a), one(self.res(&p.r)))
                } else {
                    format!(
                        "+{} to +{} {} a month",
                        commas(a),
                        commas(b),
                        self.res(&p.r)
                    )
                };
                more.push(Self::years(&p.years));
                if p.station {
                    more.push(STATION.into());
                }
            }
            "relic" => {
                o.i = "relic".into();
                o.t = self.relic_name(&p.k);
                o.s = self.relic_line(&p.k);
                o.big = true;
                if self.has_relic(&p.k) {
                    more.push("You already have it".into());
                }
            }
            "tech" => {
                o.i = "tech".into();
                let n = self.cx.game.loc.display(&p.k);
                let part = p.p.unwrap_or(0.0);
                o.t = if part >= 0.999 {
                    n
                } else if part > 0.0 {
                    format!("{n}, {}% done", commas(part * 100.0))
                } else {
                    format!("{n}, open to research")
                };
                if self.cx.has_tech(self.cx.me, &p.k) {
                    more.push("You already know it, so expect some research instead".into());
                }
            }
            "buff" => {
                o.i = "buff".into();
                // a bonus for one world must not read like one for the empire
                o.t = if p.place.as_deref() == Some("planet") && !p.s.contains(" there") {
                    format!("{}, on that world", p.s)
                } else {
                    p.s.clone()
                };
                // "while you pay for it" says itself how long it lasts
                if p.years.is_some() || !(p.s.contains("while ") || p.s.contains("for good")) {
                    more.push(Self::years(&p.years));
                }
            }
            _ => {
                o.i = "other".into();
                o.t = p.s.clone();
            }
        }
        if let Some(c) = p.c.filter(|c| *c < 0.995) {
            more.insert(0, first_up(&chance(c)));
        }
        if !o.s.is_empty() {
            more.insert(0, o.s);
        }
        o.s = more.join(". ");
        o
    }

    /// Three prizes that differ only in the kind of research are one line.
    pub fn pays(&self, f: &Fact) -> Vec<Pay> {
        let kinds = [
            "physics_research",
            "society_research",
            "engineering_research",
        ];
        let mut out: Vec<Pay> = Vec::new();
        let mut done: BTreeSet<usize> = BTreeSet::new();
        for (i, p) in f.pays.iter().enumerate() {
            if done.contains(&i) {
                continue;
            }
            if kinds.contains(&p.r.as_str()) {
                let same: Vec<usize> = f
                    .pays
                    .iter()
                    .enumerate()
                    .filter(|(k, q)| {
                        !done.contains(k)
                            && q.t == p.t
                            && kinds.contains(&q.r.as_str())
                            && q.n == p.n
                            && q.months == p.months
                            && q.c == p.c
                            && q.station == p.station
                    })
                    .map(|(k, _)| k)
                    .collect();
                if same.len() > 1 {
                    done.extend(same.iter().copied());
                    out.push(self.together(f, p, &same));
                    continue;
                }
            }
            done.insert(i);
            let mut o = self.pay(p);
            o.o = f.one_of && f.pays.len() > 1 && p.c.is_none_or(|c| c < 0.995);
            out.push(o);
        }
        out.sort_by_key(|p| p.s.contains("You already "));
        if let Some(i) = out
            .iter()
            .position(|p| p.big && !p.s.contains("You already "))
            .or((!out.is_empty()).then_some(0))
        {
            out[i].big = true;
            let first = out.remove(i);
            out.insert(0, first);
        }
        out
    }

    fn together(&self, f: &Fact, p: &Prize, same: &[usize]) -> Pay {
        let names: Vec<String> = same.iter().map(|&k| self.res(&f.pays[k].r)).collect();
        let n = names.len() as f64;
        let list = |w: &str| match names.as_slice() {
            [a, b] => format!("{a} {w} {b}"),
            [a, b, c] => format!("{a}, {b} {w} {c}"),
            _ => names.join(", "),
        };
        let rolled = f.one_of && p.c.is_none_or(|c| c < 0.995);
        let times = if rolled { 1.0 } else { n };
        let mut more: Vec<String> = Vec::new();
        let t = if p.t == "month" {
            let [a, b] = p.n.unwrap_or([0.0, 0.0]);
            more.push(Self::years(&p.years));
            if p.station {
                more.push(STATION.into());
            }
            if a == b {
                format!("+{} research a month", commas(a * times))
            } else {
                format!(
                    "+{} to +{} research a month",
                    commas(a * times),
                    commas(b * times)
                )
            }
        } else {
            let [a, b] = p.months.unwrap_or(p.n.unwrap_or([0.0, 0.0]));
            let sums: Vec<f64> = same
                .iter()
                .map(|&k| {
                    self.month
                        .get(&f.pays[k].r)
                        .copied()
                        .unwrap_or(0.0)
                        .max(0.0)
                })
                .collect();
            let min = p.min.unwrap_or(0.0);
            let (lo, hi) = if rolled {
                let least = sums.iter().copied().fold(f64::INFINITY, f64::min);
                let most = sums.iter().copied().fold(0.0, f64::max);
                ((a * least).max(min), (b * most).max(min))
            } else {
                (
                    sums.iter().map(|m| (a * m).max(min)).sum(),
                    sums.iter().map(|m| (b * m).max(min)).sum(),
                )
            };
            more.push(format!("What you make in {} months", between(a, b, commas)));
            format!("About {} research", between(lo, hi, about))
        };
        let of = if rolled {
            format!("{}, whichever the game picks", first_up(&list("or")))
        } else {
            first_up(&list("and"))
        };
        more.insert(0, of);
        Pay {
            i: p.r.clone(),
            t,
            s: more.join(". "),
            big: false,
            o: rolled,
        }
    }

    /// A note when there is no room for more of `r`.
    fn full(&self, r: &str, more: &mut Vec<String>) {
        if self
            .room(r)
            .is_some_and(|room| self.stock.get(r).copied().unwrap_or(0.0) >= room)
        {
            more.push(FULL.into());
        }
    }

    pub fn relic_name(&self, k: &str) -> String {
        self.cx.game.loc.display(k)
    }

    /// The file a relic's picture is in: mostly its own key.
    fn relic_art(&self, k: &str) -> String {
        let dir = self.cx.game.game_path.join("gfx/interface/icons/relics");
        if dir.join(format!("{k}.dds")).is_file() {
            return k.to_string();
        }
        self.cx
            .game
            .science
            .relics
            .get(k)
            .and_then(|r| r.portrait.as_ref())
            .and_then(|p| {
                // "GFX_relic_baol" is the file r_baol.dds
                let own = p.strip_prefix("GFX_relic_").map(|x| format!("r_{x}"));
                self.icon(p).or(own)
            })
            .unwrap_or_else(|| k.to_string())
    }

    pub fn relic_line(&self, k: &str) -> String {
        let Some(f) = facts().relics.get(k) else {
            return "A relic".into();
        };
        let dot = |s: &str| s.trim_end_matches('.').to_string();
        let mut v: Vec<String> = Vec::new();
        if !f.passive.is_empty() {
            v.push(
                f.passive
                    .iter()
                    .map(|s| dot(s))
                    .collect::<Vec<_>>()
                    .join(". "),
            );
        }
        if !f.using.is_empty() {
            let price: Vec<String> = f
                .cost
                .iter()
                .map(|(r, n)| format!("{} {}", commas(*n), self.res(r)))
                .collect();
            let price = if price.is_empty() {
                String::new()
            } else {
                format!(", for {}", price.join(" and "))
            };
            v.push(match f.years {
                Some(y) => format!(
                    "Every {} years{price}: {}",
                    commas(y),
                    first_low(&dot(&f.using))
                ),
                None => format!("Used once{price}: {}", first_low(&dot(&f.using))),
            });
        }
        if v.is_empty() {
            v.push(dot(&f.line));
        }
        v.join(". ")
    }

    /// How much of a resource there is room for, when the files say.
    pub fn room(&self, r: &str) -> Option<f64> {
        let base = *self.cx.game.science.room.get(r)?;
        let rifts = if r == "astral_threads" {
            250.0
                * self
                    .cx
                    .g
                    .science
                    .rifts_done
                    .get(&self.cx.me)
                    .copied()
                    .unwrap_or(0) as f64
        } else {
            0.0
        };
        Some(
            (base + rifts + self.mods.get(&format!("country_resource_max_{r}_add")))
                .max(self.stock.get(r).copied().unwrap_or(0.0)),
        )
    }

    // ------------------------------------------------------------------ shared pieces

    fn fact(&self, f: &mut Find, fact: Option<&Fact>) {
        let Some(x) = fact else {
            f.w = 1;
            f.line = "Nobody has written down what this one pays yet. The game tells you when it is done.".into();
            return;
        };
        f.w = x.w;
        f.line = x.line.clone();
        f.pays = self.pays(x);
        f.pick = x.pick.clone();
        f.next = x.next.clone();
        f.ri = (x.pays.iter())
            .find(|p| p.t == "relic")
            .map(|p| self.relic_art(&p.k));
        f.trap = x.warn.as_ref().map(|(t, w)| Trap {
            t: t.clone(),
            w: w.clone(),
            skip: x.w == 0,
        });
        // a relic's own price is part of the bargain
        if f.trap.is_none() {
            f.trap = (x.pays.iter())
                .filter(|p| p.t == "relic")
                .find_map(|p| facts().relics.get(&p.k)?.warn.as_ref())
                .map(|(t, w)| Trap {
                    t: t.clone(),
                    w: w.clone(),
                    skip: false,
                });
        }
        if f.trap.is_none() && x.w == 0 {
            f.trap = Some(Trap {
                t: "Trap".into(),
                w: "What you get isn’t worth what it costs you.".into(),
                skip: true,
            });
        }
    }

    fn sys_of(&self, planet: u64) -> Option<u64> {
        self.cx.g.planet_system.get(&planet).copied()
    }

    fn sys(&self, i: usize) -> String {
        self.cx.name_of(i)
    }

    /// What has to happen before a science ship can work in system `i`. Returns the needs, the
    /// first of them, and a reason when it can't be done at all.
    fn access(&self, i: usize, f: &mut Find) -> Option<String> {
        // an empire without systems, such as nomads, starts from where its ships are
        let mut from: Vec<usize> = self.cx.mine.iter().copied().collect();
        if from.is_empty() {
            let sc = &self.cx.g.science;
            from = (sc.leaders.iter().filter_map(|l| l.fleet.and(l.system)))
                .chain(sc.empty_ships.iter().map(|x| x.1))
                .filter_map(|s| self.cx.idx(s))
                .chain(super::home(self.cx))
                .collect();
        }
        let Some(way) = self.way(&from, i) else {
            return Some("No lane you know leads there.".into());
        };
        if !self.cx.mine.is_empty() && !self.cx.mine.contains(&i) {
            f.j = Some(way.jumps);
        }
        if let Some(o) = way.shut {
            f.miss.push(Need {
                t: format!("A way through {}", self.short(o)),
                s: "Their borders are closed to you.".into(),
                ok: false,
                k: "way",
            });
        }
        if let Some((d, who)) = &way.danger {
            f.miss.push(Need {
                t: format!("Clear the way at {}", self.sys(*d)),
                s: format!(
                    "Hostile: {}. They would attack a science ship.",
                    first_up(who)
                ),
                ok: false,
                k: "guard",
            });
        }
        if let Some((o, m, date)) = &way.until {
            f.until = Some(*m);
            f.soon = Some(format!(
                "{} may close their borders in {}, and every way there crosses them.",
                self.short(*o),
                crate::month_text(date)
            ));
        }
        if let Some((p, n, who)) = self.guard(i) {
            let ours = self.cx.our_power;
            let fleets = format!("{n} {}", if *n == 1 { "fleet" } else { "fleets" });
            if *p > 4.0 * ours {
                return Some(format!(
                    "{} guard it with {fleets}, about {} power in all. You have {}.",
                    first_up(who),
                    about(*p),
                    about(ours)
                ));
            }
            f.miss.push(Need {
                t: "Beat its guards".into(),
                s: format!(
                    "{}: {fleets}, about {} power. You have {}.",
                    first_up(who),
                    about(*p),
                    about(ours)
                ),
                ok: false,
                k: "guard",
            });
        }
        None
    }

    fn claim(&self, i: usize, jumps: Option<u32>) -> Need {
        Need {
            t: format!("Claim {}", self.sys(i)),
            s: match jumps.filter(|j| *j > 0) {
                Some(j) => format!(
                    "Nobody owns it. It is {j} {} from your border.",
                    if j == 1 { "jump" } else { "jumps" }
                ),
                None => "Nobody owns it.".into(),
            },
            ok: false,
            k: "claim",
        }
    }

    /// An empire's name in a sentence: its adjective-free name as the map writes it.
    pub fn short(&self, o: u64) -> String {
        self.cx.ename(Some(o))
    }

    fn settle(&self, f: &mut Find, why: Option<String>) {
        let mine = f
            .sys
            .and_then(|s| self.cx.idx(s))
            .is_none_or(|i| self.cx.mine.contains(&i));
        if !mine {
            for p in &mut f.pays {
                p.s = p.s.replace(
                    STATION,
                    "Claim the system and build a station to collect it",
                );
            }
        }
        if let Some(w) = why {
            f.st = "no";
            f.why = Some(w);
            f.miss.clear();
            f.until = None;
            f.soon = None;
            for p in &mut f.pays {
                p.s =
                    p.s.replace(FULL, "")
                        .trim()
                        .trim_end_matches('.')
                        .to_string();
            }
        } else if let Some(n) = f.miss.iter().find(|m| !m.ok) {
            f.st = "unlock";
            f.need = n.k;
        } else {
            f.st = "now";
        }
    }

    /// What a dig, an anomaly or a rift in somebody else's space says.
    fn theirs(&self, i: usize) -> Option<u64> {
        self.cx.graph.owner[i].filter(|&o| o != self.cx.me)
    }

    // ------------------------------------------------------------------ digs

    pub fn digs(&self) -> Vec<Find> {
        let mut out = Vec::new();
        let cx = self.cx;
        let abroad = cx
            .snap
            .traditions
            .picks
            .iter()
            .any(|t| t == "tr_archivism_frontier_archaeology");
        for s in &cx.g.science.sites {
            let Some(def) = cx.game.science.sites.get(&s.kind) else {
                continue;
            };
            if s.index >= def.stages.len() {
                continue;
            }
            let Some(i) = self.sys_of(s.planet).and_then(|x| cx.idx(x)) else {
                continue;
            };
            let mut f = Find {
                id: format!("d{}", s.id),
                k: "dig",
                key: s.kind.clone(),
                n: self.named(&s.kind),
                sys: Some(cx.graph.ids[i]),
                img: self.picture(def.picture.as_ref()),
                stages: Some((def.stages.len() - s.index, def.stages.len())),
                ship: true,
                work: Some(Work::Dig {
                    stages: def.stages[s.index..].to_vec(),
                    clues: s.clues.max(0) as f64,
                }),
                ..Default::default()
            };
            self.fact(&mut f, facts().digs.get(&s.kind));
            let mine = cx.mine.contains(&i);
            let why = if let Some(o) = self.theirs(i) {
                Some(format!(
                    "In {} space. Only the owner can dig there.",
                    self.short(o)
                ))
            } else {
                let why = self.access(i, &mut f);
                // nobody can claim what hasn't been surveyed, so that comes first
                if why.is_none() && !s.visible_to.contains(&cx.me) && !mine {
                    f.miss.push(Need {
                        t: format!("Survey {}", self.sys(i)),
                        s: "The dig only shows once you have.".into(),
                        ok: false,
                        k: "survey",
                    });
                }
                if !mine && !abroad && why.is_none() {
                    f.miss.push(self.claim(i, f.j));
                    let n = "tr_archivism_frontier_archaeology";
                    if cx.game.loc.contains(n) {
                        let first = "tr_archivism_xeno_paleontology";
                        let has = cx.snap.traditions.picks.iter().any(|t| t == first);
                        f.note = format!(
                            "The {} tradition{} lets you dig in unclaimed space, without claiming it.",
                            cx.game.loc.display(n),
                            if has {
                                String::new()
                            } else {
                                format!(", which comes after {},", cx.game.loc.display(first))
                            }
                        );
                    }
                }
                why
            };
            if let Some(e) = s.excavator {
                if cx
                    .g
                    .fleets
                    .iter()
                    .any(|x| x.id == e && x.owner == Some(cx.me))
                {
                    f.busy = Some(e);
                }
            }
            self.settle(&mut f, why);
            out.push(f);
        }
        out
    }

    // ------------------------------------------------------------------ anomalies

    pub fn anomalies(&self) -> Vec<Find> {
        let cx = self.cx;
        let mut out = Vec::new();
        for (planet, a) in &cx.g.science.anomalies {
            let Some(def) = cx.game.science.anomalies.get(&a.kind) else {
                continue;
            };
            let Some(i) = self.sys_of(*planet).and_then(|x| cx.idx(x)) else {
                continue;
            };
            let mut f = Find {
                id: format!("a{planet}"),
                k: "anom",
                key: a.kind.clone(),
                n: self.named(&a.kind),
                sys: Some(cx.graph.ids[i]),
                img: self.picture(def.picture.as_ref()),
                ship: true,
                work: Some(Work::Anomaly { level: def.level }),
                ..Default::default()
            };
            self.fact(&mut f, facts().anomalies.get(&a.kind));
            // halfway through it already
            for l in &cx.g.science.leaders {
                let Some(o) = l.order.as_ref().filter(|o| o.kind == "research_anomaly") else {
                    continue;
                };
                if let (Some(p), true) = (o.progress, o.planet == Some(*planet)) {
                    f.busy = l.fleet;
                    f.on = true;
                    f.left = Some((1.0 - p / 100.0).clamp(0.0, 1.0));
                }
            }
            let why = if a.listed.contains(&cx.me) {
                self.access(i, &mut f)
            } else if let Some(o) = a.listed.first() {
                f.grp = "found";
                Some(format!(
                    "{} found it first, and an anomaly belongs to whoever finds it.",
                    self.short(*o)
                ))
            } else if a.surveyed {
                f.grp = "missed";
                Some("The place has been surveyed, and the game never offered this to you.".into())
            } else {
                let why = self.access(i, &mut f);
                if why.is_none() {
                    f.miss.push(Need {
                        t: format!("Survey {}", self.sys(i)),
                        s: if a.partly {
                            "Part of it was never surveyed, so this should be yours to find."
                        } else {
                            "Nobody has yet, so it should be yours to find."
                        }
                        .into(),
                        ok: false,
                        k: "survey",
                    });
                }
                why
            };
            self.settle(&mut f, why);
            out.push(f);
        }
        out
    }

    // ------------------------------------------------------------------ rifts

    pub fn has_rift_tech(&self) -> bool {
        self.cx.has_tech(self.cx.me, "tech_rift_sphere")
    }

    pub fn rifts(&self) -> Vec<Find> {
        let cx = self.cx;
        let sc = &cx.g.science;
        let known = self.has_rift_tech();
        let mut out = Vec::new();
        let left: Vec<(&String, &Fact)> = facts()
            .rifts
            .iter()
            .filter(|(k, _)| {
                let Some(d) = cx.game.science.rifts.get(*k).filter(|d| !d.special) else {
                    return false;
                };
                // every empire has its own pool: a story is gone once this one has had it, or
                // while the game keeps its relic or its one place for somebody else
                !(sc.rifts.iter()).any(|r| r.explorer == Some(cx.me) && r.kind.as_ref() == Some(*k))
                    && !d.relics.iter().any(|r| {
                        sc.global_flags
                            .contains(&format!("astral_rift_with_relic_{r}_being_explored"))
                    })
                    && match k.as_str() {
                        "genesis" => !sc.global_flags.contains("genesis_rift_being_explored"),
                        "microverse" => !sc.country_flags.contains("astral_scar_instability_found"),
                        "interdimensional_circus" => {
                            !sc.country_flags.contains("greatest_show_anomaly_found")
                        }
                        _ => true,
                    }
            })
            .collect();
        let relics = left
            .iter()
            .filter(|(_, f)| {
                f.pays.iter().any(|p| {
                    p.t == "relic" && !self.has_relic(&p.k) && !sc.relics_held.contains_key(&p.k)
                })
            })
            .count();
        for r in &sc.rifts {
            let Some(i) = cx.idx(r.system) else { continue };
            if r.status == "finished" && r.explorer == Some(cx.me) {
                continue;
            }
            let mut f = Find {
                id: format!("r{}", r.id),
                k: "rift",
                key: r.kind.clone().unwrap_or_default(),
                n: format!("{} rift", self.sys(i)),
                sys: Some(r.system),
                img: Some("astral_rift".into()),
                ship: true,
                w: 3,
                ..Default::default()
            };
            let mine_inside = r.explorer == Some(cx.me);
            let why = if let Some(e) = r.explorer.filter(|_| !mine_inside) {
                f.w = 1;
                f.line = "A rift can be explored once.".into();
                Some(if r.status == "finished" {
                    format!("{} explored it already.", self.short(e))
                } else {
                    format!("{} went in first.", self.short(e))
                })
            } else {
                if let Some(x) = r
                    .kind
                    .as_ref()
                    .filter(|_| mine_inside)
                    .and_then(|k| facts().rifts.get(k))
                {
                    self.fact(&mut f, Some(x));
                    f.busy = r.fleet;
                } else {
                    f.line = "A tear into another dimension. Nobody can say which story is inside until a ship goes in.".into();
                    f.pays = vec![
                        Pay {
                            i: "relic".into(),
                            t: "Perhaps a relic".into(),
                            s: format!("{relics} of the {} stories left end in one", left.len()),
                            big: true,
                            ..Default::default()
                        },
                        Pay {
                            i: "astral_threads".into(),
                            t: "Astral threads".into(),
                            s: "At the end of most stories".into(),
                            ..Default::default()
                        },
                    ];
                    let kill = left
                        .iter()
                        .filter(|(_, f)| {
                            f.warn
                                .as_ref()
                                .is_some_and(|w| w.0.to_lowercase().contains("kill"))
                        })
                        .count();
                    if kill > 0 {
                        f.trap = Some(Trap {
                            t: "Can kill".into(),
                            w: format!("{kill} of the {} stories left can kill the scientist, mostly when you pick a risky answer. Send somebody you can spare.", left.len()),
                            skip: false,
                        });
                    }
                }
                if let Some(o) = self.theirs(i) {
                    Some(format!(
                        "In {} space. Only the owner can go in.",
                        self.short(o)
                    ))
                } else {
                    let why = self.access(i, &mut f);
                    if !known && why.is_none() {
                        f.miss.insert(
                            0,
                            Need {
                                t: format!(
                                    "{} technology",
                                    cx.game.loc.display("tech_rift_sphere")
                                ),
                                s: "It lets your ships go in.".into(),
                                ok: false,
                                k: "rift",
                            },
                        );
                    }
                    if why.is_none() && !cx.mine.contains(&i) {
                        f.miss.push(self.claim(i, f.j));
                    }
                    why
                }
            };
            self.settle(&mut f, why);
            if f.st == "no" {
                f.trap = None;
                f.pays.clear();
            }
            out.push(f);
        }
        // the nearest first; a galaxy can hold dozens
        out.sort_by_key(|f| (f.st == "no", f.j.unwrap_or(0)));
        out
    }

    // ------------------------------------------------------------------ special projects

    pub fn projects(&self) -> Vec<Find> {
        let cx = self.cx;
        let mut out: Vec<Find> = Vec::new();
        for p in &cx.g.science.projects {
            let def = cx.game.science.projects.get(&p.key);
            let fact = facts().projects.get(&p.key);
            // some are work for other ships than a science ship
            let sci = def.is_some_and(|d| d.ships.contains_key("shipclass_science_ship"));
            let by = def.filter(|_| !sci).and_then(|d| {
                let has = |k: &str| d.ships.contains_key(k);
                let who = if has("shipclass_constructor") {
                    "a construction ship"
                } else if has("shipclass_transport") {
                    "an army"
                } else if !d.ships.is_empty() || d.power.is_some() {
                    "a war fleet"
                } else {
                    return None;
                };
                Some((who, d.days.filter(|x| *x > 0.0).map(|x| x / 30.0)))
            });
            let ship = by.is_none() && (sci || fact.is_some_and(|x| x.ship));
            // where a ship has to go; what your labs do has no such place
            let spot = if ship || by.is_some() {
                p.place.or(p.system)
            } else {
                p.system
            };
            // several of the same project are one entry
            if spot.is_none() && out.iter().any(|f| f.key == p.key) {
                continue;
            }
            let idx = spot.and_then(|s| cx.idx(s));
            let mut f = Find {
                id: format!("p{}", p.id),
                k: "proj",
                key: p.key.clone(),
                n: self.named(&p.key),
                sys: idx.map(|i| cx.graph.ids[i]),
                img: self.picture(def.and_then(|d| d.picture.as_ref())),
                ship,
                by,
                on: p.running,
                ..Default::default()
            };
            self.fact(&mut f, fact);
            if let Some((area, cost)) = def.and_then(|d| Some((d.area.clone()?, d.cost?))) {
                if cost > 0.0 {
                    let r = format!("{area}_research");
                    let m = self.month.get(&r).copied().unwrap_or(0.0);
                    if m > 0.0 {
                        f.lab = Some(cost / m);
                    }
                    f.cost = Some((r, cost));
                }
            }
            if let Some(d) = def.and_then(|d| d.days).filter(|d| *d > 0.0) {
                if ship {
                    f.work = Some(Work::Stay {
                        months: d / 30.0,
                        skill: def.and_then(|d| d.skill).unwrap_or(0.0) as i64,
                    });
                }
            }
            // the save doesn't say who is at it, but a ship of yours that waits there is
            if p.running && ship {
                f.busy = (cx.g.science.leaders.iter())
                    .find(|l| l.fleet.is_some() && l.system.is_some() && l.system == spot)
                    .and_then(|l| l.fleet);
            }
            if let Some(d) = p.days_left {
                f.until = Some(d / 30.0);
                f.soon = Some(format!("It is gone in {}.", per(d / 30.0)));
                // the days left say it better than the general warning
                f.trap = f.trap.filter(|t| t.t != "Time limit");
            }
            let (until, soon) = (f.until, f.soon.clone());
            let why = match idx.filter(|_| ship || by.is_some()) {
                Some(i) => self.access(i, &mut f),
                None => None,
            };
            if let (Some(a), Some(b)) = (until, f.until) {
                if a <= b {
                    f.until = until;
                    f.soon = soon;
                }
            }
            self.settle(&mut f, why);
            out.push(f);
        }
        out
    }

    // ------------------------------------------------------------------ astral actions

    /// Threads the next use costs: it goes up with every use.
    fn price(&self, d: &stellaris_gamedata::science::ActionDef) -> f64 {
        let used = d
            .counter
            .as_ref()
            .and_then(|c| self.cx.snap.country_variables.get(c))
            .copied()
            .unwrap_or(0.0);
        (d.threads + d.step * used).min(d.most.max(d.threads))
    }

    pub fn actions(&self) -> Vec<Find> {
        let cx = self.cx;
        let sc = &cx.g.science;
        let done = sc.rifts_done.get(&cx.me).copied().unwrap_or(0) as i64;
        let have = self.stock.get("astral_threads").copied().unwrap_or(0.0);
        let gain = self.month.get("astral_threads").copied().unwrap_or(0.0);
        let room = self.room("astral_threads").unwrap_or(500.0);
        let mut out = Vec::new();
        for (key, a) in &sc.actions {
            let Some(def) = cx.game.science.actions.get(key) else {
                continue;
            };
            // the second step of another action shows once that one has been used
            let step = cx
                .game
                .science
                .actions
                .values()
                .any(|d| d.upgrade.as_ref() == Some(key));
            // learning what you already know is no use, and the game doesn't offer it
            let known = facts().actions.get(key).is_some_and(|f| {
                !f.pays.is_empty()
                    && (f.pays.iter()).all(|p| p.t == "tech" && cx.has_tech(cx.me, &p.k))
            });
            let own_way = def.rifts > 0 || key == "action_astral_splitting";
            if a.uses_left == Some(0) || (step && !a.unlocked) || !facts().actions.contains_key(key)
            {
                continue;
            }
            if !a.unlocked && (!own_way || known) {
                continue;
            }
            // only nomads have arkships
            if key.contains("exodus") && !a.unlocked {
                continue;
            }
            let cost = self.price(def);
            let mut f = Find {
                id: format!("x:{key}"),
                k: "act",
                key: key.clone(),
                n: cx.game.loc.display(key),
                icon: def.picture.as_ref().and_then(|p| self.icon(p)),
                cost: Some(("astral_threads".into(), cost)),
                rifts: (def.rifts > 0).then_some(def.rifts),
                ..Default::default()
            };
            self.fact(&mut f, facts().actions.get(key));
            if !a.unlocked {
                if def.rifts > 0 {
                    f.miss.push(Need {
                        t: format!(
                            "{} {} explored",
                            def.rifts,
                            if def.rifts == 1 { "rift" } else { "rifts" }
                        ),
                        s: if done == 0 {
                            "You have explored none yet.".into()
                        } else {
                            format!("You have explored {done}.")
                        },
                        ok: done >= def.rifts,
                        k: "rift",
                    });
                }
                for t in &def.techs {
                    if key == "action_folding_hyperspace" {
                        break;
                    }
                    if !cx.has_tech(cx.me, t) {
                        f.miss.push(Need {
                            t: format!("{} technology", cx.game.loc.display(t)),
                            s: "You haven’t researched it.".into(),
                            ok: false,
                            k: if t == "tech_rift_sphere" {
                                "rift"
                            } else {
                                "tech"
                            },
                        });
                    }
                }
                if key == "action_folding_hyperspace"
                    && !def.techs.iter().any(|t| cx.has_tech(cx.me, t))
                {
                    f.miss.push(Need {
                        t: "A jump drive".into(),
                        s: "You haven’t researched one.".into(),
                        ok: false,
                        k: "tech",
                    });
                }
            }
            if key == "action_lateral_artifacting" && cx.g.player.relics.len() < 2 {
                f.miss.push(Need {
                    t: "Two relics".into(),
                    s: match cx.g.player.relics.len() {
                        0 => "You have none yet.".into(),
                        _ => "You have one.".into(),
                    },
                    ok: false,
                    k: "wait",
                });
            }
            if def.step > 0.0 && cost < def.most {
                f.note = format!(
                    "Every use makes the next one cost {} more, up to {}.",
                    commas(def.step),
                    commas(def.most)
                );
            }
            let later = a
                .next
                .as_deref()
                .filter(|d| crate::year_of(d).is_some_and(|y| y > cx.year));
            if let Some(d) = later.filter(|_| a.unlocked) {
                f.miss.push(Need {
                    t: format!("Wait until {}", crate::month_text(d)),
                    s: "It was used not long ago.".into(),
                    ok: false,
                    k: "wait",
                });
            }
            let left = cost - have;
            f.miss.push(Need {
                t: format!("{} astral threads", commas(cost)),
                s: if left <= 0.0 {
                    format!("You have {}.", commas(have))
                } else if cost > room {
                    format!(
                        "You can store {} today. Each rift you explore adds room for 250.",
                        commas(room)
                    )
                } else if gain > 0.0 {
                    format!(
                        "You have {}, so about {} at {} a month.",
                        commas(have),
                        per(left / gain),
                        commas(gain)
                    )
                } else {
                    format!("You have {}, and make none.", commas(have))
                },
                ok: left <= 0.0,
                k: "threads",
            });
            for (r, n) in &def.also {
                let h = self.stock.get(r).copied().unwrap_or(0.0);
                f.miss.push(Need {
                    t: format!("{} {}", commas(*n), self.res(r)),
                    s: format!("You have {}.", commas(h)),
                    ok: h >= *n,
                    k: "threads",
                });
            }
            if a.unlocked && f.miss.iter().all(|m| m.ok) {
                f.miss.clear();
                if have >= room - 0.5 && gain > 0.0 {
                    f.note = format!(
                        "Your threads are full at {}, so the {} you make each month are wasted. {}",
                        commas(have),
                        commas(gain),
                        f.note
                    )
                    .trim()
                    .to_string();
                }
            }
            self.settle(&mut f, None);
            out.push(f);
        }
        out
    }

    /// The file an astral action's picture is in.
    fn icon(&self, sprite: &str) -> Option<String> {
        let file = self.cx.game.sprites.get(sprite)?.replace('\\', "/");
        Some(
            file.rsplit_once('/')?
                .1
                .trim_end_matches(".dds")
                .to_string(),
        )
    }

    // ------------------------------------------------------------------ prizes not on the map

    /// Great prizes that may still come up, or can't any more, by the game's own rules.
    pub fn specials(&self, finds: &[Find]) -> Vec<Find> {
        let cx = self.cx;
        let sc = &cx.g.science;
        let mut out = Vec::new();
        let dlc = |n: &str| cx.snap.save.required_dlcs.iter().any(|d| d.contains(n));
        let lead = |k: &str| finds.iter().any(|f| f.key == k);
        let relic = |id: &str, k: &'static str, key: &str, line: &str, img: &str| Find {
            id: format!("m:{id}"),
            k,
            n: self.relic_name(key),
            w: 4,
            ri: Some(self.relic_art(key)),
            img: Some(img.into()),
            line: line.into(),
            pays: vec![Pay {
                i: "relic".into(),
                t: self.relic_name(key),
                s: self.relic_line(key),
                big: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        let taken = |key: &str| {
            sc.relics_held
                .get(key)
                .map(|o| format!("{} has it already.", self.short(*o)))
        };

        // ---- the Head of Zarqlan: ancrel.6098
        let key = "r_severed_head";
        if dlc("Ancient Relics") && !self.has_relic(key) && !lead("site_zarqlan") {
            let guard = cx.g.countries.values().find(|c| {
                c.fallen
                    .as_ref()
                    .is_some_and(|x| x.flags.iter().any(|y| y == "fallen_empire_2"))
                    && c.kind.contains("fallen_empire")
            });
            let mut f = relic(
                "zarqlan",
                "dig",
                key,
                "The head of a prophet, in a tomb that has not turned up yet.",
                "excavation_team",
            );
            let gone = sc.global_flags.contains("zarqlan_spawned");
            let why = taken(key).or_else(|| {
                gone.then(|| "Its tomb turned up in another empire’s space.".to_string())
            });
            if let Some(g) = guard {
                let year = 2200.0 + sc.mid_game.unwrap_or(100.0) + 20.0;
                let met = cx.cards.get(&g.id).is_none_or(|c| c.met);
                f.miss.push(Need {
                    t: format!("Meet {}", self.short(g.id)),
                    s: if met { "You have." } else { "You never have." }.into(),
                    ok: met,
                    k: "way",
                });
                f.miss.push(Need {
                    t: if cx.year < year {
                        format!("Wait for {year:.0}")
                    } else {
                        "Wait for the tomb".into()
                    },
                    s: format!(
                        "{} its tomb can appear inside your borders, about 1 chance in 20 a year. One time in four it goes to another empire.",
                        if cx.year < year { "Then" } else { "Now" }
                    ),
                    ok: false,
                    k: "wait",
                });
                self.settle(&mut f, why);
                f.need = if f.st == "unlock" { "wait" } else { "" };
                out.push(f);
            }
        }

        // ---- the Eternal Throne: one empire in the galaxy gets the story
        let key = "r_eternal_throne";
        if dlc("Astral") && !self.has_relic(key) && !sc.rifts.is_empty() {
            let mut f = relic(
                "throne",
                "rift",
                key,
                "Once any empire has finished five rifts, the game picks one empire with three or more. Only that one gets the story that can end in the Throne.",
                "astral_rift_crystal_1",
            );
            let done = sc.rifts_done.get(&cx.me).copied().unwrap_or(0);
            if !self.has_rift_tech() {
                f.miss.push(Need {
                    t: format!("{} technology", cx.game.loc.display("tech_rift_sphere")),
                    s: "It lets your ships into rifts.".into(),
                    ok: false,
                    k: "rift",
                });
            }
            f.miss.push(Need {
                t: "Finish three rifts or more".into(),
                s: format!(
                    "{} After that the game picks one empire.",
                    match done {
                        0 => "You have finished none.".to_string(),
                        n => format!("You have finished {n}."),
                    }
                ),
                ok: false,
                k: "wait",
            });
            self.settle(&mut f, taken(key));
            if f.st == "unlock" {
                f.need = "wait";
            }
            out.push(f);
        }

        // ---- the Grand Herald: found by surveying a dry or ruined world
        let k = "site_grand_herald";
        if dlc("Ancient Relics")
            && !sc.sites.iter().any(|s| s.kind == k)
            && cx.game.science.sites.contains_key(k)
        {
            let mut f = Find {
                id: "m:herald".into(),
                k: "dig",
                n: cx.game.loc.display(k),
                img: self.picture(
                    cx.game
                        .science
                        .sites
                        .get(k)
                        .and_then(|s| s.picture.as_ref()),
                ),
                ..Default::default()
            };
            self.fact(&mut f, facts().digs.get(k));
            f.miss.push(Need {
                t: "Find it first".into(),
                s: "It can still turn up on a dry or ruined world when you survey new systems."
                    .into(),
                ok: false,
                k: "wait",
            });
            self.settle(&mut f, None);
            f.need = "wait";
            out.push(f);
        }
        out
    }

    // ------------------------------------------------------------------ what leads to what

    /// The parts of a story of digs, first to last, when `key` is one of them.
    pub fn story(&self, key: &str) -> Vec<String> {
        let d = &facts().digs;
        let mut first = key.to_string();
        for _ in 0..12 {
            match d
                .iter()
                .find(|(_, f)| f.next.as_deref() == Some(first.as_str()))
            {
                Some((k, _)) => first = k.clone(),
                None => break,
            }
        }
        let mut out = vec![first];
        while let Some(n) = d.get(out.last().unwrap()).and_then(|f| f.next.clone()) {
            if out.contains(&n) || out.len() > 12 {
                break;
            }
            out.push(n);
        }
        out
    }

    fn need_step(m: &Need, next: bool) -> RoadStep {
        RoadStep {
            n: m.t.clone(),
            s: m.s.clone(),
            st: next as i8,
            img: Some(
                match m.k {
                    "way" => "diplomatic_visit",
                    "claim" => "outpost",
                    "survey" => "inf_science_ship",
                    "guard" => "fleet_evil",
                    "rift" => "astral_rift",
                    "tech" => "physics_research",
                    _ => "star_chart",
                }
                .into(),
            ),
            f: None,
            me: false,
        }
    }

    /// The road to a find: its story when it's part of one, else what it still needs.
    pub fn road(&self, f: &Find, all: &[Find]) -> Road {
        let story = if f.k == "dig" {
            self.story(&f.key)
        } else {
            Vec::new()
        };
        if story.len() > 1 && !f.key.is_empty() {
            let sc = &self.cx.g.science;
            let last = facts().digs.get(story.last().unwrap());
            let mut steps: Vec<RoadStep> = Vec::new();
            let mut next = true;
            for k in &story {
                let site = sc.sites.iter().find(|s| &s.kind == k);
                let def = self.cx.game.science.sites.get(k);
                let over = site
                    .zip(def)
                    .is_some_and(|(s, d)| s.index >= d.stages.len());
                let here = all.iter().find(|x| &x.key == k);
                let mut st = if over {
                    2
                } else if next {
                    next = false;
                    1
                } else {
                    0
                };
                for m in here.iter().flat_map(|h| h.miss.iter().filter(|m| !m.ok)) {
                    steps.push(Self::need_step(m, st == 1));
                    st = 0;
                }
                steps.push(RoadStep {
                    n: self.named(k),
                    s: match (st, here) {
                        (2, _) => "Done".into(),
                        (_, Some(h)) if h.st == "now" => "Ready to dig".into(),
                        (_, Some(h)) if h.st == "no" => "Out of reach".into(),
                        (_, Some(_)) => "Then dig here".into(),
                        _ => "Opens after the one before".into(),
                    },
                    st,
                    img: self.picture(def.and_then(|d| d.picture.as_ref())),
                    f: here.map(|h| h.id.clone()),
                    me: *k == f.key,
                });
            }
            let prize = last.map(|x| self.pays(x)).unwrap_or_default();
            let ri = last
                .and_then(|x| x.pays.iter().find(|p| p.t == "relic"))
                .map(|p| self.relic_art(&p.k));
            let top = prize.into_iter().next().unwrap_or_default();
            return Road {
                n: top.t,
                g: top.s,
                i: top.i,
                ri,
                s: steps,
            };
        }
        let top = f.pays.first().cloned().unwrap_or_default();
        let mut s: Vec<RoadStep> = f
            .miss
            .iter()
            .filter(|m| !m.ok)
            .enumerate()
            .map(|(i, m)| Self::need_step(m, i == 0))
            .collect();
        s.push(RoadStep {
            n: f.n.clone(),
            s: match (f.st, f.k) {
                ("no", _) => "Out of reach".into(),
                (_, "act") => "Use it".into(),
                (_, "dig") => "Dig".into(),
                (_, "anom") => "Study it".into(),
                (_, "rift") => "Go in".into(),
                _ => "Do the project".into(),
            },
            st: if f.st == "no" {
                -1
            } else if s.is_empty() {
                1
            } else {
                0
            },
            img: f.img.clone(),
            f: Some(f.id.clone()),
            me: true,
        });
        Road {
            n: top.t,
            g: top.s,
            i: top.i,
            ri: f.ri.clone(),
            s,
        }
    }
}

/// The first letter small, unless the word is a name or an abbreviation.
fn first_low(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), s.chars().nth(1)) {
        (Some(a), Some(b)) if b.is_lowercase() || b == ' ' => a.to_lowercase().chain(c).collect(),
        _ => s.to_string(),
    }
}
