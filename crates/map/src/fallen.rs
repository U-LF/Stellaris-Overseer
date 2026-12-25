//! Fallen empires: the record card the map opens for one. What it is like, the one rule not
//! to break, when it can wake and whether that can be early, and what happens if you anger
//! it, checked against the save and the empire the map is drawn for.
//!
//! The rules come from the game's scripts (events, war goals, personalities, opinion
//! modifiers), read by hand for 4.6.2 and written here in our own words; docs/save-format.md
//! lists the save fields each check reads. The temper meter follows the game's own
//! `aggressiveness` for each kind; cruelty is our own reading of their laws.

use std::collections::BTreeSet;

use serde::Serialize;
use stellaris_save::extract::galaxy::{is_fallen, GCountry, GFallen};
use stellaris_save::model::Body;

use crate::creatures::Creature;
use crate::{day_text, k, Ctx};

/// Fleet power a sleeping one needs before it gives orders.
const DEMAND_FLEET: f64 = 100_000.0;
/// Fleet power it needs to wake, and to send gifts and requests.
const WAKE_FLEET: f64 = 60_000.0;
/// A fleet this strong anywhere among the regular empires lets one wake...
const RIVAL_FLEET: f64 = 70_000.0;
/// ...or a federation's this strong...
const RIVAL_FEDERATION: f64 = 90_000.0;
/// ...and past this one the wait halves.
const HURRY_FLEET: f64 = 120_000.0;
/// Average wait in years once every condition holds (`mean_time_to_happen`).
const WAKE_YEARS: f64 = 50.0;
/// Years awake before decadence sets in (`DECADENCE_START`).
const FADE_YEARS: i64 = 20;

/// The record card of one fallen empire, in the order the page draws it.
#[derive(Debug, Serialize)]
pub struct FallenCard {
    pub id: u64,
    /// spiritualist, materialist, xenophobe, xenophile, machine, hive_growth, hive_war,
    /// hive_control or other.
    pub base: &'static str,
    pub name: String,
    /// calm (asleep, no quarrel), angry (asleep, you broke its rule) or awake.
    pub mood: &'static str,
    /// What sort of people they are ("Xenophobes"; awake, "Conquerors").
    pub tag: &'static str,
    pub line: &'static str,
    /// The game's event picture that shows them (`gfx/event_pictures`).
    pub pic: &'static str,
    #[serde(skip)]
    pub jumps: Option<u32>,
    pub meters: Vec<Meter>,
    pub rule: Rule,
    /// The two lines about waking on the front.
    pub short: Vec<Line>,
    pub wake: Wake,
    /// The last tab: what happens if you anger them, or, awake, what you can do.
    pub back: Vec<Note>,
    /// What has passed between you, newest first.
    pub log: Vec<Log>,
    /// Systems never to settle around a sleeping xenophobe.
    pub nogo: Vec<u64>,
    /// Worlds to pin on the map: Holy Worlds, or the system of yours that broke the rule.
    pub pins: Vec<Place>,
}

/// One to five, and a word for it.
#[derive(Debug, Serialize)]
pub struct Meter {
    pub t: &'static str,
    /// 0 when your intel can't tell.
    pub n: u8,
    pub v: String,
}

#[derive(Debug, Serialize)]
pub struct Rule {
    pub head: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub places: Vec<Place>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Place {
    pub sys: u64,
    pub name: String,
}

/// A line on the front: what, the answer, and the reason.
#[derive(Debug, Serialize)]
pub struct Line {
    pub icon: &'static str,
    pub t: &'static str,
    pub b: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v: Option<String>,
    /// bad, good or empty.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub tone: &'static str,
}

/// The waking tab.
#[derive(Debug, Serialize, Default)]
pub struct Wake {
    /// A year or a word in large type, and what it means.
    pub big: Option<[String; 2]>,
    /// "Can they wake early?" and the answer.
    pub early: Option<Early>,
    /// What must be true before one wakes by itself.
    pub checks: Vec<Check>,
    /// The odds once all of that holds.
    pub odds: Option<String>,
    /// Awake: since when, and how long it stays at its strongest.
    pub facts: Vec<Note>,
    /// What they do once awake (asleep), or how long that lasts.
    pub then: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Early {
    pub ask: &'static str,
    /// YES, HARDLY or NO.
    pub w: &'static str,
    pub line: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub tone: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub t: String,
    pub v: String,
    /// None when your intel can't tell.
    pub ok: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct Note {
    pub t: String,
    pub v: String,
}

#[derive(Debug, Serialize)]
pub struct Log {
    pub t: String,
    pub date: String,
}

/// Which kind of fallen empire a country is, from its personality and its flags.
pub fn base_of(c: &GCountry) -> &'static str {
    let flag = |f: &str| {
        c.fallen
            .as_ref()
            .is_some_and(|x| x.flags.iter().any(|y| y == f))
    };
    let p = c.personality.as_deref().unwrap_or("");
    if flag("fallen_empire_hive_growth") || p.ends_with("hive_mind_growth") {
        "hive_growth"
    } else if flag("fallen_empire_hive_war") || p.ends_with("hive_mind_war") {
        "hive_war"
    } else if flag("fallen_empire_hive_control") || p.ends_with("hive_mind_control") {
        "hive_control"
    } else if p.ends_with("fallen_empire_machine") {
        "machine"
    } else if p.ends_with("_spiritualist") {
        "spiritualist"
    } else if p.ends_with("_materialist") {
        "materialist"
    } else if p.ends_with("_xenophobe") {
        "xenophobe"
    } else if p.ends_with("_xenophile") {
        "xenophile"
    } else {
        "other"
    }
}

/// The machine that turned on everyone when it woke.
pub fn is_berserk(c: &GCountry) -> bool {
    c.personality
        .as_deref()
        .is_some_and(|p| p.starts_with("berserk"))
}

/// What an awakened one is to you, for the threat list, and whether it comes for you at all.
pub fn awake_stance(c: &GCountry) -> (&'static str, bool) {
    match base_of(c) {
        _ if is_berserk(c) => ("Awake, and it attacks everyone it can reach", true),
        "machine" => (
            "Awake to fight the crisis. It has no quarrel with you",
            false,
        ),
        "hive_growth" => ("Awake. They eat every world they can reach", true),
        "hive_war" => (
            "Awake. Expect a war for sport: they take no worlds and no subjects",
            true,
        ),
        _ => ("Awake. Expect a war to make you their subject", true),
    }
}

fn is_hive(base: &str) -> bool {
    base.starts_with("hive")
}

/// What the player's empire is and does, for the triggers.
struct Me {
    gestalt: bool,
    mechanical: bool,
    /// Its bans never come to another machine empire.
    machine: bool,
    /// Fanatic Purifiers are never told to stop purging.
    purifier: bool,
    /// On the path that every fallen empire hates most.
    cosmogenesis: bool,
    /// Zarqlan's Head opens the Holy Worlds.
    zarqlan: bool,
    flags: Vec<String>,
    subjects: BTreeSet<u64>,
}

impl Me {
    fn new(cx: &Ctx) -> Me {
        let h = &cx.report.header;
        let keys = |v: &[stellaris_export::report::Named]| -> Vec<String> {
            v.iter().map(|n| n.key.clone()).collect()
        };
        let ethics = keys(&h.ethics);
        let gestalt = ethics.iter().any(|e| e == "ethic_gestalt_consciousness");
        let authority = h.authority.as_ref().map(|a| a.key.as_str()).unwrap_or("");
        let flags = cx.snap.gating.country_flags.clone();
        Me {
            gestalt,
            machine: authority == "auth_machine_intelligence",
            purifier: keys(&h.civics)
                .iter()
                .any(|c| c == "civic_fanatic_purifiers"),
            cosmogenesis: cx.g.player.perks.iter().any(|p| p == "ap_cosmogenesis"),
            zarqlan: cx.g.player.relics.iter().any(|r| r == "r_severed_head"),
            mechanical: authority == "auth_machine_intelligence"
                || flags.iter().any(|f| f == "synthetic_empire")
                || matches!(
                    cx.g.player.founder_class.as_deref(),
                    Some("MACHINE" | "ROBOT")
                ),
            flags,
            subjects: cx
                .snap
                .diplomacy
                .subjects
                .iter()
                .filter(|s| s.overlord.0 == cx.me)
                .map(|s| s.subject.0)
                .collect(),
        }
    }
}

fn policy<'a>(cx: &'a Ctx, key: &str) -> Option<&'a str> {
    cx.snap
        .policies
        .iter()
        .find(|p| p.policy == key)
        .map(|p| p.selected.as_str())
}

