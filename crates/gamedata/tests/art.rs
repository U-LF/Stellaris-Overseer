//! Game art lookup against the real install (skipped without one).

use std::path::PathBuf;

use stellaris_gamedata::art::{
    compose_flag, flag_layer, load_flag_colors, load_sprites, min_side, render_png, resolve,
};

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
fn common_art_resolves_and_renders() {
    let Some(game) = game_path().filter(|p| p.join("interface").is_dir()) else {
        return;
    };
    let mut warnings = Vec::new();
    let sprites = load_sprites(&game, &mut warnings);
    assert!(sprites.len() > 2000, "only {} sprites", sprites.len());
    assert!(warnings.len() < 10, "sprite warnings: {warnings:?}");

    for (cat, key) in [
        ("resources", "energy"),
        ("resources", "physics_research"),
        ("resources", "sr_dark_matter"),
        ("jobs", "researcher"),
        ("buildings", "building_research_lab_1"),
        ("districts", "district_city"),
        ("ethics", "ethic_militarist"),
        ("civics", "civic_distinguished_admiralty"),
        ("authority", "auth_dictatorial"),
        ("origin", "origin_lost_colony"),
        ("traditions", "tradition_discovery"),
        ("traditions", "tr_discovery_adopt"),
        ("perks", "ap_technological_ascendancy"),
        ("megastructures", "dyson_swarm_2"),
        ("megastructures", "dyson_sphere_1"),
        ("planets", "pc_continental"),
        ("planet_scenes", "pc_continental"),
        ("ui", "species"),
    ] {
        let p =
            resolve(&game, &sprites, cat, key).unwrap_or_else(|| panic!("no art for {cat}/{key}"));
        let png = render_png(&p, min_side(cat))
            .unwrap_or_else(|| panic!("cannot render {}", p.display()));
        assert_eq!(&png[1..4], b"PNG");
    }
    // unknown keys and path tricks find nothing
    assert!(resolve(&game, &sprites, "buildings", "no_such_building").is_none());
    assert!(resolve(&game, &sprites, "buildings", "../../launcher-settings").is_none());
    assert!(resolve(&game, &sprites, "nonsense", "energy").is_none());
}

#[test]
fn flag_colours_and_layers() {
    let Some(game) = game_path().filter(|p| p.join("flags").is_dir()) else {
        return;
    };
    let mut warnings = Vec::new();
    let colors = load_flag_colors(&game, &mut warnings);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(colors.get("red"), Some(&[158, 22, 22]));
    assert_eq!(colors.get("black"), Some(&[27, 27, 27]));

    let bg = flag_layer(&game, "backgrounds", "stripe.dds").expect("stripe background");
    let em = flag_layer(&game, "human", "flag_human_4.dds").expect("human emblem");
    let f = compose_flag(
        Some(&bg),
        Some(&em),
        &[colors.get("red").copied(), colors.get("black").copied()],
        256,
    )
    .unwrap();
    assert_eq!((f.w, f.h), (256, 256));
    // a corner is the background's first colour
    assert_eq!(&f.px[0..4], &[158, 22, 22, 255]);
    assert!(flag_layer(&game, "..", "colors.txt").is_none());
}
