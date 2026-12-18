//! What the map's empire knows: its fog of war and its intel on other empires.
//!
//! With [`View::Intel`] the map is built from copies of the galaxy, the diplomacy and the
//! empire cards cut down to what the empire could see in-game, so every verdict uses only
//! that. [`View::Hidden`] goes further: every other empire counts as never met, with no
//! intel on it. [`View::All`] is the save as it is.
//!
//! What each intel level shows follows the game's files (`common/intel_levels`,
//! `common/intel_categories`, `INTEL_LEVEL_DESC`):
//!
//! | Intel on an empire | Shows |
//! |---|---|
//! | met | its name, flag and colour |
//! | 10 (government 1) | where its capital is |
//! | 20 (diplomacy 1) | its federation, its rivalries |
//! | 30 (military 1) | its fleet against yours in the game's words, its starbases, the war it is preparing |
//! | 50 (diplomacy 2) | its pacts, overlord and subjects |
//! | 90 (military 3, economy 3) | its fleets and their exact power, its colonies' pops and output |
//!
//! | Intel on a system | Shows |
//! |---|---|
//! | low (explored or charted) | the system, its lanes and owner, how many planets it has |
//! | medium | planet types, deposits, dig sites |
//! | high, full (sensor range) | fleets moving in it, the defences of its starbase |
//!
//! Other empires' technologies stay unknown at every level: the game's technology intel
//! only tells how far along they are.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use stellaris_export::empires::{EmpireCard, Joiner};
use stellaris_export::Report;
use stellaris_save::extract::galaxy::Galaxy;
use stellaris_save::Snapshot;

/// The name an empire goes by before you meet it.
pub const UNMET: &str = "Unidentified empire";
/// The name every other empire goes by when you choose to hide them.
pub const HIDDEN: &str = "Hidden empire";

/// Which galaxy the map is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Everything the save records.
    All,
    /// What the empire's intel and exploration show, as in the game.
    Intel,
    /// As [`View::Intel`], with every other empire unmet.
    Hidden,
}

impl View {
    pub fn key(self) -> &'static str {
        match self {
            View::All => "all",
            View::Intel => "intel",
            View::Hidden => "off",
        }
    }
    /// What an empire you don't know goes by, and the same in a sentence.
    fn alias(self) -> (&'static str, &'static str) {
        match self {
            View::Hidden => (HIDDEN, "a hidden empire"),
            _ => (UNMET, "an unidentified empire"),
        }
    }
}

/// A fleet figure as far as intel goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Known {
    Exact,
    /// The game's word for it against yours, and the share of yours it stands for.
    Word(&'static str, f64),
    Unknown,
}

/// The game's words for a fleet against yours (`RELATIVE_POWER_*`), the share of yours
/// each is taken as when a number is needed, and what each means.
const WORDS: [(f64, &str, f64, &str); 5] = [
    (2.5, "Overwhelming", 3.0, "far stronger than yours"),
    (1.5, "Superior", 2.0, "stronger than yours"),
    (1.0 / 1.5, "Equivalent", 1.0, "about as strong as yours"),
    (1.0 / 2.5, "Inferior", 0.5, "weaker than yours"),
    (0.0, "Pathetic", 0.2, "much weaker than yours"),
];

/// The word for a fleet `ratio` times yours: superior from 1.5×, overwhelming from 2.5×,
/// and the same steps below (as the Empires view words it).
fn word_for(ratio: f64) -> (&'static str, f64) {
    let i = if ratio >= WORDS[0].0 {
        0
    } else if ratio >= WORDS[1].0 {
        1
    } else if ratio > WORDS[2].0 {
        2
    } else if ratio > WORDS[3].0 {
        3
    } else {
        4
    };
    (WORDS[i].1, WORDS[i].2)
}

/// What the words mean, for the verdicts' sentences.
pub fn meaning(word: &str) -> &'static str {
    WORDS
        .iter()
        .find(|w| w.1 == word)
        .map(|w| w.3)
        .unwrap_or("unknown")
}

