//! The game's own event log: every country's `timeline_events`, and the few
//! facts about each country that only a history needs. Field paths are
//! documented in docs/save-format.md ("Event log").

use std::collections::{BTreeMap, BTreeSet};

use stellaris_core::clausewitz::{parse_value, scan, Block, Node};
use stellaris_core::ids::NONE_ID;
use stellaris_core::name::NameTemplate;
use stellaris_core::{OverseerError, Result};

use super::empires::listed_type;
use super::planets::block_of;
use crate::gamestate::{Database, Gamestate};

/// The entry the game adds to every country's log each new year. It says nothing.
const YEAR_MARK: &str = "timeline_event_year";

/// One `timeline_events` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub date: String,
    /// `definition` without its `timeline_` prefix, e.g. `first_rebellion`.
    pub what: String,
    /// `types` and `data` side by side: what the entry is about.
    pub about: Vec<(String, u64)>,
}

/// One country's log, oldest entry first, as the save lists it.
#[derive(Debug, Clone, Default)]
pub struct CountryLog {
    pub entries: Vec<LogEntry>,
    /// `ruler` and that leader's name.
    pub ruler: Option<(u64, Option<NameTemplate>)>,
    /// `last_changed_country_type`: when a country last changed its `type` (a
    /// fallen empire waking up has no log entry of its own).
    pub type_changed: Option<String>,
    pub victory_score: Option<f64>,
}

/// What a log entry's planet, system or megastructure is, from this save.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    pub name: Option<NameTemplate>,
    /// A megastructure's `type`.
    pub kind: Option<String>,
    pub system: Option<u64>,
}

/// One field of a database entry, without parsing the rest of it (a country
/// block is large and its log is a small part of it).
fn field(db: &Database, id: &str, name: &str) -> Result<Option<Node>> {
    let Some(raw) = db.raw(id).filter(|r| r.first() == Some(&b'{')) else {
        return Ok(None);
    };
    let bad = |m: String| OverseerError::format(format!("{}.{id}.{name}", db.path), m);
    let entries =
        scan::scan_entries(raw, 1..raw.len().saturating_sub(1)).map_err(|e| bad(e.to_string()))?;
    let Some(e) = entries.iter().find(|e| scan::key_str(raw, e) == name) else {
        return Ok(None);
    };
    parse_value(&raw[e.value.clone()])
        .map(Some)
        .map_err(|e| bad(e.to_string()))
}

fn entry(b: &Block) -> Option<LogEntry> {
    let what = b.string("definition")?;
    if what == YEAR_MARK {
        return None;
    }
    let kinds = b.block("types").map(|t| t.items_str()).unwrap_or_default();
    let ids = b.block("data").map(|d| d.items_u64()).unwrap_or_default();
    Some(LogEntry {
        date: b.string("date")?,
        what: what
            .strip_prefix("timeline_")
            .map(String::from)
            .unwrap_or(what),
        about: kinds.into_iter().map(String::from).zip(ids).collect(),
    })
}

/// Every country that has log entries, or is of a kind the app lists.
pub fn logs(gs: &Gamestate) -> Result<BTreeMap<u64, CountryLog>> {
    let countries = gs.database(&["country"])?;
    let leaders = gs.optional_database(&["leaders"])?;
    let mut out = BTreeMap::new();
    for key in countries.keys() {
        let Ok(id) = key.parse::<u64>() else { continue };
        let entries: Vec<LogEntry> = field(&countries, key, "timeline_events")?
            .as_ref()
            .and_then(Node::as_block)
            .map(|b| b.item_blocks().filter_map(entry).collect())
            .unwrap_or_default();
        let kind = field(&countries, key, "type")?;
        let listed = kind
            .as_ref()
            .and_then(Node::as_str)
            .is_some_and(listed_type);
        if entries.is_empty() && !listed {
            continue;
        }
        let scalar = |name: &str| field(&countries, key, name);
        let ruler = scalar("ruler")?
            .and_then(|n| n.as_u64())
            .filter(|r| *r != NONE_ID)
            .map(|r| {
                let name = leaders
                    .as_ref()
                    .and_then(|db| block_of(db.get(r).ok().flatten()))
                    .and_then(|b| b.get("name").and_then(NameTemplate::from_node));
                (r, name)
            });
        out.insert(
            id,
            CountryLog {
                entries,
                ruler,
                type_changed: scalar("last_changed_country_type")?
                    .and_then(|n| n.as_str().map(String::from))
                    .filter(|d| !d.is_empty()),
                victory_score: scalar("victory_score")?.and_then(|n| n.as_f64()),
            },
        );
    }
    Ok(out)
}

/// Names and systems for everything `about` mentions, by (type, id). What the
/// save no longer has is left out.
pub fn places(
    gs: &Gamestate,
    about: &BTreeSet<(String, u64)>,
) -> Result<BTreeMap<(String, u64), Place>> {
    let mut out = BTreeMap::new();
    for (kind, path) in [
        ("planet", &["planets", "planet"][..]),
        ("megastructure", &["megastructures"][..]),
        ("galactic_object", &["galactic_object"][..]),
        ("species", &["species_db"][..]),
    ] {
        let mut ids = about.iter().filter(|(k, _)| k == kind).peekable();
        if ids.peek().is_none() {
            continue;
        }
        let Some(db) = gs.optional_database(path)? else {
            continue;
        };
        for (_, id) in ids {
            let Some(b) = block_of(db.get(id)?) else {
                continue;
            };
            out.insert(
                (kind.to_string(), *id),
                Place {
                    name: b.get("name").and_then(NameTemplate::from_node),
                    kind: (kind == "megastructure")
                        .then(|| b.string("type"))
                        .flatten(),
                    system: match kind {
                        "galactic_object" => Some(*id),
                        "species" => None,
                        _ => b
                            .path(&["coordinate", "origin"])
                            .and_then(Node::as_u64)
                            .filter(|s| *s != NONE_ID),
                    },
                },
            );
        }
    }
    Ok(out)
}

