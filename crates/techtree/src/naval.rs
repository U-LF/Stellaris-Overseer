//! Naval capacity: how much the empire's warships may use before their upkeep
//! rises.
//!
//! Saves keep what is in use (`used_naval_capacity`) but not the maximum, so it
//! is worked out as the game does: (`NAVAL_CAPACITY_BASE` + every
//! `country_naval_cap_add`) × (1 + every `country_naval_cap_mult`) × the
//! galaxy's naval capacity setting, within 0 and `NAVAL_CAPACITY_MAX`.
//!
//! The bonuses come from the empire's techs, traditions, perks, civics, ethics,
//! policies, edicts, timed modifiers and council (see [`crate::mods`]); from
//! what it holds many of: jobs (per 100 effective workforce), starbase modules
//! and buildings, planet buildings and megastructures; from the difficulty
//! setting; and a penalty while a naval council seat is empty.
//!
//! (`navy_coverage` in the save is not this: it is navy size ÷ empire sprawl,
//! the "Naval Coverage" of Power Projection.)

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_core::ids::LeaderId;
use stellaris_gamedata::cond::{nomadic, Cond, Evaluator, Tri, NOMAD_ORIGINS};
use stellaris_gamedata::modifiers::{HeldMods, Triggered};
use stellaris_gamedata::GameData;
use stellaris_save::Snapshot;

use crate::mods;

pub const ADD: &str = "country_naval_cap_add";
pub const MULT: &str = "country_naval_cap_mult";

/// Council seats whose councilor the game requires for full naval capacity
/// (`COUNCIL_NAVAL_POSITIONS` in common/defines; that list is not a number, so
/// it is written here).
const NAVAL_POSITIONS: &[&str] = &[
    "councilor_gestalt_legion",
    "councilor_defense",
    "councilor_defense_nomadic",
];

