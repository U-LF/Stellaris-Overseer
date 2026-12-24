//! Why each faction approves of you as much as it does, what would raise it,
//! and every way the game gives you to pull pops toward your ethics.
//!
//! Faction approval is `POP_FACTION_APPROVAL_BASE` plus the points of each
//! demand (`common/pop_faction_types`, met or not) plus `faction_approval`
//! from modifiers (suppression, the authority, the running agenda, ...).
//! Demands are checked against the save with the game's own conditions; one
//! the save can't decide is `unknown`. When the known parts already give the
//! saved approval, the unknown ones evidently add nothing; when one unknown
//! demand's points close the gap exactly, it is shown as `inferred`.
//!
//! The levers are found, not listed by hand: every source in the game files
//! whose modifier changes `pop_ethic_<ethic>_attraction_mult` or
//! `pop_government_ethic_attraction` (edicts, agendas, perks, policies,
//! traditions, civics, buildings, colony types, councilors, faction actions),
//! with its state for this empire read from the save.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_core::ids::*;
use stellaris_gamedata::cond::{nomadic, Cond, Evaluator, Tri, NOMAD_ORIGINS};
use stellaris_gamedata::modifiers::Fields;
use stellaris_gamedata::politics::is_attraction_field;
use stellaris_gamedata::GameData;
use stellaris_save::model::*;

