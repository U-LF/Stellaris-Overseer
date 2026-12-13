//! Tech icons against the real install (skipped without one).

use std::path::PathBuf;

use stellaris_gamedata::icons::{build_sheet, decode_dds, icon_path, ICON_SIZE};
use stellaris_gamedata::{script::ScriptVars, Localisation, TechDb};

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
fn every_tech_has_a_readable_icon_in_the_sheet() {
    let Some(game) = game_path().filter(|p| p.join("gfx/interface/icons/technologies").is_dir())
    else {
        return;
    };
    let mut warnings = Vec::new();
    let loc = Localisation::load_english(&game).unwrap();
    let vars = ScriptVars::load_global(&game, &mut warnings);
    let db = TechDb::load(&game, &loc, &vars, &mut warnings);
    assert!(db.techs.len() > 500);

    // the files the game would use exist and decode (almost all at the native
    // size; a few, like null_void_beam at 58×58, are scaled into the sheet)
    let mut native = 0;
    for t in db.techs.values() {
        let p = icon_path(&game, t).unwrap_or_else(|| panic!("no icon for {}", t.key));
        let img = decode_dds(&std::fs::read(&p).unwrap())
            .unwrap_or_else(|| panic!("cannot read {}", p.display()));
        assert!(
            img.w >= 32 && img.w == img.h,
            "{} is {}x{}",
            p.display(),
            img.w,
            img.h
        );
        native += usize::from(img.w == ICON_SIZE);
    }
    assert!(native * 10 > db.techs.len() * 9);
    // an `icon = name` override is followed (tech_xeno_linguistics is used by another tech)
    if let Some(t) = db.techs.values().find(|t| {
        t.icon
            .as_deref()
            .is_some_and(|i| !i.contains('/') && i != t.key)
    }) {
        let p = icon_path(&game, t).unwrap();
        assert!(
            p.ends_with(format!("{}.dds", t.icon.as_deref().unwrap())),
            "{} -> {}",
            t.key,
            p.display()
        );
    }

    let mut w = Vec::new();
    let sheet = build_sheet(&game, &db.techs, &mut w);
    assert!(w.iter().all(|x| !x.contains("could not")), "{w:?}");
    assert_eq!(
        sheet.index.len(),
        db.techs.len(),
        "every tech should have an icon: {w:?}"
    );
    assert!(sheet.index.values().all(|&i| i < sheet.cols * sheet.rows));
    // a JPEG of cols × rows tiles
    assert_eq!(&sheet.jpeg[..3], &[0xff, 0xd8, 0xff]);
    assert_eq!(sheet.stride, ICON_SIZE + 2 * sheet.pad);
    assert!(
        sheet.jpeg.len() < 2_500_000,
        "sheet is {} bytes",
        sheet.jpeg.len()
    );
}