/// Workforce that makes one job: a job's modifiers count once per 100 workforce.
const JOB_WORKFORCE: f64 = 100.0;

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct NavalSource {
    /// base, tech, tradition, perk, civic, ethic, authority, policy, edict,
    /// empire, council, job, starbase_module, starbase_building, building,
    /// megastructure, difficulty, vacant_seat
    pub kind: String,
    pub key: String,
    /// How many there are (jobs of 100 workforce, modules, buildings; for the
    /// AI's difficulty bonus, the share of it that applies so far).
    pub count: f64,
    /// Naval capacity it adds.
    pub add: f64,
    /// Fraction it adds to the multiplier (0.15 = +15%).
    pub mult: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct NavalCapacity {
    pub used: Option<f64>,
    pub base: f64,
    /// Σ flat bonuses, the base not included.
    pub add: f64,
    /// Σ percentage bonuses (0.4 = +40%).
    pub mult: f64,
    /// The galaxy's naval capacity setting.
    pub galaxy_mult: f64,
    /// (base + add) × (1 + mult) × galaxy_mult, within 0 and NAVAL_CAPACITY_MAX.
    pub max: f64,
    /// Every source, the base first, then largest effect first.
    pub sources: Vec<NavalSource>,
    /// Bonuses that might apply but can't be settled from the save (a
    /// condition about something it doesn't record, or a size set by a planet
    /// modifier), so are not counted.
    pub unknown: Vec<String>,
}

pub fn naval_capacity(snap: &Snapshot, game: &GameData) -> NavalCapacity {
    let ctx = Ctx::new(snap, game);
    let facts = mods::empire_facts(snap);
    let ev = Evaluator::new(&game.triggers, &facts, None);
    let em = mods::empire_modifiers(snap, game);
    let def = |k: &str, d: f64| game.world.defines.get(k).copied().unwrap_or(d);

    let mut rows: BTreeMap<(String, String), NavalSource> = BTreeMap::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut put = |kind: &str, key: &str, count: f64, add: f64, mult: f64| {
        if add == 0.0 && mult == 0.0 {
            return;
        }
        let r = rows
            .entry((kind.to_string(), key.to_string()))
            .or_insert_with(|| NavalSource {
                kind: kind.to_string(),
                key: key.to_string(),
                ..Default::default()
            });
        r.count += count;
        r.add += add;
        r.mult += mult;
    };

    // techs, traditions, perks, civics, ethics, authority, policies, edicts,
    // timed modifiers and the council
    for s in &em.sources {
        let get = |k: &str| {
            s.fields
                .iter()
                .filter(|(f, _)| f == k)
                .map(|(_, v)| v * s.times)
                .sum::<f64>()
        };
        put(s.kind, &s.key, 0.0, get(ADD), get(MULT));
    }

    for p in &snap.planets {
        let body = p
            .planet_id
            .as_ref()
            .and_then(|id| snap.territory.iter().find(|b| b.id == *id));
        let place = Place::Planet {
            deposits: body.map(|b| b.deposits.as_slice()).unwrap_or(&[]),
            modifiers: body.map(|b| b.modifiers.as_slice()).unwrap_or(&[]),
            buildings: &p.buildings,
            zones: p
                .districts
                .iter()
                .flat_map(|d| d.slots.iter())
                .filter_map(|z| z.zone.as_ref().map(|z| z.zone.as_str()))
                .collect(),
            governor: p.governor.as_ref(),
        };
        // a job's bonuses count once per 100 effective workforce: the pops in
        // it plus what modifiers add or take away (`bonus_workforce`)
        for j in &p.jobs {
            let Some(h) = game.modifiers.held.get(&format!("job:{}", j.job)) else {
                continue;
            };
            let pops = j.workforce.unwrap_or(0.0);
            if pops <= 0.0 {
                continue;
            }
            let n = (pops + j.bonus_workforce.unwrap_or(0.0)).max(0.0) / JOB_WORKFORCE;
            let (a, m) = held_effect(h, n, &place, &ctx, &ev, &mut |why| {
                note(&mut unknown, format!("job_{}: {why}", j.job))
            });
            put("job", &j.job, n, a, m);
        }
        for b in &p.buildings {
            if let Some(h) = game.modifiers.held.get(&format!("building:{b}")) {
                let (a, m) = held_effect(h, 1.0, &place, &ctx, &ev, &mut |why| {
                    note(&mut unknown, format!("{b}: {why}"))
                });
                put("building", b, 1.0, a, m);
            }
        }
    }

    // starbases: modules and buildings, each checked on its own starbase
    for sb in &snap.starbases {
        let place = Place::Starbase(&sb.buildings);
        for (kind, list) in [
            ("starbase_module", &sb.modules),
            ("starbase_building", &sb.buildings),
        ] {
            for x in list {
                if let Some(h) = game.modifiers.held.get(&format!("{kind}:{x}")) {
                    let (a, m) = held_effect(h, 1.0, &place, &ctx, &ev, &mut |why| {
                        note(&mut unknown, format!("{x}: {why}"))
                    });
                    put(kind, x, 1.0, a, m);
                }
            }
        }
    }

    for mg in &snap.megastructures {
        if let Some(h) = game
            .modifiers
            .held
            .get(&format!("megastructure:{}", mg.kind))
        {
            let (a, m) = held_effect(h, 1.0, &Place::Empire, &ctx, &ev, &mut |why| {
                note(&mut unknown, format!("{}: {why}", mg.kind))
            });
            put("megastructure", &mg.kind, 1.0, a, m);
        }
    }

    // difficulty: the AI's bonus for the chosen difficulty, or the player's
    // at the two lowest ones
    if let Some(d) = galaxy(snap, "difficulty") {
        let me = snap.player.country.0;
        let human = snap.human_countries.is_empty() || snap.human_countries.contains(&me);
        let key = if human {
            format!("difficulty_{d}_player")
        } else {
            format!("difficulty_{d}")
        };
        if let Some(f) = game.world.static_modifiers.get(&key) {
            let get = |k: &str| {
                f.iter()
                    .filter(|(x, _)| x == k)
                    .map(|(_, v)| v)
                    .sum::<f64>()
            };
            // with difficulty scaling on, the AI's bonus grows from nothing at
            // the start to full at the mid- or late-game start year
            let k = if human { 1.0 } else { difficulty_scale(snap) };
            put("difficulty", &key, k, get(ADD) * k, get(MULT) * k);
        }
    }

    // federation perks: those for every member, and those for its president
    let me = snap.player.country.0;
    let fed = snap
        .diplomacy
        .federations
        .iter()
        .find(|f| f.members.iter().any(|c| c.0 == me));
    if let Some(f) = fed {
        let president = f.leader.is_some_and(|l| l.0 == me);
        for perk in &f.perks {
            for (kind, on) in [
                ("federation_perk", true),
                ("federation_president_perk", president),
            ] {
                if !on {
                    continue;
                }
                if let Some(h) = game.modifiers.held.get(&format!("{kind}:{perk}")) {
                    let (a, m) = held_effect(h, 1.0, &Place::Empire, &ctx, &ev, &mut |why| {
                        note(&mut unknown, format!("{perk}: {why}"))
                    });
                    put("federation_perk", perk, 1.0, a, m);
                }
            }
        }
    }

    // a naval council seat without a councilor
    for seat in &snap.council {
        if NAVAL_POSITIONS.contains(&seat.position.as_str()) && seat.leader.is_none() {
            put(
                "vacant_seat",
                &seat.position,
                0.0,
                0.0,
                def("NAVAL_CAPACITY_NO_LEADER_PENALTY", -0.25),
            );
        }
    }

    let base = def("NAVAL_CAPACITY_BASE", 50.0);
    let galaxy_mult = galaxy(snap, "naval_capacity_mult")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(1.0);
    let mut sources: Vec<NavalSource> = rows.into_values().collect();
    let add: f64 = sources.iter().map(|s| s.add).sum();
    let mult: f64 = sources.iter().map(|s| s.mult).sum();
    let mut max =
        ((base + add) * (1.0 + mult) * galaxy_mult).clamp(0.0, def("NAVAL_CAPACITY_MAX", 9999.0));
    // a federation's Fleet Contribution law: members give up that share of
    // their naval capacity to the federation's navy (common/federation_laws,
    // "how much Naval Capacity our Members give up"); a president perk can spare
    // the president
    if let Some(f) = fed {
        let share = f
            .laws
            .iter()
            .filter_map(|l| game.world.federation_fleet_contribution.get(l))
            .sum::<f64>();
        if share > 0.0 {
            let president = f.leader.is_some_and(|l| l.0 == me);
            let spared: f64 = if president {
                f.perks
                    .iter()
                    .filter_map(|p| {
                        game.modifiers
                            .held
                            .get(&format!("federation_president_perk:{p}"))
                    })
                    .flat_map(|h| h.fields.iter())
                    .filter(|(k, _)| {
                        k == "country_federation_fleet_contribution_naval_cap_reduction_discount"
                    })
                    .map(|(_, v)| v)
                    .sum::<f64>()
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let give = max * share * (1.0 - spared);
            if give > 0.0 {
                sources.push(NavalSource {
                    kind: "federation_fleet".into(),
                    key: f
                        .laws
                        .iter()
                        .find(|l| game.world.federation_fleet_contribution.contains_key(*l))
                        .cloned()
                        .unwrap_or_default(),
                    count: share,
                    add: -give,
                    mult: 0.0,
                });
                max -= give;
            }
        }
    }
    sources.sort_by(|a, b| {
        let w = |s: &NavalSource| s.add.abs() + s.mult.abs() * (base + add);
        w(b).total_cmp(&w(a)).then_with(|| a.key.cmp(&b.key))
    });
    sources.insert(
        0,
        NavalSource {
            kind: "base".into(),
            key: "NAVAL_CAPACITY_BASE".into(),
            count: 0.0,
            add: base,
            mult: 0.0,
        },
    );
    NavalCapacity {
        used: snap.economy.naval_capacity_used,
        base,
        add,
        mult,
        galaxy_mult,
        max,
        sources,
        unknown,
    }
}

/// A source's name as the game shows it ("Anchorage", "Soldier", "Fleet
/// Supremacy", "Difficulty: Captain", ...).
pub fn source_name(game: &GameData, s: &NavalSource) -> String {
    let loc = |k: &str| game.loc.display(k);
    match s.kind.as_str() {
        "base" => "Base".into(),
        "job" => game.loc.display_any(&[&format!("job_{}", s.key), &s.key]),
        "starbase_module" | "starbase_building" => {
            game.loc.display_any(&[&format!("sm_{}", s.key), &s.key])
        }
        "difficulty" => {
            let d = s
                .key
                .trim_start_matches("difficulty_")
                .trim_end_matches("_player");
            format!("Difficulty: {}", loc(&d.to_uppercase()))
        }
        "vacant_seat" => format!("No {}", loc(&s.key)),
        "federation_fleet" => format!("Federation fleet: {}", loc(&s.key)),
        "federation_perk" => game
            .loc
            .display_any(&[&format!("fed_perk_{}", s.key), &s.key]),
        "building" | "megastructure" => loc(&s.key),
        k => mods::source_name(game, k, &s.key),
    }
}

/// How much of the AI's difficulty bonus applies now (0–1).
fn difficulty_scale(snap: &Snapshot) -> f64 {
    let years = |key: &str| galaxy(snap, key).and_then(|v| v.parse::<f64>().ok());
    let span = match galaxy(snap, "scaling") {
        Some("scaling_mid") => years("mid_game_start"),
        Some("scaling_late") => years("end_game_start"),
        _ => return 1.0,
    };
    let Some(span) = span.filter(|s| *s > 0.0) else {
        return 1.0;
    };
    let date = |d: &str| -> Option<f64> {
        let mut it = d
            .trim_matches('"')
            .split('.')
            .map(|x| x.parse::<f64>().ok());
        let (y, m, dd) = (it.next()??, it.next()??, it.next()??);
        Some(y + (m - 1.0) / 12.0 + (dd - 1.0) / 360.0)
    };
    let start = galaxy(snap, "start_date").and_then(date).unwrap_or(2200.0);
    let now = date(&snap.save.date).unwrap_or(start);
    ((now - start) / span).clamp(0.0, 1.0)
}

fn galaxy<'a>(snap: &'a Snapshot, key: &str) -> Option<&'a str> {
    snap.galaxy
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.trim_matches('"'))
}