/// Who holds a Holy World, as far as its guardians mind.
#[derive(Clone, Copy, PartialEq)]
enum Holder {
    You,
    YourSubject,
    Other,
}

/// Holy Worlds the empire knows of, and who holds each.
fn holy_worlds(cx: &Ctx, me: &Me) -> Vec<(Place, Holder)> {
    let mut out: Vec<(Place, Holder)> = bodies(cx)
        .filter(|b| b.modifiers.iter().any(|m| m == "holy_planet"))
        .filter_map(|b| {
            let sys = b.system.as_ref().map(|s| s.id.0)?;
            let star = cx.sys_name.get(&sys)?;
            if cx
                .fog
                .is_some_and(|f| !f.charted(sys) || !f.sees_planets(sys))
            {
                return None;
            }
            let name = b.name.as_ref().map(|n| cx.game.loc.name(n));
            let holder = match b.owner {
                _ if me.zarqlan => Holder::Other,
                Some(o) if o == cx.me => Holder::You,
                Some(o) if me.subjects.contains(&o) => Holder::YourSubject,
                _ => Holder::Other,
            };
            Some((
                Place {
                    sys,
                    name: name
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| star.to_string()),
                },
                holder,
            ))
        })
        .collect();
    out.sort_by(|a, b| a.0.name.cmp(&b.0.name).then(a.0.sys.cmp(&b.0.sys)));
    out
}

fn bodies<'a>(cx: &'a Ctx) -> impl Iterator<Item = &'a Body> {
    cx.snap.territory.iter().chain(cx.snap.galaxy_bodies.iter())
}

/// What the whole galaxy says about waking, shared by every file.
struct Stage {
    end: Option<f64>,
    /// One has woken on its own, or woke to fight a crisis.
    spent: bool,
    /// No crisis wakes any more of them: some already did, or a rival is waking.
    guarded: bool,
    /// (condition holds, how) for "someone is strong enough".
    strong: (Option<bool>, String),
    /// A regular empire's fleet is past [`HURRY_FLEET`].
    hurry: bool,
    /// A regular empire holds a world that was a fallen empire's: the wait falls to a tenth
    /// for all but the one it came from.
    taken: bool,
    /// Nothing guards the system between the hive fragments any more: theirs falls to a tenth.
    unguarded: bool,
    count: usize,
    war_in_heaven: bool,
}

fn setting<'a>(cx: &'a Ctx, key: &str) -> Option<&'a str> {
    cx.snap
        .galaxy
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim_matches('"'))
}

fn stage(cx: &Ctx) -> Stage {
    let start = cx
        .game
        .world
        .defines
        .get("START_YEAR")
        .copied()
        .unwrap_or(2200.0);
    let global = |f: &str| cx.snap.gating.global_flags.iter().any(|x| x == f);
    let regular = |c: u64| cx.kind_of(c) == "default";
    let exact = |c: u64| c == cx.me || cx.pword(c).is_none();
    let mut best: Option<(f64, u64)> = Some((cx.our_power, cx.me));
    let mut unseen = false;
    for (&id, _) in cx.g.countries.iter().filter(|(id, _)| regular(**id)) {
        if !exact(id) {
            unseen = true;
        } else if id != cx.me && best.is_none_or(|b| cx.power_of(id) > b.0) {
            best = Some((cx.power_of(id), id));
        }
    }
    let (top, who) = best.unwrap_or((0.0, cx.me));
    let label = |id: u64| {
        if id == cx.me {
            "yours".to_string()
        } else {
            cx.ename(Some(id))
        }
    };
    let feds = cx
        .report
        .empires
        .as_ref()
        .map(|e| e.federations.as_slice())
        .unwrap_or_default();
    let fed = feds
        .iter()
        // the hive fragments' own federation isn't one of the young empires'
        .filter(|f| f.members.iter().any(|m| regular(m.id)))
        .filter(|f| f.members.iter().all(|m| exact(m.id)))
        .max_by(|a, b| a.total_power.total_cmp(&b.total_power));
    let taken = bodies(cx).any(|b| {
        b.flags.iter().any(|f| f == "fallen_empire_world")
            && b.owner.is_some_and(regular)
            && cx.fog.is_none_or(|f| {
                b.system
                    .as_ref()
                    .is_some_and(|s| f.charted(s.id.0) && f.sees_planets(s.id.0))
            })
    });
    let strong = if top > RIVAL_FLEET {
        (Some(true), capital(&format!("{}, {}", label(who), k(top))))
    } else if let Some(f) = fed.filter(|f| f.total_power > RIVAL_FEDERATION) {
        (Some(true), format!("{}, {}", f.name, k(f.total_power)))
    } else if taken {
        (Some(true), "Someone holds a fallen empire's world".into())
    } else if unseen {
        (None, "Your intel can’t tell".into())
    } else {
        (
            Some(false),
            format!("The strongest is {}, {}", label(who), k(top)),
        )
    };
    Stage {
        end: setting(cx, "end_game_start")
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| start + v),
        spent: global("sleepers_awake_happened") || global("guardians_of_the_galaxy_happened"),
        unguarded: cx.g.last_thought_guards == Some(0),
        guarded: global("guardians_of_the_galaxy_happened")
            || global("sleepers_awake_rival_waking"),
        strong,
        hurry: top > HURRY_FLEET,
        taken,
        count: cx
            .g
            .countries
            .values()
            .filter(|c| c.kind == "fallen_empire")
            .count(),
        war_in_heaven: cx
            .snap
            .gating
            .required_dlcs
            .iter()
            .any(|d| d.starts_with("Leviathans")),
    }
}

impl Stage {
    /// Average wait in years once every condition holds.
    fn wait(&self, hive: bool) -> f64 {
        let mut y = WAKE_YEARS;
        if self.hurry {
            y *= 0.5;
        }
        y *= match self.count {
            0 | 1 => 1.0,
            2 => 1.5,
            3 => 2.0,
            _ => 2.5,
        };
        if hive && self.unguarded {
            y *= 0.1;
        }
        y
    }
    /// Chance in percent that it happens within ten years.
    fn decade(&self, hive: bool) -> f64 {
        100.0 * (1.0 - 0.5f64.powf(10.0 / self.wait(hive)))
    }
}

/// What the hive that fights for sport does to those it beats.
const SPORT: &str = "Losing to them costs you no worlds, and a good fight earns you a gift.";

