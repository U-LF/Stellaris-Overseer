//! Phase 0 checks against the real fixture saves in tests/fixtures.

use std::path::PathBuf;

use stellaris_core::ids::{ColonyId, CountryId, SpeciesRef};
use stellaris_save::extract::{country_block, detect_player, empire_header};
use stellaris_save::{find_saves, load_save};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

#[test]
fn mid_fixture_header() {
    let p = fixture("mid_2264_06_07.sav");
    let before = std::fs::read(&p).unwrap();
    let s = load_save(&p).unwrap();
    assert_eq!(
        std::fs::read(&p).unwrap(),
        before,
        "original save must be untouched"
    );

    assert_eq!(s.meta.version, "Corona Borealis v4.6.1");
    assert_eq!(s.meta.date, "2264.06.07");
    assert_eq!(s.meta.name, "Commonwealth of Man 35");
    assert_eq!(s.gamestate.top_scalar("date"), Some("2264.06.07"));

    let player = detect_player(&s.gamestate, None).unwrap();
    assert_eq!(player.country, CountryId(0));
    assert!(!player.overridden);

    let c = country_block(&s.gamestate, player.country).unwrap();
    let h = empire_header(player.country, &c);
    assert_eq!(h.name.unwrap().key, "EMPIRE_DESIGN_humans2");
    assert_eq!(
        h.ethics,
        vec!["ethic_xenophobe", "ethic_fanatic_militarist"]
    );
    assert_eq!(
        h.civics,
        vec!["civic_nationalistic_zeal", "civic_distinguished_admiralty"]
    );
    assert_eq!(h.origin.as_deref(), Some("origin_lost_colony"));
    assert_eq!(h.government.as_deref(), Some("gov_military_dictatorship"));
    assert_eq!(h.capital, Some(ColonyId(1526726656)));
    assert_eq!(h.founder_species, Some(SpeciesRef(2483027970)));
}

#[test]
fn early_fixture_header() {
    let s = load_save(&fixture("early_2200_new_start.sav")).unwrap();
    assert_eq!(s.meta.date, "2200.01.01");
    let player = detect_player(&s.gamestate, None).unwrap();
    assert_eq!(player.country, CountryId(0));
    let c = country_block(&s.gamestate, player.country).unwrap();
    let h = empire_header(player.country, &c);
    assert_eq!(h.name.unwrap().key, "EMPIRE_DESIGN_humans2");
    assert_eq!(h.capital, Some(ColonyId(1526726656)));
}

#[test]
fn player_override() {
    let s = load_save(&fixture("early_2200_new_start.sav")).unwrap();
    let p = detect_player(&s.gamestate, Some(5)).unwrap();
    assert_eq!(p.country, CountryId(5));
    assert!(p.overridden);
    assert!(country_block(&s.gamestate, CountryId(999_999)).is_err());
}

#[test]
fn finds_fixtures_newest_first() {
    let saves = find_saves(&[fixture("")]);
    assert!(saves.len() >= 2);
    assert!(saves.windows(2).all(|w| w[0].modified >= w[1].modified));
}

#[test]
fn colony_and_planet_ids_are_distinct_namespaces() {
    // Documented in docs/save-format.md: 1526726656 is a star in planets.planet
    // but the capital colony in `colony`.
    let s = load_save(&fixture("mid_2264_06_07.sav")).unwrap();
    let planets = s.gamestate.database(&["planets", "planet"]).unwrap();
    let star = planets.get(1526726656u64).unwrap().unwrap();
    assert_eq!(
        star.as_block().unwrap().str("planet_class"),
        Some("pc_a_star")
    );
    let colonies = s.gamestate.database(&["colony"]).unwrap();
    let cap = colonies.get(1526726656u64).unwrap().unwrap();
    assert_eq!(
        cap.as_block().unwrap().str("final_designation"),
        Some("col_capital")
    );
    assert_eq!(
        cap.as_block()
            .unwrap()
            .path(&["carrier", "reference"])
            .unwrap()
            .as_u64(),
        Some(7)
    );
}

#[test]
fn save_still_being_written_is_retried() {
    use std::io::Write;
    use std::time::Duration;
    let full = std::fs::read(fixture("early_2200_new_start.sav")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("writing.sav");
    let half = full.len() / 2;
    std::fs::write(&target, &full[..half]).unwrap();
    let t2 = target.clone();
    let rest = full[half..].to_vec();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(900));
        let mut f = std::fs::OpenOptions::new().append(true).open(&t2).unwrap();
        f.write_all(&rest).unwrap();
    });
    let s = load_save(&target).expect("loader should wait for the write to finish");
    writer.join().unwrap();
    assert_eq!(s.meta.date, "2200.01.01");
    assert!(
        s.timings.attempts >= 2,
        "expected at least one retry, got {}",
        s.timings.attempts
    );
}

/// Saves from before 4.6 have no `num_pops` on colonies or countries, so the app
/// adds up each colony's species and each country's colonies instead. This checks
/// on a 4.6 save, which has both, that the sums give the same numbers.
#[test]
fn pop_sums_match_the_saved_totals() {
    let s = load_save(&fixture("mid_2264_06_07.sav")).unwrap();
    let snap = stellaris_save::extract::snapshot(&s, None).unwrap();
    assert!(!snap.planets.is_empty());
    for p in &snap.planets {
        let species: f64 = p.species.iter().map(|x| x.pops).sum();
        assert_eq!(p.num_pops, Some(species), "{:?}", p.name);
    }
    let planets: f64 = snap.planets.iter().filter_map(|p| p.num_pops).sum();
    assert_eq!(snap.economy.num_pops, Some(planets));
}

/// Every ship of a fleet is under the design it is built to, with what that design carries.
#[test]
fn fleets_list_the_designs_their_ships_carry() {
    let s = load_save(&fixture("mid_2264_06_07.sav")).unwrap();
    let snap = stellaris_save::extract::snapshot(&s, None).unwrap();
    for f in &snap.fleets {
        let ships: usize = f.loadouts.iter().map(|l| l.ships.len()).sum();
        assert_eq!(ships, f.ship_count, "{:?}", f.name);
    }
    let wing = snap.fleets.iter().find(|f| f.id.0 == 3).unwrap();
    let [cannonball] = &wing.loadouts[..] else {
        panic!("one design, not {}", wing.loadouts.len());
    };
    assert_eq!(
        cannonball.name.as_ref().unwrap().key,
        "HUMAN2_SHIP_Cannonball"
    );
    assert_eq!(cannonball.size, "corvette");
    assert_eq!(cannonball.ships.len(), 20);
    assert!(cannonball.ships.iter().all(Option::is_some));
    let fitted = |k: &str| cannonball.components.iter().filter(|c| *c == k).count();
    assert_eq!(fitted("SMALL_DISRUPTOR_1"), 3);
    assert_eq!(fitted("SMALL_ARMOR_3"), 2);
    assert_eq!(fitted("SMALL_SHIELD_2"), 1);
    assert_eq!(fitted("CORVETTE_FUSION_REACTOR"), 1);
}