/// Intel needed for each level of a category (`common/intel_levels`).
const GOV: [i64; 4] = [10, 40, 70, 99];
const DIP: [i64; 4] = [20, 50, 80, 99];
const ECO: [i64; 4] = [30, 60, 90, 99];
const MIL: [i64; 4] = [30, 60, 90, 99];

fn level(v: i64, at: &[i64; 4]) -> u8 {
    at.iter().filter(|&&t| v >= t).count() as u8
}

/// Intel needed to see a fleet in the game's words, and exactly.
pub const NEED_WORD: i64 = 30;
pub const NEED_EXACT: i64 = 90;

#[derive(Debug, Clone)]
pub struct Fog {
    pub view: View,
    pub me: u64,
    /// Countries the intel rules apply to: the listed empires other than yours.
    ruled: BTreeSet<u64>,
    met: BTreeSet<u64>,
    /// Intel (0-100) on each ruled country; 0 when unmet.
    intel: BTreeMap<u64, i64>,
    /// How each ruled country's fleet is known.
    known: BTreeMap<u64, Known>,
    /// The real names of the empires not met, to keep out of every sentence.
    hidden_names: Vec<String>,
    our: f64,
    charted: BTreeSet<u64>,
    best: BTreeMap<u64, u8>,
    now: BTreeMap<u64, u8>,
    /// Stars you have no intel on, where they are.
    pub unknown: Vec<[f64; 2]>,
    /// Lanes from a known system into unexplored space: (system, where the lane points).
    pub stubs: Vec<(u64, [f64; 2])>,
}

impl Fog {
    pub fn view(&self) -> View {
        self.view
    }
    /// Does this empire's intel limit what is known of `c`?
    pub fn rules(&self, c: u64) -> bool {
        self.ruled.contains(&c)
    }
    pub fn met(&self, c: u64) -> bool {
        !self.rules(c) || self.met.contains(&c)
    }
    pub fn intel(&self, c: u64) -> Option<i64> {
        self.rules(c)
            .then(|| self.intel.get(&c).copied().unwrap_or(0))
    }
    fn at(&self, c: u64, cat: &[i64; 4], lvl: u8) -> bool {
        !self.rules(c) || level(self.intel.get(&c).copied().unwrap_or(0), cat) >= lvl
    }
    /// Where its capital is (government 1).
    pub fn sees_capital(&self, c: u64) -> bool {
        self.at(c, &GOV, 1)
    }
    /// Its federation and rivalries (diplomacy 1).
    pub fn sees_federation(&self, c: u64) -> bool {
        self.at(c, &DIP, 1)
    }
    /// Its pacts, overlord and subjects (diplomacy 2).
    pub fn sees_pacts(&self, c: u64) -> bool {
        self.at(c, &DIP, 2)
    }
    /// Its starbases and the war it is preparing (military 1).
    pub fn sees_military(&self, c: u64) -> bool {
        self.at(c, &MIL, 1)
    }
    /// Its fleets wherever they are (military 3).
    pub fn sees_fleets(&self, c: u64) -> bool {
        self.at(c, &MIL, 3)
    }
    /// Its colonies' pops and output (economy 3).
    pub fn sees_economy(&self, c: u64) -> bool {
        self.at(c, &ECO, 3)
    }
    pub fn power(&self, c: u64) -> Known {
        self.known.get(&c).copied().unwrap_or(Known::Exact)
    }
    /// The game's word for `c`'s fleet when the exact figure is beyond your intel
    /// ("Unknown" when even that is).
    pub fn word(&self, c: u64) -> Option<String> {
        match self.power(c) {
            Known::Exact => None,
            Known::Word(w, _) => Some(w.to_string()),
            Known::Unknown => Some("Unknown".into()),
        }
    }
    /// The same for a side: exact only when every member is; the word is for their
    /// fleets taken together.
    pub fn side_word(&self, ids: &[u64], total: f64) -> Option<String> {
        let ks: Vec<Known> = ids.iter().map(|&c| self.power(c)).collect();
        if ks.iter().all(|k| *k == Known::Exact) {
            None
        } else if ks.contains(&Known::Unknown) {
            Some("Unknown".into())
        } else {
            Some(word_for(total / self.our.max(1.0)).0.to_string())
        }
    }
    pub fn charted(&self, sys: u64) -> bool {
        self.charted.contains(&sys)
    }
    /// Planet types and deposits are known from medium intel on a system.
    pub fn sees_planets(&self, sys: u64) -> bool {
        self.best.get(&sys).copied().unwrap_or(0) >= 2
    }
    /// Fleet movement is known from high intel on a system (sensor range).
    pub fn in_sensors(&self, sys: u64) -> bool {
        self.now.get(&sys).copied().unwrap_or(0) >= 3
    }
    /// A starbase's defences: in sensor range, or with military intel on its owner.
    pub fn sees_station(&self, owner: u64, sys: u64) -> bool {
        owner == self.me || self.in_sensors(sys) || self.sees_military(owner)
    }