/// What a kind is like asleep and awake.
struct Kind {
    tag: &'static str,
    line: &'static str,
    pic: &'static str,
    up_tag: &'static str,
    up_line: &'static str,
    up_pic: &'static str,
    /// What its subjects give up; None when it takes none.
    terms: Option<&'static str>,
    /// One to five, asleep: the game's `aggressiveness` for it (0.5, 1, 1.5 and 2 are 2 to 5).
    temper: u8,
    /// One to five: our own reading of its laws.
    cruelty: u8,
    /// The word for how it treats others, and the sentence.
    others: [&'static str; 2],
    /// What it may ask of you, and what saying no does.
    asks: Option<&'static str>,
}

fn kind(base: &str) -> Kind {
    let hive = Kind {
        tag: "Hive mind",
        line: "One of three pieces of a broken hive mind.",
        pic: "hive_mind_fallen_empire",
        up_tag: "Hive mind",
        up_line: "The whole hive mind is back.",
        up_pic: "hive_mind_fallen_empire",
        terms: None,
        temper: 2,
        cruelty: 4,
        others: [
            "Farmers of people",
            "They would farm other species for food.",
        ],
        asks: None,
    };
    match base {
        "xenophobe" => Kind {
            tag: "Xenophobes",
            line: "They want nobody living next to them.",
            pic: "slaver_empire",
            up_tag: "Conquerors",
            up_line: "They set out to win back their old empire.",
            up_pic: "xenae_fleet_in_battle",
            terms: Some("Subjects hand over 30% of their basic resources and can’t expand."),
            temper: 5,
            cruelty: 5,
            others: [
                "Slavers",
                "They keep other species as slaves, and killing off a species is legal.",
            ],
            asks: None,
        },
        "spiritualist" => Kind {
            tag: "Zealots",
            line: "They guard their Holy Worlds and hate thinking machines.",
            pic: "spiritualist_ideology",
            up_tag: "Crusaders",
            up_line: "They force their faith on everyone they can beat.",
            up_pic: "sacred_path",
            terms: Some("Subjects are pushed towards fanatic spiritualism and hand over 30% of their basic resources."),
            temper: 4,
            cruelty: 2,
            others: ["No slaves", "They keep no slaves. Robots are banned."],
            asks: Some("They may ask you to make one of your rivals ban AI. Saying no only sours the mood, but saying yes and then using AI yourself can mean war."),
        },
        "materialist" => Kind {
            tag: "Librarians",
            line: "They sit on ancient knowledge and ignore everyone else.",
            pic: "ancient_databank",
            up_tag: "Knowledge police",
            up_line: "They want a share of everyone’s research, and attack whoever won’t pay.",
            up_pic: "specimen_archive",
            terms: Some("Subjects hand over 30% of their research."),
            temper: 3,
            cruelty: 2,
            others: [
                "Robot servants",
                "They keep no slaves. Robots do the work, without rights.",
            ],
            asks: Some("They may ask for one of your scientists. Saying no only sours the mood."),
        },
        "xenophile" => Kind {
            tag: "Watchers",
            line: "They look after younger species and despise slavers and killers.",
            pic: "observation",
            up_tag: "Peacekeepers",
            up_line: "They force everyone to stop fighting, by war if they must.",
            up_pic: "galactic_senate",
            terms: Some("Subjects pay nothing, but can’t keep slaves, purge or run their own diplomacy."),
            temper: 2,
            cruelty: 1,
            others: ["Kind", "No slaves and no killing. Many species live with them."],
            asks: Some("They may ask for some of your people, or to stop another empire’s purging. Saying no only sours the mood, but saying yes and then purging yourself can mean war."),
        },
        "machine" => Kind {
            tag: "Old machine",
            line: "A broken old caretaker, and hard to predict.",
            pic: "sapient_AI",
            up_tag: "Defender",
            up_line: "It helps everyone fight the crisis, then shuts itself down.",
            up_pic: "guardians",
            terms: None,
            temper: 3,
            cruelty: 4,
            others: [
                "Living batteries",
                "It would wire other species into its power grid.",
            ],
            asks: Some("It may offer strange injections (good or bad, nobody knows) or ask for odd things."),
        },
        "hive_growth" => Kind {
            tag: "Hive: the spreader",
            up_tag: "Devourers",
            up_line: "They eat every world they take, and accept no surrender.",
            up_pic: "space_monster",
            cruelty: 5,
            asks: Some("They may ask to change one of your species, or to remake the wildlife on one of your worlds. Saying no only sours the mood."),
            ..hive
        },
        "hive_war" => Kind {
            tag: "Hive: the fighter",
            up_tag: "Duellists",
            up_line: "They start wars for the fun of it.",
            up_pic: "xenae_fleet_in_battle",
            // only for those who took its side in a War in Heaven
            terms: Some("Subjects are dragged into every one of their wars and can’t expand."),
            asks: Some("They may tell you to beat a neighbour in a war, to keep the peace for 10 years, or to fight a warship they send. You can’t say no, but failing only sours the mood."),
            ..hive
        },
        "hive_control" => Kind {
            tag: "Hive: the schemer",
            up_tag: "Puppet masters",
            up_line: "They take over the Galactic Community from the inside.",
            up_pic: "galactic_senate",
            terms: Some(
                "Subjects hand over 30% of their basic resources, and can’t expand or run their own diplomacy.",
            ),
            asks: Some("They may ask for your vote or some of your people, or tell you to give up a border system. Keep that system and they may attack."),
            ..hive
        },
        _ => Kind {
            tag: "Fallen empire",
            line: "An ancient empire past its height.",
            pic: "fallen_empire",
            up_tag: "Awakened empire",
            up_line: "They want the empires around them as their subjects.",
            up_pic: "fallen_empire_awakes",
            terms: Some("What they ask of their subjects isn’t known."),
            temper: 3,
            cruelty: 3,
            others: ["Unknown", "Nobody knows how they treat others."],
            asks: None,
        },
    }
}

/// 35 → "1 in 3": the nearest odds people actually say.
fn odds(p: f64) -> &'static str {
    const SAY: &[(f64, &str)] = &[
        (90.0, "9 in 10"),
        (75.0, "3 in 4"),
        (66.0, "2 in 3"),
        (50.0, "1 in 2"),
        (40.0, "2 in 5"),
        (33.0, "1 in 3"),
        (25.0, "1 in 4"),
        (20.0, "1 in 5"),
        (10.0, "1 in 10"),
        (5.0, "1 in 20"),
        (3.0, "1 in 30"),
    ];
    SAY.iter()
        .min_by(|a, b| (a.0 - p).abs().total_cmp(&(b.0 - p).abs()))
        .map_or("", |x| x.1)
}

