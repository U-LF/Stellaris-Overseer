//! Snapshot tests of the full export (Markdown + JSON) for both fixture saves.
//!
//! These use the *installed* game files for names and tech costs, so they are
//! skipped when no Stellaris install can be found. Point `STELLARIS_GAME_PATH`
//! at an install to force one. A game update can change names/costs, in which
//! case the snapshots need to be reviewed and re-accepted
//! (`INSTA_UPDATE=always cargo test -p stellaris-export`).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use stellaris_export::{ExportConfig, Format};
use stellaris_gamedata::GameData;
use stellaris_save::{load_save, snapshot, Snapshot};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn game_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STELLARIS_GAME_PATH") {
        return Some(PathBuf::from(p));
    }
    let cfg = root().join("stellaris-overseer.toml");
    if cfg.exists() {
        if let Ok(r) = stellaris_core::Config::resolve(Some(&cfg)) {
            if let Some(p) = r.game_path {
                return Some(p);
            }
        }
    }
    stellaris_core::paths::detect_game_path()
}

fn game() -> Option<&'static GameData> {
    static GAME: OnceLock<Option<GameData>> = OnceLock::new();
    GAME.get_or_init(|| {
        let p = game_path()?;
        if !p.join("common/technology").is_dir() {
            return None;
        }
        Some(GameData::load(&p).expect("game data loads"))
    })
    .as_ref()
}

fn snap(name: &str) -> Snapshot {
    let save = load_save(&root().join("tests/fixtures").join(name)).expect("fixture loads");
    snapshot(&save, None).expect("snapshot builds")
}

fn render(name: &str, cfg: &ExportConfig, format: Format) -> Option<String> {
    let Some(g) = game() else {
        eprintln!("skipping: no Stellaris install found (set STELLARIS_GAME_PATH)");
        return None;
    };
    Some(stellaris_export::render(&snap(name), g, cfg, format))
}

const MID: &str = "mid_2264_06_07.sav";
const EARLY: &str = "early_2200_new_start.sav";

#[test]
fn mid_markdown() {
    let Some(md) = render(MID, &ExportConfig::default(), Format::Markdown) else {
        return;
    };
    insta::assert_snapshot!("mid_markdown", md);
}

#[test]
fn early_markdown() {
    let Some(md) = render(EARLY, &ExportConfig::default(), Format::Markdown) else {
        return;
    };
    insta::assert_snapshot!("early_markdown", md);
}

#[test]
fn mid_json() {
    let Some(js) = render(MID, &ExportConfig::default(), Format::Json) else {
        return;
    };
    // Must be valid JSON with internal keys next to display names.
    let v: serde_json::Value = serde_json::from_str(&js).expect("valid json");
    assert_eq!(v["header"]["origin"]["key"], "origin_lost_colony");
    assert_eq!(v["header"]["origin"]["name"], "Lost Colony");
    assert_eq!(js.lines().count(), 1, "the brief's JSON is compact");
    // indented here so a change shows up as a readable diff
    insta::assert_snapshot!("mid_json", serde_json::to_string_pretty(&v).unwrap());
}

#[test]
fn early_json() {
    let Some(js) = render(EARLY, &ExportConfig::default(), Format::Json) else {
        return;
    };
    let v: serde_json::Value = serde_json::from_str(&js).expect("valid json");
    assert_eq!(v["header"]["date"], "2200.01.01");
    insta::assert_snapshot!("early_json", serde_json::to_string_pretty(&v).unwrap());
}

#[test]
fn section_filter_keeps_header_and_only_that_section() {
    let cfg = ExportConfig::default().only("fleets").unwrap();
    let Some(md) = render(MID, &cfg, Format::Markdown) else {
        return;
    };
    assert!(md.starts_with("# Stellaris empire status: Commonwealth of Man (2264.06.07)"));
    assert!(md.contains("## Fleets"));
    for absent in ["## Economy", "## Research", "## Planets", "## Starbases"] {
        assert!(!md.contains(absent), "{absent} should be filtered out");
    }
    // research also brings traditions
    let cfg = ExportConfig::default().only("research").unwrap();
    let md = render(MID, &cfg, Format::Markdown).unwrap();
    assert!(md.contains("## Research & traditions") && md.contains("### Traditions"));
    assert!(ExportConfig::default().only("nonsense").is_err());
}

