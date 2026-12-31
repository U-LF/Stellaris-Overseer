//! Markdown rendering of a [`Report`], compact and LLM-friendly.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use stellaris_core::NOT_FOUND;

use crate::config::ExportConfig;
use crate::report::*;

/// Where a fleet is: its system, or the system it's heading to when it's
/// between systems.
fn fleet_place(f: &FleetRow) -> String {
    match (&f.location, &f.destination) {
        (Some(l), _) => l.clone(),
        (None, Some(d)) => format!("in transit to {d}"),
        (None, None) => NOT_FOUND.into(),
    }
}

/// The pre-sapient pop category: the game never records their happiness.
const PRE_SAPIENTS: &str = "pre_sapients";
use stellaris_save::model::ResourceMap;

struct Fmt {
    decimals: usize,
}

impl Fmt {
    fn n(&self, v: f64) -> String {
        let s = format!("{:.*}", self.decimals, v);
        let s = if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        };
        if s == "-0" {
            "0".into()
        } else {
            s
        }
    }
    fn opt(&self, v: Option<f64>) -> String {
        v.map(|x| self.n(x))
            .unwrap_or_else(|| NOT_FOUND.to_string())
    }
    fn signed(&self, v: Option<f64>) -> String {
        match v {
            Some(x) if x > 0.0 => format!("+{}", self.n(x)),
            Some(x) => self.n(x),
            None => NOT_FOUND.to_string(),
        }
    }
    fn pct(&self, v: Option<f64>) -> String {
        v.map(|x| format!("{}%", self.n(x * 100.0)))
            .unwrap_or_else(|| NOT_FOUND.to_string())
    }
}

