//! What sits in every system: star, the planets worth a look, starbase and what it is
//! built for, fleets, creatures, dig sites, megastructures, and what the system makes.

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_export::report::Names;
use stellaris_save::extract::galaxy::EMPIRE_TYPES;
use stellaris_save::extract::territory::guest_station;
use stellaris_save::model::Body;

use crate::Ctx;

/// Resources the map can show, in display order (fallback names; the save's own are preferred).
pub const RES: &[(&str, &str)] = &[
    ("energy", "Energy"),
    ("minerals", "Minerals"),
    ("food", "Food"),
    ("alloys", "Alloys"),
    ("consumer_goods", "Consumer goods"),
    ("physics_research", "Physics"),
    ("society_research", "Society"),
    ("engineering_research", "Engineering"),
    ("unity", "Unity"),
    ("trade", "Trade"),
    ("influence", "Influence"),
    ("volatile_motes", "Volatile motes"),
    ("exotic_gases", "Exotic gases"),
    ("rare_crystals", "Rare crystals"),
    ("sr_zro", "Zro"),
    ("sr_dark_matter", "Dark matter"),
    ("sr_living_metal", "Living metal"),
    ("nanites", "Nanites"),
    ("minor_artifacts", "Minor artifacts"),
];

#[derive(Debug, Clone, Serialize, Default)]
pub struct SystemInfo {
    pub star: String,
    pub pl: Vec<PlanetRow>,
    /// Bodies not worth listing.
    pub rest: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sb: Option<StarbaseInfo>,
    /// Warfleets: [owner, power, ships, name].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fl: Vec<(Option<String>, f64, usize, String)>,
    /// Creature fleets: [creature country, fleet name, power, hostile 1/0].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mon: Vec<(u64, String, f64, u8)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub site: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mg: Vec<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<u8>,
    /// What the system makes a month (colonies before upkeep, worked deposits).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub out: BTreeMap<String, f64>,
    /// Orbital deposits: [all of them, worked by a station].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub dep: BTreeMap<String, [f64; 2]>,
    /// `out` at today's market prices.
    pub w: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home: Option<u8>,
    /// With the map limited to your intel: only how many planets it has is known (low
    /// intel); their types and deposits need medium.
    #[serde(skip_serializing_if = "is_false")]
    pub low: bool,
    /// Unrounded output, for the verdicts.
    #[serde(skip)]
    pub output: BTreeMap<String, f64>,
    #[serde(skip)]
    pub sites_open: usize,
    /// Bodies with a mining station on an orbital deposit (Arc Furnace counts these).
    #[serde(skip)]
    pub station_bodies: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct PlanetRow {
    pub n: String,
    pub k: String,
    pub c: String,
    pub s: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub o: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pop: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made: Option<BTreeMap<String, f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dep: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub st: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hab: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ft: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct StarbaseInfo {
    pub o: String,
    pub lvl: String,
    /// The station's own power plus its owner's defence platforms there.
    pub def: f64,
    pub mods: Vec<[String; 2]>,
    pub blds: Vec<[String; 2]>,
    pub plat: usize,
    pub role: Role,
    /// Its defences are beyond your intel: out of sensor range, and no military intel on
    /// its owner.
    #[serde(skip_serializing_if = "is_false")]
    pub unseen: bool,
    #[serde(skip)]
    pub level_key: String,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// What a starbase is built for.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Role {
    /// fort, yard, anchor, trade, mine, scan, outpost or empty.
    pub k: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lean: Option<i64>,
    pub name: String,
    pub blocks: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<RoleCounts>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct RoleCounts {
    pub yard: usize,
    pub anchor: usize,
    pub guns: usize,
    pub trade: usize,
    pub plat: usize,
    pub fortb: usize,
    pub yardb: usize,
}

/// The game's own starbase types (`common/starbase_types`) score +100 per shipyard,
/// anchorage, trade hub, mining bay or detection array and +75 per gun battery or
/// hangar bay; support buildings weigh less, defence platforms add to the fort side.
fn module_role(m: &str) -> Option<&'static str> {
    Some(match m {
        "shipyard" | "orbital_ring_shipyard" => "yard",
        "anchorage" | "orbital_ring_anchorage" => "anchor",
        "trading_hub" | "solar_panel_network" => "trade",
        "astromining_bay" => "mine",
        "detection_array" => "scan",
        _ if ["battery", "hangar_bay", "launcher", "torpedo", "rampart"]
            .iter()
            .any(|w| m.contains(w)) =>
        {
            "fort"
        }
        _ => return None,
    })
}

fn building_role(b: &str) -> Option<&'static str> {
    Some(match b {
        "crew_quarters"
        | "fleet_academy"
        | "capital_yards"
        | "irassian_naval_yards"
        | "dragon_hatchery"
        | "cordyceptic_reanimation_facility" => "yard",
        "naval_logistics_office" | "mercenary_garrison" => "anchor",
        "defense_grid"
        | "command_center"
        | "target_uplink_computer"
        | "disruption_field"
        | "communications_jammer"
        | "warp_fluctuator"
        | "reloading_bay"
        | "archaeo_overcharger"
        | "zroni_storm_caster" => "fort",
        "offworld_trading_company" | "trader_proxy_office" | "transit_hub" => "trade",
        "listening_post" => "scan",
        _ => return None,
    })
}

fn role_name(k: &str) -> &'static str {
    match k {
        "fort" => "Bastion",
        "yard" => "Shipyard",
        "anchor" => "Anchorage",
        "trade" => "Trade Hub",
        "mine" => "Mining Hub",
        _ => "Detection Array",
    }
}