#[test]
fn toggles_from_export_toml_are_respected() {
    let mut cfg = ExportConfig::default();
    cfg.planets.show_jobs = false;
    cfg.planets.show_pop_groups = false;
    cfg.fleets.show_civilian = false;
    cfg.starbases.include_outposts = true;
    cfg.format.decimals = 0;
    let Some(md) = render(MID, &cfg, Format::Markdown) else {
        return;
    };
    assert!(!md.contains("| Job | Filled | Available |"));
    assert!(!md.contains("| Species | Stratum | Pops | Happiness |"));
    assert!(!md.contains("### Civilian fleets"));
    assert!(
        md.contains("| Strike Force Minotaur | Kiram | 7 Cruiser | 4151 |"),
        "decimals=0 rounds"
    );
    // with outposts included they get their own rows
    assert!(md.contains("| Hoeddim | Outpost |"));
}

#[test]
fn people_switches_take_their_parts_out() {
    let parts = [
        "#### Why each faction approves",
        "### What to fix",
        "### Pushing your ethics",
    ];
    let Some(md) = render(MID, &ExportConfig::default(), Format::Markdown) else {
        return;
    };
    for p in parts {
        assert!(md.contains(p), "{p} is in the usual brief");
    }
    let mut cfg = ExportConfig::default();
    cfg.people.show_demands = false;
    cfg.people.show_fixes = false;
    cfg.people.show_levers = false;
    let md = render(MID, &cfg, Format::Markdown).expect("game found above");
    for p in parts {
        assert!(!md.contains(p), "{p} is gone when switched off");
    }
    let json = render(MID, &cfg, Format::Json).expect("game found above");
    assert!(json.contains("\"politics\":null"), "the JSON drops it too");
    // the factions table stays
    assert!(md.contains("| Faction | Type | Ethic |"));
}

#[test]
fn values_match_the_save() {
    let Some(g) = game() else { return };
    let r = stellaris_export::build(&snap(MID), g, &ExportConfig::default());
    let eco = r.economy.as_ref().unwrap();
    let energy = eco.resources.iter().find(|x| x.key == "energy").unwrap();
    assert_eq!(
        energy.stockpile.map(|v| (v * 10.0).round() / 10.0),
        Some(19202.9)
    );
    assert_eq!(eco.colonies, 6);

    let rs = r.research.as_ref().unwrap();
    let society = rs.areas.iter().find(|a| a.area.key == "society").unwrap();
    let cur = society.current.as_ref().unwrap();
    assert_eq!(cur.tech.key, "tech_universal_marcophage");
    assert_eq!(
        cur.progress, None,
        "no progress recorded in the queue entry"
    );
    assert_eq!(cur.stored_points, Some(1569.6));
    assert_eq!(rs.researched_count, 83);

    // Early save: civilians are counted from unlimited jobs (max_workforce=-1).
    let r = stellaris_export::build(&snap(EARLY), g, &ExportConfig::default());
    let cap = &r.planets.as_ref().unwrap()[0];
    assert_eq!(cap.civilians, 1900.0);
    assert_eq!(cap.unemployed, 0.0);
}

#[test]
fn budget_lines_add_up_to_the_totals() {
    let Some(g) = game() else { return };
    for fx in [MID, EARLY] {
        let r = stellaris_export::build(&snap(fx), g, &ExportConfig::default());
        let eco = r.economy.as_ref().unwrap();
        let inc = eco.income_sources.as_ref().unwrap();
        let exp = eco.expense_sources.as_ref().unwrap();
        for row in &eco.resources {
            let si: f64 = inc.iter().filter_map(|l| l.amounts.get(&row.key)).sum();
            let se: f64 = exp.iter().filter_map(|l| l.amounts.get(&row.key)).sum();
            assert!(
                (si - row.income.unwrap()).abs() < 1e-6,
                "{fx} {} income {si} vs {:?}",
                row.key,
                row.income
            );
            assert!(
                (se - row.expense.unwrap()).abs() < 1e-6,
                "{fx} {} expense {se} vs {:?}",
                row.key,
                row.expense
            );
        }
        assert!(
            inc.iter().all(|l| !l.name.contains('_')),
            "{fx}: unlocalised budget line names"
        );
    }
}

