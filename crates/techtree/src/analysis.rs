//! Per-tech status for the player's empire: researched / researching /
//! offered / available / locked / may not be available, plus "what's next".
//!
//! Inputs are the save snapshot (what is researched, queued and offered) and
//! the installed game's tech definitions. Availability conditions are checked
//! with the three-valued evaluator; anything the save cannot answer is
//! reported as "may not be available", never assumed.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_core::config::DlcConfig;
use stellaris_gamedata::cond::{Evaluator, Facts, Tri};
use stellaris_gamedata::{GameData, Tech};
use stellaris_save::Snapshot;

pub const AREAS: [&str; 3] = ["physics", "society", "engineering"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Researched,
    Researching,
    Option,
    Available,
    Locked,
    MaybeUnavailable,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Researched => "researched",
            State::Researching => "researching",
            State::Option => "current option",
            State::Available => "available (prerequisites met)",
            State::Locked => "locked (prerequisites missing)",
            State::MaybeUnavailable => "may not be available to this empire",
        }
    }
}

/// Result of checking the tech's `potential` for this empire.
#[derive(Debug, Clone, Serialize)]
pub struct Gate {
    /// "none" (no conditions), "yes", "no" or "unknown".
    pub value: &'static str,
    /// Failing conditions ("no") or conditions that could not be checked ("unknown").
    pub reasons: Vec<String>,
    /// The conditions as written in the game files.
    pub conditions: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnlockView {
    pub kind: String,
    pub key: String,
    pub name: String,
    /// Whether the game lists it for this empire: "always", "yes", "no", "unknown".
    pub shown: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct TierGate {
    /// `previously_unlocked` of this tier (common/technology/tier).
    pub needed: i64,
    /// Researched techs of the previous tier in the same area.
    pub have_in_area: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TechNode {
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub area: String,
    pub tier: i64,
    pub categories: Vec<String>,
    /// The categories' game keys (`propulsion`...), for category research speed.
    pub category_keys: Vec<String>,
    /// Base cost from game files (before modifiers).
    pub cost: Option<f64>,
    pub cost_scripted: bool,
    pub cost_per_level: Option<f64>,
    pub prerequisites: Vec<String>,
    pub leads_to: Vec<String>,
    pub missing_prereqs: Vec<String>,
    pub is_rare: bool,
    pub is_dangerous: bool,
    pub is_insight: bool,
    pub is_repeatable: bool,
    pub is_start_tech: bool,
    pub levels: Option<i64>,
    /// Researched level (repeatables) or 1.
    pub level: Option<i64>,
    /// Base weight from game files; the actual draw chance depends on modifiers.
    pub weight: Option<f64>,
    pub has_weight_modifiers: bool,
    pub state: State,
    pub gate: Gate,
    pub queue_position: Option<usize>,
    /// Queue progress as recorded.
    pub progress: Option<f64>,
    /// `stored_techpoints_for_tech`.
    pub stored_points: Option<f64>,
    pub tier_gate: Option<TierGate>,
    /// Prerequisites are met but the tier is not unlocked yet in this area.
    pub tier_locked: bool,
    pub unlocks: Vec<UnlockView>,
    pub unlock_notes: Vec<String>,
    pub swaps: Vec<(String, String)>,
    pub source_file: String,
    /// Tile of this tech's icon in the icon sheet.
    pub icon: Option<u32>,
    /// What researching it changes (`modifier` block), named as in the game.
    pub effects: Vec<Effect>,
    /// How the base cost is written (`@tier2cost1`, or "scripted").
    pub cost_source: Option<String>,
    /// `gateway`: the tech opens a group of techs (e.g. "robotics").
    pub gateway: Option<String>,
    /// `is_reverse_engineerable` as written (None = not set).
    pub reverse_engineerable: Option<bool>,
    pub feature_flags: Vec<String>,
    /// Why a dangerous tech is dangerous, filled in with this game's settings.
    pub danger: Option<crate::danger::DangerInfo>,
}

/// One line of a tech's `modifier` block.
#[derive(Debug, Clone, Serialize)]
pub struct Effect {
    pub key: String,
    /// The game's name for the modifier (`mod_<key>`), or the key made readable.
    pub name: String,
    pub value: f64,
    /// The value is a share (`_mult`, or a fraction without `_add`): show as a percentage.
    pub percent: bool,
}

/// A game rule that reacts to dangerous techs, and whether this empire has it.
#[derive(Debug, Clone, Serialize)]
pub struct DangerRuleView {
    pub kind: String,
    pub key: String,
    pub name: String,
    pub modifier: String,
    /// The modifier's game name, if localised.
    pub modifier_name: Option<String>,
    pub value: f64,
    /// None without a save.
    pub active: Option<bool>,
}

/// Where the icons are in the sheet (the JPEG itself is in `icon_jpeg`).
#[derive(Debug, Clone, Serialize)]
pub struct IconGeometry {
    pub size: u32,
    pub stride: u32,
    pub pad: u32,
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct AreaSummary {
    pub area: String,
    pub name: String,
    pub researching: Option<String>,
    pub queued: Vec<String>,
    pub options: Vec<String>,
    pub auto_research: Option<bool>,
    /// tier → researched techs of that tier in this area.
    pub researched_by_tier: BTreeMap<i64, usize>,
    /// Techs that could be offered next (prerequisites met, conditions pass, not offered).
    pub could_be_offered: Vec<String>,
    /// (tech that becomes possible, the one missing prerequisite being researched/offered).
    pub one_step_away: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TechTree {
    pub has_save: bool,
    pub empire: Option<String>,
    pub date: Option<String>,
    pub game_version: Option<String>,
    pub installed_version: Option<String>,
    pub save_file: Option<String>,
    pub techs: Vec<TechNode>,
    pub areas: Vec<AreaSummary>,
    pub counts: BTreeMap<State, usize>,
    /// tier → previously_unlocked.
    pub tiers: BTreeMap<i64, i64>,
    pub notes: Vec<String>,
    pub icon_sheet: Option<IconGeometry>,
    /// Game rules that react to the "dangerous" flag.
    pub danger_rules: Vec<DangerRuleView>,
    /// What techs cost this empire relative to their base cost: the galaxy's
    /// tech cost setting × (1 + EMPIRE_SIZE_TECH_COST_PENALTY × (empire size −
    /// EMPIRE_SIZE_BASE)). None without a save.
    pub cost_mult: Option<f64>,
    pub empire_size: Option<f64>,
    /// The galaxy setting `technology` (tech cost slider).
    pub cost_setting: Option<f64>,
    /// Research speed bonus by area (`all_technology_research_speed` +
    /// `country_<area>_tech_research_speed`): progress a month is research
    /// a month × (1 + area speed + the tech's category speeds).
    #[serde(default)]
    pub speed: BTreeMap<String, f64>,
    /// `category_<category>_research_speed_mult` by category.
    #[serde(default)]
    pub category_speed: BTreeMap<String, f64>,
    /// Where the research speed comes from: (name, area or "all" or category, amount).
    #[serde(default)]
    pub speed_sources: Vec<(String, String, f64)>,
    /// The icon sheet image (embedded in the HTML page, not in the JSON).
    #[serde(skip)]
    pub icon_jpeg: Vec<u8>,
}

impl TechTree {
    pub fn get(&self, key: &str) -> Option<&TechNode> {
        self.techs.iter().find(|t| t.key == key)
    }

    /// Finds techs by key or English name: exact key, exact name, then
    /// entries containing every word of the query.
    pub fn find(&self, query: &str) -> Vec<&TechNode> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        if let Some(t) = self.techs.iter().find(|t| t.key.to_lowercase() == q) {
            return vec![t];
        }
        let exact: Vec<_> = self
            .techs
            .iter()
            .filter(|t| t.name.to_lowercase() == q)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        let words: Vec<&str> = q.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }
        self.techs
            .iter()
            .filter(|t| {
                let hay = format!("{} {}", t.name.to_lowercase(), t.key.to_lowercase());
                words.iter().all(|w| hay.contains(w))
            })
            .collect()
    }
}

fn area_name(a: &str) -> String {
    match a {
        "physics" => "Physics".into(),
        "society" => "Society".into(),
        "engineering" => "Engineering".into(),
        other => other.to_string(),
    }
}

/// Empire facts for the condition evaluator.
pub fn facts(snap: &Snapshot, game: &GameData, dlc: &DlcConfig) -> Facts {
    let mut f = Facts::default();
    let e = &snap.empire;
    f.ethics = e.ethics.iter().cloned().collect();
    f.civics = e.civics.iter().cloned().collect();
    f.origin = e.origin.clone();
    f.authority = e.authority.clone();
    f.government = e.government.clone();
    f.ascension_perks = snap.traditions.ascension_perks.iter().cloned().collect();
    f.traditions = snap.traditions.picks.iter().cloned().collect();
    f.technologies = snap
        .research
        .researched
        .iter()
        .map(|t| t.tech.clone())
        .collect();
    f.country_flags = snap.gating.country_flags.iter().cloned().collect();
    f.global_flags = snap.gating.global_flags.iter().cloned().collect();
    f.policy_flags = snap.gating.policy_flags.iter().cloned().collect();
    f.country_type = snap.gating.country_type.clone();
    f.dlcs.active = snap.gating.required_dlcs.iter().cloned().collect();
    f.dlcs.not_owned = dlc.not_owned.iter().cloned().collect();
    f.dlcs.assume_others_owned = dlc.assume_others_owned;
    // Evidence: techs offered now, being researched or researched had their
    // potential met for this empire.
    let mut conflicts = BTreeSet::new();
    let mut seen: Vec<&str> = Vec::new();
    for a in &snap.research.areas {
        seen.extend(a.options.iter().map(String::as_str));
        seen.extend(a.queue.iter().map(|q| q.tech.as_str()));
    }
    seen.extend(snap.research.researched.iter().map(|t| t.tech.as_str()));
    for k in seen {
        if let Some(p) = game.techs.get(k).and_then(|t| t.potential.as_ref()) {
            f.add_evidence(k, p, &mut conflicts);
        }
    }
    f
}

fn gate_of(t: &Tech, ev: Option<&Evaluator>) -> Gate {
    let conditions = t.potential_text.clone();
    let Some(p) = &t.potential else {
        return Gate {
            value: "none",
            reasons: Vec::new(),
            conditions,
        };
    };
    let Some(ev) = ev else {
        return Gate {
            value: "unknown",
            reasons: vec!["no save loaded".into()],
            conditions,
        };
    };
    let o = ev.eval(p);
    let value = match o.value {
        Tri::Yes => "yes",
        Tri::No => "no",
        Tri::Unknown => "unknown",
    };
    let mut reasons = o.reasons;
    reasons.dedup();
    Gate {
        value,
        reasons,
        conditions,
    }
}

/// Research speed for the empire: by area, by category, and its sources.
#[allow(clippy::type_complexity)]
pub fn research_speed(
    snap: &Snapshot,
    game: &GameData,
) -> (
    BTreeMap<String, f64>,
    BTreeMap<String, f64>,
    Vec<(String, String, f64)>,
) {
    let m = crate::mods::empire_modifiers(snap, game);
    let mut area = BTreeMap::new();
    for a in ["physics", "society", "engineering"] {
        area.insert(a.to_string(), crate::mods::research_speed(&m, a));
    }
    let mut cats = BTreeMap::new();
    let mut sources = Vec::new();
    for (k, _) in m.total.iter() {
        let scope = if k == "all_technology_research_speed" {
            "all".to_string()
        } else if let Some(a) = k
            .strip_prefix("country_")
            .and_then(|x| x.strip_suffix("_tech_research_speed"))
        {
            a.to_string()
        } else if let Some(c) = k
            .strip_prefix("category_")
            .and_then(|x| x.strip_suffix("_research_speed_mult"))
        {
            cats.insert(c.to_string(), m.get(k));
            c.to_string()
        } else {
            continue;
        };
        for (kind, key, v) in m.sources_of(k) {
            sources.push((crate::mods::source_name(game, kind, &key), scope.clone(), v));
        }
    }
    cats.retain(|_, v| *v != 0.0);
    (area, cats, sources)
}

pub fn analyse(snap: Option<&Snapshot>, game: &GameData, dlc: &DlcConfig) -> TechTree {
    let speed = snap.map(|s| research_speed(s, game)).unwrap_or_default();
    let facts_v = snap.map(|s| facts(s, game, dlc));
    let ev = facts_v
        .as_ref()
        .map(|f| Evaluator::new(&game.triggers, f, Some(&game.loc)));

    let researched: BTreeMap<&str, i64> = snap
        .map(|s| {
            s.research
                .researched
                .iter()
                .map(|t| (t.tech.as_str(), t.level))
                .collect()
        })
        .unwrap_or_default();
    let mut queue_pos: BTreeMap<&str, usize> = BTreeMap::new();
    let mut progress: BTreeMap<&str, f64> = BTreeMap::new();
    let mut options: BTreeSet<&str> = BTreeSet::new();
    if let Some(s) = snap {
        for a in &s.research.areas {
            for (i, q) in a.queue.iter().enumerate() {
                queue_pos.insert(q.tech.as_str(), i);
                if let Some(p) = q.progress {
                    progress.insert(q.tech.as_str(), p);
                }
            }
            options.extend(a.options.iter().map(String::as_str));
        }
    }
    let stored = snap
        .map(|s| s.research.stored_points_for_tech.clone())
        .unwrap_or_default();

    // Leads-to index.
    let mut leads: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for t in game.techs.techs.values() {
        for p in &t.prerequisites {
            leads.entry(p.as_str()).or_default().push(t.key.clone());
        }
    }

    // Researched count per (area, tier).
    let mut by_tier: BTreeMap<(String, i64), usize> = BTreeMap::new();
    for k in researched.keys() {
        if let Some(t) = game.techs.get(k) {
            *by_tier
                .entry((t.area.clone().unwrap_or_default(), t.tier.unwrap_or(0)))
                .or_default() += 1;
        }
    }
    let tiers: BTreeMap<i64, i64> = game
        .techs
        .tiers
        .iter()
        .filter_map(|(t, i)| i.previously_unlocked.map(|p| (*t, p)))
        .collect();

    let mut nodes = Vec::with_capacity(game.techs.techs.len());
    for t in game.techs.techs.values() {
        let area = t.area.clone().unwrap_or_default();
        let tier = t.tier.unwrap_or(0);
        let gate = gate_of(t, ev.as_ref());
        let missing: Vec<String> = if snap.is_some() {
            t.prerequisites
                .iter()
                .filter(|p| !researched.contains_key(p.as_str()))
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let level = researched.get(t.key.as_str()).copied();
        let tier_gate = tiers.get(&tier).filter(|n| **n > 0).map(|n| TierGate {
            needed: *n,
            have_in_area: by_tier.get(&(area.clone(), tier - 1)).copied().unwrap_or(0),
        });
        let tier_short = snap.is_some()
            && tier_gate
                .as_ref()
                .is_some_and(|g| (g.have_in_area as i64) < g.needed);

        let state = if snap.is_none() {
            if t.prerequisites.is_empty() {
                State::Available
            } else {
                State::Locked
            }
        } else if queue_pos.get(t.key.as_str()) == Some(&0) {
            State::Researching
        } else if options.contains(t.key.as_str()) {
            State::Option
        } else if level.is_some() {
            State::Researched
        } else if gate.value == "no" || gate.value == "unknown" {
            State::MaybeUnavailable
        } else if !missing.is_empty() || tier_short {
            State::Locked
        } else {
            State::Available
        };

        let unlocks_all: Vec<UnlockView> = t
            .unlocks
            .iter()
            .map(|u| {
                let shown = match (&u.show_if, ev.as_ref()) {
                    (None, _) => "always",
                    (Some(_), None) => "unknown",
                    (Some(c), Some(ev)) => match ev.eval(c).value {
                        Tri::Yes => "yes",
                        Tri::No => "no",
                        Tri::Unknown => "unknown",
                    },
                };
                UnlockView {
                    kind: u.kind.clone(),
                    key: u.key.clone(),
                    name: u.name.clone(),
                    shown,
                }
            })
            .collect();
        // Variants with the same name (e.g. one component per ship size) are one entry;
        // the most visible variant decides whether it is shown.
        let rank = |s: &str| match s {
            "always" => 0,
            "yes" => 1,
            "unknown" => 2,
            _ => 3,
        };
        let mut unlocks: Vec<UnlockView> = Vec::new();
        for u in unlocks_all {
            match unlocks
                .iter_mut()
                .find(|x| x.kind == u.kind && x.name == u.name)
            {
                Some(x) => {
                    if rank(u.shown) < rank(x.shown) {
                        *x = u;
                    }
                }
                None => unlocks.push(u),
            }
        }
        let unlock_notes: Vec<String> = t
            .unlock_notes
            .iter()
            .filter(|note| {
                !unlocks
                    .iter()
                    .any(|u| u.shown != "no" && note.contains(&u.name))
            })
            .cloned()
            .collect();

        nodes.push(TechNode {
            key: t.key.clone(),
            name: t.name.clone(),
            description: t.description.clone(),
            area,
            tier,
            category_keys: t.categories.clone(),
            categories: t
                .categories
                .iter()
                .map(|c| {
                    game.techs
                        .categories
                        .get(c)
                        .cloned()
                        .unwrap_or_else(|| c.clone())
                })
                .collect(),
            cost: t.cost,
            cost_scripted: t.cost_source.as_deref() == Some("scripted"),
            cost_per_level: t.cost_per_level,
            prerequisites: t.prerequisites.clone(),
            leads_to: leads.get(t.key.as_str()).cloned().unwrap_or_default(),
            missing_prereqs: missing,
            is_rare: t.is_rare,
            is_dangerous: t.is_dangerous,
            is_insight: t.is_insight,
            is_repeatable: t.is_repeatable,
            is_start_tech: t.is_start_tech,
            levels: t.levels,
            level,
            weight: t.weight,
            has_weight_modifiers: t.has_weight_modifiers,
            state,
            gate,
            queue_position: queue_pos.get(t.key.as_str()).copied(),
            progress: progress.get(t.key.as_str()).copied(),
            stored_points: stored.get(&t.key).copied(),
            tier_locked: tier_short && level.is_none(),
            tier_gate,
            unlocks,
            unlock_notes,
            swaps: t.swaps.clone(),
            source_file: t.source_file.clone(),
            icon: game.tech_icons.index.get(&t.key).copied(),
            effects: t
                .modifiers
                .iter()
                .map(|(k, v)| effect(game, k, *v))
                .collect(),
            cost_source: t.cost_source.clone(),
            gateway: t.gateway.clone(),
            reverse_engineerable: t.is_reverse_engineerable,
            feature_flags: t.feature_flags.clone(),
            danger: if t.is_dangerous {
                crate::danger::danger_info(&t.key, snap, game)
            } else {
                None
            },
        });
    }
    nodes.sort_by(|a, b| {
        (area_rank(&a.area), a.tier, &a.name).cmp(&(area_rank(&b.area), b.tier, &b.name))
    });

    let mut counts = BTreeMap::new();
    for n in &nodes {
        *counts.entry(n.state).or_insert(0) += 1;
    }

    let mut areas = Vec::new();
    if let Some(s) = snap {
        for a in AREAS {
            let ra = s.research.areas.iter().find(|x| x.area == a);
            let get = |k: &str| nodes.iter().find(|n| n.key == k);
            let mut could: Vec<&TechNode> = nodes
                .iter()
                .filter(|n| {
                    n.area == a
                        && n.state == State::Available
                        && n.weight.is_none_or(|w| w > 0.0)
                        && !n.is_insight
                })
                .collect();
            could.sort_by(|x, y| {
                (
                    x.tier,
                    -(x.weight.unwrap_or(0.0) as i64),
                    x.cost.unwrap_or(0.0) as i64,
                )
                    .cmp(&(
                        y.tier,
                        -(y.weight.unwrap_or(0.0) as i64),
                        y.cost.unwrap_or(0.0) as i64,
                    ))
            });
            let mut one_step: Vec<(String, String)> = Vec::new();
            for n in nodes
                .iter()
                .filter(|n| n.area == a && n.state == State::Locked && n.missing_prereqs.len() == 1)
            {
                let m = &n.missing_prereqs[0];
                if get(m).is_some_and(|p| matches!(p.state, State::Researching | State::Option)) {
                    one_step.push((n.key.clone(), m.clone()));
                }
            }
            areas.push(AreaSummary {
                area: a.to_string(),
                name: area_name(a),
                researching: ra.and_then(|r| r.queue.first()).map(|q| q.tech.clone()),
                queued: ra
                    .map(|r| r.queue.iter().skip(1).map(|q| q.tech.clone()).collect())
                    .unwrap_or_default(),
                options: ra.map(|r| r.options.clone()).unwrap_or_default(),
                auto_research: ra.and_then(|r| r.auto_research),
                researched_by_tier: by_tier
                    .iter()
                    .filter(|((ar, _), _)| ar == a)
                    .map(|((_, t), c)| (*t, *c))
                    .collect(),
                could_be_offered: could.into_iter().map(|n| n.key.clone()).collect(),
                one_step_away: one_step,
            });
        }
    }

    let mut notes = Vec::new();
    if let Some(s) = snap {
        if let Some(inst) = &game.installed_version {
            if !s.save.game_version.contains(inst.trim_start_matches('v')) {
                notes.push(format!("Save was written by {} but the installed game is {inst}; tech data comes from the installed game.", s.save.game_version));
            }
        }
    }

    TechTree {
        has_save: snap.is_some(),
        empire: snap.map(|s| {
            s.empire
                .name
                .as_ref()
                .map(|n| game.loc.name(n))
                .unwrap_or_default()
        }),
        date: snap.map(|s| s.save.date.clone()),
        game_version: snap.map(|s| s.save.game_version.clone()),
        installed_version: game.installed_version.clone(),
        save_file: snap.map(|s| s.save.file.clone()),
        techs: nodes,
        areas,
        counts,
        tiers,
        notes,
        icon_sheet: (!game.tech_icons.jpeg.is_empty()).then(|| {
            let i = &game.tech_icons;
            IconGeometry {
                size: i.size,
                stride: i.stride,
                pad: i.pad,
                cols: i.cols,
                rows: i.rows,
            }
        }),
        icon_jpeg: game.tech_icons.jpeg.clone(),
        cost_mult: snap.and_then(|s| {
            let size = s.economy.empire_size?;
            let d = &game.world.defines;
            let pen = d
                .get("EMPIRE_SIZE_TECH_COST_PENALTY")
                .copied()
                .unwrap_or(0.002);
            let base = d.get("EMPIRE_SIZE_BASE").copied().unwrap_or(100.0);
            let setting = s
                .galaxy
                .iter()
                .find(|(k, _)| k == "technology")
                .and_then(|(_, v)| v.parse::<f64>().ok())
                .unwrap_or(1.0);
            Some(setting * (1.0 + pen * (size - base).max(0.0)))
        }),
        speed: speed.0,
        category_speed: speed.1,
        speed_sources: speed.2,
        empire_size: snap.and_then(|s| s.economy.empire_size),
        cost_setting: snap.and_then(|s| {
            s.galaxy
                .iter()
                .find(|(k, _)| k == "technology")
                .and_then(|(_, v)| v.parse::<f64>().ok())
        }),
        danger_rules: game
            .danger_rules
            .iter()
            .map(|r| DangerRuleView {
                kind: r.kind.clone(),
                key: r.key.clone(),
                name: r.name.clone(),
                modifier: r.modifier.clone(),
                modifier_name: Some(modifier_name(game, &r.modifier)),
                value: r.value,
                active: snap.map(|s| match r.kind.as_str() {
                    "Policy" => s.policies.iter().any(|p| p.selected == r.key),
                    "Ethic" => s.empire.ethics.contains(&r.key),
                    "Civic" => s.empire.civics.contains(&r.key),
                    "Tradition" => s.traditions.picks.contains(&r.key),
                    "Ascension perk" => s.traditions.ascension_perks.contains(&r.key),
                    _ => false,
                }),
            })
            .collect(),
    }
}

/// A modifier line with the game's name for it.
fn effect(game: &GameData, key: &str, value: f64) -> Effect {
    let percent = key.ends_with("_mult")
        || (!key.ends_with("_add") && value.abs() < 1.0 && value.fract() != 0.0);
    let name = modifier_name(game, key);
    Effect {
        key: key.to_string(),
        name,
        value,
        percent,
    }
}

/// The game's name for a modifier (see `stellaris_gamedata::world::modifier_name`).
pub fn modifier_name(game: &GameData, key: &str) -> String {
    stellaris_gamedata::world::modifier_name(&game.loc, key)
}

fn area_rank(a: &str) -> usize {
    AREAS.iter().position(|x| *x == a).unwrap_or(9)
}
