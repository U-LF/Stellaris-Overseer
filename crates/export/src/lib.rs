//! Status export: Markdown (for pasting into an LLM chat) and JSON.

pub mod config;
pub mod empires;
pub use stellaris_techtree::mods;
pub mod markdown;
mod markdown_world;
pub mod report;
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
    let mut report = build(snap, game, cfg);
    match format {
        Format::Markdown => markdown::render(&report, cfg),
        Format::Json => {
            trim_for_brief(&mut report, cfg);
            // compact: the brief is pasted into chats, and indentation doubles its size
            serde_json::to_string(&report).expect("report serialises") + "\n"
        }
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
    if let Some(c) = &mut r.colonization {
        let max = cfg.colonization.max_rows.max(1);
        c.targets.truncate(max);
        c.terraform.truncate(max);
        c.best.truncate(max);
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