#[test]
fn megastructures_policies_and_edicts_in_economy() {
    let Some(g) = game() else { return };
    let r = stellaris_export::build(&snap(MID), g, &ExportConfig::default());
    let eco = r.economy.as_ref().unwrap();
    let m = eco.megastructures.as_ref().unwrap();
    let kinds: Vec<&str> = m.owned.iter().map(|x| x.kind.key.as_str()).collect();
    assert_eq!(
        kinds,
        vec!["gateway_ruined", "gateway_ruined", "orbital_arc_furnace_1"]
    );
    let furnace = m
        .owned
        .iter()
        .find(|x| x.kind.key == "orbital_arc_furnace_1")
        .unwrap();
    assert_eq!(furnace.system.as_deref(), Some("Meredith"));
    assert_eq!(furnace.base_upkeep.get("energy"), Some(&20.0));
    assert_eq!(
        m.recorded_upkeep.as_ref().unwrap().get("energy"),
        Some(&20.0)
    );
    assert_eq!(m.building.len(), 1);
    let b = &m.building[0];
    assert_eq!(b.kind.key, "dyson_swarm_1");
    assert_eq!(b.system.as_deref(), Some("Angetenar"));
    assert_eq!(b.fleet.as_deref(), Some("CNS Accommodator"));
    assert_eq!(b.progress, Some(566.0));
    assert!(b.started);
    assert_eq!(b.base_build_time, Some(1080.0));

    let pol = eco.policies.as_ref().unwrap();
    assert!(pol
        .iter()
        .any(|p| p.policy.name == "Economic Policy" && p.selected.name == "Militarized Economy"));
    let ed = eco.edicts.as_ref().unwrap();
    assert!(ed
        .iter()
        .any(|e| e.edict.name == "Research Subsidies" && e.perpetual));
    assert_eq!(eco.colony_production.as_ref().unwrap().len(), 6);

    // `export economy` carries all of it.
    let cfg = ExportConfig::default().only("economy").unwrap();
    let md = stellaris_export::render(&snap(MID), g, &cfg, Format::Markdown);
    for h in [
        "### Income by source",
        "### Expenses by source",
        "### Megastructure upkeep and construction",
        "### Colony production",
        "### Policies & edicts",
    ] {
        assert!(md.contains(h), "economy export misses {h}");
    }
    assert!(md.contains(
        "- Being built: Dyson Swarm: Array at Angetenar by CNS Accommodator: 566 / 1080 days"
    ));
    // what each one is worth is its own section, left out when only economy is asked for
    assert!(!md.contains("## Megastructures"));

    let cfg = ExportConfig::default().only("megastructures").unwrap();
    let md = stellaris_export::render(&snap(MID), g, &cfg, Format::Markdown);
    for h in ["## Megastructures", "### Yours", "### What to build next"] {
        assert!(md.contains(h), "megastructures export misses {h}");
    }
    assert!(!md.contains("## Economy"));
}

#[test]
fn brief_sections_follow_the_pick() {
    let Some(g) = game() else {
        return;
    };
    let cfg = ExportConfig::default()
        .only_sections("empires,colonization")
        .unwrap();
    let md = stellaris_export::render(&snap(MID), g, &cfg, Format::Markdown);
    assert!(md.contains("## Empires"));
    assert!(md.contains("## New worlds in your borders"));
    assert!(
        md.contains("### Game setup"),
        "the game setup comes with the header"
    );
    for absent in [
        "## Economy",
        "## Megastructures",
        "## Planets",
        "## Fleets",
        "## Research",
    ] {
        assert!(!md.contains(absent), "{absent} was not asked for");
    }
    let js = stellaris_export::render(&snap(MID), g, &cfg, Format::Json);
    let v: serde_json::Value = serde_json::from_str(&js).unwrap();
    assert!(v.get("empires").is_some() && v.get("colonization").is_some());
    assert!(v.get("megastructures").is_none() && v.get("economy").is_none());
    // the JSON brief applies the same options as the Markdown: met empires only, no designs
    for g in v["empires"]["groups"].as_array().unwrap() {
        for c in g["empires"].as_array().unwrap() {
            assert_eq!(c["met"], true);
            assert!(c["designs"].as_array().unwrap().is_empty());
        }
    }
}

#[test]
fn no_internal_keys_leak_into_markdown() {
    let Some(md) = render(MID, &ExportConfig::default(), Format::Markdown) else {
        return;
    };
    for bad in [
        "tech_",
        "ethic_",
        "civic_",
        "origin_",
        "building_",
        "district_",
        "job_",
        "shipclass_",
        "$",
    ] {
        assert!(
            !md.contains(bad),
            "markdown contains internal key fragment {bad:?}"
        );
    }
    let _ = Path::new("");
}

