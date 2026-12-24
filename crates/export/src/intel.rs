//! "Other empires" for a brief: everything the save records, only what your intel shows,
//! or none of them.
//!
//! The intel levels follow the game's files (`common/intel_levels`,
//! `common/intel_categories`) and are the ones the Empires view and the map use:
//!
//! | Intel on an empire | Shows |
//! |---|---|
//! | met | its name |
//! | 10 (government 1) | government, ethics, civics, species |
//! | 20 (diplomacy 1) | its federation |
//! | 30 (military 1, economy 1) | its fleet against yours in the game's words, how many colonies |
//! | 40 (government 2) | origin |
//! | 50 (diplomacy 2) | overlord and subjects |
//! | 60 (military 2, economy 2) | ships and designs, its largest colonies |
//! | 70 (government 3) | empire size |
//! | 90 (military 3, economy 3) | exact fleet power, pops, stockpiles and income |
//!
//! Other empires' technologies stay unknown at every level.

use std::collections::BTreeMap;

use crate::empires::{EmpireCard, EmpiresSection, Joiner};
use crate::Report;

/// Which other empires a brief tells about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Others {
    /// Everything the save records.
    #[default]
    All,
    /// What your intel on each one shows, as in the game.
    Intel,
    /// None: only your own empire.
    Hidden,
}

impl std::str::FromStr for Others {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "all" | "" => Ok(Others::All),
            "intel" => Ok(Others::Intel),
            "off" | "none" | "hidden" => Ok(Others::Hidden),
            other => Err(format!("unknown view `{other}` (use all, intel or off)")),
        }
    }
}

/// The name an empire goes by before you meet it.
pub const UNMET: &str = "Unidentified empire";
/// The name every other empire goes by when they are hidden.
pub const HIDDEN: &str = "Hidden empire";

/// Intel needed for each level of a category (`common/intel_levels`).
pub const GOV: [i64; 4] = [10, 40, 70, 99];
pub const DIP: [i64; 4] = [20, 50, 80, 99];
pub const ECO: [i64; 4] = [30, 60, 90, 99];
pub const MIL: [i64; 4] = [30, 60, 90, 99];

/// The level `v` reaches in a category.
pub fn level(v: i64, at: &[i64; 4]) -> u8 {
    at.iter().filter(|&&t| v >= t).count() as u8
}

/// The game's words for a fleet against yours (`RELATIVE_POWER_*`), the share of yours
/// each is taken as when a number is needed, and what each means.
pub const WORDS: [(f64, &str, f64, &str); 5] = [
    (2.5, "Overwhelming", 3.0, "far stronger than yours"),
    (1.5, "Superior", 2.0, "stronger than yours"),
    (1.0 / 1.5, "Equivalent", 1.0, "about as strong as yours"),
    (1.0 / 2.5, "Inferior", 0.5, "weaker than yours"),
    (0.0, "Pathetic", 0.2, "much weaker than yours"),
];

/// The word for a fleet `ratio` times yours: superior from 1.5×, overwhelming from 2.5×,
/// and the same steps below.
pub fn word_for(ratio: f64) -> (&'static str, f64) {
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

/// What the words mean, for sentences.
pub fn meaning(word: &str) -> &'static str {
    WORDS
        .iter()
        .find(|w| w.1 == word)
        .map(|w| w.3)
        .unwrap_or("unknown")
}

/// Intel needed to see a fleet in the game's words, and exactly.
pub const NEED_WORD: i64 = 30;
pub const NEED_EXACT: i64 = 90;

/// What you know of each other empire.
struct Known {
    others: Others,
    me: u64,
    our: f64,
    /// Intel on each other empire (0 when not met); empires not listed are not ruled.
    intel: BTreeMap<u64, i64>,
    met: BTreeMap<u64, bool>,
    real: BTreeMap<u64, f64>,
}