pub fn starbase_role(level: &str, modules: &[String], buildings: &[String], plat: usize) -> Role {
    if level == "starbase_level_outpost" {
        return Role {
            k: "outpost".into(),
            name: "Outpost".into(),
            ..Default::default()
        };
    }
    let mut sc: BTreeMap<&str, i64> = BTreeMap::new();
    let mut n = RoleCounts {
        plat,
        ..Default::default()
    };
    for m in modules {
        if let Some(r) = module_role(m) {
            *sc.entry(r).or_default() += if r == "fort" { 75 } else { 100 };
            match r {
                "yard" => n.yard += 1,
                "anchor" => n.anchor += 1,
                "fort" => n.guns += 1,
                "trade" => n.trade += 1,
                _ => {}
            }
        }
    }
    for b in buildings {
        if let Some(r) = building_role(b) {
            *sc.entry(r).or_default() += 35;
            match r {
                "fort" => n.fortb += 1,
                "yard" => n.yardb += 1,
                _ => {}
            }
        }
    }
    if plat > 0 {
        *sc.entry("fort").or_default() += 15 * plat as i64;
    }
    if sc.is_empty() {
        return Role {
            k: "empty".into(),
            name: "Empty starbase".into(),
            blocks: 1,
            ..Default::default()
        };
    }
    let mut ranked: Vec<(&str, i64)> = sc.into_iter().collect();
    // highest score first; ties go to the order the game lists its types in
    let order = ["fort", "yard", "anchor", "trade", "mine", "scan"];
    ranked.sort_by(|a, b| {
        b.1.cmp(&a.1).then(
            order
                .iter()
                .position(|x| *x == a.0)
                .cmp(&order.iter().position(|x| *x == b.0)),
        )
    });
    let (a, va) = ranked[0];
    let mix = ranked
        .get(1)
        .filter(|(_, vb)| *vb * 2 >= va)
        .map(|(b, _)| b.to_string());
    let tot: i64 = ranked.iter().map(|x| x.1).sum();
    let name = match &mix {
        Some(b) => format!("{}–{} hybrid", role_name(a), role_name(b).to_lowercase()),
        None => role_name(a).to_string(),
    };
    Role {
        k: a.into(),
        mix,
        lean: Some((100 * va + tot / 2) / tot.max(1)),
        name,
        blocks: 1,
        n: Some(n),
    }
}

fn station_kind(class: &str) -> Option<&'static str> {
    match class {
        "shipclass_mining_station" => Some("mining"),
        "shipclass_research_station" => Some("research"),
        "shipclass_observation_station" => Some("observation"),
        _ => None,
    }
}

/// Is this a country of space creatures (not an empire or its stand-in)? Marauder clans are
/// empires in the game (they have diplomacy of their own), so they don't count.
pub fn is_creature(cx: &Ctx, c: u64) -> bool {
    cx.g.countries
        .get(&c)
        .is_some_and(|x| !EMPIRE_TYPES.contains(&x.kind.as_str()))
}

/// Whether a creature attacks on sight: the player's relation says so when it is
/// recorded, otherwise its country type's default.
pub fn creature_hostile(cx: &Ctx, c: u64) -> bool {
    if let Some(h) = cx.g.player.relations.get(&c).and_then(|r| r.hostile) {
        return h;
    }
    let kind = cx.kind_of(c);
    cx.game
        .world
        .country_types
        .get(kind)
        .map(|t| t.hostile)
        .unwrap_or(true)
}