/// Habitability worked out from the game files and the empire's modifiers
/// matches what the game records on every pop group of the player's colonies.
#[test]
fn habitability_matches_the_save() {
    let Some(g) = game() else {
        eprintln!("skipping: no Stellaris install found (set STELLARIS_GAME_PATH)");
        return;
    };
    for name in [MID, "early_2200_new_start.sav"] {
        let s = snap(name);
        let em = stellaris_export::mods::empire_modifiers(&s, g);
        let ehab = stellaris_gamedata::world::EmpireHab {
            tolerance: em.get("pop_environment_tolerance"),
            floor: em.get("habitability_floor_add"),
            ceil: em.get("habitability_ceil_add"),
        };
        let bodies: std::collections::BTreeMap<u64, &stellaris_save::model::Body> =
            s.territory.iter().map(|b| (b.id.0, b)).collect();
        let (mut checked, mut wrong) = (0, Vec::new());
        for p in &s.planets {
            let (Some(pid), Some(class)) = (p.planet_id, p.class.as_deref()) else {
                continue;
            };
            let Some(b) = bodies.get(&pid.0) else {
                continue;
            };
            for pg in &p.pop_groups {
                let (Some(sp), Some(rec)) = (pg.species.as_ref(), pg.habitability) else {
                    continue;
                };
                let Some(spec) = s.species.get(sp) else {
                    continue;
                };
                let v = g
                    .world
                    .habitability(&spec.traits, class, &b.modifiers, &b.deposits, ehab);
                checked += 1;
                if (v - rec).abs() > 0.011 {
                    wrong.push(format!("{class}: computed {v:.3}, recorded {rec:.3}"));
                }
            }
        }
        assert!(checked > 0, "{name}: no pop groups with habitability");
        assert!(wrong.is_empty(), "{name}: {wrong:?}");
    }
}

/// A brief with other empires as far as your intel goes, or left out.
fn brief(name: &str, others: stellaris_export::intel::Others, format: Format) -> Option<String> {
    let g = game()?;
    let cfg = ExportConfig::default();
    let b = stellaris_export::Brief {
        others,
        colonies: None,
    };
    Some(stellaris_export::brief(&snap(name), g, &cfg, format, &b))
}

/// A limited brief names no empire it shouldn't, whichever sections it has.
#[test]
fn limited_briefs_hide_names_without_the_empires_section() {
    use stellaris_export::intel::Others;
    let Some(g) = game() else { return };
    let s = snap(MID);
    let full = stellaris_export::build(&s, g, &ExportConfig::default());
    let e = full.empires.as_ref().unwrap();
    let others: Vec<_> = e.groups.iter().flat_map(|x| x.empires.iter()).collect();
    let met: Vec<&str> = others
        .iter()
        .filter(|c| c.met)
        .map(|c| c.name.as_str())
        .collect();
    let mut cfg = ExportConfig::default();
    cfg.sections.empires = false;
    let write = |others| {
        let b = stellaris_export::Brief {
            others,
            colonies: None,
        };
        stellaris_export::brief(&s, g, &cfg, Format::Markdown, &b)
    };
    let (all, intel, off) = (
        write(Others::All),
        write(Others::Intel),
        write(Others::Hidden),
    );
    for t in [&all, &intel, &off] {
        assert!(!t.contains("## Empires"), "the Empires section is off");
    }
    let named = |t: &str, met_too: bool| {
        others
            .iter()
            .filter(|c| met_too || (!c.met && !met.contains(&c.name.as_str())))
            .filter(|c| t.contains(&format!("held by {}", c.name)))
            .count()
    };
    assert!(
        named(&all, true) > 0,
        "the full brief says who holds a site"
    );
    assert_eq!(named(&intel, false), 0, "an unmet empire is named");
    assert_eq!(
        named(&off, true),
        0,
        "an empire is named with none asked for"
    );
}

