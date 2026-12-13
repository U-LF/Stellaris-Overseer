//! Shared test helpers: game data from the real install, fixture saves.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::OnceLock;

use stellaris_core::config::DlcConfig;
use stellaris_gamedata::GameData;
use stellaris_save::{load_save, snapshot, Snapshot};
use stellaris_techtree::{analyse, TechTree};

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn game_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STELLARIS_GAME_PATH") {
        return Some(PathBuf::from(p));
    }
    let cfg = root().join("stellaris-overseer.toml");
    if let Ok(r) = stellaris_core::Config::resolve(Some(&cfg)) {
        if let Some(p) = r.game_path {
            return Some(p);
        }
    }
    stellaris_core::paths::detect_game_path()
}

pub fn game() -> Option<&'static GameData> {
    static G: OnceLock<Option<GameData>> = OnceLock::new();
    G.get_or_init(|| {
        let p = game_path().filter(|p| p.join("common/technology").is_dir())?;
        Some(GameData::load(&p).expect("game data"))
    })
    .as_ref()
}

pub fn snap(name: &str) -> Snapshot {
    snapshot(
        &load_save(&root().join("tests/fixtures").join(name)).unwrap(),
        None,
    )
    .unwrap()
}

pub fn dlc() -> DlcConfig {
    DlcConfig {
        not_owned: vec!["Nomads".into(), "Willpower".into()],
        assume_others_owned: true,
    }
}

pub fn mid_tree() -> Option<&'static TechTree> {
    static T: OnceLock<Option<TechTree>> = OnceLock::new();
    T.get_or_init(|| Some(analyse(Some(&snap("mid_2264_06_07.sav")), game()?, &dlc())))
        .as_ref()
}
