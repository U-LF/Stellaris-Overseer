//! Status export: Markdown (for pasting into an LLM chat) and JSON.

pub mod config;
pub mod empires;
pub mod gather;
pub mod intel;
pub mod monthly;
pub mod sizes;
pub use stellaris_techtree::mods;
pub mod markdown;
mod markdown_world;
pub mod people;
pub mod politics;
pub mod report;
pub mod warchest;
pub mod world;

pub use config::ExportConfig;
pub use report::{build, Report};

use stellaris_gamedata::GameData;
use stellaris_save::Snapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Json,
}

impl std::str::FromStr for Format {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Ok(Format::Markdown),
            "json" => Ok(Format::Json),
            other => Err(format!("unknown format `{other}` (use md or json)")),
        }
    }
}

/// A whole number of months as the game would say it: "15 months" under two
/// years, then "3 years 10 months" (never decimal years).
pub(crate) fn years_months(total_months: i64) -> String {
    let plural = |n: i64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    if total_months < 24 {
        return plural(total_months.max(1), "month");
    }
    let (y, m) = (total_months / 12, total_months % 12);
    if m == 0 {
        plural(y, "year")
    } else {
        format!("{} {}", plural(y, "year"), plural(m, "month"))
    }
}

/// Renders the export in the requested format.
pub fn render(snap: &Snapshot, game: &GameData, cfg: &ExportConfig, format: Format) -> String {
    render_report(build(snap, game, cfg), cfg, format, &Brief::default())
}

/// What a brief asks for beyond `export.toml`'s options: which other empires it tells
/// about, and which of your colonies it lists.
#[derive(Debug, Clone, Default)]
pub struct Brief {
    pub others: intel::Others,
    /// Colony ids to list (`None`: every colony).
    pub colonies: Option<Vec<u64>>,
}

/// Writes the brief `cfg` and `b` ask for.
pub fn brief(
    snap: &Snapshot,
    game: &GameData,
    cfg: &ExportConfig,
    format: Format,
    b: &Brief,
) -> String {
    let mut full = cfg.clone();
    // the names to keep back are read from the list of empires, whether the brief shows it or not
    full.sections.empires |= b.others != intel::Others::All;
    render_report(build(snap, game, &full), cfg, format, b)
}

/// Renders a report built with `cfg` (see [`build`]) as a brief.
pub fn render_report(mut report: Report, cfg: &ExportConfig, format: Format, b: &Brief) -> String {
    if let (Some(ids), Some(pl)) = (&b.colonies, report.planets.as_mut()) {
        pl.retain(|p| ids.contains(&p.colony_id));
    }
    let mut cfg = cfg.clone();
    if b.others != intel::Others::All {
        // the game shows no empire you haven't met
        cfg.empires.include_unmet = false;
    }
    let (hidden, with) = intel::limit(&mut report, b.others);
    if !cfg.sections.empires {
        report.empires = None;
    }
    let text = match format {
        Format::Markdown => markdown::render(&report, &cfg),
        Format::Json => {
            trim_for_brief(&mut report, &cfg);
            // compact: the brief is pasted into chats, and indentation doubles its size
            serde_json::to_string(&report).expect("report serialises") + "\n"
        }
    };
    if hidden.is_empty() {
        text
    } else {
        intel::scrub(&text, &hidden, with)
    }
}

