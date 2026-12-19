//! Who is at war with whom, who plans to be, who defends whom, empire capitals, gates,
//! and which megastructures each empire can build.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use stellaris_export::empires::defending_sides;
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
    /// Empires that would fight on one side when any of them is attacked, by the war
    /// check's rules, as far as the map's intel knows the links between them.
    pub blocs: Vec<Bloc>,
    /// For each empire you could declare war on, and for you: who would defend it.
    pub defends: BTreeMap<String, Defence>,
}

/// Empires bound to fight together: a federation, an overlord and the subjects that
/// defend each other, defence pacts, guarantees, and any chain of these.
#[derive(Debug, Serialize)]
pub struct Bloc {
    /// Whose colour it wears: the federation's president, else the overlord, else the
    /// strongest member (the save keeps no colour for a federation).
    pub lead: String,
    /// The federation's name, when one binds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fed: Option<String>,
    /// What binds it: federation, subjects, pact, guarantee.
    pub ties: Vec<String>,
    /// The leader first, then the rest, strongest first.
    pub members: Vec<String>,
    pub power: f64,
    /// The game's word for `power` when the exact figure is beyond your intel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<String>,
}

/// Who would defend one empire if you declared war on it (for you: if anyone did).
#[derive(Debug, Serialize)]
pub struct Defence {
    /// It first, then everyone bound to join.
    pub side: Vec<Joins>,
    /// Linked to them but staying out (federation associates).
    pub out: Vec<Joins>,
    /// Why you can't declare war on them now (a truce, a pact with you...).
    pub blocked: Vec<String>,
    pub power: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<String>,
    /// Your side's fleet against them, as War check counts it: you and the subjects that join your wars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ally: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Joins {
    pub id: String,
    pub why: String,
    pub power: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<String>,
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
    blocs(cx, &mut p);
    p
}

/// An id no country has: who would defend you against anyone.
const ANYONE: u64 = u64::MAX;

/// Who defends whom, and the blocs that makes: every empire on one defending side is in
/// one bloc, and blocs that share an empire are one bloc.
fn blocs(cx: &Ctx, p: &mut Politics) {
    let d = &cx.snap.diplomacy;
    let me = cx.me;
    let targets: Vec<u64> = cx
        .cards
        .values()
        .filter(|c| c.id != me && c.war.is_some())
        .map(|c| c.id)
        .collect();
    let mut sides = defending_sides(d, cx.game, me, &targets);
    sides.extend(defending_sides(d, cx.game, ANYONE, &[me]));

    let joins = |(id, why): &(u64, String)| Joins {
        id: id.to_string(),
        why: why.clone(),
        power: cx.power_of(*id).round(),
        w: cx.pword(*id),
    };
    for s in &sides {
        let ids: Vec<u64> = s.side.iter().map(|x| x.0).collect();
        let total: f64 = ids.iter().map(|&i| cx.power_of(i)).sum();
        let war = cx
            .cards
            .get(&s.target)
            .and_then(|c| c.war.as_ref())
            .filter(|_| s.target != me);
        let blocked = war.map(|w| w.blocked.clone()).unwrap_or_default();
        p.defends.insert(
            s.target.to_string(),
            Defence {
                side: s.side.iter().map(joins).collect(),
                out: s.stays_out.iter().map(joins).collect(),
                blocked,
                power: total.round(),
                w: cx.side_word(&ids, total),
                ally: war.map(|w| w.ally_power.round()),
            },
        );
    }

    // ---- join every defending side into blocs
    let mut parent: BTreeMap<u64, u64> = BTreeMap::new();
    fn root(parent: &mut BTreeMap<u64, u64>, a: u64) -> u64 {
        let mut r = *parent.entry(a).or_insert(a);
        while r != parent[&r] {
            r = parent[&r];
        }
        parent.insert(a, r);
        r
    }
    for s in &sides {
        let first = s.side[0].0;
        for (c, _) in &s.side[1..] {
            let (a, b) = (root(&mut parent, first), root(&mut parent, *c));
            if a != b {
                parent.insert(a, b);
            }
        }
    }
    let mut groups: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    for a in parent.keys().copied().collect::<Vec<_>>() {
        let r = root(&mut parent, a);
        groups.entry(r).or_default().insert(a);
    }

    // with your intel only, the order gives no hint of fleets you can't see: size stands in
    let systems = |c: u64| cx.sys_owner.values().filter(|&&o| o == c).count() as f64;
    let weight = |c: u64| {
        if cx.fog.is_some() {
            systems(c)
        } else {
            cx.power_of(c)
        }
    };
    let both = |a: u64, b: u64, set: &BTreeSet<u64>| set.contains(&a) && set.contains(&b);
    let feds = cx
        .report
        .empires
        .as_ref()
        .map(|e| e.federations.as_slice())
        .unwrap_or_default();
    for set in groups.into_values().filter(|s| s.len() > 1) {
        let fed = feds
            .iter()
            .map(|f| (f, f.members.iter().filter(|m| set.contains(&m.id)).count()))
            .filter(|x| x.1 > 1)
            .max_by_key(|x| x.1)
            .map(|x| x.0);
        let mut ties = Vec::new();
        if fed.is_some() {
            ties.push("federation");
        }
        if d.subjects
            .iter()
            .any(|x| both(x.overlord.0, x.subject.0, &set))
        {
            ties.push("subjects");
        }
        if d.defensive_pacts.iter().any(|(a, b)| both(a.0, b.0, &set)) {
            ties.push("pact");
        }
        if d.guarantees.iter().any(|(a, b)| both(a.0, b.0, &set)) {
            ties.push("guarantee");
        }
        let strongest = |xs: &mut dyn Iterator<Item = u64>| {
            xs.max_by(|a, b| weight(*a).total_cmp(&weight(*b)).then(b.cmp(a)))
        };
        let overlord = || {
            let mut n: BTreeMap<u64, usize> = BTreeMap::new();
            for x in d
                .subjects
                .iter()
                .filter(|x| both(x.overlord.0, x.subject.0, &set))
            {
                *n.entry(x.overlord.0).or_default() += 1;
            }
            let top = n.values().copied().max()?;
            strongest(&mut n.iter().filter(|x| *x.1 == top).map(|x| *x.0))
        };
        let lead = fed
            .and_then(|f| f.president.as_ref().map(|p| p.id))
            .filter(|p| set.contains(p))
            .or_else(|| {
                fed.and_then(|f| {
                    strongest(&mut f.members.iter().map(|m| m.id).filter(|m| set.contains(m)))
                })
            })
            .or_else(overlord)
            .or_else(|| strongest(&mut set.iter().copied()))
            .unwrap_or(me);
        let mut rest: Vec<u64> = set.iter().copied().filter(|&c| c != lead).collect();
        rest.sort_by(|a, b| weight(*b).total_cmp(&weight(*a)).then(a.cmp(b)));
        let members: Vec<u64> = std::iter::once(lead).chain(rest).collect();
        let total: f64 = members.iter().map(|&c| cx.power_of(c)).sum();
        p.blocs.push(Bloc {
            lead: lead.to_string(),
            fed: fed.map(|f| f.name.clone()),
            ties: ties.into_iter().map(String::from).collect(),
            members: members.iter().map(|c| c.to_string()).collect(),
            power: total.round(),
            w: cx.side_word(&members, total),
        });
    }
    p.blocs.sort_by(|a, b| {
        b.members
            .len()
            .cmp(&a.members.len())
            .then(b.power.total_cmp(&a.power))
    });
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