/// `planets.planet.<id>.colonize_date` for the given planets.
pub fn founded(gs: &Gamestate, planets: &[u64]) -> Result<BTreeMap<u64, String>> {
    let db = gs.database(&["planets", "planet"])?;
    let mut out = BTreeMap::new();
    for id in planets {
        if let Some(d) = field(&db, &id.to_string(), "colonize_date")?
            .and_then(|n| n.as_str().map(String::from))
            .filter(|d| !d.is_empty())
        {
            out.insert(*id, d);
        }
    }
    Ok(out)
}

/// A truce left by a war.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Truce {
    pub since: String,
    /// Everyone who keeps it: both sides together, and allies among themselves too.
    pub who: Vec<u64>,
}

/// The truces that wars left (`truce.<id>` with `truce_type = war`), and who keeps them
/// (`country.<id>.relations_manager.relation.truce`). A peace that nobody won is not in the
/// event log; its truce is what says when it was made.
pub fn truces(gs: &Gamestate) -> Result<Vec<Truce>> {
    let mut out: BTreeMap<u64, Truce> = BTreeMap::new();
    let Some(db) = gs.optional_database(&["truce"])? else {
        return Ok(Vec::new());
    };
    for key in db.keys() {
        let (Ok(id), Some(t)) = (key.parse(), block_of(db.get(key)?)) else {
            continue;
        };
        if let (Some("war"), Some(since)) = (t.str("truce_type"), t.string("start_date")) {
            out.insert(id, Truce { since, who: vec![] });
        }
    }
    if out.is_empty() {
        return Ok(Vec::new());
    }
    let countries = gs.database(&["country"])?;
    for key in countries.keys() {
        let Ok(id) = key.parse::<u64>() else { continue };
        let rel = field(&countries, key, "relations_manager")?;
        let Some(rel) = rel.as_ref().and_then(Node::as_block) else {
            continue;
        };
        let kept: BTreeSet<u64> = rel
            .get_all("relation")
            .filter_map(Node::as_block)
            .filter_map(|r| r.u64("truce"))
            .collect();
        for t in kept {
            if let Some(t) = out.get_mut(&t) {
                t.who.push(id);
            }
        }
    }
    Ok(out.into_values().filter(|t| t.who.len() > 1).collect())
}

/// `galaxy.name`: an id the game gives a galaxy when it is made. It is the same
/// in every save of a campaign, whatever its folder or empire is called.
pub fn galaxy_id(gs: &Gamestate) -> Result<Option<String>> {
    Ok(gs
        .parse_path(&["galaxy", "name"])?
        .and_then(|n| n.as_str().map(String::from))
        .filter(|s| !s.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"
galaxy={ template="huge" name="d5f8b1f7-521b" }
leaders={ 9={ name="Ann" } }
planets={ planet={ 7={ name={ key="NAME_Unity" } coordinate={ x=1 y=2 origin=3 } colonize_date="2207.04.01" } 8={ name="Bare" } } }
country={
	0={ type="default" ruler=9 victory_score=12.5 last_changed_country_type="2200.01.01"
		timeline_events={
			{ date="2200.01.01" definition="timeline_event_year" }
			{ date="2207.04.01" data={ 0 7 } types={ country planet } definition="timeline_first_colony" }
			{ date="2208.01.01" definition="timeline_event_year" }
			{ date="2230.02.03" definition="timeline_galactic_community" }
		} }
	1={ type="fallen_empire" ruler=4294967295 relations_manager={ relation={ country=0 truce=5 } relation={ country=2 truce=6 } } }
	2={ type="global_event" relations_manager={ relation={ country=1 truce=5 } relation={ country=1 truce=6 } } }
	3=none
}
truce={ 5={ start_date="2240.02.03" truce_type=war } 6={ start_date="2241.01.01" truce_type=alliance } 7={ start_date="2250.01.01" truce_type=war } }
"#;

    #[test]
    fn reads_logs_without_year_marks() {
        let gs = Gamestate::new(SRC.as_bytes().to_vec()).unwrap();
        let l = logs(&gs).unwrap();
        assert_eq!(l.keys().copied().collect::<Vec<_>>(), [0, 1]);
        let me = &l[&0];
        assert_eq!(me.entries.len(), 2);
        assert_eq!(me.entries[0].what, "first_colony");
        assert_eq!(
            me.entries[0].about,
            [("country".to_string(), 0), ("planet".to_string(), 7)]
        );
        assert!(me.entries[1].about.is_empty());
        assert_eq!(me.ruler.as_ref().unwrap().0, 9);
        assert_eq!(me.victory_score, Some(12.5));
        assert_eq!(me.type_changed.as_deref(), Some("2200.01.01"));
        assert!(l[&1].ruler.is_none(), "the none id is no ruler");

        let about = me.entries.iter().flat_map(|e| e.about.clone()).collect();
        let p = places(&gs, &about).unwrap();
        assert_eq!(p[&("planet".to_string(), 7)].system, Some(3));
        assert_eq!(founded(&gs, &[7, 8]).unwrap()[&7], "2207.04.01");
        assert_eq!(founded(&gs, &[7, 8]).unwrap().len(), 1);
        assert_eq!(galaxy_id(&gs).unwrap().as_deref(), Some("d5f8b1f7-521b"));
        // only those a war left, and that someone still keeps
        let t = truces(&gs).unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].since.as_str(), &t[0].who[..]),
            ("2240.02.03", &[1, 2][..])
        );
    }
}