impl Known {
    fn ruled(&self, c: u64) -> bool {
        c != self.me && self.intel.contains_key(&c)
    }
    fn met(&self, c: u64) -> bool {
        !self.ruled(c) || (self.others == Others::Intel && self.met.get(&c) == Some(&true))
    }
    fn at(&self, c: u64, cat: &[i64; 4], lvl: u8) -> bool {
        !self.ruled(c) || level(self.intel.get(&c).copied().unwrap_or(0), cat) >= lvl
    }
    fn name(&self, c: u64, n: &str) -> String {
        if self.met(c) {
            n.to_string()
        } else if self.others == Others::Hidden {
            HIDDEN.into()
        } else {
            UNMET.into()
        }
    }
    /// The exact figure, or the game's word when that's all your intel gives.
    fn power(&self, c: u64, real: f64) -> (f64, Option<String>) {
        if !self.ruled(c) {
            return (real, None);
        }
        let v = self.intel.get(&c).copied().unwrap_or(0);
        if v >= NEED_EXACT {
            (real, None)
        } else if v >= NEED_WORD {
            (0.0, Some(word_for(real / self.our).0.to_string()))
        } else {
            (0.0, Some("Unknown".into()))
        }
    }
    /// A side's fleets together: exact when every member's is, else the word for their
    /// total ("Unknown" when any one of them is).
    fn side(&self, ids: &[(u64, f64)]) -> Option<String> {
        let words: Vec<Option<String>> = ids.iter().map(|&(c, p)| self.power(c, p).1).collect();
        if words.iter().all(Option::is_none) {
            None
        } else if words.iter().any(|w| w.as_deref() == Some("Unknown")) {
            Some("Unknown".into())
        } else {
            let total: f64 = ids.iter().map(|&(_, p)| p).sum();
            Some(word_for(total / self.our).0.to_string())
        }
    }
}

fn cards(e: &EmpiresSection) -> impl Iterator<Item = &EmpireCard> {
    std::iter::once(&e.you).chain(e.groups.iter().flat_map(|g| g.empires.iter()))
}

