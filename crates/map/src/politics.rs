//! Who is at war with whom, who plans to be, who defends whom, empire capitals, gates,
//! and which megastructures each empire can build.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_save::extract::galaxy::GCountry;

use crate::megas::MegaRow;
use crate::systems::SystemInfo;
use crate::{day_text, Ctx, Link};

#[derive(Debug, Serialize, Default)]
pub struct Politics {
    pub wars: Vec<War>,
    pub plans: Vec<Plan>,
    pub feds: Vec<Fed>,
    pub pacts: Vec<[String; 2]>,
    pub alliances: Vec<[String; 2]>,
    pub rivals: Vec<[String; 2]>,
    /// [overlord, subject]
    pub subjects: Vec<[String; 2]>,
}

#[derive(Debug, Serialize)]
pub struct War {
    pub name: String,
    pub goal: String,
    pub since: String,
    pub a: Vec<Side>,
    pub d: Vec<Side>,
    /// War exhaustion in percent: [attackers, defenders].
    pub ex: [i64; 2],
    pub you: bool,
}

#[derive(Debug, Serialize)]
pub struct Side {
    pub id: String,
    pub name: String,
    pub power: f64,
    /// The game's word for `power` when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<String>,
    pub call: String,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub a: String,
    pub b: String,
    pub date: String,
    pub note: String,
}

#[derive(Debug, Serialize)]
pub struct Fed {
    pub name: String,
    pub members: Vec<String>,
    pub assoc: Vec<String>,
    pub power: f64,
    /// The game's word for `power` when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<String>,
}

#[derive(Debug, Serialize, Default)]
pub struct Gates {
    pub worm: Vec<Link>,
    pub lgate: Vec<LGate>,
    pub gateway: Vec<Gateway>,
    pub relay: Vec<u64>,
    /// One line under each list, worked out from this save.
    pub notes: GateNotes,
}

#[derive(Debug, Serialize, Default)]
pub struct GateNotes {
    pub worm: String,
    pub lgate: String,
    pub gateway: String,
    /// For the summary card: where the nearest wormhole from your space leads.
    pub card: String,
}