fn note(list: &mut Vec<String>, s: String) {
    if !list.contains(&s) {
        list.push(s);
    }
}

/// Where a triggered block is checked.
enum Place<'a> {
    /// The planet a job or building is on: its buildings, zones and governor.
    Planet {
        buildings: &'a [String],
        zones: Vec<&'a str>,
        governor: Option<&'a LeaderId>,
        deposits: &'a [String],
        modifiers: &'a [String],
    },
    /// The starbase a module or building is on: its buildings.
    Starbase(&'a [String]),
    /// The empire itself (megastructures).
    Empire,
}

/// What the save says about the empire that the condition checker doesn't
/// know by itself.
struct Ctx<'a> {
    snap: &'a Snapshot,
    game: &'a GameData,
    /// Traits of every leader the empire has.
    leader_traits: Vec<&'a str>,
    /// Traits of its councilors and ruler.
    councilor_traits: Vec<&'a str>,
    /// The federation it is in.
    federation: Option<&'a stellaris_save::extract::empires::FederationRecord>,
}

impl<'a> Ctx<'a> {
    fn new(snap: &'a Snapshot, game: &'a GameData) -> Self {
        let traits = |id: &LeaderId| -> Vec<&'a str> {
            snap.leaders
                .get(id)
                .map(|l| l.traits.iter().map(|t| t.as_str()).collect())
                .unwrap_or_default()
        };
        let mut councilor_traits: Vec<&str> = snap
            .council
            .iter()
            .filter_map(|c| c.leader.as_ref())
            .flat_map(traits)
            .collect();
        if let Some(r) = snap.ruler.as_ref() {
            councilor_traits.extend(traits(r));
        }
        Ctx {
            snap,
            game,
            leader_traits: snap
                .leaders
                .values()
                // the others are candidates in the recruitment pool
                .filter(|l| l.owned)
                .flat_map(|l| l.traits.iter().map(|t| t.as_str()))
                .collect(),
            councilor_traits,
            federation: snap
                .diplomacy
                .federations
                .iter()
                .find(|f| f.members.iter().any(|c| c.0 == snap.player.country.0)),
        }
    }

    fn leader_has(&self, id: Option<&LeaderId>, t: &str) -> bool {
        id.and_then(|id| self.snap.leaders.get(id))
            .is_some_and(|l| l.traits.iter().any(|x| x == t))
    }

    /// Whether the empire is nomadic: from its techs, else from a nomadic council seat or origin.
    fn nomadic(&self) -> bool {
        let techs = &self.snap.research.researched;
        nomadic(|t| techs.iter().any(|x| x.tech == t)).unwrap_or_else(|| {
            self.snap
                .council
                .iter()
                .any(|c| c.position.contains("nomadic"))
                || self
                    .snap
                    .empire
                    .origin
                    .as_deref()
                    .is_some_and(|o| NOMAD_ORIGINS.contains(&o))
        })
    }

    /// Whether the empire is on a crisis path: only those have crisis levels,
    /// and a path comes with one of these ascension perks
    /// (common/crisis_paths/crisis_path_documentation.txt).
    fn crisis_path(&self) -> bool {
        const PERKS: &[&str] = &[
            "ap_become_the_crisis",
            "ap_cosmogenesis",
            "ap_behemoths",
            "ap_galactic_hyperthermia",
            "ap_force_of_will",
            "ap_defender_of_the_galaxy",
            "ap_defender_of_the_galaxy_nomads",
        ];
        self.snap
            .traditions
            .ascension_perks
            .iter()
            .any(|p| PERKS.contains(&p.as_str()))
    }

    /// The size a `mult = value:...` gives, for the values the game files
    /// define simply enough to work out; None for the rest.
    fn script_value(&self, raw: &str) -> Option<f64> {
        if raw == "colony.modifier:job_soldier_naval_cap_add" && self.snap.ideologies == 0 {
            return Some(0.0);
        }
        // job_researcher_naval_cap_add on a planet comes from a governor with
        // the Academia Recruiter trait and from a crisis path's menace perk
        if raw == "colony.modifier:job_researcher_naval_cap_add"
            && !self
                .leader_traits
                .contains(&"leader_trait_academia_recruiter")
            && !self.crisis_path()
        {
            return Some(0.0);
        }
        let v = raw.strip_prefix("value:")?;
        // scripted_ethics_weight_mult|ETHIC|militarist|: 1, 2 or 3 for the
        // ethic, its fanatic or its absolute form
        if let Some(rest) = v.strip_prefix("scripted_ethics_weight_mult|ETHIC|") {
            let ethic = rest.trim_end_matches('|');
            let has = |k: String| self.snap.empire.ethics.contains(&k);
            return Some(if has(format!("ethic_absolute_{ethic}")) {
                3.0
            } else if has(format!("ethic_fanatic_{ethic}")) {
                2.0
            } else if has(format!("ethic_{ethic}")) {
                1.0
            } else {
                0.0
            });
        }
        // job_soldier_naval_cap_add on a planet comes only from ideology
        // tenets (common/ideologies/tenets): none without ideologies
        if v.is_empty() {
            return None;
        }
        // bellicose_naval_cap: councilors with the Bellicose trait
        if v == "bellicose_naval_cap" {
            return Some(
                self.councilor_traits
                    .iter()
                    .filter(|t| **t == "leader_trait_bellicose")
                    .count() as f64,
            );
        }
        None
    }
}

