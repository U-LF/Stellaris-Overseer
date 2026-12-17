//! The galaxy reader against the fixture saves (and, with OVERSEER_GALAXY_SAVE set,
//! any save on disk: prints what it read).

use std::path::PathBuf;

use stellaris_save::extract::galaxy::galaxy;
use stellaris_save::load_save;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn summary(path: &std::path::Path) -> String {
    let s = load_save(path).unwrap();
    let t = std::time::Instant::now();
    let g = galaxy(&s, 0).unwrap();
    let el = t.elapsed();
    let owned = g.starbases.iter().filter(|b| b.owner.is_some()).count();
    let plans: Vec<String> = g
        .countries
        .values()
        .filter_map(|c| {
            c.war_plan
                .as_ref()
                .map(|w| format!("{}->{}@{:?}", c.id, w.target, w.date))
        })
        .collect();
    format!(
        "{} in {:?}: systems {} lanes {} nebulae {} bypasses {} countries {} fleets {} starbases {} (owned {}) colonies {} megas {} sites {} claims {} community {} plans {:?} player perks {} projects {} founder {:?} contacts {} rels {} rivals {}",
        s.meta.version,
        el,
        g.systems.len(),
        g.systems.iter().map(|s| s.lanes.len()).sum::<usize>(),
        g.nebulae.len(),
        g.bypasses.len(),
        g.countries.len(),
        g.fleets.len(),
        g.starbases.len(),
        owned,
        g.colonies.len(),
        g.megastructures.len(),
        g.sites.len(),
        g.systems.iter().map(|s| s.claims.len()).sum::<usize>(),
        g.community.len(),
        plans,
        g.player.perks.len(),
        g.player.projects.len(),
        g.player.founder_class,
        g.player.first_contacts.len(),
        g.player.relations.len(),
        g.player.rivals,
    )
}

#[test]
fn galaxy_reads_fixtures() {
    for f in ["mid_2264_06_07.sav", "early_2200_new_start.sav"] {
        let s = load_save(&fixture(f)).unwrap();
        let g = galaxy(&s, 0).unwrap();
        assert!(g.systems.len() > 100, "{f}: systems");
        assert!(g
            .systems
            .iter()
            .all(|s| s.lanes.iter().all(|(_, l)| *l >= 0.0)));
        assert!(g.systems.iter().any(|s| !s.lanes.is_empty()), "{f}: lanes");
        assert!(g.countries.contains_key(&0), "{f}: player country");
        assert!(
            g.starbases.iter().any(|b| b.owner == Some(0)),
            "{f}: player starbases"
        );
        assert!(g
            .fleets
            .iter()
            .any(|x| x.owner == Some(0) && x.system.is_some()));
        let cap = g.countries[&0].capital_planet.expect("player capital");
        assert!(
            g.planet_system.contains_key(&cap),
            "{f}: capital planet in a system"
        );
        assert!(g.colonies.contains_key(&cap), "{f}: capital colony");
        eprintln!("{}", summary(&fixture(f)));
    }
}

#[test]
fn galaxy_reads_any_save() {
    let Ok(p) = std::env::var("OVERSEER_GALAXY_SAVE") else {
        return;
    };
    for one in p.split(';') {
        eprintln!("{}", summary(std::path::Path::new(one)));
    }
}
