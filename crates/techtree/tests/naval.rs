//! Naval capacity worked out from the game files (saves keep only what is in
//! use). Skipped when no Stellaris install is found (set STELLARIS_GAME_PATH).
//!
//! `NAVAL_SAVE=<path> NAVAL_DETAIL=1 cargo test -p stellaris-techtree --test
//! naval -- --nocapture every_empire` prints every empire's breakdown for
//! another save.

mod common;

use common::*;
use stellaris_save::{load_save, snapshot};
use stellaris_techtree::naval::{naval_capacity, source_name, NavalCapacity, NavalSource};

fn of(name: &str) -> Option<NavalCapacity> {
    Some(naval_capacity(&snap(name), game()?))
}

fn source<'a>(n: &'a NavalCapacity, kind: &str, key: &str) -> Option<&'a NavalSource> {
    n.sources.iter().find(|s| s.kind == kind && s.key == key)
}

#[test]
fn new_game_is_base_plus_the_capital_soldiers() {
    let Some(n) = of("early_2200_new_start.sav") else {
        return;
    };
    assert_eq!(n.used, Some(15.0));
    assert_eq!(n.base, 50.0);
    assert_eq!(n.galaxy_mult, 1.0);
    // two soldier jobs (200 workforce) with 20 bonus workforce, 4 each
    let s = source(&n, "job", "soldier").expect("soldiers");
    assert!((s.count - 2.2).abs() < 1e-9, "{s:?}");
    assert!((s.add - 8.8).abs() < 1e-9, "{s:?}");
    assert!((n.max - 58.8).abs() < 1e-9, "{n:?}");
    assert!(n.unknown.is_empty(), "{:?}", n.unknown);
}

#[test]
fn mid_game_adds_techs_traditions_anchorages_and_the_council() {
    let Some(n) = of("mid_2264_06_07.sav") else {
        return;
    };
    let g = game().unwrap();
    // 22 anchorages, +5 each and +3 more beside a Naval Logistics Office
    let a = source(&n, "starbase_module", "anchorage").expect("anchorages");
    assert_eq!(a.count, 22.0);
    assert_eq!(a.add, 176.0);
    for (k, v) in [
        ("tech_doctrine_navy_size_1", 25.0),
        ("tech_doctrine_navy_size_2", 50.0),
        ("tech_doctrine_navy_size_3", 75.0),
    ] {
        assert_eq!(source(&n, "tech", k).map(|s| s.add), Some(v), "{k}");
    }
    assert_eq!(
        source(&n, "tradition", "tr_supremacy_adopt").map(|s| s.add),
        Some(20.0)
    );
    assert_eq!(
        source(&n, "tradition", "tr_supremacy_fleet_logistical_corps").map(|s| s.mult),
        Some(0.2)
    );
    // Distinguished Admiralty: +1% per level of the Minister of Defense
    let c = source(&n, "council", "councilor_distinguished_admiralty").expect("admiralty");
    assert!(c.mult > 0.0 && c.mult <= 0.10, "{c:?}");
    // Captain gives the player nothing
    assert!(n.sources.iter().all(|s| s.kind != "difficulty"));
    assert!((n.max - (n.base + n.add) * (1.0 + n.mult)).abs() < 1e-9);
    assert!(n.max > 450.0 && n.max < 550.0, "{}", n.max);
    assert!(n.unknown.is_empty(), "{:?}", n.unknown);
    // names as the game shows them
    assert_eq!(source_name(g, a), "Anchorage");
    assert_eq!(source_name(g, &n.sources[0]), "Base");
    assert_eq!(
        source_name(g, source(&n, "job", "culture_worker").unwrap()),
        "Culture Worker"
    );
}

/// Every empire in the mid-game save settles, and the AI's difficulty bonus
/// is scaled ("Mid Game" scaling: 2264 is 64% of the way from 2200 to 2300).
#[test]
fn every_empire_settles_and_the_ai_bonus_scales() {
    let Some(g) = game() else { return };
    let other = std::env::var("NAVAL_SAVE").ok();
    let path = other
        .as_ref()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root().join("tests/fixtures/mid_2264_06_07.sav"));
    let detail = std::env::var("NAVAL_DETAIL").is_ok();
    let save = load_save(&path).unwrap();
    let me = snapshot(&save, None).unwrap();
    let mut ai = 0;
    for e in &me.diplomacy.empires {
        if e.country_type != "default" {
            continue;
        }
        let s = snapshot(&save, Some(e.header.country.0)).unwrap();
        let n = naval_capacity(&s, g);
        if detail {
            println!(
                "{:>10} {:<40} used {:>6} max {:>8.2}",
                e.header.country.0,
                g.loc
                    .name(&e.header.name.clone().unwrap_or_default())
                    .chars()
                    .take(40)
                    .collect::<String>(),
                n.used.unwrap_or(0.0),
                n.max
            );
            for x in &n.sources {
                println!(
                    "             {:<18} {:<48} ×{:<7.2} {:+8.2} {:+.3}",
                    x.kind, x.key, x.count, x.add, x.mult
                );
            }
            for u in &n.unknown {
                println!("             ? {u}");
            }
        }
        if other.is_some() {
            continue;
        }
        assert!(
            n.unknown.is_empty(),
            "{}: {:?}",
            e.header.country.0,
            n.unknown
        );
        assert!(n.max > 0.0);
        if e.header.country.0 != me.player.country.0 {
            ai += 1;
            let d = source(&n, "difficulty", "difficulty_captain").expect("AI difficulty bonus");
            assert!((d.count - 0.644).abs() < 0.01, "{d:?}");
            assert!((d.mult - 0.25 * d.count).abs() < 1e-9, "{d:?}");
        }
    }
    if other.is_none() {
        assert!(ai > 5, "{ai}");
    }
}