/// Applies the brief's options to the JSON the way the Markdown applies them, so
/// a JSON brief is as long as the reader needs. (The web views build the report
/// with every option on and never pass through here.)
fn trim_for_brief(r: &mut Report, cfg: &ExportConfig) {
    if let Some(e) = &mut r.empires {
        let eo = &cfg.empires;
        for g in &mut e.groups {
            if !eo.include_unmet {
                g.empires.retain(|c| c.met);
            }
        }
        for c in std::iter::once(&mut e.you)
            .chain(e.groups.iter_mut().flat_map(|g| g.empires.iter_mut()))
        {
            if !eo.show_designs {
                c.designs.clear();
            }
            if !eo.show_species {
                c.species.clear();
            }
            // the main four, as in the Markdown; per-world-type habitability follows from the
            // traits, so the views draw it and the brief skips it
            c.species.truncate(4);
            for s in &mut c.species {
                s.hab.clear();
            }
            if !eo.show_war_check {
                c.war = None;
            }
            if !eo.show_economy && !c.you {
                c.stock.clear();
                c.net.clear();
                c.classes.clear();
                c.top_colonies.clear();
            }
        }
        // only federations and wars with someone you know, as the game shows them
        let known: std::collections::BTreeSet<u64> = std::iter::once(e.you.id)
            .chain(e.groups.iter().flat_map(|g| g.empires.iter()).map(|c| c.id))
            .collect();
        e.federations.retain(|f| {
            eo.show_federations
                && f.members
                    .iter()
                    .chain(f.associates.iter())
                    .any(|m| known.contains(&m.id))
        });
        e.wars.retain(|w| {
            eo.show_wars
                && (w.involves_you
                    || w.attackers
                        .iter()
                        .chain(w.defenders.iter())
                        .any(|s| known.contains(&s.id)))
        });
    }
    if let Some(m) = &mut r.megastructures {
        let mo = &cfg.megastructures;
        m.catalog.retain(|c| {
            if c.rank.is_some() {
                mo.show_build_next
            } else {
                mo.show_locked
            }
        });
        for c in &mut m.catalog {
            if !mo.show_places {
                c.places = None;
            }
            if let Some(p) = &mut c.places {
                for z in [&mut p.yours, &mut p.neighbours, &mut p.galaxy] {
                    z.sites.truncate(3);
                    for s in &mut z.sites {
                        s.ladder.clear();
                    }
                }
            }
            if !mo.show_stages {
                c.ladder.clear();
            }
        }
        if !mo.show_stages {
            for o in &mut m.owned {
                o.ladder.clear();
            }
        }
    }
    // the rest of the brief's switches, as the Markdown honours them (each only takes
    // something out when it is off, so the defaults change nothing)
    if let Some(p) = &mut r.people {
        let po = &cfg.people;
        if !po.show_species {
            p.species.clear();
        }
        if !po.show_rights {
            // living standard and citizenship stay, as in the Markdown
            for s in &mut p.species {
                s.rights
                    .retain(|r| r.kind == "living_standard" || r.kind == "citizenship");
            }
        }
        if !po.show_ethics {
            p.ethics.clear();
            p.attraction_choices.clear();
            p.pulled_away.clear();
            p.conquered = None;
        }
        p.pulled_away.truncate(8);
        if !po.show_factions {
            p.factions.clear();
            p.forming.clear();
        }
        if let Some(pol) = &mut p.politics {
            if !po.show_demands || !po.show_factions {
                pol.checks.clear();
            }
            if !po.show_fixes {
                pol.fixes.clear();
                pol.top = None;
                pol.unity_after = None;
            }
            if !po.show_levers {
                pol.levers.clear();
            }
        }
        if p.politics.as_ref().is_some_and(|pol| {
            pol.checks.is_empty() && pol.fixes.is_empty() && pol.levers.is_empty()
        }) {
            p.politics = None;
        }
    }
    if let Some(e) = &mut r.economy {
        if !cfg.economy.show_budget_breakdown {
            e.income_sources = None;
            e.expense_sources = None;
        }
    }
    if let Some(rs) = &mut r.research {
        for a in &mut rs.areas {
            if !cfg.research.show_options {
                a.options.clear();
            }
            if !cfg.research.show_queue {
                a.queued_after.clear();
            }
        }
        if !cfg.research.show_stored_points {
            rs.stored_points.clear();
        }
    }
    if let Some(pl) = &mut r.planets {
        let po = &cfg.planets;
        for p in pl {
            if !po.show_habitability {
                p.species.clear();
            }
            if !po.show_districts {
                p.districts.clear();
            }
            if !po.show_buildings {
                p.buildings.clear();
            }
            if !po.show_construction {
                p.construction.clear();
            }
            if !po.show_pop_groups {
                p.pop_groups.clear();
            }
            if !po.show_jobs {
                p.jobs.clear();
            }
            if !po.show_production {
                p.production = None;
            }
        }
    }
    if let Some(fl) = &mut r.fleets {
        let fo = &cfg.fleets;
        if !fo.show_military {
            fl.military.clear();
        }
        if !fo.show_civilian {
            fl.civilian.clear();
        }
        if !fo.show_orders {
            for f in fl.military.iter_mut().chain(fl.civilian.iter_mut()) {
                f.order = None;
                f.order_raw = None;
            }
        }
        if !fo.show_designs {
            for f in &mut fl.military {
                f.designs.clear();
            }
        }
        if !fo.show_stations_summary {
            fl.stations.clear();
        }
    }
    if let Some(sb) = &mut r.starbases {
        if !cfg.starbases.show_construction {
            for s in &mut sb.starbases {
                s.construction.clear();
            }
        }
    }
    if let Some(c) = &mut r.colonization {
        let max = cfg.colonization.max_rows.max(1);
        c.targets.truncate(max);
        c.terraform.truncate(max);
        c.best.truncate(max);
        if !cfg.colonization.show_settle {
            c.targets.clear();
        }
        if !cfg.colonization.show_terraform {
            c.terraform.clear();
        }
        if !cfg.colonization.show_best {
            c.best.clear();
        }
    }
}

#[cfg(test)]
mod duration_tests {
    use super::years_months;

    #[test]
    fn durations_read_as_years_and_months() {
        assert_eq!(years_months(1), "1 month");
        assert_eq!(years_months(15), "15 months");
        assert_eq!(years_months(24), "2 years");
        assert_eq!(years_months(46), "3 years 10 months");
        assert_eq!(years_months(25), "2 years 1 month");
        assert_eq!(years_months(163), "13 years 7 months");
    }
}