use crate::report::Names;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Politics {
    pub checks: Vec<FactionCheck>,
    /// Ranked by the unity they bring.
    pub fixes: Vec<Fix>,
    pub levers: Vec<Lever>,
    /// Faction unity a month now (the budget's `pop_factions` unity).
    pub unity_now: Option<f64>,
    /// With every fix done.
    pub unity_after: Option<f64>,
    /// The faction with the most to gain: its approval now and with its fixes.
    pub top: Option<TopFaction>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopFaction {
    pub faction: u64,
    pub name: String,
    pub from: f64,
    pub to: f64,
    /// How many fixes take it there.
    pub fixes: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FactionCheck {
    pub id: u64,
    /// Demands that count, unmet first.
    pub lines: Vec<DemandLine>,
    /// `faction_approval` from modifiers, in points.
    pub mods: Vec<ApprovalMod>,
    /// `POP_FACTION_APPROVAL_BASE`, in points.
    pub base: f64,
    /// Approval from the known parts, 0–1.
    pub computed: f64,
    /// Within one point of the approval the game saved.
    pub matches: bool,
    /// Points the save's approval holds beyond the settled lines and modifiers:
    /// what the `unknown` demands add up to.
    pub unexplained: f64,
    /// The save has an approval for this faction (a faction that just formed has none
    /// yet: then nothing is inferred and the sum is the game files' count alone).
    pub saved: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DemandLine {
    pub key: String,
    pub title: String,
    pub desc: Option<String>,
    pub met: f64,
    pub unmet: f64,
    /// The points it adds now.
    pub value: f64,
    /// `met`, `unmet`, `inferred_met`, `inferred_unmet` or `unknown`.
    pub state: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApprovalMod {
    pub key: String,
    pub name: String,
    pub points: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fix {
    pub faction: u64,
    pub faction_name: String,
    /// `unsuppress`, `council`, `policy`, `rights`, `edict` or `demand`.
    pub kind: &'static str,
    pub title: String,
    /// What it takes: `free`, `policy`, `seat`, `recruit`, `rights`, `edict` or `other`.
    pub cost: &'static str,
    pub why: Option<String>,
    pub how: Vec<String>,
    /// Approval points it adds.
    pub points: f64,
    pub approval_from: f64,
    pub approval_to: f64,
    /// Members' happiness from the approval level, before and after.
    pub happiness_from: Option<f64>,
    pub happiness_to: Option<f64>,
    pub members: Option<f64>,
    /// Unity a month it adds.
    pub unity: Option<f64>,
    /// What it does to ethic attraction (e.g. ending a suppression).
    pub attraction: Option<String>,
    /// No way to do it now (no leader can take the seat, say).
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lever {
    pub key: String,
    /// `capital`, `council`, `faction`, `edict`, `agenda`, `perk`, `policy`,
    /// `tradition`, `civic`, `authority`, `building`, `governor` or `councilor`.
    pub kind: &'static str,
    pub name: String,
    /// The governing ethics it pushes (`militarist`, ...).
    pub ethics: Vec<String>,
    /// `+25%` (a multiplier) or `+0.5` / `+5` (added pull).
    pub value: String,
    /// `on` (working now), `fix` (you work against it), `open` (you can do it
    /// now), `later` (needs something first) or `no` (not for this empire).
    pub state: &'static str,
    pub cost: Option<String>,
    pub note: String,
    /// Its other effects, named.
    pub also: Vec<String>,
}

fn pole(e: &str) -> Option<&str> {
    let e = e.strip_prefix("ethic_")?;
    let e = e
        .strip_prefix("fanatic_")
        .or_else(|| e.strip_prefix("absolute_"))
        .unwrap_or(e);
    (e != "gestalt_consciousness").then_some(e)
}

fn field(f: &Fields, k: &str) -> Option<f64> {
    f.iter().find(|(x, _)| x == k).map(|(_, v)| *v)
}

fn tri_all(it: impl IntoIterator<Item = Tri>) -> Tri {
    let mut unk = false;
    for t in it {
        match t {
            Tri::No => return Tri::No,
            Tri::Unknown => unk = true,
            Tri::Yes => {}
        }
    }
    if unk {
        Tri::Unknown
    } else {
        Tri::Yes
    }
}

fn tri_any(it: impl IntoIterator<Item = Tri>) -> Tri {
    let mut unk = false;
    let mut any = false;
    for t in it {
        any = true;
        match t {
            Tri::Yes => return Tri::Yes,
            Tri::Unknown => unk = true,
            Tri::No => {}
        }
    }
    if !any {
        Tri::Yes
    } else if unk {
        Tri::Unknown
    } else {
        Tri::No
    }
}

fn tri_not(t: Tri) -> Tri {
    match t {
        Tri::Yes => Tri::No,
        Tri::No => Tri::Yes,
        Tri::Unknown => Tri::Unknown,
    }
}

fn tri(b: bool) -> Tri {
    if b {
        Tri::Yes
    } else {
        Tri::No
    }
}

fn cmp(a: f64, op: &str, b: f64) -> Tri {
    tri(match op {
        "=" | "==" => (a - b).abs() < 1e-9,
        ">" => a > b,
        "<" => a < b,
        ">=" => a >= b,
        "<=" => a <= b,
        "!=" => (a - b).abs() >= 1e-9,
        _ => return Tri::Unknown,
    })
}

/// The scope a condition is checked in.
#[derive(Debug, Clone, Copy)]
enum Sc {
    Faction,
    Country,
    Leader(u64),
    Species(u64),
    /// Another empire, reached through a relation.
    Other(u64),
    Federation,
}

/// The value of `key = x` among a block's direct leaves.
fn leaf<'c>(c: &'c Cond, key: &str) -> Option<(&'c str, &'c str)> {
    match c {
        Cond::All(v) => v.iter().find_map(|x| match x {
            Cond::Leaf { key: k, op, value } if k == key => {
                Some((op.as_str(), value.trim_matches('"')))
            }
            _ => None,
        }),
        Cond::Leaf { key: k, op, value } if k == key => {
            Some((op.as_str(), value.trim_matches('"')))
        }
        _ => None,
    }
}

fn sub<'c>(c: &'c Cond, key: &str) -> Option<&'c Cond> {
    match c {
        Cond::All(v) => v.iter().find_map(|x| match x {
            Cond::Scope { key: k, inner } if k == key => Some(inner.as_ref()),
            _ => None,
        }),
        _ => None,
    }
}

/// The save's facts about the empire, as the faction demands ask for them.
struct Ev<'a> {
    snap: &'a Snapshot,
    game: &'a GameData,
    faction: &'a Faction,
    player: u64,
    councilors: BTreeSet<u64>,
    owned: Vec<u64>,
    owned_species: Vec<u64>,
    years: Option<f64>,
    federation: Option<u64>,
    at_war: bool,
    naval: Option<(f64, f64)>,
    /// The other country last entered (`prev` / `prevprev` from inside it).
    last_other: std::cell::Cell<Option<u64>>,
    unknown: std::cell::RefCell<BTreeSet<String>>,
}

impl<'a> Ev<'a> {
    fn eval(&self, c: &Cond, sc: Sc, depth: usize) -> Tri {
        if depth > 30 {
            return Tri::Unknown;
        }
        match c {
            Cond::All(v) => tri_all(v.iter().map(|x| self.eval(x, sc, depth + 1))),
            Cond::Any(v) => tri_any(v.iter().map(|x| self.eval(x, sc, depth + 1))),
            Cond::NoneOf(v) => tri_not(tri_any(v.iter().map(|x| self.eval(x, sc, depth + 1)))),
            Cond::NotAll(v) => tri_not(tri_all(v.iter().map(|x| self.eval(x, sc, depth + 1)))),
            Cond::Bare(_) => Tri::Yes,
            Cond::Leaf { key, op, value } => self.leaf(key, op, value.trim_matches('"'), sc, depth),
            Cond::Scope { key, inner } => self.scope(key, inner, sc, depth),
        }
    }

    fn country_rec(&self, id: u64) -> Option<&'a stellaris_save::extract::empires::EmpireRecord> {
        self.snap
            .diplomacy
            .empires
            .iter()
            .find(|e| e.header.country.0 == id)
    }

    fn base_species(&self, mut s: u64) -> u64 {
        for _ in 0..8 {
            match self.snap.species.get(&SpeciesRef(s)).and_then(|x| x.base) {
                Some(b) if b.0 != s => s = b.0,
                _ => break,
            }
        }
        s
    }

    fn same_species(&self, a: Option<u64>) -> Tri {
        match (a, self.snap.empire.founder_species) {
            (Some(a), Some(f)) => tri(self.base_species(a) == self.base_species(f.0)),
            _ => Tri::Unknown,
        }
    }

    fn same_class(&self, a: Option<u64>) -> Tri {
        let class = |s: u64| {
            self.snap
                .species
                .get(&SpeciesRef(s))
                .and_then(|x| x.class.clone())
        };
        match (
            a.and_then(class),
            self.snap.empire.founder_species.and_then(|f| class(f.0)),
        ) {
            (Some(a), Some(b)) => tri(a == b),
            _ => Tri::Unknown,
        }
    }

    fn leader_of(&self, sc: Sc) -> Option<&'a Leader> {
        match sc {
            Sc::Leader(id) => self.snap.leaders.get(&LeaderId(id)),
            _ => None,
        }
    }

    fn rights_of(&self, s: u64) -> Option<&'a SpeciesRights> {
        let p = &self.snap.people;
        p.rights.get(&SpeciesRef(s)).or(p.rights_default.as_ref())
    }

    fn scope(&self, key: &str, inner: &Cond, sc: Sc, depth: usize) -> Tri {
        let d = depth + 1;
        let optional = key.ends_with('?');
        let k = key.trim_end_matches('?');
        match k {
            "AND" => return self.eval(inner, sc, d),
            "custom_tooltip" | "hidden_trigger" => {
                let kept: Vec<Cond> = match inner {
                    Cond::All(v) => v
                        .iter()
                        .filter(|x| !matches!(x, Cond::Leaf { key, .. } if matches!(key.as_str(), "fail_text" | "text" | "success_text")))
                        .cloned()
                        .collect(),
                    other => vec![other.clone()],
                };
                return self.eval(&Cond::All(kept), sc, d);
            }
            "owner" | "root.owner" | "from" | "root.owner.capital_scope.owner" => {
                return self.eval(inner, Sc::Country, d)
            }
            "root" => return self.eval(inner, Sc::Faction, d),
            // ideology factions (Force of Will) store an `ideology`; a faction without one has none
            "ideology" | "Ideology" if matches!(sc, Sc::Faction) && !self.faction.has_ideology => {
                return Tri::No
            }
            "prev" | "prevprev" => {
                return match sc {
                    Sc::Leader(_) | Sc::Species(_) | Sc::Other(_) | Sc::Federation => {
                        self.eval(inner, Sc::Country, d)
                    }
                    _ => match self.last_other.get() {
                        Some(o) => self.eval(inner, Sc::Other(o), d),
                        None => self.eval(inner, Sc::Country, d),
                    },
                }
            }
            "ruler" | "owner.ruler" | "root.owner.ruler" => {
                return match self.snap.ruler {
                    Some(r) if self.snap.leaders.contains_key(&r) => {
                        self.eval(inner, Sc::Leader(r.0), d)
                    }
                    _ if optional => Tri::No,
                    _ => Tri::Unknown,
                }
            }
            "federation" | "owner.federation" => {
                return match self.federation {
                    Some(_) => self.eval(inner, Sc::Federation, d),
                    None => Tri::No,
                }
            }
            _ => {}
        }
        match (sc, k) {
            (Sc::Country, "any_owned_leader") => tri_any(
                self.owned
                    .iter()
                    .map(|l| self.eval(inner, Sc::Leader(*l), d)),
            ),
            (Sc::Country, "count_owned_leader") => {
                let Some(limit) = sub(inner, "limit") else {
                    return Tri::Unknown;
                };
                let Some((op, n)) = leaf(inner, "count") else {
                    return Tri::Unknown;
                };
                let res: Vec<Tri> = self
                    .owned
                    .iter()
                    .map(|l| self.eval(limit, Sc::Leader(*l), d))
                    .collect();
                if res.contains(&Tri::Unknown) {
                    return Tri::Unknown;
                }
                let have = res.iter().filter(|t| **t == Tri::Yes).count() as f64;
                let seats = self
                    .owned
                    .iter()
                    .filter(|l| {
                        self.councilors.contains(l) && Some(LeaderId(**l)) != self.snap.ruler
                    })
                    .count() as f64;
                let target = match n {
                    "value:count_councilors" => seats,
                    "value:count_councilors_xenos_2" => seats - 2.0,
                    x => match x.parse::<f64>() {
                        Ok(v) => v,
                        Err(_) => return Tri::Unknown,
                    },
                };
                cmp(have, op, target)
            }
            (Sc::Country, "any_owned_species") => tri_any(
                self.owned_species
                    .iter()
                    .map(|s| self.eval(inner, Sc::Species(*s), d)),
            ),
            (Sc::Country, "any_relation" | "any_country") => {
                let ids: Vec<u64> = if self.snap.diplomacy.player_relations.is_empty() {
                    self.snap
                        .diplomacy
                        .empires
                        .iter()
                        .filter(|e| e.header.country.0 != self.player && e.player_view.is_some())
                        .map(|e| e.header.country.0)
                        .collect()
                } else {
                    self.snap
                        .diplomacy
                        .player_relations
                        .iter()
                        .map(|(c, _)| c.0)
                        .filter(|c| *c != self.player)
                        .collect()
                };
                tri_any(ids.into_iter().map(|o| {
                    let before = self.last_other.replace(Some(o));
                    let t = self.eval(inner, Sc::Other(o), d);
                    self.last_other.set(before);
                    t
                }))
            }
            (Sc::Leader(_), "switch") => {
                let Some((_, trig)) = leaf(inner, "trigger") else {
                    return Tri::Unknown;
                };
                if trig != "has_ethic" {
                    return Tri::Unknown;
                }
                let Some(e) = self.leader_of(sc).and_then(|l| l.ethic.as_deref()) else {
                    return Tri::Unknown;
                };
                match sub(inner, e).or_else(|| sub(inner, "default")) {
                    Some(b) => self.eval(b, sc, d),
                    None => Tri::No,
                }
            }
            (Sc::Species(s), "has_citizenship_type" | "has_living_standard") => {
                let Some((_, t)) = leaf(inner, "type") else {
                    return Tri::Unknown;
                };
                let Some(r) = self.rights_of(s) else {
                    return Tri::Unknown;
                };
                let have = if k == "has_citizenship_type" {
                    r.citizenship.as_deref()
                } else {
                    r.living_standard.as_deref()
                };
                match have {
                    Some(h) => tri(h == t),
                    None => Tri::Unknown,
                }
            }
            _ => {
                self.unknown.borrow_mut().insert(format!("{sc:?}:{k}={{}}"));
                Tri::Unknown
            }
        }
    }

    fn leaf(&self, key: &str, op: &str, v: &str, sc: Sc, depth: usize) -> Tri {
        let yes = v == "yes";
        let yn = |b: bool| tri(b == yes);
        let s = self.snap;
        let num = || v.parse::<f64>().ok();
        match key {
            "always" => return tri(yes),
            "custom_tooltip" | "fail_text" | "text" | "success_text" | "optimize_memory" => {
                return Tri::Yes
            }
            "years_passed" => {
                return match (self.years, num()) {
                    (Some(y), Some(n)) => cmp(y, op, n),
                    _ => Tri::Unknown,
                }
            }
            "host_has_dlc" => return tri(s.gating.required_dlcs.iter().any(|d| d == v)),
            _ => {}
        }
        if key == "exists" {
            return match (sc, v) {
                (_, "owner" | "owner_species" | "root.owner" | "this") => Tri::Yes,
                (_, "owner.federation" | "federation") => tri(self.federation.is_some()),
                (Sc::Leader(_), _) => Tri::Yes,
                (Sc::Country, "overlord") => tri(self
                    .country_rec(self.player)
                    .is_some_and(|e| e.overlord.is_some())),
                (Sc::Other(id), "overlord") => {
                    tri(self.country_rec(id).is_some_and(|e| e.overlord.is_some()))
                }
                (Sc::Country, "ruler") => tri(s.ruler.is_some()),
                _ => Tri::Unknown,
            };
        }
        let r = match sc {
            Sc::Country => self.country_leaf(key, op, v, yes),
            Sc::Leader(id) => {
                let l = s.leaders.get(&LeaderId(id));
                match key {
                    "has_ethic" => l.and_then(|l| l.ethic.as_deref()).map(|e| tri(e == v)),
                    "is_same_species" => {
                        Some(self.same_species(l.and_then(|l| l.species).map(|x| x.0)))
                    }
                    "is_same_species_class" => {
                        Some(self.same_class(l.and_then(|l| l.species).map(|x| x.0)))
                    }
                    "is_councilor" => Some(yn(self.councilors.contains(&id))),
                    "is_ruler" => Some(yn(s.ruler == Some(LeaderId(id)))),
                    "leader_class" => l.and_then(|l| l.class.as_deref()).map(|c| tri(c == v)),
                    "has_trait" => l.map(|l| tri(l.traits.iter().any(|t| t == v))),
                    _ => None,
                }
            }
            Sc::Species(id) => {
                let sp = s.species.get(&SpeciesRef(id));
                match key {
                    "is_same_species" => Some(self.same_species(Some(id))),
                    "is_same_species_class" => Some(self.same_class(Some(id))),
                    "has_trait" => sp.map(|x| tri(x.traits.iter().any(|t| t == v))),
                    "is_sapient" => sp.map(|x| yn(x.sapient)),
                    "is_robotic" if !self.game.triggers.contains_key("is_robotic") => sp.map(|x| {
                        yn(x.class.as_deref() == Some("ROBOT")
                            || x.traits
                                .iter()
                                .any(|t| t == "trait_mechanical" || t == "trait_machine_unit"))
                    }),
                    _ => None,
                }
            }
            Sc::Other(id) => {
                let e = self.country_rec(id);
                let ctype = e.map(|e| e.country_type.clone()).or_else(|| {
                    s.diplomacy
                        .player_relations
                        .iter()
                        .find(|(c, _)| c.0 == id)
                        .map(|(_, t)| t.clone())
                });
                match key {
                    "is_country_type" => ctype.map(|t| tri(t == v)),
                    // its techs aren't read: a nomad origin says yes, a save without the
                    // Nomads DLC says no, anything else stays open
                    "is_nomadic" => {
                        let nomad = e
                            .and_then(|e| e.header.origin.as_deref())
                            .is_some_and(|o| NOMAD_ORIGINS.contains(&o));
                        (nomad || !s.gating.required_dlcs.iter().any(|d| d == "Nomads"))
                            .then(|| yn(nomad))
                    }
                    // `= root.owner`: a scope, not yes/no
                    "has_diplo_migration_treaty" | "has_migration_access" => e
                        .and_then(|e| e.player_view.as_ref())
                        .map(|r| tri(r.migration_access)),
                    "has_communications" => e
                        .and_then(|e| e.player_view.as_ref())
                        .map(|r| tri(r.communications)),
                    "is_in_federation_with" => {
                        Some(match (self.federation, e.and_then(|e| e.federation)) {
                            (Some(a), Some(b)) => tri(a == b),
                            _ => Tri::No,
                        })
                    }
                    "has_government" => e
                        .and_then(|e| e.header.government.as_deref())
                        .map(|g| tri(g == v)),
                    "is_ai" => Some(yn(!s.human_countries.contains(&id))),
                    _ => None,
                }
            }
            Sc::Faction => match key {
                "has_modifier" => Some(tri(self.faction.modifiers.iter().any(|m| m == v))),
                // the save stores a faction's flags in `flags`; none there means none set
                "has_pop_faction_flag" => Some(tri(self.faction.flags.iter().any(|m| m == v))),
                _ => None,
            },
            Sc::Federation => match key {
                "has_federation_perk" => {
                    let rec = s
                        .diplomacy
                        .federations
                        .iter()
                        .find(|f| Some(f.id) == self.federation);
                    rec.map(|f| tri(f.perks.iter().any(|p| p == v)))
                }
                _ => None,
            },
        };
        if let Some(r) = r {
            return r;
        }
        // a scripted trigger, checked in the same scope
        if let Some(body) = self.game.triggers.get(key) {
            if matches!(v, "yes" | "no") && !format!("{body:?}").contains('$') {
                let t = self.eval(body, sc, depth + 1);
                return if yes { t } else { tri_not(t) };
            }
        }
        self.unknown.borrow_mut().insert(format!("{sc:?}:{key}"));
        Tri::Unknown
    }

    fn country_leaf(&self, key: &str, op: &str, v: &str, yes: bool) -> Option<Tri> {
        let s = self.snap;
        let e = &s.empire;
        let yn = |b: bool| tri(b == yes);
        let has = |list: &[String]| tri(list.iter().any(|x| x == v));
        let me = self.country_rec(self.player);
        let rel = |f: fn(&stellaris_save::extract::empires::RelationFacts) -> bool| {
            s.diplomacy
                .empires
                .iter()
                .filter(|x| x.header.country.0 != self.player)
                .filter_map(|x| x.player_view.as_ref())
                .filter(|r| f(r))
                .count() as f64
        };
        let n = v.parse::<f64>().ok();
        Some(match key {
            "has_ethic" => has(&e.ethics),
            "has_civic" | "has_valid_civic" => has(&e.civics),
            "has_origin" => tri(e.origin.as_deref() == Some(v)),
            "has_authority" => tri(e.authority.as_deref() == Some(v)),
            "has_government" => tri(e.government.as_deref() == Some(v)
                || e.government.as_deref() == Some(&format!("gov_{v}"))),
            "has_policy_flag" => has(&s.gating.policy_flags),
            "has_country_flag" => has(&s.gating.country_flags),
            "has_global_flag" => has(&s.gating.global_flags),
            "has_modifier" => has(&s.country_modifiers),
            "has_edict" => tri(s.edicts.iter().any(|x| x.edict == v)),
            "has_technology" => tri(s.research.researched.iter().any(|t| t.tech == v)),
            "has_ascension_perk" => has(&s.traditions.ascension_perks),
            "has_tradition" => has(&s.traditions.picks),
            "is_country_type" => tri(s.gating.country_type.as_deref() == Some(v)),
            "has_federation" => yn(self.federation.is_some()),
            "is_nomadic" => yn(nomadic(|t| {
                s.research.researched.iter().any(|x| x.tech == t)
            })?),
            "has_diplo_migration_treaty" | "has_migration_access" => {
                let o = self.last_other.get()?;
                let r = self.country_rec(o)?.player_view.as_ref()?;
                tri(r.migration_access)
            }
            "is_subject" => yn(me.is_some_and(|m| m.overlord.is_some())),
            "is_overlord" => yn(me.is_some_and(|m| !m.subjects.is_empty())),
            "is_at_war" => yn(self.at_war),
            "num_communications" => cmp(rel(|r| r.communications), op, n?),
            "num_rivals" => cmp(rel(|r| r.is_rival), op, n?),
            "num_migration_pacts" => cmp(rel(|r| r.migration_access), op, n?),
            "num_research_agreements" => cmp(rel(|r| r.research_agreement), op, n?),
            "used_naval_capacity_percent" => {
                let (used, max) = self.naval?;
                if max <= 0.0 {
                    return None;
                }
                cmp(used / max, op, n?)
            }
            _ => return None,
        })
    }
}