/// With your intel only, a megastructure site is in a system whose planets you know.
#[test]
fn intel_brief_lists_sites_in_known_systems() {
    let Some(g) = game() else { return };
    for fx in [EARLY, MID] {
        let s = snap(fx);
        let known = s.surveyed_systems.as_ref().expect("the save lists them");
        assert!(!known.is_empty() && known.len() < 900, "{}", known.len());
        let names: std::collections::BTreeSet<String> = s
            .territory
            .iter()
            .chain(s.galaxy_bodies.iter())
            .filter_map(|b| b.system.as_ref())
            .filter(|x| known.contains(&x.id.0))
            .filter_map(|x| x.name.as_ref())
            .map(|n| g.loc.name(n))
            .collect();
        let r = stellaris_export::build(&s, g, &ExportConfig::default());
        let m = r.megastructures.unwrap();
        let (mut shown, mut dropped) = (0, 0);
        for c in &m.catalog {
            let (Some(all), Some(k)) = (&c.places, &c.known_places) else {
                continue;
            };
            assert_eq!(all.yours.total, k.yours.total);
            for z in [&k.neighbours, &k.galaxy] {
                shown += z.total;
                for site in &z.sites {
                    assert!(names.contains(&site.system), "{} is unknown", site.system);
                }
            }
            dropped +=
                all.neighbours.total + all.galaxy.total - k.neighbours.total - k.galaxy.total;
        }
        assert!(
            dropped > 0,
            "{fx}: some of the galaxy is unexplored ({shown} shown)"
        );
    }
}

/// Defence platforms are in the brief even when Economy lists the other stations.
#[test]
fn brief_counts_defence_platforms() {
    let Some(g) = game() else { return };
    let s = snap(MID);
    let n = s.stations.get("shipclass_military_station").copied();
    let md = stellaris_export::render(&s, g, &ExportConfig::default(), Format::Markdown);
    let line = md
        .lines()
        .find(|l| l.starts_with("Stations (not fleets): "));
    match n {
        Some(n) if n > 0 => {
            let line = line.expect("the stations line is there");
            assert!(line.ends_with(&format!(" x{n}")), "{line}");
            assert!(!line.contains("Mining"), "said once, in Economy: {line}");
        }
        _ => assert!(line.is_none(), "{line:?}"),
    }
}

