//! Space creatures: where they sit, how strong they are, what they hit with, which of your
//! weapons strip them fastest, and the facts about your empire that decide which of their
//! options (study, hunt, tame…) you can take.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_gamedata::cond::{nomadic, NOMAD_ORIGINS};
use stellaris_gamedata::world::{CombatStats, ComponentDef};

use crate::systems::{creature_hostile, is_creature};
use crate::Ctx;

/// What each creature is, its options and how to get them, researched in the game files
/// (shipped with the app; option rules are checked against the save in the map view).
const LORE: &str = include_str!("../data/creatures.json");

#[derive(Debug, Serialize, Clone)]
pub struct Creature {
    pub id: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub hostile: bool,
    pub moves: bool,
    pub relation: Option<Relation>,
    /// Warships only, as the game's own fleet power counts it (`shipclass_military`).
    pub power: f64,
    /// Their stations: starbases and the defence platforms around them, which don't move.
    #[serde(skip_serializing_if = "is_zero")]
    pub stations: f64,
    pub fleets: Vec<CFleet>,
    pub pools: Pools,
    pub hit_with: Vec<HitWith>,
    pub big_guns: bool,
    pub fast: bool,
    pub protect: Protect,
}

#[derive(Debug, Serialize, Clone)]
pub struct Relation {
    pub contact: bool,
    pub killed_by_you: u64,
}