/// (add, mult) of a held thing, `n` times over: its fixed bonuses plus each
/// triggered block that holds here. A block that may hold but can't be
/// settled, or whose size can't be worked out, is reported through `skip`.
fn held_effect(
    h: &HeldMods,
    n: f64,
    place: &Place,
    ctx: &Ctx,
    ev: &Evaluator,
    skip: &mut dyn FnMut(String),
) -> (f64, f64) {
    let get = |f: &[(String, f64)], k: &str| {
        f.iter()
            .filter(|(x, _)| x == k)
            .map(|(_, v)| v)
            .sum::<f64>()
    };
    let (mut a, mut m) = (get(&h.fields, ADD) * n, get(&h.fields, MULT) * n);
    for t in &h.triggered {
        let (ta, tm) = (get(&t.fields, ADD), get(&t.fields, MULT));
        if ta == 0.0 && tm == 0.0 {
            continue;
        }
        let c = localise(&t.potential, place, ctx, false, 0);
        let o = ev.eval(&c);
        match o.value {
            Tri::No => {}
            Tri::Unknown => skip(format!("depends on {}", o.reasons.join("; "))),
            Tri::Yes => match scale(t, ctx) {
                Some(k) => {
                    a += ta * k * n;
                    m += tm * k * n;
                }
                None => skip(format!(
                    "sized by {}",
                    t.mult_script.as_deref().unwrap_or("a script value")
                )),
            },
        }
    }
    (a, m)
}