    /// Takes the names of empires not met out of every string in `v`.
    pub fn scrub(&self, v: &mut Value) {
        if self.hidden_names.is_empty() {
            return;
        }
        match v {
            Value::String(s) => {
                let t = self.scrub_text(s);
                if t != *s {
                    *s = t;
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| self.scrub(x)),
            Value::Object(o) => o.values_mut().for_each(|x| self.scrub(x)),
            _ => {}
        }
    }
    fn scrub_text(&self, s: &str) -> String {
        let with = self.view.alias().1;
        let mut t = s.to_string();
        for n in &self.hidden_names {
            t = replace_word(&t, n, with);
        }
        // a sentence that now starts with it
        if t.starts_with(with) && !s.starts_with(with) {
            let mut c = t.chars();
            if let Some(first) = c.next() {
                t = first.to_uppercase().chain(c).collect();
            }
        }
        t
    }
}

/// Replaces whole-word occurrences of `name` (not inside a longer word).
fn replace_word(text: &str, name: &str, with: &str) -> String {
    if name.is_empty() || !text.contains(name) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(name) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + name.len()..].chars().next();
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        out.push_str(&rest[..i]);
        if word(before) || word(after) {
            out.push_str(name);
        } else {
            out.push_str(with);
        }
        rest = &rest[i + name.len()..];
    }
    out.push_str(rest);
    out
}

fn all_cards(r: &Report) -> Vec<&EmpireCard> {
    r.empires
        .as_ref()
        .map(|e| {
            std::iter::once(&e.you)
                .chain(e.groups.iter().flat_map(|g| g.empires.iter()))
                .collect()
        })
        .unwrap_or_default()
}

