//! The player's empire-wide modifiers: every source the save records the
//! empire has (researched techs, traditions, ascension perks, civics and
//! origin, ethics, authority, policies, edicts, timed empire modifiers and the
//! council), with what each adds from the game files.

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_gamedata::cond::{Cond, Evaluator, Facts, Tri};
use stellaris_gamedata::modifiers::Fields;
use stellaris_gamedata::GameData;
use stellaris_save::extract::header::EmpireHeader;
use stellaris_save::model::{ResearchedTech, Traditions};
use stellaris_save::Snapshot;

/// One source and what it adds.
#[derive(Debug, Clone, Serialize)]
pub struct ModSource {
    /// tech, tradition, perk, civic, ethic, authority, policy, edict, empire, council
    pub kind: &'static str,
    /// Game key (a council seat is `position:leader trait or position`).
    pub key: String,
    /// Times it counts: tech levels, or the councilor's level for a council position.
    pub times: f64,
    pub fields: Fields,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct EmpireMods {
    /// Every modifier summed over all sources.
    pub total: BTreeMap<String, f64>,
    pub sources: Vec<ModSource>,
}

impl EmpireMods {
    pub fn get(&self, key: &str) -> f64 {
        self.total.get(key).copied().unwrap_or(0.0)
    }

    /// Sum of several modifiers.
    pub fn sum(&self, keys: &[&str]) -> f64 {
        keys.iter().map(|k| self.get(k)).sum()
    }

    /// The sources that add to `key`, largest first: (kind, key, amount).
    pub fn sources_of(&self, key: &str) -> Vec<(&'static str, String, f64)> {
        let mut v: Vec<_> = self
            .sources
            .iter()
            .filter_map(|s| {
                s.fields
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, x)| (s.kind, s.key.clone(), x * s.times))
            })
            .filter(|(_, _, x)| *x != 0.0)
            .collect();
        v.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
        v
    }
}