fn names(xs: &[String]) -> String {
    match xs.len() {
        0 => String::new(),
        1 => xs[0].clone(),
        n if n > 3 => format!("{} and {} more", xs[..3].join(", "), n - 3),
        n => format!("{} and {}", xs[..n - 1].join(", "), xs[n - 1]),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Its fleet beside yours: one to five, a short word for the meter, and "a fleet 15 times
/// yours" for a sentence.
pub fn fleet(cx: &Ctx, id: u64) -> (u8, String, String) {
    if let Some(w) = cx.pword(id) {
        let (n, short) = match w.as_str() {
            "Overwhelming" => (5, "Far stronger"),
            "Superior" => (4, "Stronger"),
            "Equivalent" => (3, "About equal"),
            "Inferior" => (2, "Weaker"),
            "Pathetic" => (1, "Far weaker"),
            _ => return (0, "Unknown".into(), "a fleet you know nothing about".into()),
        };
        let word = short.to_lowercase();
        return (
            n,
            short.into(),
            if n == 3 {
                "a fleet about as strong as yours".into()
            } else {
                format!("a fleet {word} than yours")
            },
        );
    }
    let r = cx.power_of(id) / cx.our_power;
    let n = match r {
        r if r < 0.5 => 1,
        r if r < 1.0 => 2,
        r if r < 3.0 => 3,
        r if r < 10.0 => 4,
        _ => 5,
    };
    if r >= 100.0 {
        (
            n,
            "Over 100× yours".into(),
            "a fleet over 100 times yours".into(),
        )
    } else if r >= 1.15 {
        let x = if r >= 9.5 {
            format!("{r:.0}")
        } else {
            format!("{r:.1}").trim_end_matches(".0").to_string()
        };
        (n, format!("{x}× yours"), format!("a fleet {x} times yours"))
    } else if r > 0.87 {
        (n, "About yours".into(), "a fleet as big as yours".into())
    } else {
        let p = (r * 100.0).round() as i64;
        (
            n,
            format!("{p}% of yours"),
            format!("a fleet {p}% the size of yours"),
        )
    }
}

/// The cards of every fallen empire the map's country may read. `fights` holds their fleets
/// as [`crate::creatures`] sizes them up.
pub fn cards(cx: &Ctx, fights: Vec<Creature>) -> Vec<FallenCard> {
    let me = Me::new(cx);
    let st = stage(cx);
    let holy = holy_worlds(cx, &me);
    let mut fights: std::collections::BTreeMap<u64, Creature> =
        fights.into_iter().map(|c| (c.id, c)).collect();
    let mut out: Vec<FallenCard> = Vec::new();
    for (&id, c) in &cx.g.countries {
        let Some(f) = c.fallen.as_ref().filter(|_| is_fallen(&c.kind)) else {
            continue;
        };
        if cx.fog.is_some_and(|x| !x.met(id)) || !cx.sys_owner.values().any(|o| *o == id) {
            continue;
        }
        let fight = fights
            .remove(&id)
            .filter(|_| cx.fog.is_none_or(|x| x.sees_fleets(id)));
        out.push(card(cx, &me, &st, &holy, id, c, f, fight.as_ref()));
    }
    out.sort_by(|a, b| {
        (b.mood == "awake")
            .cmp(&(a.mood == "awake"))
            .then(
                a.jumps
                    .unwrap_or(u32::MAX)
                    .cmp(&b.jumps.unwrap_or(u32::MAX)),
            )
            .then(a.id.cmp(&b.id))
    });
    out
}

#[allow(clippy::too_many_arguments)]
fn card(
    cx: &Ctx,
    me: &Me,
    st: &Stage,
    holy: &[(Place, Holder)],
    id: u64,
    c: &GCountry,
    f: &GFallen,
    fight: Option<&Creature>,
) -> FallenCard {
    let base = base_of(c);
    let awake = c.kind == "awakened_fallen_empire";
    let berserk = is_berserk(c);
    let up = awake.then_some(if berserk {
        Up::Berserk
    } else if base == "machine" {
        Up::Guardian
    } else if cx
        .snap
        .diplomacy
        .subjects
        .iter()
        .any(|s| s.overlord.0 == id && s.subject.0 == cx.me)
    {
        Up::Master
    } else {
        Up::Free
    });
    let mut kd = kind(base);
    if me.gestalt && base == "spiritualist" {
        // a hive mind or a machine has no ethics to shift
        kd.terms = Some("Subjects hand over 30% of their basic resources.");
    }
    let theirs: BTreeSet<usize> = cx.systems_of(id).into_iter().collect();
    let near = theirs
        .iter()
        .map(|&i| cx.border_dist[i])
        .min()
        .filter(|&d| d != u32::MAX);
    let place = |i: usize| Place {
        sys: cx.graph.ids[i],
        name: cx.name_of(i),
    };
    let touches = |i: usize| cx.graph.lanes[i].iter().any(|j| theirs.contains(j));
    // what broke the rule, and what would
    let (mut broken, mut risky): (Vec<Place>, Vec<Place>) = (Vec::new(), Vec::new());
    if !awake && base == "xenophobe" {
        broken = cx
            .mine
            .iter()
            .filter(|&&i| touches(i))
            .map(|&i| place(i))
            .collect();
        let mut free: Vec<usize> = (0..cx.graph.len())
            .filter(|&i| cx.graph.owner[i].is_none() && touches(i))
            .collect();
        free.sort_by_key(|&i| cx.border_dist[i]);
        risky = free.into_iter().map(place).collect();
    } else if !awake && base == "spiritualist" {
        broken = holy
            .iter()
            .filter(|h| h.1 != Holder::Other)
            .map(|h| h.0.clone())
            .collect();
        if !me.zarqlan {
            risky = holy.iter().map(|h| h.0.clone()).collect();
        }
    }
    // the machine can't be made a rival
    let rivals = base != "machine"
        && cx
            .g
            .relations
            .rivals
            .iter()
            .any(|&(a, b)| (a, b) == (cx.me, id) || (a, b) == (id, cx.me));
    let grudge = grudge(f, base);
    let mood = if awake {
        "awake"
    } else if rivals || grudge.is_some() || !broken.is_empty() {
        "angry"
    } else {
        "calm"
    };
    let (level, short, theirs_txt) = fleet(cx, id);
    let temper = match (awake, base) {
        (true, "hive_growth" | "hive_war") => 5,
        (true, "hive_control") => 3,
        _ if berserk => 5,
        _ => kd.temper,
    };
    let slaves = f
        .pops
        .filter(|p| *p > 0.0)
        .map(|p| f.enslaved / p)
        .filter(|s| *s > 0.02);
    let since = f.woke.as_deref().and_then(crate::ymd).map(|d| d.0);
    let (tag, line, pic) = match (awake, berserk) {
        (true, true) => (
            "Rampaging",
            "It attacks everyone it can reach.",
            "machine_space_battle",
        ),
        (true, false) => (kd.up_tag, kd.up_line, kd.up_pic),
        _ => (kd.tag, kd.line, kd.pic),
    };
    FallenCard {
        id,
        base,
        name: cx.ename(Some(id)),
        mood,
        tag,
        line,
        pic,
        jumps: near,
        meters: vec![
            Meter {
                t: "Fleet",
                n: level,
                v: short,
            },
            Meter {
                t: "Temper",
                n: temper,
                v: [
                    "Very calm",
                    "Calm",
                    "Touchy",
                    "Quick to anger",
                    "Short fuse",
                ][usize::from(temper.clamp(1, 5)) - 1]
                    .into(),
            },
            Meter {
                t: "Cruelty",
                n: kd.cruelty,
                v: kd.others[0].into(),
            },
        ],
        rule: rule(
            cx,
            me,
            base,
            up,
            &kd,
            &Quarrel {
                rivals,
                grudge,
                broken: &broken,
                subject: base == "spiritualist" && !holy.iter().any(|h| h.1 == Holder::You),
            },
            &risky,
        ),
        short: Vec::new(),
        wake: Wake::default(),
        back: back(
            cx,
            me,
            base,
            up,
            &kd,
            f,
            id,
            &theirs_txt,
            slaves,
            fight,
            !broken.is_empty(),
            rivals,
        ),
        log: log(me, f),
        nogo: if base == "xenophobe" && broken.is_empty() {
            risky.iter().map(|p| p.sys).collect()
        } else {
            Vec::new()
        },
        pins: if !broken.is_empty() {
            broken
        } else if base == "spiritualist" {
            risky
        } else {
            Vec::new()
        },
    }
    .with_waking(cx, st, base, id, f, berserk, since, &kd)
}

/// What an awakened one is to you.
#[derive(Clone, Copy, PartialEq)]
enum Up {
    /// It demands that you become its subject, or simply attacks.
    Free,
    /// You already are its subject.
    Master,
    /// The machine that woke to help against the crisis...
    Guardian,
    /// ...or that turned on everyone instead.
    Berserk,
}

/// What stands between you and a sleeping one.
struct Quarrel<'a> {
    rivals: bool,
    grudge: Option<(&'static str, &'static str)>,
    broken: &'a [Place],
    /// The only ones who broke its rule are your subjects.
    subject: bool,
}

/// What you did to it that it still holds against you: the words, and what to expect. An
/// insult counts while it costs you enough for an order (-99); the others give it the right to
/// attack for as long as they last.
fn grudge(f: &GFallen, base: &str) -> Option<(&'static str, &'static str)> {
    let it = base == "machine";
    let has = |m: &str| f.opinions.iter().find(|o| o.modifier == m);
    if has("opinion_refused_fallen_empire_demand").is_some() {
        Some(if it {
            ("You refused its order.", "It may attack you any time.")
        } else {
            ("You refused their order.", "They may attack you any time.")
        })
    } else if has("opinion_angered_fallen_machine_empire").is_some()
        || has("opinion_majorly_failed_fallen_empire_task").is_some()
    {
        Some(if it {
            ("You broke its ban.", "It may attack you any time.")
        } else {
            ("You broke your word.", "They may attack you any time.")
        })
    } else if has("opinion_insult").is_some_and(|o| o.value.is_none_or(|v| v < -99.0)) {
        Some((
            if it {
                "You insulted it."
            } else {
                "You insulted them."
            },
            "Expect an order any month, until the insult fades.",
        ))
    } else {
        None
    }
}

/// The one rule on the front: broken, or the first thing never to do.
fn rule(
    cx: &Ctx,
    me: &Me,
    base: &str,
    up: Option<Up>,
    kd: &Kind,
    q: &Quarrel,
    risky: &[Place],
) -> Rule {
    let it = base == "machine";
    if let Some(up) = up {
        let (text, why) = match (up, base, kd.terms) {
            (Up::Master, _, t) => ("You are their subject.", t.unwrap_or_default().into()),
            (Up::Guardian, _, _) => ("Leave it be.", "It has no quarrel with you.".into()),
            (Up::Berserk, _, _) => (
                "There is no giving in.",
                "It takes no subjects and accepts no surrender.".into(),
            ),
            (Up::Free, "hive_war", _) => ("Expect a war for sport.", SPORT.into()),
            (Up::Free, _, Some(t)) => (
                "Expect a war to make you their subject.",
                format!("{t} You can’t be absorbed."),
            ),
            (Up::Free, _, None) => (
                "There is no giving in.",
                "They take no subjects and accept no surrender. The best you can get is a draw."
                    .into(),
            ),
        };
        return Rule {
            head: "What now",
            text: text.into(),
            why: Some(why).filter(|w: &String| !w.is_empty()),
            places: Vec::new(),
        };
    }
    let angry = if it {
        "You made it angry"
    } else {
        "You made them angry"
    };
    if let Some((text, why)) = q.grudge {
        return Rule {
            head: angry,
            text: text.into(),
            why: Some(why.into()),
            places: q.broken.to_vec(),
        };
    }
    if !q.broken.is_empty() {
        let n: Vec<String> = q.broken.iter().map(|p| p.name.clone()).collect();
        return Rule {
            head: "You broke their rule",
            text: if base == "xenophobe" {
                format!(
                    "{} {} right next to them.",
                    names(&n),
                    if n.len() == 1 { "sits" } else { "sit" }
                )
            } else {
                format!(
                    "{} {}, {}.",
                    if q.subject {
                        "Your subject holds"
                    } else {
                        "You hold"
                    },
                    names(&n),
                    if n.len() == 1 {
                        "a Holy World"
                    } else {
                        "all Holy Worlds"
                    }
                )
            },
            why: Some("Leave, or expect an order any month.".into()),
            places: q.broken.to_vec(),
        };
    }
    if q.rivals {
        return Rule {
            head: angry,
            text: "You are their rival.".into(),
            why: Some("End the rivalry, or expect an order any month.".into()),
            places: Vec::new(),
        };
    }
    let (text, why) = match base {
        "xenophobe" => (
            "Don’t claim a system next to them.",
            Some(if risky.is_empty() && cx.fog.is_some() {
                "Even an outpost counts. You haven’t explored their border yet, so look before you claim."
            } else {
                "Even an outpost counts."
            }),
        ),
        "spiritualist" if !me.zarqlan => (
            "Don’t settle a Holy World.",
            risky
                .is_empty()
                .then_some("You haven’t found any yet. Check a world before you settle it."),
        ),
        "materialist" => (
            "Don’t take the Cosmogenesis path.",
            Some("That path digs up their secrets."),
        ),
        "machine" if !me.machine => (
            "Don’t break its ban.",
            Some("Turn down its requests and it may ban you from wars for 20 years, or from settling for 10. Wait it out."),
        ),
        "machine" => ("Don’t insult it.", None),
        b if is_hive(b) && all_three(cx) => (
            "Don’t fly a ship into Last Thought.",
            Some("It lies between the three pieces. Leave when they warn you. Stay, and all three may attack."),
        ),
        _ => ("Don’t insult them or call them a rival.", None),
    };
    Rule {
        head: "Rule number one",
        text: text.into(),
        why: why.map(String::from),
        places: risky.to_vec(),
    }
}

/// The three hive fragments still stand, as far as you know: only together do they guard the
/// system between them.
fn all_three(cx: &Ctx) -> bool {
    cx.fog.is_some()
        || cx
            .g
            .countries
            .values()
            .filter(|c| is_fallen(&c.kind) && is_hive(base_of(c)))
            .count()
            >= 3
}

/// The last tab.
#[allow(clippy::too_many_arguments)]
fn back(
    cx: &Ctx,
    me: &Me,
    base: &str,
    up: Option<Up>,
    kd: &Kind,
    f: &GFallen,
    id: u64,
    fleet: &str,
    slaves: Option<f64>,
    fight: Option<&Creature>,
    broken: bool,
    rivals: bool,
) -> Vec<Note> {
    let it = base == "machine";
    let mut v: Vec<Note> = Vec::new();
    let mut add = |t: &str, x: String| v.push(Note { t: t.into(), v: x });
    if let Some(up) = up {
        match (up, base, kd.terms) {
            (Up::Master, _, t) => {
                if let Some(t) = t {
                    add("As their subject", format!("{t} You can’t be absorbed."));
                }
                add(
                    "Break free",
                    format!("You would have to beat {fleet}. It gets easier as they weaken."),
                );
            }
            (Up::Guardian, _, _) => add("Leave it be", "It has no quarrel with you.".into()),
            (Up::Berserk, _, _) => add(
                "No deal",
                format!("It accepts no surrender. It has {fleet}."),
            ),
            (Up::Free, "hive_war", _) => {
                add(
                    "If you lose",
                    "You keep every world. The harder you fought, the bigger the gift they send afterwards.".into(),
                );
                add("If you fight", format!("They come for you with {fleet}."));
            }
            (Up::Free, _, Some(t)) => {
                add(
                    "If you give in",
                    format!("Surrender in that war and you become their subject. {t} You can’t be absorbed."),
                );
                add("If you fight", format!("They come for you with {fleet}."));
            }
            (Up::Free, _, None) => add(
                "No deal",
                format!(
                    "They accept no surrender: the best you can get is a draw. They have {fleet}."
                ),
            ),
        }
    } else {
        // what else angers them, past the rule on the front
        let front = matches!(base, "xenophile" | "other")
            || (is_hive(base) && !all_three(cx))
            || (base == "spiritualist" && me.zarqlan);
        let mut also: Vec<String> = Vec::new();
        if !(front || it && me.machine) {
            also.push(if it { "insulting it" } else { "insulting them" }.into());
        }
        if !it {
            also.push("claiming their systems".into());
            if !front && !rivals {
                also.push("calling them a rival".into());
            }
        }
        if base == "materialist" {
            also.push("researching fallen empire technology".into());
        }
        let mut more = match also.split_last() {
            Some((last, [])) => vec![format!("{}.", capital(last))],
            Some((last, rest)) => vec![format!("{} or {last}.", capital(&rest.join(", ")))],
            None => Vec::new(),
        };
        if base == "spiritualist" {
            more.push("Destroying a Holy World is worse: they wake that same week and go to war with whoever did it.".into());
        } else if is_hive(base) && all_three(cx) {
            more.push("Attack one of the three pieces and all three fight back.".into());
        }
        if !more.is_empty() {
            add(
                if it {
                    "Also angers it"
                } else {
                    "Also angers them"
                },
                more.join(" "),
            );
        }
        if base == "materialist" || me.cosmogenesis {
            add(
                "The Cosmogenesis path",
                "Every step costs you with all fallen empires. At its last level every sleeping one declares war on you at once.".into(),
            );
        }
        let exact = cx.pword(id).is_none();
        // losing the war they start over an order
        let lost = if it || me.gestalt {
            ""
        } else {
            " Lose that war and they also kill your ruler."
        };
        let refused = f
            .opinions
            .iter()
            .any(|o| o.modifier == "opinion_refused_fallen_empire_demand");
        if refused {
            add(
                if it {
                    "If it attacks"
                } else {
                    "If they attack"
                },
                format!("You face {fleet}.{lost}"),
            );
        } else if f.flags.iter().any(|x| x == "fallen_empire_lost_war") {
            add(
                "No more orders",
                if it {
                    "It has lost a war, so it no longer orders anyone around."
                } else {
                    "They have lost a war, so they no longer order anyone around."
                }
                .into(),
            );
        } else if exact && cx.power_of(id) <= DEMAND_FLEET {
            add(
                "No orders for now",
                if it {
                    "Under 100k fleet power, it is too weak to order anyone around."
                } else {
                    "Under 100k fleet power, they are too weak to order anyone around."
                }
                .into(),
            );
        } else {
            let ai = !me.gestalt
                && !me.mechanical
                && cx.has_tech(cx.me, "tech_synthetic_workers")
                && policy(cx, "artificial_intelligence_policy").is_some_and(|p| p != "ai_outlawed");
            let cruel = !me.gestalt
                && !me.purifier
                && (policy(cx, "slavery").is_some_and(|p| p != "slavery_not_allowed")
                    || policy(cx, "purge").is_some_and(|p| p == "purge_allowed"));
            // a rivalry alone brings the plain order, not the one about their rule
            let plain = rivals && !broken;
            let shame = |also: &str| {
                format!(
                    "For 10 years {}, and your people are less happy.",
                    if me.cosmogenesis {
                        format!("your research {also}runs at half speed")
                    } else {
                        format!("you {also}earn a third less influence")
                    }
                )
            };
            let (say, lose) = match base {
                "xenophobe" if !plain => (
                    "Leave every system next to us.",
                    format!("You and your subjects lose every colony and starbase there. Only a capital world is spared. {}", shame("also ")),
                ),
                "spiritualist" if !plain && !me.zarqlan => (
                    "Leave our Holy Worlds.",
                    format!("Every colony you have on one is destroyed. {}", shame("also ")),
                ),
                "spiritualist" if ai => (
                    "Ban thinking machines.",
                    format!("AI becomes illegal in your empire. {}", shame("also ")),
                ),
                "xenophile" if cruel => (
                    "End your slavery and purging.",
                    format!("Both become illegal, for you and your subjects. {}", shame("also ")),
                ),
                _ => ("Bow to us.", shame("")),
            };
            add(
                if it {
                    "Then it gives an order"
                } else {
                    "Then they give an order"
                },
                format!("“{say}”"),
            );
            add("If you obey", lose);
            add(
                "If you refuse",
                format!("{} may attack.{lost}", capital(fleet)),
            );
        }
    }
    let bring: Vec<String> = fight
        .map(|c| {
            c.hit_with
                .iter()
                .filter(|h| h.have && h.value > 1.0)
                .take(2)
                .map(|h| h.label.to_lowercase())
                .collect()
        })
        .unwrap_or_default();
    add(
        "In a fight",
        format!(
            "{}{}",
            match (up.is_some(), it) {
                (true, true) => "It builds new ships now, so strike hard or wait for it to weaken.",
                (true, false) => "They build new ships now, so strike hard or wait for them to weaken.",
                (false, true) => "While it sleeps, it barely replaces lost ships: one small fleet every 10 years at most, only in peace, and only once it is below 100k.",
                (false, false) => "While they sleep, they barely replace lost ships: one small fleet every 10 years at most, only in peace, and only once they are below 100k.",
            },
            if bring.is_empty() {
                String::new()
            } else {
                format!(" Bring {}.", names(&bring))
            }
        ),
    );
    add(
        if it {
            "How it treats others"
        } else {
            "How they treat others"
        },
        match slaves.filter(|_| base == "xenophobe") {
            Some(s) => format!(
                "{} of their people are slaves, and killing off a species is legal.",
                if (0.45..0.55).contains(&s) {
                    "Half".into()
                } else {
                    format!("{:.0}%", s * 100.0)
                }
            ),
            None => kd.others[1].into(),
        },
    );
    if up.is_none() {
        let weak = cx.our_power < 100_000.0;
        let gifts = match base {
            "spiritualist" | "materialist" | "xenophile" if weak => "If they like you, they may send resources, a research boost, a rare technology or, later on, warships. Say yes: refusing offends them.",
            "machine" if weak => "Now and then it may send resources, a research boost, a rare technology or, later on, warships, more often if you do its tasks. Refusing offends it.",
            "spiritualist" | "materialist" | "xenophile" => "No gifts: they only help the weak, and your fleet is past 100k.",
            "machine" => "No gifts: it only helps the weak, and your fleet is past 100k.",
            b if is_hive(b) => "No gifts. They set you odd tasks, and finishing them earns goodwill.",
            _ => "No gifts, no trade, no requests.",
        };
        add(
            "Favours",
            match kd.asks {
                Some(a) => format!("{gifts} {a}"),
                None => gifts.into(),
            },
        );
    }
    v
}

impl FallenCard {
    /// Fills in everything about waking: the two lines on the front and the tab.
    #[allow(clippy::too_many_arguments)]
    fn with_waking(
        mut self,
        cx: &Ctx,
        st: &Stage,
        base: &str,
        id: u64,
        f: &GFallen,
        berserk: bool,
        since: Option<i64>,
        kd: &Kind,
    ) -> Self {
        let line = |icon, t, b: String, v: Option<String>, tone| Line {
            icon,
            t,
            b,
            v,
            tone,
        };
        let it = base == "machine";
        if self.mood == "awake" {
            let fade = since.map(|y| y + FADE_YEARS);
            let now = cx.year as i64;
            self.short.push(line(
                "eye",
                "Awake",
                since.map_or("Yes".into(), |y| format!("Since {y}")),
                None,
                "",
            ));
            if it && !berserk {
                self.short.push(line(
                    "clock",
                    "Until",
                    "The crisis is beaten".into(),
                    Some("Then it shuts itself down and leaves its worlds empty.".into()),
                    "",
                ));
                self.wake.then = vec![
                    "It shuts itself down once the crisis is beaten, and leaves its worlds empty."
                        .into(),
                ];
                return self;
            }
            self.short.push(line(
                "clock",
                "Weaker",
                fade.map_or("After 20 years".into(), |y| format!("From {y}")),
                Some(if it {
                    "Slowly, and faster the more worlds it holds.".into()
                } else {
                    "Slowly, and faster the more worlds they and their subjects hold.".into()
                }),
                "",
            ));
            if let (Some(s), Some(y)) = (since, fade) {
                self.wake.facts = vec![
                    Note {
                        t: format!("Woke up in {s}"),
                        v: "With a big new fleet".into(),
                    },
                    Note {
                        t: format!("Full strength until {y}"),
                        v: if y > now {
                            format!(
                                "{} more year{}",
                                y - now,
                                if y - now == 1 { "" } else { "s" }
                            )
                        } else {
                            "That is over".into()
                        },
                    },
                ];
            }
            self.wake.then = vec![strongest(fade, now, it)];
            return self;
        }

        // ---- by themselves
        let cosmo = f.flags.iter().any(|x| x == "cosmogenesis_fe_empire");
        let lead =
            cx.g.strongest_fragment
                .filter(|_| is_hive(base))
                .map(|x| (x == id, x));
        let vague = cx.pword(id).is_some();
        let late = st.end.is_some_and(|e| cx.year >= e);
        if !it && !cosmo && !st.spent {
            let at_war = cx.report.empires.as_ref().is_some_and(|e| {
                e.wars
                    .iter()
                    .any(|x| x.attackers.iter().chain(&x.defenders).any(|s| s.id == id))
            });
            let mut chk = |t: String, v: String, ok| self.wake.checks.push(Check { t, v, ok });
            if let Some(e) = st.end {
                let n = (e - cx.year).ceil() as i64;
                chk(
                    format!("The year {}", e as i64),
                    if late {
                        "It has come".into()
                    } else {
                        format!("{n} year{} to go", if n == 1 { "" } else { "s" })
                    },
                    Some(late),
                );
            }
            chk(
                "An empire past 70k, or a federation past 90k".into(),
                st.strong.1.clone(),
                st.strong.0,
            );
            chk(
                "Their own fleet is over 60k".into(),
                if vague {
                    "Your intel can’t tell".into()
                } else {
                    format!("It is {}", k(cx.power_of(id)))
                },
                (!vague).then_some(cx.power_of(id) > WAKE_FLEET),
            );
            chk(
                "They are at peace".into(),
                if at_war {
                    "They are at war"
                } else {
                    "They are"
                }
                .into(),
                Some(!at_war),
            );
            if is_hive(base) {
                match lead {
                    Some((true, _)) => chk(
                        "They lead the three pieces".into(),
                        "They do".into(),
                        Some(true),
                    ),
                    Some((false, x)) => chk(
                        "They lead the three pieces".into(),
                        format!("{} does", cx.ename(Some(x))),
                        Some(false),
                    ),
                    None => chk(
                        "They lead the three pieces".into(),
                        "Nothing in the game shows it".into(),
                        None,
                    ),
                }
            }
            let leads = matches!(lead, Some((true, _)));
            self.wake.odds = Some(if st.taken {
                "Someone holds a fallen empire’s world. That makes the others ten times as likely to wake.".into()
            } else {
                format!(
                    "Even then it isn’t certain: about {} every 10 years.{}",
                    odds(st.decade(leads)),
                    match cx.g.last_thought_guards {
                        Some(0) if leads =>
                            " The guards at Last Thought are gone, which makes it far more likely.",
                        Some(_) if leads =>
                            " Destroy the guards at Last Thought and they wake ten times sooner.",
                        _ => "",
                    }
                )
            });
        }
        let all = |x| self.wake.checks.iter().all(|c| c.ok == x);
        let (big, by) = if it {
            (
                ["NEVER".into(), "by itself".to_string()],
                "Never".to_string(),
            )
        } else if cosmo {
            (
                ["NEVER".into(), "by themselves".to_string()],
                "Never".to_string(),
            )
        } else if st.spent {
            (
                [
                    "NEVER".into(),
                    "by themselves: another one already has".to_string(),
                ],
                "Not any more, another one already has".to_string(),
            )
        } else if let (Some(e), false) = (st.end, late) {
            (
                [
                    format!("{}", e as i64),
                    "is the soonest they wake by themselves".to_string(),
                ],
                format!("From {}", e as i64),
            )
        } else if all(Some(true)) {
            (
                ["ANY YEAR".into(), "from now on".to_string()],
                "Any year, from now on".to_string(),
            )
        } else if self.wake.checks.iter().any(|c| c.ok == Some(false)) {
            (
                ["NOT YET".into(), "something is missing".to_string()],
                "Not yet, something is missing".to_string(),
            )
        } else {
            (
                ["MAYBE".into(), "your intel can’t tell".to_string()],
                "Maybe already".to_string(),
            )
        };
        self.wake.big = Some(big);
        self.short.push(line(
            "clock",
            if it { "By itself" } else { "By themselves" },
            by,
            None,
            "",
        ));

        // ---- early, or some other way
        let guardian = |b: &str| matches!(b, "materialist" | "xenophile" | "hive_war");
        let sleeping: Vec<&str> =
            cx.g.countries
                .iter()
                .filter(|(i, c)| {
                    c.kind == "fallen_empire" && (cx.fog.is_some() || cx.power_of(**i) > WAKE_FLEET)
                })
                .map(|(_, c)| base_of(c))
                .collect();
        let picked = f.flags.iter().any(|x| x == "sleepers_awake_ancient_rival");
        let (w, tone, why) = if picked {
            (
                "YES",
                "bad",
                "They were picked as the rival of the one that woke, and usually follow within 10 years."
                    .to_string(),
            )
        } else if base == "spiritualist" && !cosmo {
            (
                "YES",
                "bad",
                "If anyone ruins a Holy World, they wake that same week.".to_string(),
            )
        } else if guardian(base) && !st.guarded {
            // one of the willing in 60 of 100 crises; in 15 more all are called, but the first
            // to stir is the only one that wakes
            let n = sleeping.iter().filter(|b| guardian(b)).count().max(1);
            (
                "YES",
                "",
                if cx.fog.is_some() {
                    "If a galactic crisis starts, they may wake to help, 5 to 10 years in."
                        .to_string()
                } else {
                    format!(
                        "If a galactic crisis starts: about {} that they wake to help, 5 to 10 years in.",
                        odds(75.0 / n as f64)
                    )
                },
            )
        } else if it {
            (
                "NO",
                "good",
                "It only wakes for the Contingency, one of the crises that can end a game."
                    .to_string(),
            )
        } else if matches!(lead, Some((false, _))) {
            (
                "NO",
                "good",
                "Another piece leads the three. When that one wakes, it swallows the other two."
                    .to_string(),
            )
        } else if !st.war_in_heaven || st.count < 2 {
            ("NO", "good", "Nothing else wakes them.".to_string())
        } else if st.spent && cx.fog.is_some() {
            (
                "HARDLY",
                "good",
                "Only if they were picked as the rival of the one that woke.".to_string(),
            )
        } else if st.spent {
            (
                "NO",
                "good",
                "One has already woken, and they weren’t picked as its rival.".to_string(),
            )
        } else {
            (
                "HARDLY",
                "good",
                "Only if another one wakes first, and they are picked as its rival.".to_string(),
            )
        };
        let other = late || st.spent;
        self.short.push(line(
            "fire",
            if other { "Another way?" } else { "Earlier?" },
            format!("{}.", capital(&w.to_lowercase())),
            Some(why.clone()),
            tone,
        ));
        self.wake.early = Some(Early {
            ask: match (other, it) {
                (true, true) => "Can something else wake it?",
                (true, false) => "Can something else wake them?",
                (false, true) => "Can it wake early?",
                (false, false) => "Can they wake early?",
            },
            w,
            line: why,
            tone,
        });

        // ---- and then
        self.wake.then = if it {
            let flag = |x: &str| f.flags.iter().any(|y| y == x);
            vec![if flag("fallen_machine_empire_awaken_1") {
                kd.up_line.to_string()
            } else if flag("fallen_machine_empire_awaken_2") {
                "In this game it turns on everyone, you included.".into()
            } else {
                "Two times in three it helps everyone fight the crisis, then shuts itself down. Otherwise it attacks everyone.".into()
            }]
        } else {
            vec![
                match kd.terms.filter(|_| base != "hive_war") {
                    Some(t) => format!("{} {t}", kd.up_line),
                    None if base == "hive_war" => format!("{} {SPORT}", kd.up_line),
                    None => kd.up_line.into(),
                },
                strongest(None, 0, false),
            ]
        };
        self
    }
}

/// The game's decadence: nothing for the first years awake, then a slow slide.
fn strongest(fade: Option<i64>, now: i64, it: bool) -> String {
    let them = if it { "it" } else { "them" };
    let later = "so a war you’d lose today may be winnable later.";
    match fade {
        Some(y) if y <= now => {
            format!("Since {y} the game has been slowly wearing {them} down, {later}")
        }
        Some(y) => format!(
            "Until {y} nothing weakens {them}. After that the game slowly wears {them} down, {later}"
        ),
        None => format!(
            "For their first 20 years nothing weakens {them}. After that the game slowly wears {them} down, {later}"
        ),
    }
}

fn log(me: &Me, f: &GFallen) -> Vec<Log> {
    let mut v: Vec<(String, Log)> = f
        .opinions
        .iter()
        .filter_map(|o| {
            let t = match o.modifier.as_str() {
                "opinion_fallen_empire_gift" => "They gave you a gift",
                "opinion_spurned_fallen_empire_gift" => "You refused their gift",
                "opinion_accepted_fallen_empire_request" => "You did what they asked",
                "opinion_refused_fallen_empire_request" => "You refused their request",
                "opinion_accepted_fallen_empire_demand" => "You obeyed their order",
                "opinion_refused_fallen_empire_demand" => "You refused their order",
                "opinion_completed_fallen_empire_task" => "You finished their task",
                "opinion_refused_fallen_empire_task" => "You refused their task",
                "opinion_failed_fallen_empire_task" => "You failed their task",
                "opinion_majorly_failed_fallen_empire_task" => "You broke your word on their task",
                "opinion_angered_fallen_machine_empire" => "You broke its order",
                "opinion_gift_given" => "You sent them a gift",
                "opinion_insult" => "You insulted them",
                _ => return None,
            };
            let date = o.date.clone().unwrap_or_default();
            Some((
                date.clone(),
                Log {
                    t: t.into(),
                    date: day_text(&date),
                },
            ))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out: Vec<Log> = Vec::new();
    // a task you hold from it: its country carries the "origin" flag, yours the task's
    for (task, text) in [
        ("fe_task_no_wars", "Their order: start no wars"),
        ("fe_task_no_colonies", "Their order: found no colonies"),
        (
            "fe_task_colonize_planet",
            "Their task: settle the world they named",
        ),
        (
            "fe_task_attack_empire",
            "Their task: attack the empire they named",
        ),
        (
            "fe_task_stop_robots",
            "Their task: make another empire ban AI",
        ),
        (
            "fe_task_stop_atrocity",
            "Their task: stop another empire’s purging",
        ),
    ] {
        let origin = format!("{task}_origin");
        if f.flags.contains(&origin) && me.flags.iter().any(|x| x == task) {
            out.push(Log {
                t: text.into(),
                date: "Still open".into(),
            });
        }
    }
    out.extend(v.into_iter().map(|x| x.1));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage_with(hurry: bool, count: usize) -> Stage {
        Stage {
            end: Some(2425.0),
            spent: false,
            guarded: false,
            strong: (Some(true), String::new()),
            hurry,
            taken: false,
            unguarded: false,
            count,
            war_in_heaven: true,
        }
    }

    #[test]
    fn the_wait_follows_the_games_multipliers() {
        assert_eq!(stage_with(false, 1).wait(false), 50.0);
        assert_eq!(stage_with(false, 2).wait(false), 75.0);
        assert_eq!(stage_with(false, 3).wait(false), 100.0);
        assert_eq!(stage_with(true, 8).wait(false), 62.5);
        let open = Stage {
            unguarded: true,
            ..stage_with(false, 8)
        };
        assert!((open.wait(true) - 12.5).abs() < 1e-9, "only the hive");
        assert_eq!(open.wait(false), 125.0);
        // half of them have gone off by the mean time
        assert!((stage_with(true, 1).decade(false) - 24.2).abs() < 0.1);
    }

    #[test]
    fn a_grudge_shows_until_it_fades() {
        let with = |m: &str, v: f64, base: &str| {
            grudge(
                &GFallen {
                    opinions: vec![stellaris_save::extract::galaxy::GOpinion {
                        modifier: m.into(),
                        date: None,
                        value: Some(v),
                    }],
                    ..Default::default()
                },
                base,
            )
            .map(|g| g.0)
        };
        assert_eq!(
            with("opinion_insult", -180.0, "machine"),
            Some("You insulted it.")
        );
        assert_eq!(with("opinion_insult", -60.0, "xenophile"), None);
        assert_eq!(
            with("opinion_refused_fallen_empire_demand", -20.0, "xenophobe"),
            Some("You refused their order.")
        );
        assert_eq!(with("opinion_fallen_empire_gift", 40.0, "xenophile"), None);
    }

    #[test]
    fn kinds_come_from_the_personality_and_the_fragments_flag() {
        let of = |p: &str, flag: Option<&str>| {
            base_of(&GCountry {
                kind: "fallen_empire".into(),
                personality: Some(p.into()),
                fallen: Some(GFallen {
                    flags: flag.into_iter().map(String::from).collect(),
                    ..Default::default()
                }),
                ..Default::default()
            })
        };
        assert_eq!(of("fallen_empire_xenophobe", None), "xenophobe");
        assert_eq!(of("awakened_fallen_empire_xenophile", None), "xenophile");
        assert_eq!(
            of("fallen_empire_hive_mind", Some("fallen_empire_hive_war")),
            "hive_war"
        );
        assert_eq!(
            of("awakened_fallen_empire_hive_mind_growth", None),
            "hive_growth"
        );
        assert_eq!(of("berserk_fallen_empire_machine", None), "machine");
        assert_eq!(of("something_a_mod_added", None), "other");
    }

    #[test]
    fn odds_read_the_way_people_say_them() {
        assert_eq!(odds(35.0), "1 in 3");
        assert_eq!(odds(75.0), "3 in 4");
        assert_eq!(odds(94.0), "9 in 10");
        assert_eq!(odds(5.4), "1 in 20");
        assert_eq!(odds(43.8), "2 in 5");
    }

    #[test]
    fn names_join_as_a_sentence() {
        let n = |v: &[&str]| names(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(n(&["Sol"]), "Sol");
        assert_eq!(n(&["Sol", "Vega"]), "Sol and Vega");
        assert_eq!(n(&["A", "B", "C", "D", "E"]), "A, B, C and 2 more");
    }
}