/// The galaxy, diplomacy and empire cards as `view` lets the map's empire know them, and
/// what it knows; `None` for [`View::All`].
pub fn limit(
    view: View,
    g: &Galaxy,
    snap: &Snapshot,
    report: &Report,
) -> Option<(Galaxy, Snapshot, Report, Fog)> {
    if view == View::All {
        return None;
    }
    let me = snap.player.country.0;
    let cards = all_cards(report);
    let our = cards
        .iter()
        .find(|c| c.id == me)
        .and_then(|c| c.power)
        .or_else(|| g.countries.get(&me).and_then(|c| c.military_power))
        .unwrap_or(1.0)
        .max(1.0);

    // ---- intel on each empire
    let mut fog = Fog {
        view,
        me,
        ruled: BTreeSet::new(),
        met: BTreeSet::new(),
        intel: BTreeMap::new(),
        known: BTreeMap::new(),
        hidden_names: Vec::new(),
        our,
        charted: BTreeSet::new(),
        best: BTreeMap::new(),
        now: BTreeMap::new(),
        unknown: Vec::new(),
        stubs: Vec::new(),
    };
    for c in cards.iter().filter(|c| c.id != me) {
        fog.ruled.insert(c.id);
        let met = view == View::Intel && c.met;
        let v = if met {
            c.intel.unwrap_or(0).clamp(0, 100)
        } else {
            0
        };
        if met {
            fog.met.insert(c.id);
        } else if !c.name.is_empty() && c.name != UNMET && c.name != HIDDEN {
            fog.hidden_names.push(c.name.clone());
        }
        fog.intel.insert(c.id, v);
        let real = c
            .power
            .or_else(|| g.countries.get(&c.id).and_then(|x| x.military_power))
            .unwrap_or(0.0);
        let k = if v >= NEED_EXACT {
            Known::Exact
        } else if v >= NEED_WORD {
            let (w, share) = word_for(real / our);
            Known::Word(w, share)
        } else {
            Known::Unknown
        };
        fog.known.insert(c.id, k);
    }
    // longest first, so a name holding a shorter one goes whole
    fog.hidden_names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    fog.hidden_names.dedup();

    // ---- systems: explored and charted only
    let s = &g.sight;
    let all_ids: BTreeSet<u64> = g.systems.iter().map(|x| x.id).collect();
    fog.charted = if s.read {
        s.charted
            .iter()
            .copied()
            .filter(|x| all_ids.contains(x))
            .collect()
    } else {
        all_ids.clone()
    };
    for (id, v) in s.best.iter().enumerate() {
        fog.best.insert(id as u64, *v);
    }
    for (id, v) in s.now.iter().enumerate() {
        fog.now.insert(id as u64, *v);
    }
    if !s.read {
        for &id in &all_ids {
            fog.best.insert(id, 4);
        }
    }
    let pos: BTreeMap<u64, [f64; 2]> = g.systems.iter().map(|x| (x.id, [x.x, x.y])).collect();
    let mut g2 = g.clone();
    let mut stubs = Vec::new();
    for sys in &mut g2.systems {
        if !fog.charted.contains(&sys.id) {
            continue;
        }
        sys.lanes.retain(|(to, _)| {
            let known = fog.charted.contains(to);
            if !known {
                if let Some(p) = pos.get(to) {
                    stubs.push((sys.id, *p));
                }
            }
            known
        });
    }
    fog.unknown = g
        .systems
        .iter()
        .filter(|x| !fog.charted.contains(&x.id))
        .map(|x| [(x.x * 100.0).round() / 100.0, (x.y * 100.0).round() / 100.0])
        .collect();
    fog.stubs = stubs;
    let fog = fog;
    // the power the verdicts reckon with: exact, the word's share of yours, or as strong
    // as yours when even the word is unknown (so nobody is waved off unseen)
    let est = |c: u64, real: f64| -> f64 {
        match fog.power(c) {
            Known::Exact => real,
            Known::Word(_, share) => (share * our).round(),
            Known::Unknown => our.round(),
        }
    };
    g2.systems.retain(|x| fog.charted.contains(&x.id));
    g2.planet_system.retain(|_, sys| fog.charted.contains(sys));
    g2.nebulae
        .retain(|n| n.systems.iter().any(|x| fog.charted.contains(x)));
    let bypass_sys: BTreeMap<u64, Option<u64>> =
        g.bypasses.iter().map(|b| (b.id, b.system)).collect();
    g2.bypasses
        .retain(|b| b.system.is_some_and(|x| fog.charted.contains(&x)));
    for b in &mut g2.bypasses {
        let far = b
            .linked_to
            .and_then(|l| bypass_sys.get(&l).copied().flatten());
        if !far.is_some_and(|x| fog.charted.contains(&x)) {
            b.linked_to = None;
        }
    }

    // ---- starbases, fleets and stations
    g2.starbases
        .retain(|b| b.system.is_some_and(|x| fog.charted.contains(&x)));
    for b in &mut g2.starbases {
        if let (Some(o), Some(sys)) = (b.owner, b.system) {
            if !fog.sees_station(o, sys) {
                b.power = 0.0;
            }
        }
    }
    let sensors: BTreeSet<u64> = s.fleets.iter().copied().collect();
    let seen: BTreeSet<(u64, u64)> = s.hostiles.iter().map(|h| (h.system, h.owner)).collect();
    g2.fleets.retain(|f| {
        let Some(sys) = f.system else {
            return f.owner == Some(me);
        };
        if !fog.charted.contains(&sys) {
            return false;
        }
        let Some(o) = f.owner else {
            return sensors.contains(&f.id);
        };
        if o == me || sensors.contains(&f.id) {
            return true;
        }
        match f.ship_class.as_deref().unwrap_or("") {
            // stations stand still where anyone exploring sees them
            "shipclass_starbase"
            | "shipclass_mining_station"
            | "shipclass_research_station"
            | "shipclass_observation_station" => true,
            // defence platforms count with the starbase they guard
            "shipclass_military_station" => fog.sees_station(o, sys),
            _ => fog.rules(o) && fog.sees_fleets(o) || seen.contains(&(sys, o)),
        }
    });
    let kept: BTreeSet<u64> = g2.fleets.iter().map(|f| f.id).collect();
    for c in g2.countries.values_mut() {
        c.fleets.retain(|f| kept.contains(f));
    }

    // ---- colonies, megastructures, dig sites
    g2.colonies.retain(|p, _| g2.planet_system.contains_key(p));
    for c in g2.colonies.values_mut() {
        if let Some(o) = c.owner {
            if !fog.sees_economy(o) {
                c.pops = None;
                c.produces.clear();
            }
        }
    }
    g2.megastructures
        .retain(|m| m.system.is_some_and(|x| fog.charted.contains(&x)));
    g2.sites.retain(|x| {
        g2.planet_system
            .get(&x.planet)
            .is_some_and(|sys| fog.sees_planets(*sys))
    });

    // ---- countries
    for (&id, c) in g2.countries.iter_mut() {
        if !fog.rules(id) {
            continue;
        }
        if !fog.met(id) {
            c.name = None;
            c.colors.clear();
            c.personality = None;
        }
        if !fog.sees_capital(id) {
            c.capital_planet = None;
            c.starting_system = None;
        }
        if !fog.sees_military(id) {
            c.war_plan = None;
        }
        c.techs.clear();
        c.military_power = c.military_power.map(|p| est(id, p));
    }
    let knows = |a: u64, b: u64, at: &dyn Fn(u64) -> bool| -> bool {
        a == me || b == me || (fog.met(a) && fog.met(b) && (at(a) || at(b)))
    };
    g2.relations
        .closed
        .retain(|&(a, b)| knows(a, b, &|c| fog.sees_pacts(c)));
    g2.relations
        .rivals
        .retain(|&(a, b)| knows(a, b, &|c| fog.sees_federation(c)));
    g2.relations
        .alliances
        .retain(|&(a, b)| knows(a, b, &|c| fog.sees_pacts(c)));

    // ---- diplomacy
    let mut snap2 = snap.clone();
    let d = &mut snap2.diplomacy;
    for f in &mut d.federations {
        f.members
            .retain(|m| m.0 == me || (fog.met(m.0) && fog.sees_federation(m.0)));
        f.associates
            .retain(|m| m.0 == me || (fog.met(m.0) && fog.sees_federation(m.0)));
    }
    d.federations
        .retain(|f| !f.members.is_empty() || !f.associates.is_empty());
    d.subjects
        .retain(|x| knows(x.overlord.0, x.subject.0, &|c| fog.sees_pacts(c)));
    d.defensive_pacts
        .retain(|(a, b)| knows(a.0, b.0, &|c| fog.sees_pacts(c)));
    d.non_aggression
        .retain(|(a, b)| knows(a.0, b.0, &|c| fog.sees_pacts(c)));
    d.guarantees
        .retain(|(a, b)| knows(a.0, b.0, &|c| fog.sees_pacts(c)));
    d.wars.retain(|w| {
        let ps: Vec<u64> = w
            .attackers
            .iter()
            .chain(w.defenders.iter())
            .map(|p| p.country.0)
            .collect();
        ps.contains(&me) || ps.iter().any(|&p| fog.rules(p) && fog.met(p))
    });

    // ---- empire cards
    let mut report2 = report.clone();
    if let Some(e) = report2.empires.as_mut() {
        let real: BTreeMap<u64, f64> = all_cards(report)
            .iter()
            .map(|c| (c.id, c.power.unwrap_or(0.0)))
            .collect();
        let rp = |id: u64| real.get(&id).copied().unwrap_or(0.0);
        let name_of = |id: u64, n: &str| -> String {
            if fog.met(id) {
                n.to_string()
            } else {
                view.alias().0.to_string()
            }
        };
        let fix_joiners = |js: &mut Vec<Joiner>| {
            for j in js.iter_mut() {
                j.power = est(j.id, j.power);
                j.name = name_of(j.id, &j.name);
            }
        };
        let fix_card = |c: &mut EmpireCard| {
            if c.id == me {
                return;
            }
            c.name = name_of(c.id, &c.name);
            if !fog.met(c.id) {
                c.adjective = None;
            }
            c.power = c.power.map(|p| est(c.id, p));
            if !fog.sees_federation(c.id) {
                c.federation = None;
            }
            if !fog.sees_pacts(c.id) {
                c.overlord = None;
                c.subjects.clear();
            }
            if let Some(w) = c.war.as_mut() {
                fix_joiners(&mut w.enemies);
                fix_joiners(&mut w.allies);
                fix_joiners(&mut w.stays_out);
                w.enemy_power = w.enemies.iter().map(|j| j.power).sum();
                w.ally_power = w.allies.iter().map(|j| j.power).sum();
            }
        };
        fix_card(&mut e.you);
        for grp in &mut e.groups {
            for c in &mut grp.empires {
                fix_card(c);
            }
            grp.total_power = grp.empires.iter().filter_map(|c| c.power).sum();
        }
        e.wars.retain(|w| {
            w.involves_you
                || w.attackers
                    .iter()
                    .chain(w.defenders.iter())
                    .any(|p| p.id == me || (fog.rules(p.id) && fog.met(p.id)))
        });
        for w in &mut e.wars {
            for p in w.attackers.iter_mut().chain(w.defenders.iter_mut()) {
                p.power = est(p.id, p.power);
                p.name = name_of(p.id, &p.name);
            }
            w.attacker_power = w.attackers.iter().map(|p| p.power).sum();
            w.defender_power = w.defenders.iter().map(|p| p.power).sum();
        }
        for f in &mut e.federations {
            let ok = |id: u64| id == me || (fog.met(id) && fog.sees_federation(id));
            f.members.retain(|m| ok(m.id));
            f.associates.retain(|m| ok(m.id));
            f.total_power = f
                .members
                .iter()
                .chain(f.associates.iter())
                .map(|m| est(m.id, rp(m.id)))
                .sum();
            if f.president.as_ref().is_some_and(|p| !ok(p.id)) {
                f.president = None;
            }
        }
        e.federations
            .retain(|f| !f.members.is_empty() || !f.associates.is_empty());
    }
    Some((g2, snap2, report2, fog))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_follow_the_game() {
        assert_eq!(word_for(3.0).0, "Overwhelming");
        assert_eq!(word_for(2.5).0, "Overwhelming");
        assert_eq!(word_for(2.0).0, "Superior");
        assert_eq!(word_for(1.0).0, "Equivalent");
        assert_eq!(word_for(0.5).0, "Inferior");
        assert_eq!(word_for(0.1).0, "Pathetic");
        assert_eq!(word_for(0.0).0, "Pathetic");
    }

    #[test]
    fn levels_follow_the_game() {
        assert_eq!(level(9, &GOV), 0);
        assert_eq!(level(10, &GOV), 1);
        assert_eq!(level(29, &MIL), 0);
        assert_eq!(level(30, &MIL), 1);
        assert_eq!(level(89, &MIL), 2);
        assert_eq!(level(90, &MIL), 3);
        assert_eq!(level(49, &DIP), 1);
        assert_eq!(level(50, &DIP), 2);
    }

    #[test]
    fn names_go_whole_words_only() {
        assert_eq!(
            replace_word(
                "War of the Blorg Union",
                "Blorg Union",
                "an unidentified empire"
            ),
            "War of the an unidentified empire"
        );
        assert_eq!(replace_word("Blorgish", "Blorg", "x"), "Blorgish");
        assert_eq!(replace_word("Blorg-Kel war", "Blorg", "x"), "x-Kel war");
    }
}