fn scale(t: &Triggered, ctx: &Ctx) -> Option<f64> {
    match (&t.mult, &t.mult_script) {
        (_, Some(s)) => ctx.script_value(s),
        (Some(k), None) => Some(*k),
        (None, None) => Some(1.0),
    }
}

fn yes() -> Cond {
    Cond::All(Vec::new())
}

fn no() -> Cond {
    Cond::Leaf {
        key: "always".into(),
        op: "=".into(),
        value: "no".into(),
    }
}

fn tri(t: bool) -> Cond {
    if t {
        yes()
    } else {
        no()
    }
}

/// Undecided, with the condition shown as the reason.
fn open(c: &Cond) -> Cond {
    Cond::Scope {
        key: "?".into(),
        inner: Box::new(c.clone()),
    }
}

/// Every `key = value` directly inside a block.
fn leaves(c: &Cond) -> Vec<(&str, &str)> {
    match c {
        Cond::All(v) => v.iter().flat_map(leaves).collect(),
        Cond::Leaf { key, value, .. } => vec![(key.as_str(), value.trim_matches('"'))],
        _ => Vec::new(),
    }
}

/// A job's, building's or module's condition seen from the empire, with what
/// the save can answer filled in: `owner` scopes are the empire, `exists =
/// owner` holds, scripted triggers are spelled out, and questions about its own
/// planet or starbase (buildings, zones, governor) and about the empire's
/// leaders, nomadism and crisis path are answered. In the planet's or
/// starbase's own scope (`local`) anything else is left undecided.
fn localise(c: &Cond, place: &Place, ctx: &Ctx, local: bool, depth: u8) -> Cond {
    if depth > 12 {
        return open(c);
    }
    let rec = |x: &Cond, local: bool| localise(x, place, ctx, local, depth + 1);
    let map = |v: &[Cond]| v.iter().map(|x| rec(x, local)).collect();
    match c {
        Cond::All(v) => Cond::All(map(v)),
        Cond::Any(v) => Cond::Any(map(v)),
        Cond::NoneOf(v) => Cond::NoneOf(map(v)),
        Cond::NotAll(v) => Cond::NotAll(map(v)),
        Cond::Bare(_) => yes(),
        Cond::Scope { key, inner } => match key.as_str() {
            "owner" | "owner?" => rec(inner, false),
            "colony" | "colony?" | "planet" | "planet?"
                if matches!(place, Place::Planet { .. }) =>
            {
                rec(inner, true)
            }
            "has_zone" => {
                let z = leaves(inner)
                    .into_iter()
                    .find(|(k, _)| *k == "zone")
                    .map(|(_, v)| v);
                match (place, z) {
                    (Place::Planet { zones, .. }, Some(z)) => tri(zones.contains(&z)),
                    _ => open(c),
                }
            }
            "num_zones" => {
                let ls = leaves(inner);
                let ty = ls.iter().find(|(k, _)| *k == "type").map(|(_, v)| *v);
                match (place, ty) {
                    (Place::Planet { zones, .. }, Some(t)) => {
                        let n = zones.iter().filter(|z| **z == t).count() as f64;
                        match inner.as_ref() {
                            Cond::All(v) => {
                                let ok = v.iter().all(|x| match x {
                                    Cond::Leaf { key, op, value } if key == "value" => {
                                        let want = value.parse::<f64>().unwrap_or(1.0);
                                        match op.as_str() {
                                            ">=" => n >= want,
                                            ">" => n > want,
                                            "<" => n < want,
                                            "<=" => n <= want,
                                            _ => n == want,
                                        }
                                    }
                                    _ => true,
                                });
                                tri(ok)
                            }
                            _ => open(c),
                        }
                    }
                    _ => open(c),
                }
            }
            "local_or_sector_governor_has_trait" => {
                let t = leaves(inner)
                    .into_iter()
                    .find(|(k, _)| *k == "TRAIT")
                    .map(|(_, v)| v);
                match (t, place) {
                    (Some(t), _) if !ctx.leader_traits.contains(&t) => no(),
                    (Some(t), Place::Planet { governor, .. }) if ctx.leader_has(*governor, t) => {
                        yes()
                    }
                    _ => open(c),
                }
            }
            "ideology" | "ideology?" if ctx.snap.ideologies == 0 => no(),
            "owner.federation" | "federation" => match ctx.federation {
                None => no(),
                Some(f) => {
                    let ls = leaves(inner);
                    if !ls.is_empty()
                        && ls.len() == leaves_count(inner)
                        && ls.iter().all(|(k, _)| *k == "has_federation_perk")
                    {
                        tri(ls.iter().all(|(_, p)| f.perks.iter().any(|x| x == p)))
                    } else {
                        open(c)
                    }
                }
            },
            "any_owned_leader" => {
                let ls = leaves(inner);
                let traits: Vec<&str> = ls
                    .iter()
                    .filter(|(k, _)| *k == "has_trait")
                    .map(|(_, v)| *v)
                    .collect();
                let councilor = ls.iter().any(|(k, v)| *k == "is_councilor" && *v == "yes");
                let only_known = ls.len() == leaves_count(inner)
                    && ls
                        .iter()
                        .all(|(k, _)| matches!(*k, "has_trait" | "is_councilor"));
                if traits.iter().any(|t| !ctx.leader_traits.contains(t)) {
                    no()
                } else if councilor && only_known {
                    tri(traits.iter().all(|t| ctx.councilor_traits.contains(t)))
                } else {
                    open(c)
                }
            }
            _ if local => open(c),
            _ => c.clone(),
        },
        Cond::Leaf { key, op, value } => {
            let value = value.trim_matches('"');
            match key.as_str() {
                "exists" if value == "owner" => yes(),
                "exists" if matches!(value, "owner.federation" | "federation") => {
                    tri(ctx.federation.is_some())
                }
                "exists"
                    if matches!(place, Place::Planet { .. })
                        && matches!(value, "colony" | "planet") =>
                {
                    yes()
                }
                "has_deposit" if local => match place {
                    Place::Planet { deposits, .. } => tri(deposits.iter().any(|d| d == value)),
                    _ => open(c),
                },
                "has_modifier" if local => match place {
                    Place::Planet { modifiers, .. } => tri(modifiers.iter().any(|d| d == value)),
                    _ => open(c),
                },
                "is_scope_valid" if value == "yes" => yes(),
                "always" => c.clone(),
                "is_nomadic" => tri(ctx.nomadic() == (value == "yes")),
                "has_crisis_level" if !ctx.crisis_path() => no(),
                "has_starbase_building" | "has_building" | "has_active_building" => match place {
                    Place::Starbase(b) if key == "has_starbase_building" => {
                        tri(b.iter().any(|x| x == value))
                    }
                    Place::Planet { buildings, .. } if key != "has_starbase_building" => {
                        tri(buildings.iter().any(|x| x == value))
                    }
                    _ => open(c),
                },
                k if op == "="
                    && (value == "yes" || value == "no")
                    && ctx.game.triggers.contains_key(k) =>
                {
                    let body = rec(&ctx.game.triggers[k], local);
                    if value == "yes" {
                        body
                    } else {
                        Cond::NoneOf(vec![body])
                    }
                }
                _ if local => open(c),
                _ => c.clone(),
            }
        }
    }
}

fn leaves_count(c: &Cond) -> usize {
    match c {
        Cond::All(v) => v.iter().map(leaves_count).sum(),
        _ => 1,
    }
}