pub fn system_info(cx: &Ctx) -> BTreeMap<u64, SystemInfo> {
    let g = cx.g;
    let names = Names { game: cx.game };
    let w = &cx.game.world;
    let bonus: BTreeMap<String, f64> = cx
        .report
        .megastructures
        .as_ref()
        .map(|m| m.station_bonus.clone())
        .unwrap_or_default();
    let mut hab: BTreeMap<u64, i64> = BTreeMap::new();
    if let Some(c) = &cx.report.colonization {
        for t in &c.targets {
            hab.insert(t.planet_id, (t.habitability * 100.0).round() as i64);
        }
        for t in &c.best {
            hab.entry(t.planet_id)
                .or_insert((t.habitability * 100.0).round() as i64);
        }
    }
    let mut station_on: BTreeMap<u64, &'static str> = BTreeMap::new();
    for f in &g.fleets {
        if let (Some(k), Some(p)) = (
            f.ship_class.as_deref().and_then(station_kind),
            f.orbit_planet,
        ) {
            station_on.insert(p, k);
        }
    }
    let bodies: BTreeMap<u64, &Body> = cx
        .snap
        .territory
        .iter()
        .chain(cx.snap.galaxy_bodies.iter())
        .map(|b| (b.id.0, b))
        .collect();

    let mut out: BTreeMap<u64, SystemInfo> = BTreeMap::new();
    for s in &g.systems {
        let owner = cx.sys_owner.get(&s.id).copied();
        let mut x = SystemInfo {
            star: s
                .star_class
                .as_deref()
                .map(|k| cx.game.loc.display(k))
                .unwrap_or_default(),
            ..Default::default()
        };
        let mut made: BTreeMap<String, f64> = BTreeMap::new();
        x.low = cx.fog.is_some_and(|f| !f.sees_planets(s.id));
        for pid in &s.planets {
            if x.low {
                x.rest += 1;
                continue;
            }
            let Some(b) = bodies.get(pid) else {
                x.rest += 1;
                continue;
            };
            let col = g.colonies.get(pid);
            let st = station_on.get(pid).copied();
            let mut orb = Vec::new();
            let mut feats = 0;
            for d in &b.deposits {
                let Some(def) = w.deposits.get(d) else {
                    continue;
                };
                if def.for_colonizable {
                    feats += 1;
                } else if !def.produces.is_empty() {
                    orb.push(d.clone());
                    if col.is_none() {
                        for (r, a) in &def.produces {
                            let e = x.dep.entry(r.clone()).or_insert([0.0, 0.0]);
                            e[0] += a;
                            if st.is_some() {
                                e[1] += a;
                            }
                        }
                    }
                }
            }
            if st == Some("mining") && !orb.is_empty() {
                x.station_bodies += 1;
            }
            if let Some(c) = col {
                for (r, v) in &c.produces {
                    *made.entry(r.clone()).or_default() += v;
                }
            }
            let pops = col.and_then(|c| c.pops).filter(|p| *p > 0.0);
            let h = hab.get(pid).copied();
            let interesting = pops.is_some()
                || !orb.is_empty()
                || st.is_some()
                || (feats > 0 && col.is_none())
                || h.is_some();
            if !interesting {
                x.rest += 1;
                continue;
            }
            let class = b.class.clone().unwrap_or_default();
            x.pl.push(PlanetRow {
                n: b.name
                    .as_ref()
                    .map(|n| cx.game.loc.name(n))
                    .unwrap_or_default(),
                c: cx.game.loc.display(&class),
                k: class,
                s: b.size.unwrap_or(0),
                o: b.owner.map(|o| o.to_string()),
                pop: pops.map(f64::round),
                made: col.map(|c| {
                    c.produces
                        .iter()
                        .filter(|(_, v)| **v >= 1.0)
                        .map(|(k, v)| (k.clone(), (v * 10.0).round() / 10.0))
                        .collect()
                }),
                dep: (!orb.is_empty()).then_some(orb),
                st: st.map(String::from),
                hab: h,
                ft: (feats > 0 && col.is_none()).then_some(feats),
            });
        }
        // what it makes: colonies (before upkeep) and worked deposits, with your station bonus in your space
        let ours = owner == Some(cx.me);
        for (r, [_, held]) in &x.dep {
            *made.entry(r.clone()).or_default() += held
                * (1.0
                    + if ours {
                        bonus.get(r).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    });
        }
        x.w = made
            .iter()
            .filter(|(_, v)| **v > 0.0)
            .map(|(r, v)| cx.price(r) * v)
            .sum::<f64>()
            .round();
        x.out = made
            .iter()
            .filter(|(_, v)| **v >= 0.5)
            .map(|(k, v)| (k.clone(), (v * 10.0).round() / 10.0))
            .collect();
        x.output = made;
        x.dep = x
            .dep
            .iter()
            .map(|(k, [a, b])| {
                (
                    k.clone(),
                    [(a * 10.0).round() / 10.0, (b * 10.0).round() / 10.0],
                )
            })
            .collect();
        if s.flags.iter().any(|f| f == "empire_home_system")
            && owner.is_none_or(|o| cx.fog.is_none_or(|f| f.sees_capital(o)))
        {
            x.home = Some(1);
        }
        out.insert(s.id, x);
    }

    // starbases, with the owner's defence platforms in the system
    let mut plat: BTreeMap<(u64, u64), (usize, f64)> = BTreeMap::new();
    for f in &g.fleets {
        if f.ship_class.as_deref() == Some("shipclass_military_station") {
            if let (Some(s), Some(o)) = (f.system, f.owner) {
                let e = plat.entry((s, o)).or_default();
                e.0 += f.ships.len();
                e.1 += f.power;
            }
        }
    }
    for sb in &g.starbases {
        let (Some(s), Some(o)) = (sb.system, sb.owner) else {
            continue;
        };
        let Some(x) = out.get_mut(&s) else { continue };
        let level = sb.level.clone().unwrap_or_default();
        // an enclave's or the voidworms' station beside an empire's own doesn't stand for the system
        if x.sb.is_some() && guest_station(Some(&level)) {
            continue;
        }
        let (pn, pp) = plat.get(&(s, o)).copied().unwrap_or((0, 0.0));
        // beyond your sensors and military intel: its level shows, what is fitted in it doesn't
        let unseen = cx.fog.is_some_and(|f| !f.sees_station(o, s));
        let none: &[String] = &[];
        let (modules, buildings, pn) = if unseen {
            (none, none, 0)
        } else {
            (&sb.modules[..], &sb.buildings[..], pn)
        };
        x.sb = Some(StarbaseInfo {
            o: o.to_string(),
            lvl: names.starbase_level(&level).name,
            def: (sb.power + pp).round(),
            mods: modules
                .iter()
                .map(|m| [m.clone(), names.starbase_part(m).name])
                .collect(),
            blds: buildings
                .iter()
                .map(|m| [m.clone(), names.starbase_part(m).name])
                .collect(),
            plat: pn,
            role: if unseen {
                Role {
                    k: "unknown".into(),
                    name: "Starbase".into(),
                    ..Default::default()
                }
            } else {
                starbase_role(&level, modules, buildings, pn)
            },
            unseen,
            level_key: level,
        });
    }

    // fleets: warfleets and creatures
    for f in &g.fleets {
        let Some(s) = f.system else { continue };
        let Some(x) = out.get_mut(&s) else { continue };
        let class = f.ship_class.as_deref().unwrap_or("");
        let name = f
            .name
            .as_ref()
            .map(|n| cx.game.loc.name(n))
            .unwrap_or_default();
        match f.owner {
            Some(o) if is_creature(cx, o) => {
                if f.power > 0.0 || !f.ships.is_empty() {
                    x.mon
                        .push((o, name, f.power.round(), u8::from(creature_hostile(cx, o))));
                }
            }
            owner
                if (class == "shipclass_military" || class == "shipclass_military_special")
                    && f.power > 0.0 =>
            {
                x.fl.push((
                    owner.map(|o| o.to_string()),
                    f.power.round(),
                    f.ships.len(),
                    name,
                ));
            }
            _ => {}
        }
    }

    // megastructures, relays and dig sites
    for m in &g.megastructures {
        let Some(x) = m.system.and_then(|s| out.get_mut(&s)) else {
            continue;
        };
        if m.kind == "hyper_relay" {
            x.relay = Some(1);
        } else {
            x.mg.push(m.id);
        }
    }
    // a finished dig keeps its entry: it is done once every stage of its type is
    let over = |s: &stellaris_save::extract::galaxy::GSite| {
        s.done
            || (cx.game.science.sites.get(&s.kind))
                .is_some_and(|d| !d.stages.is_empty() && s.index >= d.stages.len())
    };
    for site in g.sites.iter().filter(|s| !over(s)) {
        if let Some(x) = g
            .planet_system
            .get(&site.planet)
            .and_then(|s| out.get_mut(s))
        {
            x.site.push(cx.game.loc.display(&site.kind));
            x.sites_open += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_starbase_leans_to_what_it_has_most_of() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let r = starbase_role(
            "starbase_level_starfortress",
            &s(&["shipyard", "shipyard", "gun_battery", "gun_battery"]),
            &s(&["crew_quarters"]),
            0,
        );
        assert_eq!(r.k, "yard");
        assert_eq!(r.name, "Shipyard–bastion hybrid");
        let r = starbase_role(
            "starbase_level_starport",
            &s(&["shipyard", "shipyard", "shipyard"]),
            &[],
            0,
        );
        assert_eq!(r.name, "Shipyard");
        let r = starbase_role("starbase_level_outpost", &[], &[], 0);
        assert_eq!(r.k, "outpost");
        let r = starbase_role(
            "starbase_level_starhold",
            &s(&["gun_battery", "hangar_bay"]),
            &[],
            4,
        );
        assert_eq!(r.k, "fort");
        assert_eq!(r.name, "Bastion");
    }
}
