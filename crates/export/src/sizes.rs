//! How much each part of a brief adds, for the copy window: every size is the length of
//! the brief written with that part minus the length written without it, so the window
//! never has to guess. The reference is the usual brief (export.toml): a part that is on
//! there is measured by taking it out, one that is off by putting it in.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use stellaris_gamedata::GameData;
use stellaris_save::Snapshot;

use crate::{build, render_report, Brief, ExportConfig, Format};

/// A colony's share of the Planets section.
#[derive(Debug, Clone, Serialize)]
pub struct ColonySize {
    pub id: u64,
    pub name: String,
    /// The colony with the usual parts.
    pub size: usize,
    /// What each `planets.*` switch adds to or takes from this colony.
    pub parts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sizes {
    /// The header and notes, in every brief.
    pub base: usize,
    /// The options the sizes start from (export.toml), as the window's starting choices.
    pub defaults: Value,
    /// Each section alone with its usual parts, keyed by its switch (`economy`,
    /// `game_setup`, `research` with traditions, ...).
    pub sections: BTreeMap<String, usize>,
    /// What each switch adds to or takes from its section's usual parts
    /// (`planets.show_jobs`, `sections.traditions`, ...).
    pub parts: BTreeMap<String, usize>,
    pub colonies: Vec<ColonySize>,
}

/// The options' groups, and the section switches each one needs on.
const GROUPS: [(&str, &[&str]); 10] = [
    ("game_setup", &["game_setup"]),
    ("economy", &["economy"]),
    ("research", &["research", "traditions"]),
    ("planets", &["planets"]),
    ("colonization", &["colonization"]),
    ("people", &["people"]),
    ("megastructures", &["megastructures"]),
    ("fleets", &["fleets"]),
    ("starbases", &["starbases"]),
    ("empires", &["empires"]),
];

/// Sizes of every part of a brief written from `base`'s other settings, in `format`,
/// telling about other empires as `b.others` says.
pub fn sizes(
    snap: &Snapshot,
    game: &GameData,
    base: &ExportConfig,
    format: Format,
    b: &Brief,
) -> Sizes {
    let all = serde_json::to_value(base).expect("options serialise");
    let only = |secs: &[&str]| {
        let mut v = all.clone();
        for (k, x) in v["sections"].as_object_mut().into_iter().flatten() {
            *x = Value::Bool(k == "header" || k == "notes" || secs.contains(&k.as_str()));
        }
        v
    };
    let cfg =
        |v: &Value| -> ExportConfig { serde_json::from_value(v.clone()).expect("options parse") };
    let write = |c: &ExportConfig, cols: Option<Vec<u64>>| {
        let brief = Brief {
            others: b.others,
            colonies: cols,
        };
        render_report(build(snap, game, c), c, format, &brief).len()
    };
    let flip = |v: &Value, path: (&str, &str)| {
        let mut o = v.clone();
        let now = o[path.0][path.1].as_bool().unwrap_or(false);
        o[path.0][path.1] = Value::Bool(!now);
        o
    };
    // what a switch changes: with it minus without it, whichever way it is now
    let diff = |v: &Value, path: (&str, &str), now: usize, other: usize| {
        if v[path.0][path.1].as_bool().unwrap_or(false) {
            now.saturating_sub(other)
        } else {
            other.saturating_sub(now)
        }
    };

    let none = cfg(&only(&[]));
    let base_len = write(&none, None);
    let mut sections = BTreeMap::new();
    let mut parts = BTreeMap::new();
    for (g, secs) in GROUPS {
        let on = only(secs);
        let len_on = write(&cfg(&on), None);
        sections.insert(g.to_string(), len_on.saturating_sub(base_len));
        let keys: Vec<String> = on
            .get(g)
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter(|(_, x)| x.is_boolean())
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default();
        for k in keys {
            let other = write(&cfg(&flip(&on, (g, &k))), None);
            parts.insert(format!("{g}.{k}"), diff(&on, (g, &k), len_on, other));
        }
        for s in &secs[1..] {
            let other = write(&cfg(&flip(&on, ("sections", s))), None);
            parts.insert(
                format!("sections.{s}"),
                diff(&on, ("sections", s), len_on, other),
            );
        }
    }

    // each colony, with every part on and without each one
    let on = only(&["planets"]);
    let keys: Vec<String> = on["planets"]
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(_, x)| x.is_boolean())
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();
    let pcfg = cfg(&on);
    let report = build(snap, game, &pcfg);
    let empty = {
        let brief = Brief {
            others: b.others,
            colonies: Some(Vec::new()),
        };
        render_report(report.clone(), &pcfg, format, &brief).len()
    };
    let one = |r: &crate::Report, c: &ExportConfig, id: u64| {
        let brief = Brief {
            others: b.others,
            colonies: Some(vec![id]),
        };
        render_report(r.clone(), c, format, &brief).len()
    };
    let offs: Vec<(String, ExportConfig, crate::Report)> = keys
        .iter()
        .map(|k| {
            let c = cfg(&flip(&on, ("planets", k)));
            let r = build(snap, game, &c);
            (k.clone(), c, r)
        })
        .collect();
    let colonies = report
        .planets
        .iter()
        .flatten()
        .map(|p| {
            let with = one(&report, &pcfg, p.colony_id);
            ColonySize {
                id: p.colony_id,
                name: p.name.clone(),
                size: with.saturating_sub(empty),
                parts: offs
                    .iter()
                    .map(|(k, c, r)| {
                        let other = one(r, c, p.colony_id);
                        (
                            format!("planets.{k}"),
                            diff(&on, ("planets", k), with, other),
                        )
                    })
                    .collect(),
            }
        })
        .collect();
    Sizes {
        base: base_len,
        defaults: all,
        sections,
        parts,
        colonies,
    }
}