/// What the save records about the empire, for the game's conditions.
pub fn empire_facts(snap: &Snapshot) -> Facts {
    let e = &snap.empire;
    Facts {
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

/// A leader-scope condition seen from the empire: `owner = { X }` is X and
/// `exists = owner` holds; anything else about the leader stays as it is
/// (and so stays undecided).
fn owner_scope(c: &Cond) -> Cond {
    match c {
        Cond::All(v) => Cond::All(v.iter().map(owner_scope).collect()),
        Cond::Any(v) => Cond::Any(v.iter().map(owner_scope).collect()),
        Cond::NoneOf(v) => Cond::NoneOf(v.iter().map(owner_scope).collect()),
        Cond::NotAll(v) => Cond::NotAll(v.iter().map(owner_scope).collect()),
        Cond::Scope { key, inner } if key == "owner" || key == "owner?" => owner_scope(inner),
        Cond::Leaf { key, value, .. } if key == "exists" && value == "owner" => {
            Cond::All(Vec::new())
        }
        other => other.clone(),
    }
}

fn push(out: &mut EmpireMods, kind: &'static str, key: &str, times: f64, f: &Fields) {
    if f.is_empty() {
        return;
    }
    for (k, v) in f {
        *out.total.entry(k.clone()).or_insert(0.0) += v * times;
    }
    out.sources.push(ModSource {
        kind,
        key: key.to_string(),
        times,
        fields: f.clone(),
    });
}

/// Adds a source's own fields, then each of its triggered blocks whose
/// condition holds (`leader`: the condition is written in a leader's scope).
#[allow(clippy::too_many_arguments)]
fn add(
    out: &mut EmpireMods,
    game: &GameData,
    ev: &Evaluator,
    kind: &'static str,
    key: &str,
    label: &str,
    times: f64,
    f: Option<&Fields>,
    leader: bool,
) {
    if let Some(f) = f {
        push(out, kind, label, times, f);
    }
    for t in game.modifiers.triggered.get(key).into_iter().flatten() {
        let c = if leader {
            owner_scope(&t.potential)
        } else {
            t.potential.clone()
        };
        if ev.eval(&c).value == Tri::Yes {
            push(out, kind, label, times, &t.fields);
        }
    }
}

/// Techs, traditions, ascension perks, civics and origin, ethics and authority.
fn core_sources(
    out: &mut EmpireMods,
    game: &GameData,
    ev: &Evaluator,
    header: &EmpireHeader,
    research: &[ResearchedTech],
    traditions: &Traditions,
) {
    let d = &game.modifiers;
    for t in research {
        let f = d.techs.get(&t.tech);
        add(
            out,
            game,
            ev,
            "tech",
            &t.tech,
            &t.tech,
            t.level.max(1) as f64,
            f,
            false,
        );
    }
    for t in &traditions.picks {
        add(
            out,
            game,
            ev,
            "tradition",
            t,
            t,
            1.0,
            d.traditions.get(t),
            false,
        );
    }
    for p in &traditions.ascension_perks {
        add(out, game, ev, "perk", p, p, 1.0, d.perks.get(p), false);
    }
    for c in header.civics.iter().chain(header.origin.iter()) {
        add(out, game, ev, "civic", c, c, 1.0, d.civics.get(c), false);
    }
    for e in &header.ethics {
        add(out, game, ev, "ethic", e, e, 1.0, d.ethics.get(e), false);
    }
    if let Some(a) = &header.authority {
        add(
            out,
            game,
            ev,
            "authority",
            a,
            a,
            1.0,
            d.authorities.get(a),
            false,
        );
    }
}

/// Another empire's modifiers from what the save records of it: techs,
/// traditions, perks, civics, ethics and authority (its policies, edicts and
/// council are not read).
pub fn country_modifiers(
    game: &GameData,
    header: &EmpireHeader,
    research: &[ResearchedTech],
    traditions: &Traditions,
) -> EmpireMods {
    let f = Facts {
        ethics: header.ethics.iter().cloned().collect(),
        civics: header.civics.iter().cloned().collect(),
        origin: header.origin.clone(),
        authority: header.authority.clone(),
        government: header.government.clone(),
        ascension_perks: traditions.ascension_perks.iter().cloned().collect(),
        traditions: traditions.picks.iter().cloned().collect(),
        technologies: research.iter().map(|t| t.tech.clone()).collect(),
        ..Default::default()
    };
    let ev = Evaluator::new(&game.triggers, &f, None);
    let mut out = EmpireMods::default();
    core_sources(&mut out, game, &ev, header, research, traditions);
    out
}

pub fn empire_modifiers(snap: &Snapshot, game: &GameData) -> EmpireMods {
    let d = &game.modifiers;
    let facts = empire_facts(snap);
    let ev = Evaluator::new(&game.triggers, &facts, None);
    let mut out = EmpireMods::default();
    core_sources(
        &mut out,
        game,
        &ev,
        &snap.empire,
        &snap.research.researched,
        &snap.traditions,
    );
    for p in &snap.policies {
        let k = format!("{}/{}", p.policy, p.selected);
        add(
            &mut out,
            game,
            &ev,
            "policy",
            &k,
            &k,
            1.0,
            d.policies.get(&k),
            false,
        );
    }
    for e in &snap.edicts {
        add(
            &mut out,
            game,
            &ev,
            "edict",
            &e.edict,
            &e.edict,
            1.0,
            d.edicts.get(&e.edict),
            false,
        );
    }
    for m in &snap.country_modifiers {
        add(
            &mut out,
            game,
            &ev,
            "empire",
            m,
            m,
            1.0,
            game.world.static_modifiers.get(m),
            false,
        );
    }
    // council: each seat's position (× its leader's skill) and the traits of
    // everyone on it; the ruler sits on the council too.
    let mut seated: Vec<(String, stellaris_core::ids::LeaderId)> = snap
        .council
        .iter()
        .filter_map(|c| c.leader.map(|l| (c.position.clone(), l)))
        .collect();
    if let Some(r) = snap.ruler {
        if !seated.iter().any(|(_, l)| *l == r) {
            seated.push(("ruler".to_string(), r));
        }
    }
    for (position, id) in seated {
        let Some(leader) = snap.leaders.get(&id) else {
            continue;
        };
        let skill = (leader.level.unwrap_or(1) + leader.bonus_skill.unwrap_or(0)).max(1) as f64;
        add(
            &mut out,
            game,
            &ev,
            "council",
            &position,
            &position,
            skill,
            d.councilors.get(&position),
            false,
        );
        for t in &leader.traits {
            let label = format!("{position}:{t}");
            add(
                &mut out,
                game,
                &ev,
                "council",
                t,
                &label,
                1.0,
                d.councilor_traits.get(t),
                true,
            );
        }
    }
    out
}

/// Research speed bonus for one area (`physics`, `society`, `engineering`):
/// `all_technology_research_speed` plus `country_<area>_tech_research_speed`.
pub fn research_speed(m: &EmpireMods, area: &str) -> f64 {
    m.get("all_technology_research_speed") + m.get(&format!("country_{area}_tech_research_speed"))
}

/// A source's name as the game shows it: "Colonization II", "Council: Paranoid", ...
pub fn source_name(game: &GameData, kind: &str, key: &str) -> String {
    match kind {
        "council" => match key.split_once(':') {
            Some((pos, t)) => {
                let who = if pos == "ruler" {
                    "Ruler".to_string()
                } else {
                    game.loc.display(pos)
                };
                format!("{who}: {}", game.loc.display(t))
            }
            None => game.loc.display(key),
        },
        "policy" => key
            .split_once('/')
            .map(|(p, o)| {
                format!(
                    "{}: {}",
                    game.loc.display(&format!("policy_{p}")),
                    game.loc.display(o)
                )
            })
            .unwrap_or_else(|| game.loc.display(key)),
        "edict" => game
            .loc
            .display(&format!("edict_{key}"))
            .replace("edict_", "")
            .to_string(),
        _ => game.loc.display(key),
    }
}