/// Facts for the country-scope evaluator (edicts, perks, agendas, policies).
fn country_facts(snap: &Snapshot) -> stellaris_gamedata::cond::Facts {
    let e = &snap.empire;
    stellaris_gamedata::cond::Facts {
        ethics: e.ethics.iter().cloned().collect(),
        civics: e.civics.iter().cloned().collect(),
        origin: e.origin.clone(),
        authority: e.authority.clone(),
        government: e.government.clone(),
        ascension_perks: snap.traditions.ascension_perks.iter().cloned().collect(),
        traditions: snap.traditions.picks.iter().cloned().collect(),
        technologies: snap
            .research
            .researched
            .iter()
            .map(|t| t.tech.clone())
            .collect(),
        country_flags: snap.gating.country_flags.iter().cloned().collect(),
        global_flags: snap.gating.global_flags.iter().cloned().collect(),
        policy_flags: snap.gating.policy_flags.iter().cloned().collect(),
        country_type: snap.gating.country_type.clone(),
        dlcs: stellaris_gamedata::cond::DlcFacts {
            active: snap.gating.required_dlcs.iter().cloned().collect(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn pct(v: f64) -> String {
    let p = (v * 100.0).round();
    if p >= 0.0 {
        format!("+{p}%")
    } else {
        format!("\u{2212}{}%", -p)
    }
}

fn signed(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r >= 0.0 {
        format!("+{r}")
    } else {
        format!("\u{2212}{}", -r)
    }
}

/// Names the demand texts ask for.
struct Fill<'a> {
    faction: &'a str,
    species: &'a str,
    species_plural: &'a str,
    empire: &'a str,
}

/// A localisation key's text with `$KEY$` references resolved and `[Root.GetName]`
/// and the like filled in.
fn loc_text(loc: &stellaris_gamedata::loc::Localisation, key: &str, f: &Fill) -> Option<String> {
    fn resolve(loc: &stellaris_gamedata::loc::Localisation, raw: &str, depth: usize) -> String {
        if depth > 4 || !raw.contains('$') {
            return raw.to_string();
        }
        let mut out = String::new();
        let mut rest = raw;
        while let Some(a) = rest.find('$') {
            out.push_str(&rest[..a]);
            let after = &rest[a + 1..];
            match after.find('$') {
                Some(b) => {
                    let name = after[..b].split('|').next().unwrap_or("");
                    match loc.raw(name) {
                        Some(r) => out.push_str(&resolve(loc, r, depth + 1)),
                        None => out.push_str(name),
                    }
                    rest = &after[b + 1..];
                }
                None => {
                    out.push_str(&rest[a..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out
    }
    let raw = resolve(loc, loc.raw(key)?, 0);
    let mut out = String::new();
    let mut rest = raw.as_str();
    while let Some(a) = rest.find('[') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find(']') else {
            out.push_str(&rest[a..]);
            rest = "";
            break;
        };
        let tok = rest[a + 1..a + b].to_ascii_lowercase();
        let val = match tok.as_str() {
            "root.getname" => Some(f.faction),
            "root.owner.getspeciesname" => Some(f.species),
            "root.owner.getspeciesnameplural" => Some(f.species_plural),
            "root.owner.getrulertitle" => Some("Ruler"),
            "root.owner.getname" | "root.owner.getadj" => Some(f.empire),
            "owner.species.gethandname" => Some("hands"),
            "owner.species.getspawnnameplural" => Some("offspring"),
            _ => None,
        };
        match val {
            Some(v) => out.push_str(v),
            None => out.push_str(&rest[a..a + b + 1]),
        }
        rest = &rest[a + b + 1..];
    }
    out.push_str(rest);
    let t = stellaris_gamedata::loc::strip_formatting(&out);
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

pub fn politics(snap: &Snapshot, game: &GameData, naval: Option<(f64, f64)>) -> Option<Politics> {
    if snap.people.factions.is_empty() {
        return None;
    }
    let n = Names { game };
    let loc = &game.loc;
    let defs = &game.politics;
    let m = &game.modifiers;
    let def = |k: &str| game.world.defines.get(k).copied();
    let sm = |k: &str| game.world.static_modifiers.get(k);
    let player = snap.empire.country.0;
    let councilors: BTreeSet<u64> = snap
        .council
        .iter()
        .filter_map(|c| c.leader.map(|l| l.0))
        .collect();
    let owned: Vec<u64> = snap
        .leaders
        .iter()
        .filter(|(_, l)| l.owned)
        .map(|(id, _)| id.0)
        .collect();
    let mut owned_species: Vec<u64> = snap
        .planets
        .iter()
        .flat_map(|p| p.pop_groups.iter().filter_map(|g| g.species.map(|s| s.0)))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if let Some(f) = snap.empire.founder_species {
        if !owned_species.contains(&f.0) {
            owned_species.push(f.0);
        }
    }
    let years = snap
        .save
        .date
        .split('.')
        .next()
        .and_then(|y| y.parse::<f64>().ok())
        .map(|y| y - 2200.0);
    let me = snap
        .diplomacy
        .empires
        .iter()
        .find(|e| e.header.country.0 == player);
    let federation = me.and_then(|e| e.federation).or_else(|| {
        snap.diplomacy
            .federations
            .iter()
            .find(|f| f.members.iter().any(|c| c.0 == player))
            .map(|f| f.id)
    });
    let at_war = snap.diplomacy.wars.iter().any(|w| {
        w.attackers
            .iter()
            .chain(w.defenders.iter())
            .any(|p| p.country.0 == player)
    });
    let founder = snap
        .empire
        .founder_species
        .and_then(|f| snap.species.get(&f));
    let species_name = founder.map(|s| n.template(&s.name)).unwrap_or_default();
    let species_plural = founder
        .and_then(|s| s.plural.as_ref().map(|p| loc.name(p)))
        .unwrap_or_else(|| species_name.clone());
    let empire_name = n.template(&snap.empire.name);

    // ---- approval: demands and modifiers
    let base = def("POP_FACTION_APPROVAL_BASE").unwrap_or(0.5);
    let (vlow, low, high, vhigh) = (
        def("POP_FACTION_APPROVAL_VERY_LOW"),
        def("POP_FACTION_APPROVAL_LOW"),
        def("POP_FACTION_APPROVAL_HIGH"),
        def("POP_FACTION_APPROVAL_VERY_HIGH"),
    );
    let happiness = |a: f64| -> Option<f64> {
        let (vlow, low, high, vhigh) = (vlow?, low?, high?, vhigh?);
        let b = if a < vlow {
            "very_low"
        } else if a < low {
            "low"
        } else if a >= vhigh {
            "very_high"
        } else if a >= high {
            "high"
        } else {
            "average"
        };
        // a band without a static modifier (average) changes nothing
        Some(
            sm(&format!("faction_approval_{b}"))
                .and_then(|f| field(f, "pop_happiness"))
                .unwrap_or(0.0),
        )
    };
    // modifiers the empire holds that change every faction's approval
    let mut empire_mods: Vec<(String, f64)> = Vec::new();
    let mut add_mod = |key: &str, f: Option<&Fields>, name: String| {
        if let Some(v) = f
            .and_then(|f| field(f, "faction_approval"))
            .filter(|v| *v != 0.0)
        {
            empire_mods.push((format!("{key}\u{1f}{name}"), v));
        }
    };
    for k in &snap.country_modifiers {
        add_mod(k, sm(k), loc.display(k));
    }
    if let Some(a) = &snap.empire.authority {
        add_mod(a, m.authorities.get(a), loc.display(a));
    }
    if let Some(a) = &snap.council_agenda {
        add_mod(a, defs.agendas.get(a).map(|x| &x.modifier), loc.display(a));
    }
    for c in &snap.empire.civics {
        add_mod(c, m.civics.get(c), loc.display(c));
    }
    if let Some(o) = &snap.empire.origin {
        add_mod(o, m.civics.get(o), loc.display(o));
    }
    for p in &snap.traditions.ascension_perks {
        add_mod(p, m.perks.get(p), loc.display(p));
    }
    for t in &snap.traditions.picks {
        add_mod(t, m.traditions.get(t), loc.display(t));
    }
    for e in &snap.edicts {
        add_mod(&e.edict, m.edicts.get(&e.edict), loc.display(&e.edict));
    }
    for p in &snap.policies {
        let k = format!("{}/{}", p.policy, p.selected);
        add_mod(&k, m.policies.get(&k), loc.display(&p.selected));
    }
    for e in &snap.empire.ethics {
        add_mod(e, m.ethics.get(e), loc.display(e));
    }

    let faction_name = |f: &Faction| {
        f.name
            .as_ref()
            .map(|t| loc.name(t))
            .unwrap_or_else(|| loc.display_any(&[&format!("pft_{}", f.kind), &f.kind]))
    };
    let mut checks = Vec::new();
    let mut demand_conds: BTreeMap<(u64, String), &stellaris_gamedata::politics::Demand> =
        BTreeMap::new();
    for f in &snap.people.factions {
        let Some(demands) = defs.demands.get(&f.kind) else {
            continue;
        };
        let ev = Ev {
            snap,
            game,
            faction: f,
            player,
            councilors: councilors.clone(),
            owned: owned.clone(),
            owned_species: owned_species.clone(),
            years,
            federation,
            at_war,
            naval,
            last_other: Default::default(),
            unknown: Default::default(),
        };
        let fname = faction_name(f);
        let fl = Fill {
            faction: &fname,
            species: &species_name,
            species_plural: &species_plural,
            empire: &empire_name,
        };
        let text = |k: &str| loc_text(loc, k.trim_matches('"'), &fl);
        let mut lines: Vec<DemandLine> = Vec::new();
        // undecided demands: (line index, the outcomes still possible)
        let mut open: Vec<(usize, Vec<(&'static str, f64)>)> = Vec::new();
        for d in demands {
            let pot = ev.eval(&d.potential, Sc::Faction, 0);
            if pot == Tri::No {
                continue;
            }
            let ok = ev.eval(&d.trigger, Sc::Faction, 0);
            // tiny placeholder effects (±0.001) only switch a title: they count as nothing
            let pts = |v: f64| if v.abs() < 0.5 { 0.0 } else { v };
            demand_conds.insert((f.id, d.title.clone()), d);
            let line = |state: &'static str, value: f64, met: bool| DemandLine {
                key: d.title.clone(),
                title: text(if met { &d.title } else { &d.unfulfilled_title })
                    .or_else(|| text(&d.title))
                    .unwrap_or_else(|| loc.display(d.title.trim_matches('"'))),
                desc: d.desc.as_deref().and_then(text),
                met: d.met,
                unmet: d.unmet,
                value,
                state,
            };
            if pot == Tri::Yes && ok != Tri::Unknown {
                let met = ok == Tri::Yes;
                let v = pts(if met { d.met } else { d.unmet });
                if v != 0.0 {
                    lines.push(line(if met { "met" } else { "unmet" }, v, met));
                }
                continue;
            }
            let mut opts: Vec<(&'static str, f64)> = Vec::new();
            if pot == Tri::Unknown {
                opts.push(("none", 0.0));
            }
            if ok != Tri::No {
                opts.push(("inferred_met", pts(d.met)));
            }
            if ok != Tri::Yes {
                opts.push(("inferred_unmet", pts(d.unmet)));
            }
            if opts.iter().all(|o| o.1 == 0.0) {
                continue;
            }
            open.push((lines.len(), opts));
            lines.push(line("unknown", 0.0, true));
        }
        let mut mods: Vec<ApprovalMod> = f
            .modifiers
            .iter()
            .filter_map(|k| {
                let v = sm(k).and_then(|x| field(x, "faction_approval"))?;
                (v != 0.0).then(|| ApprovalMod {
                    key: k.clone(),
                    name: loc.display(k),
                    points: v * 100.0,
                })
            })
            .collect();
        mods.extend(empire_mods.iter().map(|(k, v)| {
            let (key, name) = k.split_once('\u{1f}').unwrap_or((k, k));
            ApprovalMod {
                key: key.to_string(),
                name: name.to_string(),
                points: v * 100.0,
            }
        }));
        let known: f64 =
            lines.iter().map(|l| l.value).sum::<f64>() + mods.iter().map(|x| x.points).sum::<f64>();
        let clamp = |p: f64| (base + p / 100.0).clamp(0.0, 1.0);
        let saved = f.approval.unwrap_or(0.0);
        // Every mix of outcomes for the undecided demands that gives the saved
        // approval. A demand whose value is the same in all of them is settled.
        let mut fits: Vec<Vec<usize>> = Vec::new();
        if open.len() <= 8 && f.approval.is_some() {
            let mut pick = vec![0usize; open.len()];
            loop {
                let sum: f64 = open.iter().zip(&pick).map(|((_, o), k)| o[*k].1).sum();
                if (clamp(known + sum) - saved).abs() * 100.0 < 0.6 {
                    fits.push(pick.clone());
                }
                let mut i = 0;
                while i < pick.len() {
                    pick[i] += 1;
                    if pick[i] < open[i].1.len() {
                        break;
                    }
                    pick[i] = 0;
                    i += 1;
                }
                if i == pick.len() {
                    break;
                }
            }
        }
        let mut drop = BTreeSet::new();
        for (n_open, (idx, opts)) in open.iter().enumerate() {
            let Some(first) = fits.first() else { break };
            let (st, v) = opts[first[n_open]];
            if fits.iter().all(|f| (opts[f[n_open]].1 - v).abs() < 0.5) {
                if v == 0.0 {
                    drop.insert(*idx);
                } else {
                    let met = st == "inferred_met";
                    let d = demand_conds.get(&(f.id, lines[*idx].key.clone())).copied();
                    lines[*idx].state = st;
                    lines[*idx].value = v;
                    if let (false, Some(d)) = (met, d) {
                        if let Some(t) = text(&d.unfulfilled_title) {
                            lines[*idx].title = t;
                        }
                    }
                }
            }
        }
        let mut k = 0;
        lines.retain(|_| {
            k += 1;
            !drop.contains(&(k - 1))
        });
        let matches = !fits.is_empty();
        let computed = if matches {
            let first = &fits[0];
            clamp(
                known
                    + open
                        .iter()
                        .zip(first)
                        .map(|((_, o), k)| o[*k].1)
                        .sum::<f64>(),
            )
        } else {
            clamp(known)
        };
        lines.sort_by(|a, b| {
            let rank = |s: &str| {
                if s.ends_with("unmet") {
                    0
                } else if s == "unknown" {
                    2
                } else {
                    1
                }
            };
            rank(a.state)
                .cmp(&rank(b.state))
                .then(b.value.abs().total_cmp(&a.value.abs()))
        });
        if !ev.unknown.borrow().is_empty() {
            tracing_unknown(&fname, &ev.unknown.borrow());
        }
        let settled: f64 =
            lines.iter().map(|l| l.value).sum::<f64>() + mods.iter().map(|x| x.points).sum::<f64>();
        let unexplained = if f.approval.is_some() {
            ((saved - clamp(settled)) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        checks.push(FactionCheck {
            id: f.id,
            lines,
            mods,
            base: base * 100.0,
            computed,
            matches,
            unexplained,
            saved: f.approval.is_some(),
        });
    }

    // ---- unity: the budget's faction unity over power × approval
    let budget_unity = snap
        .economy
        .income_by_category
        .iter()
        .find(|(k, _)| k == "pop_factions")
        .and_then(|(_, r)| r.get("unity"))
        .copied();
    let weight: f64 = snap
        .people
        .factions
        .iter()
        .map(|f| f.power.unwrap_or(0.0) * f.approval.unwrap_or(0.0))
        .sum();
    let unity_per = budget_unity.filter(|_| weight > 0.0).map(|u| u / weight);

    // ---- fixes
    let mut fixes: Vec<Fix> = Vec::new();
    let ethic_name = |e: &str| n.key(e).name;
    let leader_line = |l: &Leader| {
        let class = l
            .class
            .as_deref()
            .map(|c| loc.display(c))
            .unwrap_or_default();
        let lvl = l.level.map(|v| format!(", level {v}")).unwrap_or_default();
        format!("{} ({class}{lvl})", n.template(&l.name))
    };
    let seat_name = |pos: &str| loc.display(pos);
    let seat_fits = |pos: &str, l: &Leader| {
        let c = defs.council_classes.get(pos);
        c.is_none_or(|c| c.is_empty() || l.class.as_ref().is_some_and(|x| c.contains(x)))
    };
    // the ruler and councilors, each once
    let on_council: BTreeSet<LeaderId> = snap
        .ruler
        .into_iter()
        .chain(snap.council.iter().filter_map(|c| c.leader))
        .collect();
    let holders_but = |e: &str, except: LeaderId| {
        on_council
            .iter()
            .filter(|id| **id != except)
            .filter(|id| snap.leaders.get(id).and_then(|l| l.ethic.as_deref()) == Some(e))
            .count()
    };
    let make = |f: &Faction,
                kind: &'static str,
                cost: &'static str,
                title: String,
                why: Option<String>,
                how: Vec<String>,
                points: f64,
                attraction: Option<String>| {
        // no saved approval yet (a new faction): start from the game files' count
        let saved = f
            .approval
            .or_else(|| checks.iter().find(|c| c.id == f.id).map(|c| c.computed))
            .unwrap_or(0.0);
        let points = (points * 10.0).round() / 10.0;
        let to = (saved + points / 100.0).clamp(0.0, 1.0);
        Fix {
            faction: f.id,
            faction_name: faction_name(f),
            kind,
            title,
            cost,
            why,
            how,
            points,
            approval_from: saved,
            approval_to: to,
            happiness_from: happiness(saved),
            happiness_to: happiness(to),
            members: f.members,
            unity: unity_per.zip(f.power).map(|(u, p)| u * p * (to - saved)),
            attraction,
            blocked: false,
        }
    };
    // council seats wanted: (fix index, ethic)
    let mut seat_wants: Vec<(usize, String)> = Vec::new();
    for f in &snap.people.factions {
        let Some(check) = checks.iter().find(|c| c.id == f.id) else {
            continue;
        };
        let fname = faction_name(f);
        let fl = Fill {
            faction: &fname,
            species: &species_name,
            species_plural: &species_plural,
            empire: &empire_name,
        };
        let text = |k: &str| loc_text(loc, k.trim_matches('"'), &fl);
        let ethic = m.faction_ethics.get(&f.kind).cloned();
        if let Some(sup) = check.mods.iter().find(|x| x.key == "suppressed_faction") {
            let attraction = ethic.as_deref().and_then(pole).and_then(|p| {
                let v = sm(&format!("suppressed_{p}"))
                    .and_then(|x| field(x, &format!("pop_ethic_{p}_attraction_mult")))?;
                Some(format!(
                    "{} pull: {} gone",
                    ethic_name(&format!("ethic_{p}")),
                    pct(v)
                ))
            });
            let governing = ethic
                .as_deref()
                .and_then(pole)
                .is_some_and(|p| snap.empire.ethics.iter().any(|e| pole(e) == Some(p)));
            let why = if governing {
                format!(
                    "Suppression takes {} points off its approval. Its ethic, {}, is one of your governing ethics.",
                    -sup.points.round(),
                    ethic.as_deref().map(ethic_name).unwrap_or_default()
                )
            } else {
                format!(
                    "Suppression takes {} points off its approval.",
                    -sup.points.round()
                )
            };
            fixes.push(make(
                f,
                "unsuppress",
                "free",
                format!("Stop suppressing the {fname}"),
                Some(why),
                vec![format!(
                    "Factions \u{25b8} {fname} \u{25b8} cancel Suppress. Cancelling costs nothing."
                )],
                -sup.points,
                attraction,
            ));
        }
        for l in check.lines.iter().filter(|l| l.state.ends_with("unmet")) {
            let gain = l.met.max(0.0) - l.unmet;
            if gain < 1.0 {
                continue;
            }
            let d = demand_conds.get(&(f.id, l.key.clone())).copied();
            // some demands have no title of their own when met ("N/A"): use the one shown now
            let met_title = d
                .and_then(|d| text(&d.title))
                .filter(|t| !t.trim().is_empty() && t.trim() != "N/A")
                .unwrap_or_else(|| l.title.clone());
            let trigger = d.map(|d| &d.trigger);
            // council: no ruler or councilor holds the faction's ethic
            if l.key.trim_matches('"') == "faction_demand_REPRESENTED_ON_COUNCIL" {
                let Some(e) = ethic.clone() else { continue };
                let ename = ethic_name(&e);
                seat_wants.push((fixes.len(), e.clone()));
                fixes.push(make(
                    f,
                    "council",
                    "seat",
                    format!("Give the {ename}s a voice on the council"),
                    Some(format!(
                        "No ruler or councilor holds {ename}, so the {fname} counts as unrepresented ({}).",
                        signed(l.unmet)
                    )),
                    Vec::new(),
                    gain,
                    None,
                ));
                continue;
            }
            // too many councilors of another species
            if trigger.is_some_and(|t| scope_has_leaf(t, "count_owned_leader", "is_same_species")) {
                let founder_base = snap.empire.founder_species;
                let base = |s: SpeciesRef| {
                    let mut s = s;
                    for _ in 0..8 {
                        match snap.species.get(&s).and_then(|x| x.base) {
                            Some(b) if b != s => s = b,
                            _ => break,
                        }
                    }
                    s
                };
                let how: Vec<String> = snap
                    .council
                    .iter()
                    .filter_map(|c| Some((c, c.leader?)))
                    .filter(|(_, id)| Some(*id) != snap.ruler)
                    .filter_map(|(c, id)| {
                        let l = snap.leaders.get(&id)?;
                        let sp = l.species?;
                        let fb = founder_base?;
                        (base(sp) != base(fb)).then(|| {
                            let spn = snap
                                .species
                                .get(&sp)
                                .or_else(|| snap.diplomacy.species.get(&sp.0))
                                .map(|x| n.template(&x.name))
                                .unwrap_or_else(|| "another species".into());
                            format!(
                                "{}: {} is {spn}, not {species_name}.",
                                seat_name(&c.position),
                                leader_line(l)
                            )
                        })
                    })
                    .collect();
                let _ = met_title;
                fixes.push(make(
                    f,
                    "council_species",
                    "seat",
                    format!("Keep the council all {species_name}"),
                    l.desc.clone(),
                    how,
                    gain,
                    None,
                ));
                continue;
            }
            // a policy: the trigger names the flag of the option it wants
            if let Some((flag, negated)) =
                trigger.and_then(|t| find_leaf(t, "has_policy_flag", false))
            {
                if let Some(opt) = defs.policy_with_flag(&flag) {
                    let pol = loc.display_any(&[&format!("policy_{}", opt.policy), &opt.policy]);
                    let optn = loc.display(&opt.option);
                    let current = snap
                        .policies
                        .iter()
                        .find(|p| p.policy == opt.policy)
                        .map(|p| loc.display(&p.selected));
                    let title = if negated {
                        format!("Change {pol} away from {optn}")
                    } else {
                        format!("Switch {pol} to {optn}")
                    };
                    let mut how = vec![format!(
                        "Policies \u{25b8} {pol} \u{25b8} {}.",
                        if negated {
                            "another option".to_string()
                        } else {
                            optn.clone()
                        }
                    )];
                    if let Some(c) = current {
                        how.push(format!("Yours now: {c}."));
                    }
                    fixes.push(make(
                        f,
                        "policy",
                        "policy",
                        title,
                        l.desc.clone().or(Some(met_title.clone())),
                        how,
                        gain,
                        None,
                    ));
                    continue;
                }
            }
            if let Some((t, negated)) = trigger
                .and_then(|t| find_scope_type(t, &["has_citizenship_type", "has_living_standard"]))
            {
                let what = loc.display(&t);
                let title = if negated {
                    format!("Stop giving {what}")
                } else {
                    format!("Give {what}")
                };
                fixes.push(make(
                    f,
                    "rights",
                    "rights",
                    format!("{title} ({met_title})"),
                    l.desc.clone(),
                    vec!["Species \u{25b8} rights.".into()],
                    gain,
                    None,
                ));
                continue;
            }
            if let Some((ed, false)) = trigger.and_then(|t| find_leaf(t, "has_edict", false)) {
                fixes.push(make(
                    f,
                    "edict",
                    "edict",
                    format!(
                        "Enact {}",
                        stellaris_gamedata::loc::strip_formatting(
                            &loc.display_any(&[&format!("edict_{ed}"), &ed])
                        )
                    ),
                    l.desc.clone(),
                    Vec::new(),
                    gain,
                    None,
                ));
                continue;
            }
            // naval capacity: say how far your fleets are from the line
            if let Some((v, false)) =
                trigger.and_then(|t| find_leaf(t, "used_naval_capacity_percent", false))
            {
                if let (Ok(line), Some((used, max))) =
                    (v.parse::<f64>(), naval.filter(|(_, m)| *m > 0.0))
                {
                    let (title, more) = if line >= 1.0 {
                        (
                            "Run your fleets over naval capacity".to_string(),
                            " Every ship over capacity raises your fleets' upkeep.",
                        )
                    } else {
                        (
                            format!(
                                "Use over {}% of your naval capacity",
                                (line * 100.0).round()
                            ),
                            "",
                        )
                    };
                    let how = vec![format!(
                        "Your fleets use {} of {} naval capacity ({}%) now; the demand is met above {}%.{more}",
                        used.round(),
                        max.round(),
                        (used / max * 100.0).round(),
                        (line * 100.0).round()
                    )];
                    fixes.push(make(
                        f,
                        "demand",
                        "other",
                        title,
                        l.desc.clone(),
                        how,
                        gain,
                        None,
                    ));
                    continue;
                }
            }
            fixes.push(make(
                f,
                "demand",
                "other",
                met_title,
                l.desc.clone(),
                Vec::new(),
                gain,
                None,
            ));
        }
    }
    // Council seats: the fix worth the most unity picks first. An empty seat, or a
    // seat whose councilor's ethic the ruler or another councilor also holds (no
    // faction loses its voice), can go to a leader with the wanted ethic: one of
    // yours first, else a recruitment candidate.
    seat_wants.sort_by(|a, b| {
        fixes[b.0]
            .unity
            .unwrap_or(0.0)
            .total_cmp(&fixes[a.0].unity.unwrap_or(0.0))
    });
    let mut taken_seats: BTreeSet<String> = BTreeSet::new();
    let mut taken_leaders: BTreeSet<LeaderId> = BTreeSet::new();
    for (fi, e) in &seat_wants {
        let ename = ethic_name(e);
        let mut cands: Vec<(&LeaderId, &Leader)> = snap
            .leaders
            .iter()
            .filter(|(id, l)| l.ethic.as_deref() == Some(e.as_str()) && !on_council.contains(id))
            .collect();
        cands.sort_by(|a, b| {
            b.1.owned
                .cmp(&a.1.owned)
                .then(b.1.level.unwrap_or(0).cmp(&a.1.level.unwrap_or(0)))
        });
        // (empty seat?, seat, candidate, who leaves)
        let mut opts: Vec<(bool, &CouncilSeat, LeaderId, Option<LeaderId>)> = Vec::new();
        for (id, l) in &cands {
            for c in &snap.council {
                if !seat_fits(&c.position, l) || c.leader == snap.ruler && c.leader.is_some() {
                    continue;
                }
                match c.leader {
                    None => opts.push((true, c, **id, None)),
                    Some(occ) => {
                        let oe = snap.leaders.get(&occ).and_then(|o| o.ethic.clone());
                        if oe.is_some_and(|oe| holders_but(&oe, occ) > 0) {
                            opts.push((false, c, **id, Some(occ)));
                        }
                    }
                }
            }
        }
        opts.sort_by_key(|o| (!o.0, !snap.leaders.get(&o.2).is_some_and(|l| l.owned)));
        let line = |o: &(bool, &CouncilSeat, LeaderId, Option<LeaderId>)| {
            let cand = snap.leaders.get(&o.2).map(leader_line).unwrap_or_default();
            let pool = !snap.leaders.get(&o.2).is_some_and(|l| l.owned);
            let who = if pool {
                format!("Recruit {cand} from the pool")
            } else {
                format!("Appoint {cand}")
            };
            match o.3.and_then(|x| snap.leaders.get(&x)) {
                None => format!("{who} to the empty {} seat.", seat_name(&o.1.position)),
                Some(occ) => format!(
                    "{who} to the {} seat in place of {}; {} stays on the council through others.",
                    seat_name(&o.1.position),
                    leader_line(occ),
                    occ.ethic.as_deref().map(ethic_name).unwrap_or_default()
                ),
            }
        };
        let pick = opts
            .iter()
            .position(|o| !taken_seats.contains(&o.1.position) && !taken_leaders.contains(&o.2));
        let fx = &mut fixes[*fi];
        match pick {
            Some(k) => {
                let o = &opts[k];
                taken_seats.insert(o.1.position.clone());
                taken_leaders.insert(o.2);
                let pool = !snap.leaders.get(&o.2).is_some_and(|l| l.owned);
                fx.cost = if pool { "recruit" } else { "seat" };
                fx.how.push(line(o));
                // other ways, for choice
                let mut seen = BTreeSet::from([(o.1.position.clone(), o.2)]);
                for alt in opts
                    .iter()
                    .filter(|a| seen.insert((a.1.position.clone(), a.2)))
                    .take(2)
                {
                    fx.how.push(format!("Or: {}", line(alt)));
                }
            }
            None if !opts.is_empty() => {
                fx.how.push(format!(
                    "{} (that seat or leader is already in another fix).",
                    line(&opts[0])
                ));
            }
            None => {
                fx.blocked = true;
                fx.how.push(format!(
                    "No leader with {ename} can take a seat now: none of yours or in the recruitment pool fits a free or spare seat. New candidates join the pool over time."
                ));
            }
        }
    }
    fixes.sort_by(|a, b| {
        a.blocked
            .cmp(&b.blocked)
            .then(b.unity.unwrap_or(0.0).total_cmp(&a.unity.unwrap_or(0.0)))
            .then(b.points.total_cmp(&a.points))
    });

    // the faction with the most to gain, and unity with every fix done
    let mut after: BTreeMap<u64, f64> = BTreeMap::new();
    for fx in fixes.iter().filter(|x| !x.blocked) {
        let e = after.entry(fx.faction).or_insert(fx.approval_from);
        *e = (*e + fx.points / 100.0).min(1.0);
    }
    let top = after
        .iter()
        .filter_map(|(id, to)| {
            let f = snap.people.factions.iter().find(|f| f.id == *id)?;
            let from = f.approval.unwrap_or(0.0);
            Some((f, from, *to, (to - from) * f.power.unwrap_or(0.0)))
        })
        .max_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(f, from, to, _)| TopFaction {
            faction: f.id,
            name: faction_name(f),
            from,
            to,
            fixes: fixes
                .iter()
                .filter(|x| x.faction == f.id && !x.blocked)
                .count(),
        });
    let unity_after = unity_per.map(|u| {
        snap.people
            .factions
            .iter()
            .map(|f| {
                u * f.power.unwrap_or(0.0)
                    * after
                        .get(&f.id)
                        .copied()
                        .unwrap_or(f.approval.unwrap_or(0.0))
            })
            .sum()
    });

    let levers = levers(snap, game, &councilors);
    Some(Politics {
        checks,
        fixes,
        levers,
        unity_now: budget_unity,
        unity_after,
        top,
    })
}

fn tracing_unknown(_faction: &str, _keys: &BTreeSet<String>) {
    #[cfg(debug_assertions)]
    if std::env::var_os("OVERSEER_DEBUG_DEMANDS").is_some() {
        eprintln!("demands of {_faction}: undecided {_keys:?}");
    }
}

/// Whether a `scope = { ... }` block somewhere in the condition holds a `leaf` key.
fn scope_has_leaf(c: &Cond, scope: &str, leaf_key: &str) -> bool {
    match c {
        Cond::Scope { key, inner } if key == scope => find_leaf(inner, leaf_key, false).is_some(),
        Cond::Scope { inner, .. } => scope_has_leaf(inner, scope, leaf_key),
        Cond::All(v) | Cond::Any(v) | Cond::NoneOf(v) | Cond::NotAll(v) => {
            v.iter().any(|x| scope_has_leaf(x, scope, leaf_key))
        }
        _ => false,
    }
}

/// The first `key = value` leaf in a condition, and whether it sits under a NOT.
fn find_leaf(c: &Cond, key: &str, neg: bool) -> Option<(String, bool)> {
    match c {
        Cond::Leaf { key: k, value, .. } if k == key => {
            Some((value.trim_matches('"').to_string(), neg))
        }
        Cond::All(v) | Cond::Any(v) => v.iter().find_map(|x| find_leaf(x, key, neg)),
        Cond::NoneOf(v) | Cond::NotAll(v) => v.iter().find_map(|x| find_leaf(x, key, !neg)),
        Cond::Scope { inner, .. } => find_leaf(inner, key, neg),
        _ => None,
    }
}

/// The `type` of the first `has_citizenship_type = { type = x }` (or similar).
fn find_scope_type(c: &Cond, keys: &[&str]) -> Option<(String, bool)> {
    fn walk(c: &Cond, keys: &[&str], neg: bool) -> Option<(String, bool)> {
        match c {
            Cond::Scope { key, inner } if keys.contains(&key.as_str()) => {
                leaf(inner, "type").map(|(_, t)| (t.to_string(), neg))
            }
            Cond::All(v) | Cond::Any(v) => v.iter().find_map(|x| walk(x, keys, neg)),
            Cond::NoneOf(v) | Cond::NotAll(v) => v.iter().find_map(|x| walk(x, keys, !neg)),
            Cond::Scope { inner, .. } => walk(inner, keys, neg),
            _ => None,
        }
    }
    walk(c, keys, false)
}

/// Every source of ethic attraction for the governing ethics, with its state.
fn levers(snap: &Snapshot, game: &GameData, councilors: &BTreeSet<u64>) -> Vec<Lever> {
    let loc = &game.loc;
    let m = &game.modifiers;
    let defs = &game.politics;
    let sm = |k: &str| game.world.static_modifiers.get(k);
    let poles: Vec<String> = snap
        .empire
        .ethics
        .iter()
        .filter_map(|e| pole(e))
        .map(String::from)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if poles.is_empty() {
        return Vec::new();
    }
    let facts = country_facts(snap);
    let ev = Evaluator::new(&game.triggers, &facts, Some(loc));
    // what a block does for the governing ethics: (ethics, value text, size)
    let pull = |f: &Fields| -> Option<(Vec<String>, String, f64)> {
        let gov = field(f, "pop_government_ethic_attraction").unwrap_or(0.0);
        let mut hit: Vec<(String, f64)> = Vec::new();
        for p in &poles {
            let v = gov + field(f, &format!("pop_ethic_{p}_attraction_mult")).unwrap_or(0.0);
            if v.abs() > 1e-9 {
                hit.push((p.clone(), v));
            }
        }
        if hit.is_empty() {
            return None;
        }
        let first = hit[0].1;
        let size = hit.iter().map(|h| h.1).fold(0.0, f64::max);
        let value = if hit.iter().all(|h| (h.1 - first).abs() < 1e-9) {
            pct(first)
        } else {
            hit.iter()
                .map(|(p, v)| format!("{} {}", loc.display(&format!("ethic_{p}")), pct(*v)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Some((hit.into_iter().map(|h| h.0).collect(), value, size))
    };
    let also = |f: &Fields| -> Vec<String> {
        f.iter()
            .filter(|(k, _)| !is_attraction_field(k))
            .filter_map(|(k, v)| {
                let name = loc.display_any(&[&format!("mod_{k}"), k]);
                let name = stellaris_gamedata::loc::strip_formatting(&name)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                // a name the game fills in at run time ("Add Attunement with [...]"), or none
                let last = name.rsplit(' ').next().unwrap_or("");
                if name.is_empty() || matches!(last, "with" | "from" | "of" | "for" | "to") {
                    return None;
                }
                let val = if k.ends_with("_mult") {
                    pct(*v)
                } else {
                    signed(*v)
                };
                Some(format!("{val} {name}"))
            })
            .take(3)
            .collect()
    };
    // offered and allowed: `no` with the reason when not, `later` when only research or a perk is missing
    let gate = |potential: &Cond, allow: &Cond| -> (&'static str, Option<String>) {
        let later = |reasons: &[String]| {
            !reasons.is_empty()
                && reasons.iter().all(|r| {
                    r.starts_with("has_technology")
                        || r.starts_with("has_ascension_perk")
                        || r.starts_with("has_tradition")
                })
        };
        let p = ev.eval(potential);
        if p.value == Tri::No {
            return if later(&p.reasons) {
                ("later", p.reasons.first().cloned())
            } else {
                ("no", p.reasons.first().cloned())
            };
        }
        let a = ev.eval(allow);
        match a.value {
            Tri::No if later(&a.reasons) => ("later", a.reasons.first().cloned()),
            Tri::No => ("no", a.reasons.first().cloned()),
            _ => ("open", None),
        }
    };
    let reason_text = |r: Option<String>| -> Option<String> {
        let r = r?;
        let (k, v) = r.split_once(" = ")?;
        let (k, v) = (k.trim(), v.trim().trim_matches('"'));
        Some(match k {
            "has_technology" => format!("Needs the {} technology.", loc.display(v)),
            "has_ascension_perk" => format!("Needs the {} ascension perk.", loc.display(v)),
            "has_tradition" => format!("Needs the {} tradition.", loc.display(v)),
            "has_ethic" | "has_civic" | "has_valid_civic" | "has_origin" | "has_authority"
            | "has_government" => {
                format!("Needs {}.", loc.display(v))
            }
            _ if k.starts_with("is_") && v == "yes" => {
                let e = format!("ethic_{}", &k[3..]);
                if m.ethic_axes.contains_key(&e) {
                    format!("Needs {} ethics.", loc.display(&e))
                } else {
                    "Not open to your empire.".to_string()
                }
            }
            _ => "Not open to your empire.".to_string(),
        })
    };
    let agenda_name = |k: &str| {
        let base = k.strip_suffix("_forceofwill").unwrap_or(k);
        stellaris_gamedata::loc::strip_formatting(&loc.display_any(&[
            &format!("council_agenda_{k}_name"),
            &format!("council_agenda_{base}_name"),
            k,
        ]))
    };
    let mut out: Vec<Lever> = Vec::new();
    let push = |out: &mut Vec<Lever>,
                key: &str,
                kind: &'static str,
                f: &Fields,
                state: &'static str,
                cost: Option<String>,
                note: String| {
        if let Some((ethics, value, _)) = pull(f) {
            out.push(Lever {
                key: key.to_string(),
                kind,
                // edicts are named under `edict_<key>` ("Decree: Hearts and Minds")
                name: stellaris_gamedata::loc::strip_formatting(&if kind == "edict" {
                    loc.display_any(&[&format!("edict_{key}"), key])
                } else {
                    loc.display(key)
                }),
                ethics,
                value,
                state,
                cost,
                note,
                also: also(f),
            });
        }
    };

    // the capital and other colony types
    for (ct, f) in &defs.colony_types {
        let count = snap
            .planets
            .iter()
            .filter(|p| p.designation.as_deref() == Some(ct))
            .count();
        if count == 0 {
            continue;
        }
        push(
            &mut out,
            ct,
            "capital",
            f,
            "on",
            None,
            format!(
                "Pops on {} pull harder to your ethics.",
                if count == 1 {
                    "this world".to_string()
                } else {
                    format!("these {count} worlds")
                }
            ),
        );
    }
    // ruler and councilors: each adds +1 to their ethic (count_councilors_with_ethic)
    for p in &poles {
        let e_key = format!("ethic_{p}");
        let holders = snap
            .leaders
            .iter()
            .filter(|(id, l)| {
                (councilors.contains(&id.0) || snap.ruler == Some(**id))
                    && l.ethic.as_deref().and_then(pole) == Some(p.as_str())
            })
            .count();
        let empty = snap.council.iter().filter(|c| c.leader.is_none()).count();
        let name = loc.display(&e_key);
        let (state, note) = if holders > 0 {
            (
                "on",
                format!(
                    "Your ruler and councilors with {name} add +1 pull each to it, empire-wide."
                ),
            )
        } else if empty > 0 {
            (
                "open",
                format!("No ruler or councilor holds {name}. A council seat is empty."),
            )
        } else {
            ("open", format!("No ruler or councilor holds {name}."))
        };
        out.push(Lever {
            key: format!("council:{p}"),
            kind: "council",
            name: format!("{name} on the council"),
            ethics: vec![p.clone()],
            // nobody holds it yet: what each one would add
            value: if holders > 0 {
                format!("+{holders}")
            } else {
                "+1 each".to_string()
            },
            state,
            cost: None,
            note,
            also: Vec::new(),
        });
    }
    // your factions: promote or stop suppressing
    for f in &snap.people.factions {
        let Some(p) = m.faction_ethics.get(&f.kind).and_then(|e| pole(e)) else {
            continue;
        };
        if !poles.iter().any(|x| x == p) {
            continue;
        }
        let fname = f
            .name
            .as_ref()
            .map(|t| loc.name(t))
            .unwrap_or_else(|| loc.display_any(&[&format!("pft_{}", f.kind), &f.kind]));
        let promoted = snap
            .country_modifiers
            .iter()
            .any(|k| k == &format!("promoted_{p}"));
        let field_key = format!("pop_ethic_{p}_attraction_mult");
        if f.suppressed {
            if let Some(v) = sm(&format!("suppressed_{p}")).and_then(|x| field(x, &field_key)) {
                out.push(Lever {
                    key: format!("suppressed_{p}"),
                    kind: "faction",
                    name: format!("Stop suppressing the {fname}"),
                    ethics: vec![p.to_string()],
                    value: format!("{} gone", pct(v)),
                    state: "fix",
                    cost: Some("free".into()),
                    note: format!(
                        "Suppressing the {fname} cuts {} pull empire-wide.",
                        loc.display(&format!("ethic_{p}"))
                    ),
                    also: Vec::new(),
                });
            }
        }
        if let Some(v) = sm(&format!("promoted_{p}")).and_then(|x| field(x, &field_key)) {
            let (state, note) = if promoted {
                ("on", format!("You promote the {fname}."))
            } else if f.suppressed {
                ("later", "Only once the suppression ends.".to_string())
            } else {
                ("open", format!("Promote the {fname} in the Factions view."))
            };
            out.push(Lever {
                key: format!("promoted_{p}"),
                kind: "faction",
                name: format!("Promote the {fname}"),
                ethics: vec![p.to_string()],
                value: pct(v),
                state,
                cost: (!promoted)
                    .then(|| {
                        defs.promote_cost
                            .map(|c| format!("{c} unity"))
                            .unwrap_or_default()
                    })
                    .filter(|c| !c.is_empty()),
                note,
                also: Vec::new(),
            });
        }
    }
    // edicts and campaigns
    for (k, f) in &m.edicts {
        let Some(g) = defs.edicts.get(k) else {
            continue;
        };
        let active = snap.edicts.iter().any(|e| &e.edict == k);
        let missing = g
            .prerequisites
            .iter()
            .find(|t| !snap.research.researched.iter().any(|r| &r.tech == *t));
        let (state, why) = if active {
            ("on", None)
        } else {
            match gate(&g.potential, &g.allow) {
                ("no", w) => ("no", w),
                _ if missing.is_some() => {
                    ("later", missing.map(|t| format!("has_technology = {t}")))
                }
                other => other,
            }
        };
        let kind_name = if g.category.as_deref() == Some("campaigns") {
            "Campaign"
        } else {
            "Edict"
        };
        let note = reason_text(why).unwrap_or_else(|| {
            if active {
                format!("{kind_name} in force.")
            } else {
                format!("{kind_name}.")
            }
        });
        push(
            &mut out,
            k,
            "edict",
            f,
            state,
            Some(kind_name.to_lowercase()),
            note,
        );
    }
    // council agendas: what they do while running and the modifier they leave
    for (k, a) in &defs.agendas {
        // a Force of Will copy of an agenda: show one of the two
        if let Some(base) = k.strip_suffix("_forceofwill") {
            if defs.agendas.contains_key(base) && snap.council_agenda.as_deref() != Some(k.as_str())
            {
                continue;
            }
        }
        let finish = a.finish_modifier.as_deref().and_then(sm);
        let running = snap.council_agenda.as_deref() == Some(k.as_str());
        let finished = a
            .finish_modifier
            .as_ref()
            .is_some_and(|fm| snap.country_modifiers.contains(fm));
        let cooldown = snap.agenda_cooldowns.iter().find(|(x, _)| x == k);
        let big = finish
            .filter(|f| pull(f).is_some())
            .or(Some(&a.modifier).filter(|f| pull(f).is_some()));
        let Some(fields) = big else { continue };
        let (state, note) = if finished {
            ("on", "Finished: its modifier is in force.".to_string())
        } else if running {
            let p = snap
                .council_agenda_progress
                .map(|p| format!(" ({p:.0} progress so far)"))
                .unwrap_or_default();
            let _ = p;
            ("on", "Your council is working on it now.".to_string())
        } else if let Some((_, until)) = cooldown {
            (
                "later",
                format!(
                    "On cooldown{}.",
                    until
                        .as_deref()
                        .map(|d| format!(" until {d}"))
                        .unwrap_or_default()
                ),
            )
        } else {
            let (s, why) = gate(&a.potential, &a.allow);
            let busy = snap
                .council_agenda
                .as_deref()
                .map(|r| {
                    format!(
                        " Your council runs one at a time: {} is running now.",
                        agenda_name(r)
                    )
                })
                .unwrap_or_default();
            (
                s,
                reason_text(why).unwrap_or_else(|| format!("Council agenda.{busy}")),
            )
        };
        let running_pull = pull(&a.modifier).map(|(_, v, _)| v);
        let mut also_list = also(fields);
        if let (Some(rp), true) = (running_pull, finish.is_some()) {
            also_list.insert(0, format!("{rp} while it runs"));
        }
        if let Some((ethics, value, _)) = pull(fields) {
            out.push(Lever {
                key: k.clone(),
                kind: "agenda",
                name: agenda_name(k),
                ethics,
                value,
                state,
                cost: Some("agenda".into()),
                note,
                also: also_list,
            });
        }
    }
    // ascension perks (their unconditional and triggered modifiers)
    let perk_keys: BTreeSet<&String> = m
        .perks
        .keys()
        .chain(m.triggered.keys().filter(|k| k.starts_with("ap_")))
        .collect();
    for k in perk_keys {
        let mut f: Fields = m.perks.get(k).cloned().unwrap_or_default();
        for t in m.triggered.get(k).into_iter().flatten() {
            if ev.eval(&t.potential).value != Tri::No {
                f.extend(t.fields.iter().cloned());
            }
        }
        if pull(&f).is_none() {
            continue;
        }
        let held = snap.traditions.ascension_perks.contains(k);
        let (state, why) = if held {
            ("on", None)
        } else {
            match defs.perks.get(k) {
                Some(g) => {
                    let (s, w) = gate(&g.potential, &g.allow);
                    (if s == "open" { "later" } else { s }, w)
                }
                None => ("later", None),
            }
        };
        let note = if held {
            "Taken.".into()
        } else {
            reason_text(why).unwrap_or_else(|| "Ascension perk: needs a free perk slot.".into())
        };
        push(
            &mut out,
            k,
            "perk",
            &f,
            state,
            (!held).then(|| "perk".into()),
            note,
        );
    }
    // policies
    for (k, f) in &m.policies {
        let Some(opt) = defs.policies.get(k) else {
            continue;
        };
        let on = snap
            .policies
            .iter()
            .any(|p| p.policy == opt.policy && p.selected == opt.option);
        let (state, why) = if on {
            ("on", None)
        } else {
            gate(&opt.potential, &opt.valid)
        };
        let pol = loc.display_any(&[&format!("policy_{}", opt.policy), &opt.policy]);
        let note = reason_text(why).unwrap_or_else(|| format!("Policy: {pol}."));
        if let Some((ethics, value, _)) = pull(f) {
            out.push(Lever {
                key: k.clone(),
                kind: "policy",
                name: stellaris_gamedata::loc::strip_formatting(&loc.display(&opt.option)),
                ethics,
                value,
                state,
                cost: Some("policy".into()),
                note,
                also: also(f),
            });
        }
    }
    // traditions, civics, the authority, councilor seats: in force or not
    for (k, f) in &m.traditions {
        let held = snap.traditions.picks.contains(k);
        let tree = game.defs.tradition_category_of(k).map(|c| loc.display(c));
        let note = if held {
            "Adopted.".into()
        } else {
            format!(
                "Tradition{}.",
                tree.map(|t| format!(" in {t}")).unwrap_or_default()
            )
        };
        push(
            &mut out,
            k,
            "tradition",
            f,
            if held { "on" } else { "later" },
            None,
            note,
        );
    }
    for c in snap.empire.civics.iter().chain(snap.empire.origin.iter()) {
        if let Some(f) = m.civics.get(c) {
            push(&mut out, c, "civic", f, "on", None, "Your civic.".into());
        }
    }
    if let Some(a) = &snap.empire.authority {
        if let Some(f) = m.authorities.get(a) {
            push(
                &mut out,
                a,
                "authority",
                f,
                "on",
                None,
                "Your authority.".into(),
            );
        }
    }
    for seat in &snap.council {
        if let Some(f) = m.councilors.get(&seat.position) {
            let filled = seat.leader.is_some();
            push(
                &mut out,
                &seat.position,
                "councilor",
                f,
                if filled { "on" } else { "open" },
                None,
                if filled {
                    "Seat filled.".into()
                } else {
                    "Seat empty.".into()
                },
            );
        }
    }
    // buildings with planet-wide attraction
    for (k, b) in &defs.buildings {
        let count = snap
            .planets
            .iter()
            .filter(|p| p.buildings.iter().any(|x| x == k))
            .count();
        let missing: Vec<&String> = b
            .techs
            .iter()
            .filter(|t| !snap.research.researched.iter().any(|r| &r.tech == *t))
            .collect();
        let (state, note) = if count > 0 {
            (
                "on",
                format!(
                    "Built on {count} world{}: pulls pops there.",
                    if count == 1 { "" } else { "s" }
                ),
            )
        } else if !missing.is_empty() {
            (
                "later",
                format!(
                    "Needs {}.",
                    missing
                        .iter()
                        .map(|t| loc.display(t))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
        } else {
            match ev.eval(&b.potential).value {
                Tri::No => ("no", "Not buildable for you.".into()),
                _ => ("open", "Building: pulls pops on its world.".into()),
            }
        };
        push(&mut out, k, "building", &b.fields, state, None, note);
    }
    // governors: a planet's governor adds pull to their ethic there
    if let Some(g) = defs
        .governor
        .iter()
        .find(|g| g.kind == "planet" && !g.opposed)
    {
        for p in &poles {
            let governed: Vec<&Planet> = snap
                .planets
                .iter()
                .filter(|pl| {
                    pl.governor
                        .and_then(|l| snap.leaders.get(&l))
                        .and_then(|l| l.ethic.as_deref())
                        .and_then(pole)
                        == Some(p.as_str())
                })
                .collect();
            let without = snap
                .planets
                .iter()
                .filter(|pl| pl.governor.is_none())
                .count();
            let name = loc.display(&format!("ethic_{p}"));
            out.push(Lever {
                key: format!("governor:{p}"),
                kind: "governor",
                name: format!("{name} governors"),
                ethics: vec![p.clone()],
                value: signed(g.add),
                state: if governed.is_empty() { "open" } else { "on" },
                cost: None,
                note: format!(
                    "A governor with {name} adds {} pull on their world. {} {} one; {without} {} no governor.",
                    signed(g.add),
                    match governed.len() { 0 => "None of your worlds".to_string(), 1 => "1 world".to_string(), k => format!("{k} worlds") },
                    if governed.len() == 1 { "has" } else { "have" },
                    if without == 1 { "has" } else { "have" }
                ),
                also: Vec::new(),
            });
        }
    }
    // same source listed twice (a triggered and a plain block, or two policies
    // with the same option): keep the one in the best state
    let rank = |s: &str| match s {
        "fix" => 0,
        "on" => 1,
        "open" => 2,
        "later" => 3,
        _ => 4,
    };
    out.sort_by(|a, b| rank(a.state).cmp(&rank(b.state)));
    let mut seen = BTreeSet::new();
    out.retain(|l| {
        seen.insert(l.key.clone())
            && seen.insert(format!("{}\u{1f}{}\u{1f}{}", l.kind, l.name, l.value))
    });
    let rank = |s: &str| match s {
        "fix" => 0,
        "open" => 1,
        "on" => 2,
        "later" => 3,
        _ => 4,
    };
    out.sort_by(|a, b| {
        rank(a.state)
            .cmp(&rank(b.state))
            .then(a.kind.cmp(b.kind))
            .then(a.name.cmp(&b.name))
    });
    out
}
