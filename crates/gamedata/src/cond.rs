//! Script conditions (`potential`, `show_tech_unlock_if`, scripted triggers)
//! as a small tree, and a three-valued evaluator against what the save tells
//! us about the empire.
//!
//! The evaluator never guesses: a condition it cannot decide from recorded
//! facts is `Unknown`, and the caller shows it as "may not be available".

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use stellaris_core::clausewitz::{Block, Node};

use crate::loc::Localisation;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Cond {
    /// All must hold (a plain block, `AND`).
    All(Vec<Cond>),
    /// At least one (`OR`).
    Any(Vec<Cond>),
    /// None may hold (`NOT`, `NOR`; NOT with several entries acts as NOR).
    NoneOf(Vec<Cond>),
    /// Not all may hold (`NAND`).
    NotAll(Vec<Cond>),
    /// `key op value`.
    Leaf {
        key: String,
        op: String,
        value: String,
    },
    /// `key = { ... }`: a scope change, `if`, a parameterised scripted trigger, ...
    Scope { key: String, inner: Box<Cond> },
    /// A bare word inside a block (e.g. `optimize_memory`).
    Bare(String),
}

impl Cond {
    pub fn from_block(b: &Block) -> Cond {
        Cond::All(children(b))
    }

    /// Compact text: `is_gestalt = no, NOT { has_origin = origin_x }`.
    pub fn render(&self) -> String {
        match self {
            Cond::All(v) => join(v),
            Cond::Any(v) => format!("OR {{ {} }}", join(v)),
            Cond::NoneOf(v) => format!("NOT {{ {} }}", join(v)),
            Cond::NotAll(v) => format!("NAND {{ {} }}", join(v)),
            Cond::Leaf { key, op, value } => format!("{key} {op} {value}"),
            Cond::Scope { key, inner } => format!("{key} = {{ {} }}", inner.render()),
            Cond::Bare(s) => s.clone(),
        }
    }

    /// `key = yes/no` leaves at the top level of an AND (used as evidence).
    fn conjunct_leaves(&self) -> Vec<(&str, &str)> {
        match self {
            Cond::All(v) => v.iter().flat_map(|c| c.conjunct_leaves()).collect(),
            Cond::Leaf { key, op, value } if op == "=" && (value == "yes" || value == "no") => {
                vec![(key.as_str(), value.as_str())]
            }
            _ => Vec::new(),
        }
    }
}

fn join(v: &[Cond]) -> String {
    v.iter()
        .filter(|c| !matches!(c, Cond::Bare(b) if b == "optimize_memory"))
        .map(Cond::render)
        .collect::<Vec<_>>()
        .join(", ")
}

fn children(b: &Block) -> Vec<Cond> {
    let mut out = Vec::new();
    for f in &b.fields {
        out.push(match &f.value {
            Node::Scalar(s) => Cond::Leaf {
                key: f.key.clone(),
                op: f.op.to_string(),
                value: s.text.clone(),
            },
            Node::Block(inner) => match f.key.as_str() {
                "AND" => Cond::All(children(inner)),
                "OR" => Cond::Any(children(inner)),
                "NOT" | "NOR" => Cond::NoneOf(children(inner)),
                "NAND" => Cond::NotAll(children(inner)),
                _ => Cond::Scope {
                    key: f.key.clone(),
                    inner: Box::new(Cond::All(children(inner))),
                },
            },
        });
    }
    for it in &b.items {
        match it {
            Node::Scalar(s) => out.push(Cond::Bare(s.text.clone())),
            Node::Block(inner) => out.push(Cond::All(children(inner))),
        }
    }
    out
}

/// Three-valued truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tri {
    Yes,
    No,
    Unknown,
}

/// Whether an empire is nomadic, told from its techs; None when it has neither.
///
/// `is_nomadic` is an engine trigger and the save has no field for it, but the game starts
/// every settled empire with `tech_starbase_1` and every nomadic one with `tech_waystation_1`
/// (each has `is_nomadic` in its `starting_potential`), and gives a nomadic empire that
/// settles the starbase tech as well (`common/scripted_effects/nomads_effects.txt`). The
/// country type `nomad` is not it: that is the wandering traders, and playable nomads are
/// `default` like everyone else.
pub fn nomadic(has_tech: impl Fn(&str) -> bool) -> Option<bool> {
    if has_tech("tech_starbase_1") {
        Some(false)
    } else if has_tech("tech_waystation_1") {
        Some(true)
    } else {
        None
    }
}

