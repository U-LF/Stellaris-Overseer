//! The faction and ethics definitions the People page relies on, read from the real
//! install (skipped without one). Values are the game's own (4.6.2).

use std::path::PathBuf;

use stellaris_gamedata::GameData;

fn game_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STELLARIS_GAME_PATH") {
        return Some(PathBuf::from(p));
    }
    let cfg = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stellaris-overseer.toml");
    stellaris_core::Config::resolve(Some(&cfg))
        .ok()
        .and_then(|r| r.game_path)
        .or_else(stellaris_core::paths::detect_game_path)
}

#[test]
fn politics_definitions_load() {
    let Some(game) = game_path().filter(|p| p.join("common/technology").is_dir()) else {
        return;
    };
    let g = GameData::load(&game).expect("game data loads");
    let p = &g.politics;

    // faction demands: the supremacists want the council represented, all of their species
    let sup = p.demands.get("supremacist").expect("supremacist demands");
    let council = sup
        .iter()
        .find(|d| d.title.trim_matches('"') == "faction_demand_REPRESENTED_ON_COUNCIL")
        .expect("represented on council");
    assert_eq!((council.met, council.unmet), (5.0, -20.0));
    assert!(sup
        .iter()
        .any(|d| d.title.contains("SUPREMACIST_COUNCIL_SAME_SPECIES")));

    // the imperialists' naval demand reads its threshold from the trigger
    let imp = p.demands.get("imperialist").expect("imperialist demands");
    let low = imp
        .iter()
        .find(|d| d.title == "IMPERIALIST_FLEET_USAGE_LOW")
        .expect("low naval usage");
    assert_eq!(low.unmet, -10.0);

    // promoting a faction costs unity; the crafters' seat is an official's
    assert_eq!(p.promote_cost, Some(1000.0));
    assert_eq!(
        p.council_classes
            .get("councilor_crafters")
            .map(Vec::as_slice),
        Some(&["official".to_string()][..])
    );

    // governors pull their world toward their ethic
    assert!(p
        .governor
        .iter()
        .any(|g| g.kind == "planet" && !g.opposed && g.add > 0.0));

    // council agendas leave a finish modifier; the capital pulls to the government's ethics
    let dop = p
        .agendas
        .get("agenda_display_of_power")
        .expect("display of power");
    assert_eq!(
        dop.finish_modifier.as_deref(),
        Some("agenda_display_of_power_finish")
    );
    let cap = p
        .colony_types
        .get("col_capital")
        .expect("capital colony type");
    assert!(
        cap.iter()
            .any(|(k, v)| k == "pop_government_ethic_attraction" && *v == 1.0),
        "{cap:?}"
    );

    // edicts keep the techs they need
    let te = p
        .edicts
        .get("thought_enforcement")
        .expect("thought enforcement");
    assert_eq!(
        te.prerequisites,
        vec!["tech_thought_enforcement".to_string()]
    );
}