#[derive(Debug, Serialize)]
pub struct LGate {
    pub sys: u64,
    pub active: bool,
    pub owner: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Gateway {
    pub sys: u64,
    pub o: Option<String>,
    pub ruined: bool,
}

fn pair(a: u64, b: u64) -> [String; 2] {
    let (x, y) = (a.min(b), a.max(b));
    [x.to_string(), y.to_string()]
}

pub fn politics(cx: &Ctx) -> Politics {
    let mut p = Politics::default();
    let emp = cx.report.empires.as_ref();
    if let Some(e) = emp {
        for w in &e.wars {
            let side = |v: &Vec<stellaris_export::empires::WarSide>| {
                v.iter()
                    .map(|x| Side {
                        id: x.id.to_string(),
                        name: x.name.clone(),
                        power: x.power.round(),
                        w: cx.pword(x.id),
                        call: x.call.clone(),
                    })
                    .collect()
            };
            p.wars.push(War {
                name: w.name.clone(),
                goal: w.goal.clone().unwrap_or_default(),
                since: w.start_date.as_deref().map(day_text).unwrap_or_default(),
                a: side(&w.attackers),
                d: side(&w.defenders),
                ex: [
                    (w.attacker_exhaustion.unwrap_or(0.0) * 100.0).round() as i64,
                    (w.defender_exhaustion.unwrap_or(0.0) * 100.0).round() as i64,
                ],
                you: w.involves_you,
            });
        }
        for f in &e.federations {
            let ids: Vec<u64> = f
                .members
                .iter()
                .chain(f.associates.iter())
                .map(|m| m.id)
                .collect();
            p.feds.push(Fed {
                name: f.name.clone(),
                members: f.members.iter().map(|m| m.id.to_string()).collect(),
                assoc: f.associates.iter().map(|m| m.id.to_string()).collect(),
                power: f.total_power.round(),
                w: cx.side_word(&ids, f.total_power),
            });
        }
    }
    // planned wars: the AI's chosen target and the date it means to be ready
    let fed_of: BTreeMap<String, &Fed> = p
        .feds
        .iter()
        .flat_map(|f| f.members.iter().map(move |m| (m.clone(), f)))
        .collect();
    for (id, c) in &cx.g.countries {
        let Some(w) = &c.war_plan else { continue };
        if !cx.g.countries.contains_key(&w.target) || w.target == *id {
            continue;
        }
        let a = id.to_string();
        let b = w.target.to_string();
        let with: Vec<String> = fed_of
            .get(&a)
            .map(|f| {
                f.members
                    .iter()
                    .filter(|m| **m != a && **m != b)
                    .map(|m| cx.ename(m.parse().ok()))
                    .collect()
            })
            .unwrap_or_default();
        let note = match with.len() {
            0 => String::new(),
            1 => format!("{} is in its federation and may fight beside it", with[0]),
            _ => format!(
                "{} are in its federation and may fight beside it",
                with.join(", ")
            ),
        };
        p.plans.push(Plan {
            a,
            b,
            date: w
                .date
                .as_deref()
                .map(day_text)
                .unwrap_or_else(|| "soon".into()),
            note,
        });
    }
    let dip = &cx.snap.diplomacy;
    let mut pacts: BTreeSet<[String; 2]> = BTreeSet::new();
    for (a, b) in &dip.defensive_pacts {
        pacts.insert(pair(a.0, b.0));
    }
    p.pacts = pacts.into_iter().collect();
    p.alliances =
        cx.g.relations
            .alliances
            .iter()
            .map(|&(a, b)| pair(a, b))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
    p.rivals =
        cx.g.relations
            .rivals
            .iter()
            .map(|&(a, b)| [a.to_string(), b.to_string()])
            .collect();
    p.subjects = dip
        .subjects
        .iter()
        .map(|s| [s.overlord.0.to_string(), s.subject.0.to_string()])
        .collect();
    p
}

/// Each empire's capital system: its capital planet's system if it still holds it, else
/// its starting system if it still holds that, else the system of its biggest colony.
pub fn capitals(cx: &Ctx) -> BTreeMap<u64, u64> {
    let mut biggest: BTreeMap<u64, (f64, u64)> = BTreeMap::new();
    for (planet, c) in &cx.g.colonies {
        let (Some(o), Some(&s)) = (c.owner, cx.g.planet_system.get(planet)) else {
            continue;
        };
        let p = c.pops.unwrap_or(0.0);
        let e = biggest.entry(o).or_insert((-1.0, s));
        if p > e.0 {
            *e = (p, s);
        }
    }
    let mut out = BTreeMap::new();
    for (id, c) in &cx.g.countries {
        let holds = |s: u64| cx.sys_owner.get(&s) == Some(id);
        let got = c
            .capital_planet
            .and_then(|p| cx.g.planet_system.get(&p).copied())
            .filter(|s| holds(*s))
            .or(c.starting_system.filter(|s| holds(*s)))
            .or_else(|| biggest.get(id).map(|x| x.1).filter(|s| holds(*s)));
        if let Some(s) = got {
            out.insert(*id, s);
        }
    }
    out
}

/// What sort of power a country is, for the hover ("Fallen empire · Xenophobe", "Marauders").
pub fn etype(c: Option<&GCountry>) -> Option<String> {
    let c = c?;
    let fe = |p: &str| match p {
        "fallen_empire_materialist" => "Materialist",
        "fallen_empire_spiritualist" => "Spiritualist",
        "fallen_empire_xenophobe" => "Xenophobe",
        "fallen_empire_xenophile" => "Xenophile",
        "fallen_empire_machine" => "Machine",
        "fallen_empire_hive_mind" | "fallen_empire_hive" => "Hive mind",
        _ => "asleep",
    };
    Some(match c.kind.as_str() {
        "fallen_empire" => format!(
            "Fallen empire · {}",
            fe(c.personality.as_deref().unwrap_or(""))
        ),
        "awakened_fallen_empire" => "Awakened fallen empire".into(),
        "dormant_marauders" | "ruined_marauders" => "Marauders".into(),
        "awakened_marauders" => "The Great Khan".into(),
        "caravaneer_home" => "Caravaneers · traders".into(),
        _ => return None,
    })
}

/// The techs that unlock each kind of megastructure.
pub const MEGA_TECH: &[&str] = &[
    "tech_habitat_1",
    "tech_dyson_swarm",
    "tech_orbital_arc_furnace",
    "tech_hyper_relays",
    "tech_mega_engineering",
    "tech_dyson_sphere",
    "tech_ring_world",
    "tech_mega_shipyard",
    "tech_matter_decompressor",
    "tech_strategic_coordination",
    "tech_science_nexus",
    "tech_sentry_array",
    "tech_quantum_catapult",
    "tech_interstellar_assembly",
    "tech_gateway_construction",
];

/// Which megastructure techs each regular empire has, and the techs' names.
pub fn mega_techs(cx: &Ctx) -> (BTreeMap<String, Vec<String>>, BTreeMap<String, String>) {
    let mut can = BTreeMap::new();
    for (id, c) in &cx.g.countries {
        // other empires' technologies are beyond intel: the game only tells how far along they are
        if c.kind != "default" || cx.fog.is_some_and(|f| f.rules(*id)) {
            continue;
        }
        let have: Vec<String> = MEGA_TECH
            .iter()
            .filter(|t| c.techs.iter().any(|x| x == *t))
            .map(|t| t.to_string())
            .collect();
        can.insert(id.to_string(), have);
    }
    let names = MEGA_TECH
        .iter()
        .map(|t| (t.to_string(), cx.game.loc.display(t)))
        .collect();
    (can, names)
}

pub fn gates(cx: &Ctx, sx: &BTreeMap<u64, SystemInfo>, megas: &[MegaRow]) -> Gates {
    let g = cx.g;
    let by_id: BTreeMap<u64, &stellaris_save::extract::galaxy::GBypass> =
        g.bypasses.iter().map(|b| (b.id, b)).collect();
    let mut worm = Vec::new();
    let mut seen = BTreeSet::new();
    for b in g.bypasses.iter().filter(|b| b.kind == "wormhole") {
        let (Some(a), Some(o)) = (
            b.system,
            b.linked_to
                .and_then(|l| by_id.get(&l))
                .and_then(|o| o.system),
        ) else {
            continue;
        };
        if a != o && seen.insert((a.min(o), a.max(o))) {
            worm.push(Link {
                a,
                b: o,
                t: "wormhole".into(),
                active: b.active,
            });
        }
    }
    let lgate: Vec<LGate> = g
        .bypasses
        .iter()
        .filter(|b| b.kind == "lgate")
        .filter_map(|b| {
            b.system.map(|s| LGate {
                sys: s,
                active: b.active,
                owner: cx.sys_owner.get(&s).map(|o| o.to_string()),
            })
        })
        .collect();
    let gateway: Vec<Gateway> = megas
        .iter()
        .filter(|m| m.fam.starts_with("gateway"))
        .map(|m| Gateway {
            sys: m.sys,
            o: m.o.clone(),
            ruined: m.kind.ends_with("_ruined"),
        })
        .collect();
    let relay: Vec<u64> = sx
        .iter()
        .filter(|(_, x)| x.relay.is_some())
        .map(|(s, _)| *s)
        .collect();

    let can_worm = cx.has_tech(cx.me, "tech_wormhole_stabilization");
    let worm_note = if worm.is_empty() {
        String::new()
    } else if can_worm {
        "You can travel through them: you have Wormhole Stabilization.".into()
    } else {
        "You need Wormhole Stabilization to travel through them.".into()
    };
    let opened = cx
        .snap
        .gating
        .global_flags
        .iter()
        .any(|f| f == "l_cluster_opened" || f == "lgates_activated_globally");
    let lgate_note = if lgate.is_empty() {
        String::new()
    } else if opened {
        "The L-Gates have been opened.".into()
    } else {
        "Still sealed. Opening one needs the L-Gate Activation tech, then its special project."
            .into()
    };
    let ruined = gateway.iter().filter(|x| x.ruined).count();
    let gateway_note = if gateway.is_empty() {
        String::new()
    } else if ruined == gateway.len() {
        "All ruined: repairing one needs Gateway Activation.".into()
    } else if ruined > 0 {
        format!("{ruined} ruined: repairing them needs Gateway Activation.")
    } else {
        "All working.".into()
    };
    // the nearest wormhole mouth to your space
    let card = worm
        .iter()
        .filter(|w| w.active)
        .filter_map(|w| {
            let (ia, ib) = (cx.idx(w.a)?, cx.idx(w.b)?);
            let (near, far) = if cx.border_dist[ia] <= cx.border_dist[ib] {
                (w.a, w.b)
            } else {
                (w.b, w.a)
            };
            Some((cx.border_dist[ia].min(cx.border_dist[ib]), near, far))
        })
        .min()
        .map(|(d, near, far)| {
            let n = cx.sys_name.get(&near).cloned().unwrap_or_default();
            let f = cx.sys_name.get(&far).cloned().unwrap_or_default();
            if d == 0 {
                format!("Your {n} wormhole leads to {f}")
            } else if d == u32::MAX {
                format!("Nearest: {n} to {f}, no lane you know leads there")
            } else {
                format!("Nearest: {n} to {f}, {d} jumps from you")
            }
        })
        .unwrap_or_default();
    Gates {
        worm,
        lgate,
        gateway,
        relay,
        notes: GateNotes {
            worm: worm_note,
            lgate: lgate_note,
            gateway: gateway_note,
            card,
        },
    }
}