#[derive(Debug, Serialize, Clone)]
pub struct CFleet {
    pub id: u64,
    pub name: String,
    pub sys: u64,
    pub power: f64,
    pub ships: usize,
    /// A starbase or defence platform, not a fleet that moves.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub station: bool,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Debug, Serialize, Clone, Copy, Default)]
pub struct Pools {
    pub hull: f64,
    pub armor: f64,
    pub shield: f64,
    pub evasion: f64,
    pub ships: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct HitWith {
    pub mult: f64,
    pub hit: f64,
    pub value: f64,
    pub line: String,
    pub label: String,
    pub kind: String,
    pub have: bool,
    pub tier: u32,
    pub part: Option<String>,
    pub tech: Option<String>,
}

/// Shares of their damage: what gets through each of your layers and how it arrives.
#[derive(Debug, Serialize, Clone, Copy, Default)]
pub struct Protect {
    pub shield: f64,
    pub armor: f64,
    pub pass_shield: f64,
    pub pass_armor: f64,
    pub missile: f64,
    pub craft: f64,
    pub short: f64,
}

/// The facts the creature options' rules are checked against.
#[derive(Debug, Serialize, Clone, Default)]
pub struct MeFacts {
    pub ethics: Vec<String>,
    pub authority: Option<String>,
    pub gov: Option<String>,
    pub civics: Vec<String>,
    pub origin: Option<String>,
    pub perks: Vec<String>,
    pub techs: Vec<String>,
    pub flags: Vec<String>,
    pub dlcs: Vec<String>,
    pub mods: Vec<String>,
    pub gc: bool,
    pub rivals: usize,
    pub traditions: Vec<String>,
    pub projects: Vec<String>,
    /// none, contact or nocontact
    pub curators: String,
    pub nomadic: bool,
    pub founder_class: Option<String>,
    pub menace: Vec<String>,
    /// country id → first contact status
    pub fc: BTreeMap<String, String>,
}

/// One creature design: ships, hull, armour, shield, evasion and parts.
type DesignSum = (usize, f64, f64, f64, f64, Vec<String>);

/// Weapon lines to compare, with their damage type.
const LINES: &[(&str, &str, &str)] = &[
    ("lasers", "Lasers", "energy"),
    ("plasma", "Plasma", "energy"),
    ("energy_lance", "Lances", "energy"),
    ("mass_drivers", "Mass drivers", "kinetic"),
    ("autocannons", "Autocannons", "kinetic"),
    ("kinetic_artillery", "Kinetic artillery", "kinetic"),
    ("missiles", "Missiles", "explosive"),
    ("torpedoes", "Torpedoes", "explosive"),
    ("strike_craft", "Strike craft", "strike_craft"),
];

struct LineOption {
    line: &'static str,
    label: &'static str,
    kind: &'static str,
    have: bool,
    tier: u32,
    tech: Option<String>,
    part: Option<String>,
    stats: Option<CombatStats>,
}

/// The best tier of a weapon line you have researched (tier 1 if none) and a
/// representative weapon of it: medium first, then large, then small.
fn line_option(
    cx: &Ctx,
    line: &'static str,
    label: &'static str,
    kind: &'static str,
) -> LineOption {
    let prefix = format!("tech_{line}_");
    let tiers: Vec<u32> =
        cx.g.countries
            .get(&cx.me)
            .map(|c| {
                c.techs
                    .iter()
                    .filter_map(|t| t.strip_prefix(&prefix).and_then(|n| n.parse().ok()))
                    .collect()
            })
            .unwrap_or_default();
    let have = !tiers.is_empty();
    let tier = tiers.iter().copied().max().unwrap_or(1);
    let tech = format!("tech_{line}_{tier}");
    let banned = ["BIO", "MUTAT", "FLAGELLA", "MARAUDER", "SENTINEL"];
    let mut cands: Vec<(&String, &ComponentDef)> = cx
        .game
        .world
        .components
        .iter()
        .filter(|(k, d)| {
            matches!(d.role.as_str(), "weapon" | "missile" | "strike_craft")
                && d.techs.contains(&tech)
                && !banned.iter().any(|b| k.contains(b))
                && d.combat.is_some()
        })
        .collect();
    let rank = |k: &str| {
        if k.starts_with("MEDIUM_") {
            0
        } else if k.starts_with("LARGE_") {
            1
        } else if k.starts_with("SMALL_") {
            2
        } else {
            3
        }
    };
    cands.sort_by(|a, b| rank(a.0).cmp(&rank(b.0)).then(a.0.cmp(b.0)));
    let pick = cands.first();
    LineOption {
        line,
        label,
        kind,
        have,
        tier: if have { tier } else { 0 },
        tech: Some(cx.game.loc.display(&tech)),
        part: pick.map(|(k, _)| cx.game.loc.display(k)),
        stats: pick.and_then(|(_, d)| d.combat.clone()),
    }
}

/// How fast a weapon strips a target's layers, relative to plain damage, and how often it hits.
fn score(s: &CombatStats, p: &Pools) -> (f64, f64, f64) {
    let (ps, pa) = (s.shield_penetration, s.armor_penetration);
    let mut t = 0.0;
    if ps < 1.0 {
        t += p.shield * (1.0 - ps) / s.shield_damage.max(0.05);
    }
    if pa < 1.0 {
        t += p.armor * (1.0 - pa) / s.armor_damage.max(0.05);
    }
    t += p.hull / s.hull_damage.max(0.05);
    let mult = (p.hull + p.armor + p.shield) / t.max(1e-9);
    let acc = if s.accuracy > 0.0 { s.accuracy } else { 0.8 };
    let hit = (acc - (p.evasion / 100.0 - s.tracking).max(0.0)).clamp(0.0, 1.0);
    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    (r2(mult), r2(hit), r2(mult * hit))
}

/// Space creatures, then the marauder clans: marauders are empires, not monsters, but their
/// fleets are fought the same way and their lore lists what you can do with them.
/// The country type of a marauder clan that hasn't risen as the Great Khan.
pub const MARAUDERS: &str = "dormant_marauders";

pub fn creatures(
    cx: &Ctx,
) -> (
    Vec<Creature>,
    Vec<Creature>,
    serde_json::Value,
    MeFacts,
    BTreeMap<String, String>,
) {
    let g = cx.g;
    let w = &cx.game.world;
    let options: Vec<LineOption> = LINES
        .iter()
        .map(|&(l, lbl, kind)| line_option(cx, l, lbl, kind))
        .collect();
    let mut out = Vec::new();
    for (&id, c) in &g.countries {
        if !(is_creature(cx, id) || c.kind == MARAUDERS) || c.fleets.is_empty() {
            continue;
        }
        let mut fleets = Vec::new();
        let mut names: BTreeMap<String, usize> = BTreeMap::new();
        // per design: ships, hull, armour, shield, evasion, weapons
        let mut designs: BTreeMap<u64, DesignSum> = BTreeMap::new();
        for f in g.fleets.iter().filter(|f| f.owner == Some(id)) {
            let name = f
                .name
                .as_ref()
                .map(|n| cx.game.loc.name(n))
                .unwrap_or_default();
            *names.entry(name.clone()).or_default() += 1;
            for sid in &f.ships {
                let Some(s) = g.creature_ships.get(sid) else {
                    continue;
                };
                let did = s.design.unwrap_or(0);
                let e = designs.entry(did).or_insert_with(|| {
                    let d = g.creature_designs.get(&did);
                    let size = d.and_then(|d| d.size.clone()).unwrap_or_default();
                    let (mut add, mut mult) = w
                        .ship_size_evasion
                        .get(&size)
                        .copied()
                        .unwrap_or((0.0, 0.0));
                    let parts: Vec<String> = d.map(|d| d.components.clone()).unwrap_or_default();
                    for p in &parts {
                        if let Some(cd) = w.components.get(p) {
                            add += cd.evasion.0;
                            mult += cd.evasion.1;
                        }
                    }
                    let ev = if mult > -1.0 {
                        (add * (1.0 + mult)).max(0.0)
                    } else {
                        0.0
                    };
                    (0, s.hull, s.armor, s.shield, ev.min(90.0), parts)
                });
                e.0 += 1;
            }
            if let Some(sys) = f.system {
                fleets.push(CFleet {
                    id: f.id,
                    name,
                    sys,
                    power: f.power.round(),
                    ships: f.ships.len(),
                    station: matches!(
                        f.ship_class.as_deref(),
                        Some("shipclass_starbase" | "shipclass_military_station")
                    ),
                });
            }
        }
        if fleets.is_empty() {
            continue;
        }
        // pools: everything they have, evasion weighted by how much there is to strip
        let mut p = Pools::default();
        let mut evw = 0.0;
        for (cnt, h, a, s, ev, _) in designs.values() {
            let n = *cnt as f64;
            p.hull += n * h;
            p.armor += n * a;
            p.shield += n * s;
            evw += n * (h + a + s) * ev;
            p.ships += *cnt;
        }
        let tot = p.hull + p.armor + p.shield;
        p.evasion = ((evw / tot.max(1.0)) * 10.0).round() / 10.0;
        // their damage, by share
        let mut dmg: BTreeMap<&str, f64> = BTreeMap::new();
        for (n, _, _, _, _, parts) in designs.values() {
            for part in parts {
                let Some(cd) = w.components.get(part) else {
                    continue;
                };
                let Some(st) = &cd.combat else { continue };
                if cd.role == "point_defence" {
                    continue;
                }
                let rate = *n as f64 * st.count.max(1.0) * (st.min_damage + st.max_damage)
                    / 2.0
                    / st.cooldown.max(1.0);
                *dmg.entry("all").or_default() += rate;
                *dmg.entry("pass_shield").or_default() += rate * st.shield_penetration;
                *dmg.entry("pass_armor").or_default() += rate * st.armor_penetration;
                *dmg.entry("vs_shield").or_default() +=
                    rate * st.shield_damage * (1.0 - st.shield_penetration);
                *dmg.entry("vs_armor").or_default() +=
                    rate * st.armor_damage * (1.0 - st.armor_penetration);
                if cd.role == "missile" {
                    *dmg.entry("missile").or_default() += rate;
                }
                if cd.role == "strike_craft" {
                    *dmg.entry("craft").or_default() += rate;
                }
                if st.range > 0.0 && st.range <= 20.0 {
                    *dmg.entry("short").or_default() += rate;
                }
            }
        }
        let all = dmg.get("all").copied().unwrap_or(0.0).max(1e-9);
        let share = |k: &str| (dmg.get(k).copied().unwrap_or(0.0) / all * 1000.0).round() / 1000.0;
        let protect = Protect {
            shield: (share("vs_shield") * 100.0).round() / 100.0,
            armor: (share("vs_armor") * 100.0).round() / 100.0,
            pass_shield: share("pass_shield"),
            pass_armor: share("pass_armor"),
            missile: share("missile"),
            craft: share("craft"),
            short: share("short"),
        };
        // your weapons against them, best of each damage type (researched first)
        let mut ranks: Vec<HitWith> = options
            .iter()
            .filter_map(|o| {
                let st = o.stats.as_ref()?;
                let (mult, hit, value) = score(st, &p);
                Some(HitWith {
                    mult,
                    hit,
                    value,
                    line: o.line.into(),
                    label: o.label.into(),
                    kind: o.kind.into(),
                    have: o.have,
                    tier: o.tier,
                    part: o.part.clone(),
                    tech: o.tech.clone(),
                })
            })
            .collect();
        ranks.sort_by(|a, b| (!a.have).cmp(&!b.have).then(b.value.total_cmp(&a.value)));
        let mut seen = BTreeSet::new();
        ranks.retain(|r| seen.insert(r.kind.clone()));
        ranks.sort_by(|a, b| b.value.total_cmp(&a.value));
        let name = c
            .name
            .as_ref()
            .map(|n| cx.game.loc.name(n))
            .filter(|n| !n.is_empty() && !n.starts_with("NAME_") && *n != c.kind)
            .or_else(|| names.iter().max_by_key(|x| x.1).map(|x| x.0.clone()))
            .unwrap_or_else(|| c.kind.clone());
        let rel = g.player.relations.get(&id).map(|r| Relation {
            contact: r.contact,
            killed_by_you: r.killed_ships.max(0.0) as u64,
        });
        out.push(Creature {
            id,
            kind: c.kind.clone(),
            name,
            hostile: creature_hostile(cx, id),
            moves: w.country_types.get(&c.kind).map(|t| t.ai).unwrap_or(false),
            relation: rel,
            power: fleets
                .iter()
                .filter(|f| !f.station)
                .map(|f| f.power)
                .sum::<f64>()
                .round(),
            stations: fleets
                .iter()
                .filter(|f| f.station)
                .map(|f| f.power)
                .sum::<f64>()
                .round(),
            fleets,
            big_guns: p.evasion <= 10.0,
            fast: p.evasion >= 40.0,
            pools: Pools {
                hull: p.hull.round(),
                armor: p.armor.round(),
                shield: p.shield.round(),
                ..p
            },
            hit_with: ranks,
            protect,
        });
    }
    out.sort_by(|a, b| b.power.total_cmp(&a.power));

    // lore, with rule names in the player's language where the game has them
    let mut lore: serde_json::Value = serde_json::from_str(LORE).unwrap_or(serde_json::Value::Null);
    let mut names: BTreeMap<String, String> = lore
        .get("names")
        .and_then(|n| n.as_object())
        .map(|m| {
            m.iter()
                .map(|(k, v)| {
                    let fallback = v.as_str().unwrap_or(k).to_string();
                    (
                        k.clone(),
                        cx.game
                            .loc
                            .text(k)
                            .filter(|t| !t.trim().is_empty() && !t.contains('$'))
                            .unwrap_or(fallback),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut lore = lore
        .get_mut("types")
        .map(|t| t.take())
        .unwrap_or(serde_json::Value::Null);
    // `note` and `confidence` are research notes on the game script, kept for checking the
    // data by hand; the page never shows them, so they stay out of what is sent
    for t in lore
        .as_object_mut()
        .into_iter()
        .flat_map(|m| m.values_mut())
    {
        for o in t
            .get_mut("options")
            .and_then(|o| o.as_array_mut())
            .into_iter()
            .flatten()
        {
            if let Some(o) = o.as_object_mut() {
                o.remove("note");
                o.remove("confidence");
            }
        }
    }

    // the facts the option rules check
    let h = &cx.report.header;
    let snap = cx.snap;
    let gp = &g.player;
    let me = MeFacts {
        ethics: h.ethics.iter().map(|n| n.key.clone()).collect(),
        authority: h.authority.as_ref().map(|n| n.key.clone()),
        gov: h.government.as_ref().map(|n| n.key.clone()),
        civics: h.civics.iter().map(|n| n.key.clone()).collect(),
        origin: h.origin.as_ref().map(|n| n.key.clone()),
        perks: gp.perks.clone(),
        techs: snap
            .research
            .researched
            .iter()
            .map(|t| t.tech.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        flags: snap.gating.country_flags.clone(),
        dlcs: snap.gating.required_dlcs.clone(),
        mods: gp.timed_modifiers.clone(),
        gc: g.community.contains(&cx.me),
        rivals: gp.rivals,
        traditions: snap.traditions.picks.clone(),
        projects: gp.projects.clone(),
        curators: {
            let cur: Vec<u64> = g
                .countries
                .iter()
                .filter(|(_, c)| {
                    c.kind == "enclave"
                        && c.name
                            .as_ref()
                            .is_some_and(|n| n.key == "NAME_Curator_Order")
                })
                .map(|(id, _)| *id)
                .collect();
            if cur.is_empty() {
                "none".into()
            } else if cur
                .iter()
                .any(|c| gp.relations.get(c).is_some_and(|r| r.contact))
            {
                "contact".into()
            } else {
                "nocontact".into()
            }
        },
        nomadic: nomadic(|t| snap.research.researched.iter().any(|x| x.tech == t)).unwrap_or_else(
            || {
                h.origin
                    .as_ref()
                    .is_some_and(|o| NOMAD_ORIGINS.contains(&o.key.as_str()))
            },
        ),
        founder_class: gp.founder_class.clone(),
        menace: gp.menace.clone(),
        fc: gp
            .first_contacts
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    };
    for n in h
        .ethics
        .iter()
        .chain(h.civics.iter())
        .chain(h.origin.iter())
        .chain(h.authority.iter())
        .chain(h.government.iter())
    {
        names.entry(n.key.clone()).or_insert_with(|| n.name.clone());
    }
    for p in &me.perks {
        names
            .entry(p.clone())
            .or_insert_with(|| cx.game.loc.display(p));
    }
    let (clans, out): (Vec<Creature>, Vec<Creature>) =
        out.into_iter().partition(|c| c.kind == MARAUDERS);
    (out, clans, lore, me, names)
}