fn names(v: &[Named]) -> String {
    if v.is_empty() {
        "none".into()
    } else {
        v.iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub fn render(r: &Report, cfg: &ExportConfig) -> String {
    let f = Fmt {
        decimals: cfg.format.decimals,
    };
    let mut o = String::new();

    if cfg.sections.header {
        let h = &r.header;
        let _ = writeln!(
            o,
            "# Stellaris empire status: {} ({})",
            h.empire_name, h.date
        );
        let _ = writeln!(o);
        let installed = h
            .installed_game_version
            .as_deref()
            .map(|v| format!(" (installed: {v})"))
            .unwrap_or_default();
        let _ = writeln!(o, "- Game version: {}{}", h.game_version, installed);
        let _ = writeln!(o, "- In-game date: {}", h.date);
        let _ = writeln!(
            o,
            "- Empire: {}{}",
            h.empire_name,
            h.founder_species
                .as_deref()
                .map(|s| format!(" (founder species: {s})"))
                .unwrap_or_default()
        );
        let gov = match (&h.government, &h.authority) {
            (Some(g), Some(a)) => format!("{} ({})", g.name, a.name),
            (Some(g), None) => g.name.clone(),
            (None, Some(a)) => a.name.clone(),
            (None, None) => NOT_FOUND.into(),
        };
        let _ = writeln!(o, "- Government: {gov}");
        let _ = writeln!(o, "- Ethics: {}", names(&h.ethics));
        let _ = writeln!(o, "- Civics: {}", names(&h.civics));
        let _ = writeln!(
            o,
            "- Origin: {}",
            h.origin
                .as_ref()
                .map(|x| x.name.clone())
                .unwrap_or_else(|| NOT_FOUND.into())
        );
        let _ = writeln!(o, "- Save: {}", h.save_file);
        let _ = writeln!(o);
        let _ = writeln!(o, "_Values are as recorded in the save, rounded to {} decimal(s), unless a line says it is worked out from the game files. \"{}\" means the save does not contain that value._", cfg.format.decimals, NOT_FOUND);
        let _ = writeln!(o);
    }
    if let Some(g) = &r.galaxy {
        crate::markdown_world::game_setup(&mut o, g);
    }

    if let Some(e) = &r.economy {
        render_economy(&mut o, e, cfg, &f, r.megastructures.is_some());
    }
    if let Some(m) = &r.megastructures {
        crate::markdown_world::megastructures(&mut o, m, cfg, &r.res_names);
    }

    if r.research.is_some() || r.traditions.is_some() {
        let _ = writeln!(o, "## Research & traditions");
        let _ = writeln!(o);
    }
    if let Some(rs) = &r.research {
        if !rs.found {
            let _ = writeln!(o, "Research: {NOT_FOUND}.");
            let _ = writeln!(o);
        } else {
            // "Name (T3, 9320 points, DANGEROUS)"
            let tech_label = |t: &TechRef| -> String {
                let mut bits: Vec<String> = Vec::new();
                if let Some(tier) = t.tier {
                    bits.push(format!("T{tier}"));
                }
                if let Some(c) = t.cost {
                    bits.push(format!("{} points", f.n(c.round())));
                }
                if t.dangerous {
                    bits.push("DANGEROUS".into());
                }
                if bits.is_empty() {
                    t.name.clone()
                } else {
                    format!("{} ({})", t.name, bits.join(", "))
                }
            };
            let _ = writeln!(
                o,
                "| Area | Research a month | Speed bonus | Researching | Done | Cost for you | Time left |"
            );
            let _ = writeln!(o, "|---|---:|---:|---|---:|---:|---|");
            for a in &rs.areas {
                let pm = f.opt(a.per_month);
                let sp = format!("{:+}%", (a.speed * 100.0).round());
                match &a.current {
                    Some(c) => {
                        let name = match c.tech.tier {
                            Some(tier) => format!(
                                "{} (T{tier}){}",
                                c.tech.name,
                                if c.tech.dangerous { ", DANGEROUS" } else { "" }
                            ),
                            None => c.tech.name.clone(),
                        };
                        let left = match c.months_left {
                            Some(m) if m < 1.0 => "under a month".to_string(),
                            Some(m) => crate::years_months(m.ceil() as i64),
                            None => NOT_FOUND.to_string(),
                        };
                        let _ = writeln!(
                            o,
                            "| {} | {} | {} | {} | {} | {} | {} |",
                            a.area.name,
                            pm,
                            sp,
                            cell(&name),
                            progress_cell(c, &f),
                            c.tech
                                .cost
                                .map(|x| f.n(x.round()))
                                .unwrap_or_else(|| NOT_FOUND.into()),
                            left
                        );
                    }
                    None => {
                        let why = if a.queue_found {
                            "queue empty"
                        } else {
                            "nothing being researched (no queue in save)"
                        };
                        let _ = writeln!(
                            o,
                            "| {} | {} | {} | {} | - | - | - |",
                            a.area.name, pm, sp, why
                        );
                    }
                }
            }
            let _ = writeln!(o);
            match (rs.cost_mult, rs.empire_size) {
                (Some(m), Some(size)) => {
                    let setting = rs.cost_setting.unwrap_or(1.0);
                    let size_pct = ((m / setting - 1.0) * 100.0).round();
                    let _ = writeln!(
                        o,
                        "_Cost for you = the game-file base cost × {}: {}empire size {} adds {}%.{} Time left is at this month's research income with your research speed bonus._",
                        format!("{:.2}", m).trim_end_matches('0').trim_end_matches('.'),
                        if (setting - 1.0).abs() > 1e-9 { format!("galaxy tech cost setting ×{}, ", f.n(setting)) } else { String::new() },
                        f.n(size),
                        size_pct,
                        difficulty_text(rs)
                    );
                }
                _ => {
                    let _ = writeln!(o, "_Cost is the game-file base cost: empire size is {NOT_FOUND}, so your real cost could not be worked out._");
                }
            }
            if !rs.speed_sources.is_empty() {
                let list: Vec<String> = rs
                    .speed_sources
                    .iter()
                    .map(|(n, scope, v)| {
                        let to = match scope.as_str() {
                            "all" => String::new(),
                            "physics" | "society" | "engineering" => format!(" ({scope})"),
                            c => format!(" ({} techs)", c.replace('_', " ")),
                        };
                        format!("{n} {:+}%{to}", (v * 100.0).round())
                    })
                    .collect();
                let _ = writeln!(o, "_Research speed: {}._", list.join(", "));
            }
            let _ = writeln!(o);
            // why each dangerous tech in play is dangerous, once each
            let mut seen = std::collections::BTreeSet::new();
            let dangers: Vec<String> = rs
                .areas
                .iter()
                .flat_map(|a| a.current.iter().map(|c| &c.tech).chain(a.queued_after.iter()).chain(a.options.iter()))
                .filter(|t| t.dangerous && seen.insert(t.key.clone()))
                .map(|t| format!("- {} is DANGEROUS: {}", t.name, t.danger.as_deref().unwrap_or("the game flags it as dangerous; the risk is not one this tool has checked.")))
                .collect();
            if !dangers.is_empty() {
                for d in dangers {
                    let _ = writeln!(o, "{d}");
                }
                let _ = writeln!(o);
            }
            if cfg.research.show_queue && rs.areas.iter().any(|a| !a.queued_after.is_empty()) {
                for a in rs.areas.iter().filter(|a| !a.queued_after.is_empty()) {
                    let _ = writeln!(
                        o,
                        "- Queued next ({}): {}",
                        a.area.name,
                        a.queued_after
                            .iter()
                            .map(&tech_label)
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                let _ = writeln!(o);
            }
            if cfg.research.show_options {
                let _ = writeln!(o, "Current research options:");
                let _ = writeln!(o);
                for a in &rs.areas {
                    let opts = if a.options.is_empty() {
                        "none recorded".to_string()
                    } else {
                        a.options
                            .iter()
                            .map(&tech_label)
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    let _ = writeln!(o, "- {}: {}", a.area.name, opts);
                }
                let _ = writeln!(o);
            }
            let _ = write!(o, "- Researched techs: {}", rs.researched_count);
            if !rs.repeatable_levels.is_empty() {
                let reps: Vec<String> = rs
                    .repeatable_levels
                    .iter()
                    .map(|(t, l)| format!("{} lvl {l}", t.name))
                    .collect();
                let _ = write!(o, " (repeatables: {})", reps.join(", "));
            }
            let _ = writeln!(o);
            if cfg.research.show_stored_points && !rs.stored_points.is_empty() {
                let parts: Vec<String> = rs
                    .stored_points
                    .iter()
                    .map(|(t, v)| format!("{} {}", t.name, f.n(*v)))
                    .collect();
                let _ = writeln!(
                    o,
                    "- Stored points from switched techs: {}",
                    parts.join(", ")
                );
            }
            if let Some(list) = &rs.researched {
                let _ = writeln!(o, "- Researched: {}", names(list));
            }
            let _ = writeln!(o);
        }
    }
    if let Some(t) = &r.traditions {
        let _ = writeln!(o, "### Traditions");
        let _ = writeln!(o);
        if t.trees.is_empty() && t.other_picks.is_empty() {
            let _ = writeln!(o, "- No tradition trees adopted.");
        }
        for tree in &t.trees {
            let total = tree
                .total_in_tree
                .map(|n| format!("/{n}"))
                .unwrap_or_default();
            let _ = writeln!(
                o,
                "- {} ({}{} picked): {}",
                tree.category.name,
                tree.picks.len(),
                total,
                names(&tree.picks)
            );
        }
        if !t.other_picks.is_empty() {
            let _ = writeln!(o, "- Other picks: {}", names(&t.other_picks));
        }
        let _ = writeln!(o, "- Ascension perks: {}", names(&t.ascension_perks));
        let _ = writeln!(o);
    }

    if let Some(planets) = &r.planets {
        let _ = writeln!(o, "## Planets ({})", planets.len());
        let _ = writeln!(o);
        let colony_table = r.economy.is_some() && cfg.economy.show_colony_production;
        if colony_table && cfg.planets.show_production {
            let _ = writeln!(
                o,
                "_Each colony's output, net a month, is in Economy › Colony production._"
            );
            let _ = writeln!(o);
        }
        for p in planets {
            render_planet(&mut o, p, cfg, &f, colony_table);
        }
    }

    if let Some(c) = &r.colonization {
        crate::markdown_world::colonization(&mut o, c, cfg, &r.res_names);
    }

    if let Some(p) = &r.people {
        crate::people::markdown(&mut o, p, cfg);
    }

    if let Some(fl) = &r.fleets {
        let _ = writeln!(o, "## Fleets");
        let _ = writeln!(o);
        let ships = |row: &FleetRow| -> String {
            if row.ships.is_empty() {
                "0".into()
            } else {
                let list = row
                    .ships
                    .iter()
                    .map(|(k, c)| format!("{c} {}", k.name))
                    .collect::<Vec<_>>()
                    .join(", ");
                if row.ships.len() > 1 {
                    format!("{list} ({} total)", row.ship_total)
                } else {
                    list
                }
            }
        };
        if cfg.fleets.show_military {
            let arks = if fl.arkship_power > 0.0 {
                format!(", {} of it your arkships", f.n(fl.arkship_power))
            } else {
                String::new()
            };
            let _ = writeln!(
                o,
                "### Military fleets ({}, total fleet power {}{arks})",
                fl.military.len(),
                f.n(fl.total_military_power)
            );
            let _ = writeln!(o);
            if fl.military.is_empty() {
                let _ = writeln!(o, "None.");
            } else {
                let order_h = if cfg.fleets.show_orders {
                    " Current order |"
                } else {
                    ""
                };
                let order_s = if cfg.fleets.show_orders { "---|" } else { "" };
                let _ = writeln!(
                    o,
                    "| Fleet | Location | Ships | Fleet power | Admiral |{order_h}"
                );
                let _ = writeln!(o, "|---|---|---|---:|---|{order_s}");
                for m in &fl.military {
                    let order = if cfg.fleets.show_orders {
                        format!(" {} |", m.order.as_deref().unwrap_or("none"))
                    } else {
                        String::new()
                    };
                    let _ = writeln!(
                        o,
                        "| {} | {} | {} | {} | {} |{}",
                        cell(&m.name),
                        cell(&fleet_place(m)),
                        ships(m),
                        f.opt(m.power),
                        m.admiral.as_deref().unwrap_or("none"),
                        order
                    );
                }
            }
            let _ = writeln!(o);
            if cfg.fleets.show_designs && fl.military.iter().any(|m| !m.designs.is_empty()) {
                let _ = writeln!(o, "### Ship designs in your fleets");
                let _ = writeln!(o);
                for m in fl.military.iter().filter(|m| !m.designs.is_empty()) {
                    let _ = writeln!(o, "- **{}**", m.name);
                    for d in &m.designs {
                        let fit: Vec<String> = d.fit.iter().map(|g| g.line()).collect();
                        let _ = writeln!(
                            o,
                            "  - {}× {} ({}): {}",
                            d.ships.len(),
                            d.name,
                            d.hull.name,
                            if fit.is_empty() {
                                "no modules recorded".into()
                            } else {
                                fit.join("; ")
                            }
                        );
                    }
                }
                let _ = writeln!(o);
            }
        }
        if cfg.fleets.show_civilian {
            let _ = writeln!(o, "### Civilian fleets ({})", fl.civilian.len());
            let _ = writeln!(o);
            if fl.civilian.is_empty() {
                let _ = writeln!(o, "None.");
            } else {
                let order_h = if cfg.fleets.show_orders {
                    " Current order |"
                } else {
                    ""
                };
                let order_s = if cfg.fleets.show_orders { "---|" } else { "" };
                let _ = writeln!(o, "| Fleet | Type | Location | Ships | Leader |{order_h}");
                let _ = writeln!(o, "|---|---|---|---|---|{order_s}");
                for c in &fl.civilian {
                    let order = if cfg.fleets.show_orders {
                        format!(" {} |", c.order.as_deref().unwrap_or("none"))
                    } else {
                        String::new()
                    };
                    let _ = writeln!(
                        o,
                        "| {} | {} | {} | {} | {} |{}",
                        cell(&c.name),
                        c.ship_class
                            .as_ref()
                            .map(|x| x.name.clone())
                            .unwrap_or_default(),
                        cell(&fleet_place(c)),
                        ships(c),
                        c.admiral.as_deref().unwrap_or("none"),
                        order
                    );
                }
            }
            let _ = writeln!(o);
        }
        // said once: Economy lists the mining, research and observation stations, the Starbases
        // section counts the starbases
        let in_economy = |key: &str| {
            cfg.economy.show_empire_stats
                && r.economy
                    .as_ref()
                    .is_some_and(|e| e.orbital_stations.iter().any(|(n, _)| n.key == key))
        };
        let parts: Vec<String> = fl
            .stations
            .iter()
            .filter(|(k, _)| {
                if k.key == "starbase" || k.key.contains("starbase") {
                    r.starbases.is_none()
                } else {
                    !in_economy(&k.key)
                }
            })
            .map(|(k, c)| format!("{} x{c}", k.name))
            .collect();
        if cfg.fleets.show_stations_summary && !parts.is_empty() {
            let _ = writeln!(o, "Stations (not fleets): {}", parts.join(", "));
            let _ = writeln!(o);
        }
    }

    if let Some(sb) = &r.starbases {
        let of = |kind| {
            sb.starbases
                .iter()
                .filter(|s| s.nomad == Some(kind))
                .count()
        };
        let (arks, ways) = (of("ark"), of("way"));
        // what a nomad's waystations hold, by starbase
        let stock = |s: &crate::report::StarbaseRow| {
            let e = r.economy.as_ref()?;
            let w = e.waystations.as_ref()?;
            let row = w.stations.iter().find(|x| x.id == s.id)?;
            Some(format!(
                "{}{}",
                stock_text(e, &f, &row.stock),
                if row.fill.is_some_and(|x| x >= 1.0) {
                    " (full)"
                } else {
                    ""
                }
            ))
        };
        let holds = ways > 0 && r.economy.as_ref().is_some_and(|e| e.waystations.is_some());
        if arks + ways > 0 {
            let _ = writeln!(
                o,
                "## Starbases ({arks} on arkships, {ways} waystations{})",
                match sb.starbases.len() - arks - ways + sb.outpost_systems.len() {
                    0 => String::new(),
                    n => format!(", {n} others"),
                }
            );
        } else {
            let _ = writeln!(
                o,
                "## Starbases ({} upgraded, {} outposts)",
                sb.starbases.iter().filter(|s| !s.is_outpost).count(),
                sb.outpost_count
            );
        }
        let _ = writeln!(o);
        if !sb.starbases.is_empty() {
            let _ = writeln!(
                o,
                "| System | Level | Modules | Buildings | Defense platforms |{}",
                if holds {
                    " Waiting to be collected |"
                } else {
                    ""
                }
            );
            let _ = writeln!(
                o,
                "|---|---|---|---|---:|{}",
                if holds { "---|" } else { "" }
            );
            for s in &sb.starbases {
                let _ = writeln!(
                    o,
                    "| {} | {} | {} | {} | {} |{}",
                    cell(s.system.as_deref().unwrap_or(NOT_FOUND)),
                    s.level
                        .as_ref()
                        .map(|l| l.name.clone())
                        .unwrap_or_else(|| NOT_FOUND.into()),
                    names(&s.modules),
                    names(&s.buildings),
                    s.defense_platforms,
                    if holds {
                        format!(" {} |", stock(s).unwrap_or_else(|| "-".into()))
                    } else {
                        String::new()
                    }
                );
            }
            let _ = writeln!(o);
        }
        if cfg.starbases.show_construction {
            for s in sb.starbases.iter().filter(|s| !s.construction.is_empty()) {
                for c in &s.construction {
                    let _ = writeln!(
                        o,
                        "- Building at {}: {} ({} {} / {}, {} base days left)",
                        s.system.as_deref().unwrap_or(NOT_FOUND),
                        c.item.name,
                        c.kind,
                        f.opt(c.progress),
                        f.opt(c.progress_needed),
                        f.opt(c.remaining)
                    );
                }
            }
            if sb.starbases.iter().any(|s| !s.construction.is_empty()) {
                let _ = writeln!(o);
            }
        }
        if !sb.outpost_systems.is_empty() {
            let _ = writeln!(
                o,
                "Outposts ({}): {}",
                sb.outpost_systems.len(),
                sb.outpost_systems.join(", ")
            );
            let _ = writeln!(o);
        }
    }

    if let Some(e) = &r.empires {
        crate::markdown_world::empires(&mut o, e, cfg);
    }

    if cfg.sections.notes && !r.notes.is_empty() {
        let _ = writeln!(o, "## Notes");
        let _ = writeln!(o);
        for n in &r.notes {
            let _ = writeln!(o, "- {n}");
        }
        let _ = writeln!(o);
    }
    o.trim_end().to_string() + "\n"
}

/// One colony. `colony_table`: Economy's colony table is in the brief and already gives its output.
fn render_planet(
    o: &mut String,
    p: &PlanetSection,
    cfg: &ExportConfig,
    f: &Fmt,
    colony_table: bool,
) {
    let class = p
        .class
        .as_ref()
        .map(|c| c.name.clone())
        .unwrap_or_else(|| NOT_FOUND.into());
    let size = p
        .size
        .map(|s| format!("size {s}"))
        .unwrap_or_else(|| format!("size {NOT_FOUND}"));
    let desig = p
        .designation
        .as_ref()
        .map(|d| d.name.clone())
        .unwrap_or_else(|| NOT_FOUND.into());
    let _ = writeln!(o, "### {} ({}, {}): {}", p.name, class, size, desig);
    let _ = writeln!(o);
    let _ = writeln!(
        o,
        "- System: {} | Pops: {} | Stability: {} | Crime: {}",
        p.system.as_deref().unwrap_or(NOT_FOUND),
        f.opt(p.pops),
        f.opt(p.stability),
        f.opt(p.crime)
    );
    let _ = writeln!(
        o,
        "- Amenities: {} produced, {} used, {} free",
        f.opt(p.amenities),
        f.opt(p.amenities_usage),
        f.opt(p.free_amenities)
    );
    let _ = writeln!(
        o,
        "- Housing: {} used of {} ({} free)",
        f.opt(p.housing_usage),
        f.opt(p.total_housing),
        f.opt(p.free_housing)
    );
    let _ = writeln!(o, "- Governor: {}", p.governor.as_deref().unwrap_or("none"));
    if cfg.planets.show_habitability {
        let hab: Vec<String> = p
            .species
            .iter()
            .map(|s| {
                let h = match (s.habitability_min, s.habitability_max) {
                    (Some(a), Some(b)) if (a - b).abs() > 1e-9 => format!(
                        "{}-{}",
                        f.pct(Some(a)).trim_end_matches('%'),
                        f.pct(Some(b))
                    ),
                    (Some(a), _) => f.pct(Some(a)),
                    _ => NOT_FOUND.into(),
                };
                format!("{} {} ({} pops)", s.species, h, f.n(s.pops))
            })
            .collect();
        let _ = writeln!(
            o,
            "- Habitability: {}",
            if hab.is_empty() {
                "no species recorded".into()
            } else {
                hab.join(", ")
            }
        );
    }
    if p.civilians > 0.0 || p.unemployed > 0.0 || p.purging > 0.0 {
        let _ = writeln!(
            o,
            "- Civilians: {} | Unemployed: {}{}",
            f.n(p.civilians),
            f.n(p.unemployed),
            if p.purging > 0.0 {
                format!(" | Being purged: {}", f.n(p.purging))
            } else {
                String::new()
            }
        );
    }
    if cfg.planets.show_districts {
        let _ = writeln!(o, "- Districts:");
        if p.districts.is_empty() {
            let _ = writeln!(o, "  - none");
        }
        for d in &p.districts {
            let zones: Vec<String> = d
                .zones
                .iter()
                .filter_map(|z| {
                    z.zone.as_ref().map(|zn| {
                        if cfg.planets.show_buildings && !z.buildings.is_empty() {
                            format!("{} [{}]", zn.name, names(&z.buildings))
                        } else {
                            zn.name.clone()
                        }
                    })
                })
                .collect();
            let lvl = d
                .level
                .map(|l| format!("level {l}"))
                .unwrap_or_else(|| format!("level {NOT_FOUND}"));
            let _ = writeln!(
                o,
                "  - {} {}: zones {}/{} slots; {}",
                d.district.name,
                lvl,
                d.zones_built,
                d.zone_slots,
                if zones.is_empty() {
                    "no zones".into()
                } else {
                    zones.join("; ")
                }
            );
        }
    }
    if cfg.planets.show_buildings {
        // the zones above already name the buildings in them: list only the rest
        let mut in_zones: BTreeMap<&str, usize> = BTreeMap::new();
        if cfg.planets.show_districts {
            for z in p
                .districts
                .iter()
                .flat_map(|d| &d.zones)
                .filter(|z| z.zone.is_some())
            {
                for b in &z.buildings {
                    *in_zones.entry(b.key.as_str()).or_default() += 1;
                }
            }
        }
        let shown = in_zones.values().sum::<usize>() > 0;
        let rest: Vec<Named> = p
            .buildings
            .iter()
            .filter(|b| match in_zones.get_mut(b.key.as_str()) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            })
            .cloned()
            .collect();
        if !shown {
            let _ = writeln!(
                o,
                "- Buildings ({}): {}",
                p.buildings.len(),
                names(&p.buildings)
            );
        } else if !rest.is_empty() {
            let _ = writeln!(o, "- Other buildings ({}): {}", rest.len(), names(&rest));
        }
    }
    if cfg.planets.show_construction {
        if p.construction.is_empty() {
            // nothing queued: nothing to say
        } else {
            let sim = p
                .construction_simultaneous
                .map(|s| format!(", {s} at a time"))
                .unwrap_or_default();
            let _ = writeln!(o, "- Construction queue{}:", sim);
            for c in &p.construction {
                let _ = writeln!(
                    o,
                    "  {}. {} ({}): {} / {} done, {} base days left",
                    c.position + 1,
                    c.item.name,
                    c.kind,
                    f.opt(c.progress),
                    f.opt(c.progress_needed),
                    f.opt(c.remaining)
                );
            }
        }
    }
    let _ = writeln!(o);
    if cfg.planets.show_pop_groups && !p.pop_groups.is_empty() {
        let _ = writeln!(o, "| Species | Stratum | Pops | Happiness |");
        let _ = writeln!(o, "|---|---|---:|---:|");
        for g in &p.pop_groups {
            let _ = writeln!(
                o,
                "| {} | {} | {} | {} |",
                cell(&g.species),
                g.stratum.name,
                f.n(g.size),
                match g.happiness {
                    // pre-sapients have no political power: the game never
                    // records their happiness, in any version
                    None if g.stratum.key == PRE_SAPIENTS => "-".into(),
                    h => f.pct(h),
                }
            );
        }
        let _ = writeln!(o);
    }
    if cfg.planets.show_jobs && !p.jobs.is_empty() {
        let _ = writeln!(o, "| Job | Filled | Available |");
        let _ = writeln!(o, "|---|---:|---:|");
        for j in &p.jobs {
            if j.unlimited {
                let _ = writeln!(
                    o,
                    "| {} | {} | unlimited |",
                    cell(&j.job.name),
                    f.n(j.assigned)
                );
            } else {
                let avail = match (j.available, j.limit) {
                    (Some(a), Some(l)) if l < a => format!("{} (limited to {})", f.n(a), f.n(l)),
                    (a, _) => f.opt(a),
                };
                let _ = writeln!(
                    o,
                    "| {} | {} | {} |",
                    cell(&j.job.name),
                    f.opt(j.filled),
                    avail
                );
            }
        }
        let _ = writeln!(o);
    }
    if cfg.planets.show_production && !colony_table {
        if let Some(rows) = &p.production {
            let _ = writeln!(o, "| Resource | Produces | Upkeep | Net |");
            let _ = writeln!(o, "|---|---:|---:|---:|");
            for r in rows {
                let _ = writeln!(
                    o,
                    "| {} | {} | {} | {} |",
                    cell(&r.name),
                    f.opt(r.produces),
                    f.opt(r.upkeep),
                    f.signed(r.net)
                );
            }
            let _ = writeln!(o);
        } else {
            let _ = writeln!(o, "- Planet production/upkeep: {NOT_FOUND}");
            let _ = writeln!(o);
        }
    }
}

/// " Grand Admiral adds 30% per tier (tier 5: +150%), and each level of a repeatable tech
/// makes the next one dearer." Empty when neither applies.
fn difficulty_text(rs: &ResearchSection) -> String {
    let mut out = String::new();
    if rs.cost_step > 0.0 {
        let _ = write!(
            out,
            " {} difficulty adds {}% per tier (tier 5: +{}%).",
            rs.difficulty.as_deref().unwrap_or("The"),
            (rs.cost_step * 100.0 * 10.0).round() / 10.0,
            (rs.cost_step * 500.0).round()
        );
    }
    if !rs.repeatable_levels.is_empty() {
        out.push_str(" Each level of a repeatable tech makes its next one cost more.");
    }
    if rs.nomadic {
        out.push_str(" Research your ships pick up at waystations comes on top of the monthly figure, so techs can finish sooner.");
    }
    out
}

fn progress_cell(c: &crate::report::CurrentResearch, f: &Fmt) -> String {
    let base = match c.progress {
        Some(p) => f.n(p),
        None => "none recorded".to_string(),
    };
    match c.stored_points {
        Some(sp) => format!("{base} ({} stored points for this tech)", f.n(sp)),
        None => base,
    }
}

fn render_economy(
    o: &mut String,
    e: &EconomySection,
    cfg: &ExportConfig,
    f: &Fmt,
    mega_section: bool,
) {
    let res_name = |k: &str| -> String {
        e.resources
            .iter()
            .find(|r| r.key == k)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| k.to_string())
    };
    let amounts = |m: &ResourceMap| -> String {
        let mut parts: Vec<String> = Vec::new();
        for k in ordered_keys(std::iter::once(m)) {
            let v = m[&k];
            if v != 0.0 {
                parts.push(format!("{} {}", f.n(v), res_name(&k)));
            }
        }
        if parts.is_empty() {
            "none".into()
        } else {
            parts.join(", ")
        }
    };

    let _ = writeln!(o, "## Economy");
    let _ = writeln!(o);
    let _ = writeln!(o, "### Resources");
    let _ = writeln!(o);
    // At game start last month is recorded as all zeros: no history yet, so skip the column.
    let last = e
        .resources
        .iter()
        .any(|r| r.net_last_month.is_some_and(|v| v != 0.0));
    let _ = writeln!(
        o,
        "| Resource | Stockpile | Income/month | Expense/month | Net/month |{}",
        if last { " Net last month |" } else { "" }
    );
    let _ = writeln!(
        o,
        "|---|---:|---:|---:|---:|{}",
        if last { "---:|" } else { "" }
    );
    for row in &e.resources {
        let lm = if last {
            format!(" {} |", f.signed(row.net_last_month))
        } else {
            String::new()
        };
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {} |{lm}",
            cell(&row.name),
            // research is spent as it comes in: the game keeps no stockpile of it
            match row.stockpile {
                None if row.key.ends_with("_research") => "-".to_string(),
                None if row.pooled => "in the reserves".to_string(),
                v => match (row.capacity, &row.level) {
                    (Some(c), Some(l)) => format!("{} of {} ({})", f.opt(v), f.n(c), l.name),
                    _ => f.opt(v),
                },
            },
            f.opt(row.income),
            f.opt(row.expense),
            f.signed(row.net)
        );
    }
    let _ = writeln!(o);
    if !e.budget_found {
        let _ = writeln!(o, "_Monthly budget: {NOT_FOUND}._");
        let _ = writeln!(o);
    }
    if cfg.economy.show_empire_stats {
        let _ = writeln!(
            o,
            "- Empire size: {} | Colonies: {} | Pops: {}",
            f.opt(e.empire_size),
            e.colonies,
            match (e.total_pops, e.pops_sum_of_planets) {
                (None, Some(sum)) => format!("{NOT_FOUND} (sum over colonies: {})", f.n(sum)),
                (t, _) => f.opt(t),
            }
        );
        let _ = writeln!(
            o,
            "- Naval capacity used/max: {} / {}{}",
            f.opt(e.naval_capacity_used),
            f.opt(e.naval_capacity_max.map(|m| m.round())),
            if e.naval.is_some() {
                " (max worked out from the game files)"
            } else {
                ""
            }
        );
        let _ = writeln!(
            o,
            "- {} capacity used/max: {} / {}",
            if e.waystations.is_some() {
                "Waystation"
            } else {
                "Starbase"
            },
            f.opt(e.starbase_capacity_used),
            f.opt(e.starbase_capacity_max)
        );
        if let Some(w) = &e.waystations {
            let _ = writeln!(
                o,
                "- Waystations: {}, {} of them full. Together they gather about this much a month, worked out from the game's rules: {}. Waiting to be collected: {}. Neither is in the monthly income: an arkship or logistic ship has to pick it up",
                w.count,
                w.full,
                stock_text(e, f, &w.gathers),
                stock_text(e, f, &w.total)
            );
        }
        if !e.orbital_stations.is_empty() {
            let parts: Vec<String> = e
                .orbital_stations
                .iter()
                .map(|(k, c)| format!("{} x{c}", k.name))
                .collect();
            let _ = writeln!(o, "- Orbital stations: {}", parts.join(", "));
        }
        let _ = writeln!(o);
    }

    for (title, lines) in [
        ("Income by source (per month)", &e.income_sources),
        ("Expenses by source (per month)", &e.expense_sources),
    ] {
        let Some(lines) = lines else { continue };
        let _ = writeln!(o, "### {title}");
        let _ = writeln!(o);
        if lines.is_empty() {
            let _ = writeln!(o, "{}", if e.budget_found { "None." } else { NOT_FOUND });
            let _ = writeln!(o);
            continue;
        }
        for k in ordered_keys(lines.iter().map(|l| &l.amounts)) {
            let mut by: Vec<(&str, f64)> = lines
                .iter()
                .filter_map(|l| {
                    // what rounds to nothing is left out, as the old table's empty cells did
                    l.amounts
                        .get(&k)
                        .filter(|v| f.n(**v).trim_start_matches('-') != "0")
                        .map(|v| (l.name.as_str(), *v))
                })
                .collect();
            if by.is_empty() {
                continue;
            }
            by.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
            let total: f64 = by.iter().map(|x| x.1).sum();
            let _ = writeln!(
                o,
                "- {} {}: {}",
                res_name(&k),
                f.n(total),
                by.iter()
                    .map(|(n, v)| format!("{n} {}", f.n(*v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        let _ = writeln!(o);
    }

    if let Some(m) = &e.megastructures {
        let busy = m.owned.iter().any(|x| !x.construction.is_empty()) || !m.building.is_empty();
        let upkeep = m
            .recorded_upkeep
            .as_ref()
            .is_some_and(|u| u.values().any(|v| *v != 0.0));
        if busy || upkeep || !m.owned.is_empty() {
            let _ = writeln!(o, "### Megastructure upkeep and construction");
            let _ = writeln!(o);
            match &m.recorded_upkeep {
                Some(u) => {
                    let _ = writeln!(
                        o,
                        "- Megastructure upkeep recorded this month: {}",
                        amounts(u)
                    );
                }
                None => {
                    let _ = writeln!(o, "- Megastructure upkeep: {NOT_FOUND}");
                }
            }
            for x in m.owned.iter().filter(|x| !x.construction.is_empty()) {
                for c in &x.construction {
                    let _ = writeln!(
                        o,
                        "- Upgrading {}: {} ({} / {} done, {} base days left)",
                        x.kind.name,
                        c.item.name,
                        f.opt(c.progress),
                        f.opt(c.progress_needed),
                        f.opt(c.remaining)
                    );
                }
            }
            for b in &m.building {
                let mut line = format!(
                    "- Being built: {} at {}{}",
                    b.kind.name,
                    b.location
                        .as_deref()
                        .or(b.system.as_deref())
                        .unwrap_or(NOT_FOUND),
                    b.fleet
                        .as_deref()
                        .map(|x| format!(" by {x}"))
                        .unwrap_or_default()
                );
                match (b.progress, b.build_time) {
                    (Some(p), Some(t)) => line.push_str(&format!(
                        ": {} / {} days{}",
                        f.n(p),
                        f.n(t.round()),
                        if b.base_build_time.is_some_and(|x| (x - t).abs() > 0.5) {
                            " (build time with your build speed bonus)"
                        } else {
                            ""
                        }
                    )),
                    (Some(p), None) => line.push_str(&format!(": {} days of progress", f.n(p))),
                    _ => line.push_str(": progress not found in save"),
                }
                if !b.started {
                    line.push_str(" (construction not started yet)");
                }
                if !b.cost.is_empty() {
                    line.push_str(&format!("; cost {}", amounts(&b.cost)));
                }
                let _ = writeln!(o, "{line}");
            }
            if mega_section && !m.owned.is_empty() {
                let _ = writeln!(o, "- What each megastructure makes and is worth: see Megastructures below. Dyson Swarm and Arc Furnace output is booked by the game under mining deposits, not under megastructures.");
            }
            let _ = writeln!(o);
        }
    }

    if let Some(rows) = &e.colony_production {
        let _ = writeln!(o, "### Colony production (net per month, as recorded)");
        let _ = writeln!(o);
        if rows.is_empty() {
            let _ = writeln!(o, "No colonies.");
        } else {
            let cols = ordered_keys(rows.iter().filter_map(|r| r.net.as_ref()));
            let cols: Vec<String> = cols
                .into_iter()
                .filter(|k| {
                    rows.iter().any(|r| {
                        r.net
                            .as_ref()
                            .and_then(|m| m.get(k))
                            .is_some_and(|v| *v != 0.0)
                    })
                })
                .collect();
            let _ = writeln!(
                o,
                "| Colony | Designation | Pops | {} |",
                cols.iter()
                    .map(|k| res_name(k))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
            let _ = writeln!(o, "|---|---|---:|{}", "---:|".repeat(cols.len()));
            for r in rows {
                let vals: Vec<String> = match &r.net {
                    Some(m) => cols
                        .iter()
                        .map(|k| {
                            m.get(k)
                                .copied()
                                .filter(|v| *v != 0.0)
                                .map(|v| f.signed(Some(v)))
                                .unwrap_or_default()
                        })
                        .collect(),
                    None => cols.iter().map(|_| NOT_FOUND.to_string()).collect(),
                };
                let _ = writeln!(
                    o,
                    "| {} | {} | {} | {} |",
                    cell(&r.name),
                    r.designation
                        .as_ref()
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| NOT_FOUND.into()),
                    f.opt(r.pops),
                    vals.join(" | ")
                );
            }
        }
        let _ = writeln!(o);
    }

    if e.policies.is_some() || e.edicts.is_some() {
        let _ = writeln!(o, "### Policies & edicts");
        let _ = writeln!(o);
        if let Some(p) = &e.policies {
            if p.is_empty() {
                let _ = writeln!(o, "- Policies: none recorded");
            } else {
                let parts: Vec<String> = p
                    .iter()
                    .map(|x| format!("{}: {}", x.policy.name, x.selected.name))
                    .collect();
                let _ = writeln!(o, "- Policies: {}", parts.join("; "));
            }
        }
        if let Some(ed) = &e.edicts {
            if ed.is_empty() {
                let _ = writeln!(o, "- Edicts: none active");
            } else {
                let parts: Vec<String> = ed
                    .iter()
                    .map(|x| {
                        let mut s = x.edict.name.clone();
                        let mut info = Vec::new();
                        if x.perpetual {
                            info.push("perpetual".to_string());
                        }
                        if let Some(sd) = &x.start_date {
                            info.push(format!("since {sd}"));
                        }
                        if let Some(end) = &x.end_date {
                            info.push(format!("until {end}"));
                        }
                        if !info.is_empty() {
                            s.push_str(&format!(" ({})", info.join(", ")));
                        }
                        s
                    })
                    .collect();
                let _ = writeln!(o, "- Edicts: {}", parts.join(", "));
            }
        }
        let _ = writeln!(o);
    }
}

/// Resource keys in the usual display order, then any others alphabetically.
/// "1000 Minerals, 505.5 Alloys", the most first.
fn stock_text(e: &EconomySection, f: &Fmt, m: &ResourceMap) -> String {
    let mut v: Vec<(&String, &f64)> = m.iter().filter(|(_, x)| **x >= 0.05).collect();
    v.sort_by(|a, b| b.1.total_cmp(a.1));
    if v.is_empty() {
        return "nothing".into();
    }
    let name = |k: &str| match e.resources.iter().find(|r| r.key == k) {
        Some(r) => r.name.clone(),
        None => k.replace('_', " "),
    };
    v.iter()
        .map(|(k, x)| format!("{} {}", f.n(**x), name(k)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ordered_keys<'a>(maps: impl Iterator<Item = &'a ResourceMap>) -> Vec<String> {
    let mut all: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for m in maps {
        all.extend(m.keys().cloned());
    }
    let mut out: Vec<String> = RESOURCE_ORDER
        .iter()
        .filter(|k| all.contains(**k))
        .map(|s| s.to_string())
        .collect();
    out.extend(
        all.into_iter()
            .filter(|k| !RESOURCE_ORDER.contains(&k.as_str())),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_format() {
        let f = Fmt { decimals: 1 };
        assert_eq!(f.n(19202.87476), "19202.9");
        assert_eq!(f.n(20.0), "20");
        assert_eq!(f.n(-0.04), "0");
        assert_eq!(f.signed(Some(11.32)), "+11.3");
        assert_eq!(f.signed(Some(-38.109)), "-38.1");
        assert_eq!(f.opt(None), NOT_FOUND);
        assert_eq!(f.pct(Some(0.85488)), "85.5%");
    }

    #[test]
    fn fleet_place_names_the_system_or_the_destination() {
        let row = |location: Option<&str>, destination: Option<&str>| FleetRow {
            id: 1,
            name: "Scout".into(),
            kind: "Civilian".into(),
            ship_class: None,
            location: location.map(String::from),
            destination: destination.map(String::from),
            ships: Vec::new(),
            ship_total: 1,
            designs: Vec::new(),
            power: None,
            admiral: None,
            order: None,
            order_raw: None,
        };
        assert_eq!(fleet_place(&row(Some("Sol"), None)), "Sol");
        assert_eq!(fleet_place(&row(None, Some("Vega"))), "in transit to Vega");
        assert_eq!(fleet_place(&row(None, None)), NOT_FOUND);
    }
}