/// Cuts `r` down to what `others` lets a brief say about other empires, and returns the
/// real names of the empires you may not name, longest first, so the caller can take them
/// out of the finished text (with the words to put in their place).
pub fn limit(r: &mut Report, others: Others) -> (Vec<String>, &'static str) {
    let with = if others == Others::Hidden {
        "a hidden empire"
    } else {
        "an unidentified empire"
    };
    if others == Others::All {
        return (Vec::new(), with);
    }
    // where a megastructure could go: in the systems you know, or only in your own
    for c in r.megastructures.iter_mut().flat_map(|m| &mut m.catalog) {
        if others == Others::Intel {
            c.places = c.known_places.take();
        } else if let Some(p) = c.places.as_mut() {
            p.neighbours = Default::default();
            p.galaxy = Default::default();
        }
    }
    let Some(e) = r.empires.as_mut() else {
        return (Vec::new(), with);
    };
    let me = e.you.id;
    e.limited = true;
    // how many there are in all is not something your empire knows
    e.listed = if others == Others::Intel { e.met } else { 0 };
    let k = Known {
        others,
        me,
        our: e.you.power.unwrap_or(0.0).max(1.0),
        intel: cards(e)
            .filter(|c| c.id != me)
            .map(|c| {
                (
                    c.id,
                    if c.met {
                        c.intel.unwrap_or(0).clamp(0, 100)
                    } else {
                        0
                    },
                )
            })
            .collect(),
        met: cards(e).map(|c| (c.id, c.met)).collect(),
        real: cards(e).map(|c| (c.id, c.power.unwrap_or(0.0))).collect(),
    };
    // (two countries can share a name, as marauder clans do: a name you know stays)
    let known_names: std::collections::BTreeSet<&str> = cards(e)
        .filter(|c| k.met(c.id))
        .map(|c| c.name.as_str())
        .collect();
    let mut hidden: Vec<String> = cards(e)
        .filter(|c| k.ruled(c.id) && !k.met(c.id))
        .map(|c| c.name.clone())
        .filter(|n| !n.is_empty() && n != UNMET && n != HIDDEN && !known_names.contains(n.as_str()))
        .collect();
    // war names are made of the sides' adjectives ("Tortoka - Diri Territorial
    // Invasion"); an adjective can be a species name too, so only war names lose them
    let known_adj: std::collections::BTreeSet<&str> = cards(e)
        .filter(|c| k.met(c.id))
        .filter_map(|c| c.adjective.as_deref())
        .collect();
    let hidden_adj: BTreeMap<u64, String> = cards(e)
        .filter(|c| k.ruled(c.id) && !k.met(c.id))
        .filter_map(|c| Some((c.id, c.adjective.clone()?)))
        .filter(|(_, a)| !a.is_empty() && !known_adj.contains(a.as_str()))
        .collect();
    let unknown_word = if others == Others::Hidden {
        "Hidden"
    } else {
        "Unidentified"
    };
    hidden.sort_by_key(|n| std::cmp::Reverse(n.len()));
    hidden.dedup();
    let rp = |c: u64| k.real.get(&c).copied().unwrap_or(0.0);

    if others == Others::Hidden {
        // only you: no list, no federations or wars of others
        for g in &mut e.groups {
            g.empires.clear();
            g.total_power = 0.0;
        }
        e.groups.retain(|g| !g.empires.is_empty());
        e.federations.retain(|f| {
            f.members
                .iter()
                .chain(f.associates.iter())
                .any(|m| m.id == me)
        });
        e.wars.retain(|w| w.involves_you);
    }

    let fix_joiners = |js: &mut Vec<Joiner>| {
        for j in js.iter_mut() {
            let (p, w) = k.power(j.id, j.power);
            j.name = k.name(j.id, &j.name);
            j.power = p;
            j.word = w;
        }
    };
    let lock_card = |c: &mut EmpireCard| {
        if c.id == me {
            return;
        }
        let id = c.id;
        let mut locked: Vec<&str> = Vec::new();
        c.name = k.name(id, &c.name);
        if !k.met(id) {
            c.adjective = None;
        }
        let (p, w) = k.power(id, c.power.unwrap_or(0.0));
        if w.is_some() {
            c.power = None;
            c.power_rank = None;
            locked.push("exact fleet power");
        } else {
            c.power = Some(p);
        }
        c.power_word = w;
        c.tech_power = None;
        if !k.at(id, &GOV, 1) {
            c.government = None;
            c.authority = None;
            c.ethics.clear();
            c.civics.clear();
            c.species.clear();
            locked.push("government, ethics and species");
        }
        if !k.at(id, &GOV, 2) {
            c.origin = None;
            locked.push("origin");
        }
        if !k.at(id, &GOV, 3) {
            c.empire_size = None;
            locked.push("empire size");
        }
        if !k.at(id, &DIP, 1) {
            c.federation = None;
            locked.push("federation");
        }
        if !k.at(id, &DIP, 2) {
            c.overlord = None;
            c.subjects.clear();
            locked.push("overlord and subjects");
        }
        if !k.at(id, &MIL, 1) {
            c.station_power = 0.0;
        }
        if !k.at(id, &MIL, 2) {
            c.warships = 0;
            c.warfleets = 0;
            c.hulls.clear();
            c.designs.clear();
            c.naval_used = None;
            locked.push("ships and designs");
        }
        if !k.at(id, &ECO, 1) {
            c.colonies = 0;
            c.controlled = 0;
            c.classes.clear();
            locked.push("colonies");
        }
        if !k.at(id, &ECO, 2) {
            c.top_colonies.clear();
        }
        if !k.at(id, &ECO, 3) {
            c.pops = None;
            c.stock.clear();
            c.net.clear();
            c.economy_power = None;
            locked.push("pops and economy");
        }
        c.locked = locked.into_iter().map(String::from).collect();
        if let Some(w) = c.war.as_mut() {
            fix_joiners(&mut w.enemies);
            fix_joiners(&mut w.allies);
            fix_joiners(&mut w.stays_out);
            w.enemy_word = k.side(
                &w.enemies
                    .iter()
                    .map(|j| (j.id, rp(j.id)))
                    .collect::<Vec<_>>(),
            );
            w.ally_word = k.side(
                &w.allies
                    .iter()
                    .map(|j| (j.id, rp(j.id)))
                    .collect::<Vec<_>>(),
            );
            w.enemy_power = w.enemies.iter().map(|j| j.power).sum();
            w.ally_power = w.allies.iter().map(|j| j.power).sum();
        }
    };
    if let Some(w) = e.you.war.as_mut() {
        fix_joiners(&mut w.allies);
    }
    for g in &mut e.groups {
        for c in &mut g.empires {
            lock_card(c);
        }
        g.total_power = g.empires.iter().filter_map(|c| c.power).sum();
    }
    // the wars and federations of empires you know
    e.wars.retain(|w| {
        w.involves_you
            || w.attackers
                .iter()
                .chain(w.defenders.iter())
                .any(|p| k.ruled(p.id) && k.met(p.id))
    });
    for w in &mut e.wars {
        for p in w.attackers.iter().chain(w.defenders.iter()) {
            if let Some(a) = hidden_adj.get(&p.id) {
                w.name = replace_word(&w.name, a, unknown_word);
            }
        }
        w.attacker_word = k.side(
            &w.attackers
                .iter()
                .map(|p| (p.id, rp(p.id)))
                .collect::<Vec<_>>(),
        );
        w.defender_word = k.side(
            &w.defenders
                .iter()
                .map(|p| (p.id, rp(p.id)))
                .collect::<Vec<_>>(),
        );
        for p in w.attackers.iter_mut().chain(w.defenders.iter_mut()) {
            let (pw, wd) = k.power(p.id, p.power);
            p.name = k.name(p.id, &p.name);
            p.power = pw;
            p.word = wd;
        }
        w.attacker_power = w.attackers.iter().map(|p| p.power).sum();
        w.defender_power = w.defenders.iter().map(|p| p.power).sum();
    }
    let in_fed = |id: u64| id == me || (k.met(id) && k.at(id, &DIP, 1));
    for f in &mut e.federations {
        f.members.retain(|m| in_fed(m.id));
        f.associates.retain(|m| in_fed(m.id));
        f.power_word = k.side(
            &f.members
                .iter()
                .map(|m| (m.id, rp(m.id)))
                .collect::<Vec<_>>(),
        );
        f.total_power = if f.power_word.is_some() {
            0.0
        } else {
            f.members.iter().map(|m| rp(m.id)).sum()
        };
        if f.president.as_ref().is_some_and(|p| !in_fed(p.id)) {
            f.president = None;
        }
    }
    e.federations
        .retain(|f| !f.members.is_empty() || !f.associates.is_empty());
    (hidden, with)
}

