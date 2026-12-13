//! Game-data cache against the real install (skipped without one).

use std::path::PathBuf;

use stellaris_gamedata::cache::load_cached;
use stellaris_gamedata::LoadSource;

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
fn cache_is_reused_and_rebuilt_on_save_version_change() {
    let Some(game) = game_path().filter(|p| p.join("common/technology").is_dir()) else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();

    let a = load_cached(&game, dir.path(), Some("Corona Borealis v4.6.1")).unwrap();
    assert!(
        matches!(a.source, LoadSource::Rebuilt { .. }),
        "{:?}",
        a.source
    );

    let b = load_cached(&game, dir.path(), Some("Corona Borealis v4.6.1")).unwrap();
    assert!(matches!(b.source, LoadSource::Cache(_)), "{:?}", b.source);
    assert_eq!(a.techs.len(), b.techs.len());
    assert_eq!(a.loc.len(), b.loc.len());
    assert_eq!(
        b.techs.get("tech_cold_fusion_power").unwrap().cost,
        Some(2500.0)
    );
    assert_eq!(a.triggers.len(), b.triggers.len());

    // No save involved: any current cache will do.
    let c = load_cached(&game, dir.path(), None).unwrap();
    assert!(matches!(c.source, LoadSource::Cache(_)));

    // A save from another game version rebuilds.
    let d = load_cached(&game, dir.path(), Some("Some Other v9.9.9")).unwrap();
    match &d.source {
        LoadSource::Rebuilt { reason, .. } => {
            assert!(reason.contains("save game version changed"), "{reason}")
        }
        other => panic!("expected rebuild, got {other:?}"),
    }
    // Only one cache file is kept.
    let files: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".bin"))
        .collect();
    assert_eq!(files.len(), 1);

    // A corrupt cache file is rebuilt, not an error.
    std::fs::write(files[0].path(), b"garbage").unwrap();
    let e = load_cached(&game, dir.path(), Some("Some Other v9.9.9")).unwrap();
    assert!(matches!(e.source, LoadSource::Rebuilt { .. }));
}