/// The origins only a nomadic empire can have (`is_nomadic = yes` in their `possible`), for
/// empires whose techs aren't read. An empire that settled keeps its origin.
pub const NOMAD_ORIGINS: [&str; 4] = [
    "origin_default_nomads",
    "origin_sacred_path",
    "origin_heirs_of_the_khan",
    "origin_forever_cruise",
];

impl From<bool> for Tri {
    fn from(b: bool) -> Tri {
        if b {
            Tri::Yes
        } else {
            Tri::No
        }
    }
}

impl Tri {
    fn not(self) -> Tri {
        match self {
            Tri::Yes => Tri::No,
            Tri::No => Tri::Yes,
            Tri::Unknown => Tri::Unknown,
        }
    }
}

/// Result with the leaf conditions that decided it: the failing ones for
/// `No`, the undecidable ones for `Unknown`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub value: Tri,
    pub reasons: Vec<String>,
}

impl Outcome {
    fn yes() -> Self {
        Outcome {
            value: Tri::Yes,
            reasons: Vec::new(),
        }
    }
    fn of(value: Tri, reason: String) -> Self {
        let reasons = if value == Tri::Yes {
            Vec::new()
        } else {
            vec![reason]
        };
        Outcome { value, reasons }
    }
}

/// DLC knowledge: the save's `required_dlcs` plus the user's config.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DlcFacts {
    /// From the save's meta `required_dlcs`: definitely active.
    pub active: BTreeSet<String>,
    /// From config: DLCs the user does not own.
    pub not_owned: BTreeSet<String>,
    /// From config: treat any other DLC as owned.
    pub assume_others_owned: bool,
}

/// What the save records about the empire, for evaluating conditions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Facts {
    pub ethics: BTreeSet<String>,
    pub civics: BTreeSet<String>,
    pub origin: Option<String>,
    pub authority: Option<String>,
    pub government: Option<String>,
    pub ascension_perks: BTreeSet<String>,
    pub traditions: BTreeSet<String>,
    pub technologies: BTreeSet<String>,
    pub country_flags: BTreeSet<String>,
    pub global_flags: BTreeSet<String>,
    pub policy_flags: BTreeSet<String>,
    pub country_type: Option<String>,
    pub dlcs: DlcFacts,
    /// `key = yes/no` conditions known to hold because a tech whose
    /// `potential` requires them is currently offered or already researched.
    pub evidence: BTreeMap<String, (String, String)>,
}

impl Facts {
    /// Records evidence from techs that are offered/researched: each
    /// `key = yes|no` in their potential's top-level AND held for this empire.
    /// Conflicting evidence for a key removes it.
    pub fn add_evidence(&mut self, tech: &str, potential: &Cond, conflicts: &mut BTreeSet<String>) {
        for (k, v) in potential.conjunct_leaves() {
            if conflicts.contains(k) {
                continue;
            }
            match self.evidence.get(k) {
                Some((prev, _)) if prev != v => {
                    self.evidence.remove(k);
                    conflicts.insert(k.to_string());
                }
                Some(_) => {}
                None => {
                    self.evidence
                        .insert(k.to_string(), (v.to_string(), tech.to_string()));
                }
            }
        }
    }
}

fn unquote(s: &str) -> &str {
    s.trim_matches('"')
}

pub struct Evaluator<'a> {
    pub triggers: &'a BTreeMap<String, Cond>,
    pub facts: &'a Facts,
    pub loc: Option<&'a Localisation>,
    cache: RefCell<HashMap<String, Outcome>>,
}