/// Replaces whole-word occurrences of each name in `text` (not inside a longer word),
/// capitalising the replacement where it opens a line or a sentence.
pub fn scrub(text: &str, names: &[String], with: &str) -> String {
    let mut out = text.to_string();
    for n in names {
        out = replace_word(&out, n, with);
    }
    out
}

fn replace_word(text: &str, name: &str, with: &str) -> String {
    if name.is_empty() || !text.contains(name) {
        return text.to_string();
    }
    let cap: String = {
        let mut c = with.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    };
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
            // at the start of a line, a cell, a list item or a sentence
            let lead = out.trim_end_matches([' ', '*', '_']);
            let opens = lead.is_empty()
                || lead.ends_with(['\n', '|', '-', '.', '"'])
                || lead.ends_with("- ");
            out.push_str(if opens { &cap } else { with });
        }
        rest = &rest[i + name.len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_follow_the_game() {
        assert_eq!(word_for(3.0).0, "Overwhelming");
        assert_eq!(word_for(1.6).0, "Superior");
        assert_eq!(word_for(1.0).0, "Equivalent");
        assert_eq!(word_for(0.5).0, "Inferior");
        assert_eq!(word_for(0.1).0, "Pathetic");
        assert_eq!(level(45, &GOV), 2);
        assert_eq!(level(0, &MIL), 0);
    }

    #[test]
    fn names_go_whole_words_only() {
        let names = vec!["Tortoka Foundation".to_string(), "Tor".to_string()];
        let t = "- Tortoka Foundation plans war on Tor. Torment stays.";
        assert_eq!(
            scrub(t, &names, "an unidentified empire"),
            "- An unidentified empire plans war on an unidentified empire. Torment stays."
        );
        assert_eq!(
            scrub("| Tor | x |", &names, "an unidentified empire"),
            "| An unidentified empire | x |"
        );
    }

    #[test]
    fn views_parse() {
        assert_eq!("intel".parse::<Others>().unwrap(), Others::Intel);
        assert_eq!("off".parse::<Others>().unwrap(), Others::Hidden);
        assert_eq!("all".parse::<Others>().unwrap(), Others::All);
        assert!("x".parse::<Others>().is_err());
    }
}