#[test]
fn intel_brief_keeps_to_what_you_know() {
    use stellaris_export::intel::Others;
    let Some(g) = game() else { return };
    let full = stellaris_export::build(&snap(MID), g, &ExportConfig::default());
    let e = full.empires.as_ref().unwrap();
    let others: Vec<_> = e.groups.iter().flat_map(|x| x.empires.iter()).collect();
    let met: Vec<&str> = others
        .iter()
        .filter(|c| c.met)
        .map(|c| c.name.as_str())
        .collect();
    // (marauder clans can share a name: one you have met keeps it)
    let unmet: Vec<&str> = others
        .iter()
        .filter(|c| !c.met && !met.contains(&c.name.as_str()))
        .map(|c| c.name.as_str())
        .collect();
    assert!(!met.is_empty(), "the mid save has empires you have met");
    let md = brief(MID, Others::Intel, Format::Markdown).unwrap();
    if let Ok(p) = std::env::var("BRIEF_DUMP") {
        std::fs::write(format!("{p}/intel.md"), &md).unwrap();
    }
    for n in &unmet {
        assert!(!md.contains(n), "unmet {n} named in the intel brief");
    }
    assert!(met.iter().any(|n| md.contains(n)), "met empires stay named");
    // fleets you can only see in words are worded, and never as made-up numbers
    let low: Vec<_> = others
        .iter()
        .filter(|c| c.met && c.intel.unwrap_or(0) < 90 && c.power.unwrap_or(0.0) > 0.0)
        .collect();
    if let Some(c) = low.first() {
        let row = md
            .lines()
            .find(|l| l.starts_with(&format!("| {} |", c.name)))
            .unwrap_or_else(|| panic!("{} has a row", c.name));
        let exact = format!("{}", c.power.unwrap().round());
        assert!(!row.contains(&exact), "{row} shows exact power {exact}");
    }
    // the rest of the brief is the same as the full one
    let all = brief(MID, Others::All, Format::Markdown).unwrap();
    if let Ok(p) = std::env::var("BRIEF_DUMP") {
        std::fs::write(format!("{p}/all.md"), &all).unwrap();
    }
    // (unmet empires' names are taken out, e.g. who holds a megastructure site, and so are
    // the sites in systems you don't know)
    let cut = |t: &str| {
        let t = t.split("## Empires").next().unwrap();
        t.lines()
            .filter(|l| !l.starts_with("  - Best in "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut names: Vec<String> = unmet.iter().map(|n| n.to_string()).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    assert_eq!(
        cut(&md),
        stellaris_export::intel::scrub(&cut(&all), &names, "an unidentified empire")
    );
    assert_eq!(
        all,
        render(MID, &ExportConfig::default(), Format::Markdown).unwrap()
    );

    let js = brief(MID, Others::Intel, Format::Json).unwrap();
    for n in &unmet {
        assert!(!js.contains(n), "unmet {n} named in the intel JSON");
    }
    serde_json::from_str::<serde_json::Value>(&js).expect("intel JSON parses");
}

#[test]
fn hidden_brief_names_no_other_empire() {
    use stellaris_export::intel::Others;
    let Some(g) = game() else { return };
    let full = stellaris_export::build(&snap(MID), g, &ExportConfig::default());
    let e = full.empires.as_ref().unwrap();
    let md = brief(MID, Others::Hidden, Format::Markdown).unwrap();
    if let Ok(p) = std::env::var("BRIEF_DUMP") {
        std::fs::write(format!("{p}/hidden.md"), &md).unwrap();
    }
    for c in e.groups.iter().flat_map(|x| x.empires.iter()) {
        assert!(
            !md.contains(&c.name),
            "{} named with other empires hidden",
            c.name
        );
    }
    assert!(md.contains("Other empires are left out of this brief."));
    assert!(md.contains(&e.you.name));
    let js = brief(MID, Others::Hidden, Format::Json).unwrap();
    let v: serde_json::Value = serde_json::from_str(&js).unwrap();
    assert_eq!(v["empires"]["groups"].as_array().map(|a| a.len()), Some(0));
}

#[test]
fn sizes_add_up_to_the_brief() {
    use stellaris_export::intel::Others;
    let Some(g) = game() else { return };
    let s = snap(MID);
    let t = std::time::Instant::now();
    let z = stellaris_export::sizes::sizes(
        &s,
        g,
        &ExportConfig::default(),
        Format::Markdown,
        &stellaris_export::Brief::default(),
    );
    eprintln!("sizes took {:?}", t.elapsed());
    if let Ok(p) = std::env::var("BRIEF_DUMP") {
        std::fs::write(
            format!("{p}/sizes.json"),
            serde_json::to_string_pretty(&z).unwrap(),
        )
        .unwrap();
    }
    // every part that is on by default is in the default brief, so the sections add up
    let full = render(MID, &ExportConfig::default(), Format::Markdown).unwrap();
    assert!(z.base > 0 && z.sections["economy"] > 1000);
    assert!(z.parts["planets.show_jobs"] > 0 && z.parts["fleets.show_orders"] > 0);
    assert!(
        z.parts["research.show_researched_list"] > 0,
        "off by default, still measured"
    );
    assert!(z.parts["sections.traditions"] > 0);
    assert_eq!(z.colonies.len(), 6);
    let cols: usize = z.colonies.iter().map(|c| c.size).sum();
    assert!(cols <= z.sections["planets"] && cols * 10 > z.sections["planets"] * 9);
    // the usual sections add up to the usual brief
    let sum: usize = [
        "game_setup",
        "economy",
        "research",
        "planets",
        "colonization",
        "people",
        "megastructures",
        "fleets",
        "starbases",
        "empires",
    ]
    .iter()
    .map(|k| z.sections[*k])
    .sum();
    // Each section is measured alone, so Planets alone still has each colony's output table,
    // which the whole brief leaves to Economy's colony table: take that part out of the sum.
    // (within 1%: a few notes depend on which sections are in)
    let said_once = z.parts["planets.show_production"];
    let d = (z.base + sum - said_once).abs_diff(full.len());
    assert!(
        d * 100 < full.len(),
        "sections {} (less {said_once} said once) vs brief {}",
        z.base + sum,
        full.len()
    );
    // with other empires hidden, the empires you haven't met can't be added
    let h = stellaris_export::sizes::sizes(
        &s,
        g,
        &ExportConfig::default(),
        Format::Markdown,
        &stellaris_export::Brief {
            others: Others::Hidden,
            colonies: None,
        },
    );
    assert_eq!(h.parts["empires.include_unmet"], 0);
    assert!(h.sections["empires"] < z.sections["empires"]);
}