impl<'a> Evaluator<'a> {
    pub fn new(
        triggers: &'a BTreeMap<String, Cond>,
        facts: &'a Facts,
        loc: Option<&'a Localisation>,
    ) -> Self {
        Self {
            triggers,
            facts,
            loc,
            cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn eval(&self, c: &Cond) -> Outcome {
        self.eval_depth(c, 0)
    }

    fn eval_depth(&self, c: &Cond, depth: usize) -> Outcome {
        if depth > 24 {
            return Outcome::of(Tri::Unknown, format!("{} (too deeply nested)", c.render()));
        }
        match c {
            Cond::All(v) => self.all(v, depth),
            Cond::Any(v) => self.any(v, depth),
            Cond::NoneOf(v) => {
                let o = self.any(v, depth);
                self.negate(o, c)
            }
            Cond::NotAll(v) => {
                let o = self.all(v, depth);
                self.negate(o, c)
            }
            Cond::Bare(_) => Outcome::yes(),
            Cond::Scope { .. } => Outcome::of(Tri::Unknown, self.describe(c)),
            Cond::Leaf { key, op, value } => self.leaf(key, op, unquote(value), depth),
        }
    }

    fn negate(&self, o: Outcome, c: &Cond) -> Outcome {
        match o.value {
            Tri::Yes => Outcome::of(Tri::No, self.describe(c)),
            Tri::No => Outcome::yes(),
            Tri::Unknown => o,
        }
    }

    fn all(&self, v: &[Cond], depth: usize) -> Outcome {
        let outs: Vec<Outcome> = v.iter().map(|c| self.eval_depth(c, depth + 1)).collect();
        if outs.iter().any(|o| o.value == Tri::No) {
            return Outcome {
                value: Tri::No,
                reasons: outs
                    .into_iter()
                    .filter(|o| o.value == Tri::No)
                    .flat_map(|o| o.reasons)
                    .collect(),
            };
        }
        if outs.iter().any(|o| o.value == Tri::Unknown) {
            return Outcome {
                value: Tri::Unknown,
                reasons: outs
                    .into_iter()
                    .filter(|o| o.value == Tri::Unknown)
                    .flat_map(|o| o.reasons)
                    .collect(),
            };
        }
        Outcome::yes()
    }

    fn any(&self, v: &[Cond], depth: usize) -> Outcome {
        if v.is_empty() {
            return Outcome::yes();
        }
        let outs: Vec<Outcome> = v.iter().map(|c| self.eval_depth(c, depth + 1)).collect();
        if outs.iter().any(|o| o.value == Tri::Yes) {
            return Outcome::yes();
        }
        let value = if outs.iter().any(|o| o.value == Tri::Unknown) {
            Tri::Unknown
        } else {
            Tri::No
        };
        let reasons: Vec<String> = outs
            .into_iter()
            .filter(|o| o.value == value)
            .flat_map(|o| o.reasons)
            .collect();
        Outcome {
            value,
            reasons: vec![format!("one of: {}", reasons.join(" / "))],
        }
    }

    fn set_has(&self, set: &BTreeSet<String>, v: &str) -> Tri {
        if set.contains(v) {
            Tri::Yes
        } else {
            Tri::No
        }
    }

    fn opt_is(&self, o: &Option<String>, v: &str, prefix: &str) -> Tri {
        match o {
            Some(x) if x == v || *x == format!("{prefix}{v}") => Tri::Yes,
            Some(_) => Tri::No,
            None => Tri::Unknown,
        }
    }

    fn leaf(&self, key: &str, op: &str, value: &str, depth: usize) -> Outcome {
        let text = || self.describe_leaf(key, op, value);
        if op != "=" && op != "?=" {
            return Outcome::of(Tri::Unknown, text());
        }
        let f = self.facts;
        let tri = match key {
            "always" => match value {
                "yes" => Tri::Yes,
                "no" => Tri::No,
                _ => Tri::Unknown,
            },
            "has_ethic" => self.set_has(&f.ethics, value),
            "has_civic" | "has_valid_civic" => self.set_has(&f.civics, value),
            "has_origin" => self.opt_is(&f.origin, value, ""),
            "has_authority" => self.opt_is(&f.authority, value, ""),
            "has_government" => self.opt_is(&f.government, value, "gov_"),
            "has_ascension_perk" => self.set_has(&f.ascension_perks, value),
            "has_tradition" => self.set_has(&f.traditions, value),
            "has_technology" => self.set_has(&f.technologies, value),
            "has_country_flag" => self.set_has(&f.country_flags, value),
            "has_global_flag" => self.set_has(&f.global_flags, value),
            "has_policy_flag" => self.set_has(&f.policy_flags, value),
            "is_country_type" => self.opt_is(&f.country_type, value, ""),
            "is_nomadic" => match (nomadic(|t| f.technologies.contains(t)), value) {
                (Some(n), "yes") => Tri::from(n),
                (Some(n), "no") => Tri::from(!n),
                _ => self.evidence_value(key, value),
            },
            "host_has_dlc" => {
                if f.dlcs.active.contains(value) {
                    Tri::Yes
                } else if f.dlcs.not_owned.contains(value) {
                    Tri::No
                } else if f.dlcs.assume_others_owned {
                    Tri::Yes
                } else {
                    Tri::Unknown
                }
            }
            "exists" if value == "this" => Tri::Yes,
            _ => {
                if let Some(body) = self.triggers.get(key) {
                    let want = match value {
                        "yes" => true,
                        "no" => false,
                        _ => return Outcome::of(Tri::Unknown, text()),
                    };
                    let inner = self.trigger(key, body, depth);
                    let mut tri = if want { inner.value } else { inner.value.not() };
                    if tri == Tri::Unknown {
                        tri = self.evidence_value(key, value);
                    }
                    return match tri {
                        Tri::Yes => Outcome::yes(),
                        Tri::No => Outcome::of(Tri::No, text()),
                        Tri::Unknown => Outcome::of(Tri::Unknown, text()),
                    };
                }
                self.evidence_value(key, value)
            }
        };
        Outcome::of(tri, text())
    }

    /// Evidence from offered/researched techs, for conditions the save cannot answer.
    fn evidence_value(&self, key: &str, value: &str) -> Tri {
        match self.facts.evidence.get(key) {
            Some((v, _)) if v == value => Tri::Yes,
            Some((v, _)) if (v == "yes" || v == "no") && (value == "yes" || value == "no") => {
                Tri::No
            }
            _ => Tri::Unknown,
        }
    }

    fn trigger(&self, name: &str, body: &Cond, depth: usize) -> Outcome {
        if let Some(o) = self.cache.borrow().get(name) {
            return o.clone();
        }
        let o = self.eval_depth(body, depth + 1);
        self.cache.borrow_mut().insert(name.to_string(), o.clone());
        o
    }

    fn describe(&self, c: &Cond) -> String {
        match c {
            Cond::Leaf { key, op, value } => self.describe_leaf(key, op, unquote(value)),
            other => other.render(),
        }
    }

    /// The DLC a scripted trigger checks, when that is all it does
    /// (`has_ancrel = { host_has_dlc = "Ancient Relics Story Pack" }`).
    fn trigger_dlc(&self, name: &str) -> Option<&str> {
        let body = self.triggers.get(name)?;
        let items: Vec<&Cond> = match body {
            Cond::All(v) => v.iter().filter(|c| !matches!(c, Cond::Bare(_))).collect(),
            other => vec![other],
        };
        match items.as_slice() {
            [Cond::Leaf { key, op, value }] if key == "host_has_dlc" && op == "=" => {
                Some(unquote(value))
            }
            _ => None,
        }
    }

    /// `has_civic = civic_x` → `has_civic = Civic Name (civic_x)` when localised.
    fn describe_leaf(&self, key: &str, op: &str, value: &str) -> String {
        if key == "host_has_dlc" && op == "=" {
            return format!("needs the {value} DLC");
        }
        if op == "=" && matches!(value, "yes" | "no") {
            if let Some(dlc) = self.trigger_dlc(key) {
                return if value == "yes" {
                    format!("needs the {dlc} DLC")
                } else {
                    format!("only for games without the {dlc} DLC")
                };
            }
        }
        if let Some(loc) = self.loc {
            if !matches!(value, "yes" | "no") {
                if let Some(t) = loc.text(value).filter(|t| !t.trim().is_empty()) {
                    return format!("{key} {op} {t}");
                }
            }
        }
        format!("{key} {op} {value}")
    }
}

/// Scripted triggers from common/scripted_triggers (name → body).
pub fn load_scripted_triggers(
    game: &std::path::Path,
    warnings: &mut Vec<String>,
) -> BTreeMap<String, Cond> {
    let mut out = BTreeMap::new();
    for (_, doc) in
        crate::script::load_dir(&game.join("common").join("scripted_triggers"), warnings)
    {
        for f in &doc.fields {
            if let Node::Block(b) = &f.value {
                out.insert(f.key.clone(), Cond::from_block(b));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellaris_core::clausewitz::parse_document;

    fn cond(src: &str) -> Cond {
        let doc = parse_document(format!("x = {{ {src} }}").as_bytes()).unwrap();
        Cond::from_block(doc.block("x").unwrap())
    }

    fn facts() -> Facts {
        let mut f = Facts::default();
        f.ethics.insert("ethic_militarist".into());
        f.civics.insert("civic_nationalistic_zeal".into());
        f.origin = Some("origin_lost_colony".into());
        f.authority = Some("auth_dictatorial".into());
        f.government = Some("gov_military_dictatorship".into());
        f.dlcs.active.insert("Megacorp".into());
        f.dlcs.not_owned.insert("Nomads".into());
        f
    }

    #[test]
    fn three_valued_logic() {
        let mut triggers = BTreeMap::new();
        triggers.insert(
            "is_gestalt".to_string(),
            cond("has_ethic = ethic_gestalt_consciousness"),
        );
        triggers.insert(
            "has_megacorp_dlc".to_string(),
            cond("optimize_memory host_has_dlc = \"Megacorp\""),
        );
        triggers.insert(
            "has_nomads_dlc".to_string(),
            cond("host_has_dlc = \"Nomads\""),
        );
        triggers.insert(
            "uses_bio".to_string(),
            cond("exists = this uses_ship_category = bio_ship"),
        );
        let f = facts();
        let e = Evaluator::new(&triggers, &f, None);

        assert_eq!(
            e.eval(&cond("is_gestalt = no has_megacorp_dlc = yes"))
                .value,
            Tri::Yes
        );
        assert_eq!(e.eval(&cond("has_nomads_dlc = yes")).value, Tri::No);
        let o = e.eval(&cond("has_civic = civic_x is_gestalt = no"));
        assert_eq!(o.value, Tri::No);
        assert_eq!(o.reasons, vec!["has_civic = civic_x"]);
        assert_eq!(
            e.eval(&cond("NOT = { has_origin = origin_lost_colony }"))
                .value,
            Tri::No
        );
        assert_eq!(
            e.eval(&cond("NOR = { has_origin = origin_x has_civic = civic_y }"))
                .value,
            Tri::Yes
        );
        assert_eq!(
            e.eval(&cond(
                "OR = { has_origin = origin_x has_civic = civic_nationalistic_zeal }"
            ))
            .value,
            Tri::Yes
        );
        assert_eq!(
            e.eval(&cond("has_government = military_dictatorship"))
                .value,
            Tri::Yes
        );
        // engine trigger the save cannot answer
        let o = e.eval(&cond("uses_bio = yes"));
        assert_eq!(o.value, Tri::Unknown);
        assert_eq!(o.reasons, vec!["uses_bio = yes"]);
        // OR with one unknown and one false is unknown, with one true is true
        assert_eq!(
            e.eval(&cond("OR = { uses_bio = yes has_civic = civic_x }"))
                .value,
            Tri::Unknown
        );
        assert_eq!(
            e.eval(&cond(
                "OR = { uses_bio = yes has_civic = civic_nationalistic_zeal }"
            ))
            .value,
            Tri::Yes
        );
        // AND with a definite no is no even if something else is unknown
        assert_eq!(
            e.eval(&cond("uses_bio = yes has_civic = civic_x")).value,
            Tri::No
        );
        // scopes and comparisons are unknown
        assert_eq!(
            e.eval(&cond("any_owned_planet = { is_capital = yes }"))
                .value,
            Tri::Unknown
        );
        assert_eq!(e.eval(&cond("days_passed > 100")).value, Tri::Unknown);
    }

    #[test]
    fn nomadic_follows_the_starting_techs() {
        let triggers = BTreeMap::new();
        let mut f = facts();
        // the country type says nothing: playable nomads are `default` too
        f.country_type = Some("default".into());
        let e = Evaluator::new(&triggers, &f, None);
        assert_eq!(e.eval(&cond("is_nomadic = no")).value, Tri::Unknown);
        f.technologies.insert("tech_waystation_1".into());
        let e = Evaluator::new(&triggers, &f, None);
        assert_eq!(e.eval(&cond("is_nomadic = yes")).value, Tri::Yes);
        assert_eq!(e.eval(&cond("is_nomadic = no")).value, Tri::No);
        // settled: the game hands it the starbase tech
        f.technologies.insert("tech_starbase_1".into());
        let e = Evaluator::new(&triggers, &f, None);
        assert_eq!(e.eval(&cond("is_nomadic = no")).value, Tri::Yes);
        assert_eq!(e.eval(&cond("is_nomadic = yes")).value, Tri::No);
    }

    #[test]
    fn evidence_resolves_engine_triggers() {
        let mut triggers = BTreeMap::new();
        triggers.insert(
            "uses_bio".to_string(),
            cond("uses_ship_category = bio_ship"),
        );
        let mut f = facts();
        let mut conflicts = BTreeSet::new();
        f.add_evidence(
            "tech_destroyers",
            &cond("uses_bio = no is_nomadic = no"),
            &mut conflicts,
        );
        let e = Evaluator::new(&triggers, &f, None);
        assert_eq!(e.eval(&cond("uses_bio = no")).value, Tri::Yes);
        assert_eq!(e.eval(&cond("uses_bio = yes")).value, Tri::No);
        assert_eq!(e.eval(&cond("is_nomadic = no")).value, Tri::Yes);
        // conflicting evidence is dropped
        f.add_evidence("tech_x", &cond("is_nomadic = yes"), &mut conflicts);
        let e = Evaluator::new(&triggers, &f, None);
        assert_eq!(e.eval(&cond("is_nomadic = no")).value, Tri::Unknown);
    }
}
