//! Records real saves. The fixtures always; with OVERSEER_HISTORY_SAVES set to a
//! folder, every save in it (into OVERSEER_HISTORY_OUT), printing what it took.

use std::path::{Path, PathBuf};
use std::time::Instant;

use stellaris_gamedata::GameData;
use stellaris_history::{capture, Added, FileRef, Store};
use stellaris_save::{find_saves, load_save};

fn game() -> Option<GameData> {
    let path = std::env::var_os("STELLARIS_GAME_PATH")
        .map(PathBuf::from)
        .or_else(stellaris_core::paths::detect_game_path)
        .filter(|p| p.join("common").is_dir())?;
    let cache = std::env::temp_dir().join("overseer-test-cache");
    stellaris_gamedata::cache::load_cached(&path, &cache, None).ok()
}

fn record(dir: &Path, out: &Path, game: &GameData) -> Vec<Store> {
    let mut stores: Vec<Store> = Vec::new();
    let mut files = find_saves(&[dir.to_path_buf()]);
    files.reverse();
    for f in files {
        let t = Instant::now();
        let save = match load_save(&f.path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{}: {e}", f.display_name());
                continue;
            }
        };
        let loaded = t.elapsed();
        let cap = capture(&save, game, None).unwrap();
        let read = t.elapsed() - loaded;
        let id = cap.campaign.clone().unwrap();
        let i = stores.iter().position(|s| s.id() == id).unwrap_or_else(|| {
            stores.push(Store::open(out, &id, "camp", &cap.save_name).unwrap());
            stores.len() - 1
        });
        let size = serde_json::to_string(&cap.point).unwrap().len();
        let before = std::fs::metadata(stores[i].path()).map_or(0, |m| m.len());
        let t = Instant::now();
        let what = stores[i].add(&FileRef::from(&save.info), cap).unwrap();
        eprintln!(
            "{} {what:?} load {loaded:.0?} read {read:.0?} write {:.0?} | figures {size}, file grew {}",
            f.display_name(),
            t.elapsed(),
            std::fs::metadata(stores[i].path()).unwrap().len() - before,
        );
    }
    stores
}

#[test]
fn fixtures_are_recorded() {
    let Some(game) = game() else {
        eprintln!("skipping: no game installed");
        return;
    };
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let out = tempfile::tempdir().unwrap();
    let stores = record(&dir, out.path(), &game);
    assert_eq!(stores.len(), 1, "both fixtures are the same campaign");
    let s = &stores[0];
    let line = s.line(None);
    assert_eq!(s.dates(&line), ["2200.01.01", "2264.06.07"]);
    assert_eq!(s.damaged, 0);
    let points = s.points(&line).unwrap();
    let me = &points[1].1.own[&0];
    assert!(!me.colonies.is_empty() && !me.fleets.is_empty() && !me.techs.is_empty());
    assert!(me.colonies.iter().all(|c| !c.name.is_empty()));
    assert!(points[1].1.empires.len() > 20);
    let events = s.events(&line);
    assert!(events.len() > 500);
    assert!(events.iter().all(|e| e.what != "event_year"));

    // read back and added again: nothing new
    let before = std::fs::read(s.path()).unwrap();
    let mut again = Store::of_folder(out.path(), "camp").remove(0);
    for f in find_saves(&[dir]) {
        assert!(again.knows(&FileRef::from(&f)));
        let save = load_save(&f.path).unwrap();
        let cap = capture(&save, &game, None).unwrap();
        assert_eq!(again.add(&FileRef::from(&f), cap).unwrap(), Added::Known);
    }
    assert_eq!(std::fs::read(s.path()).unwrap(), before);
}

#[test]
fn any_folder_is_recorded() {
    let (Ok(dir), Ok(out)) = (
        std::env::var("OVERSEER_HISTORY_SAVES"),
        std::env::var("OVERSEER_HISTORY_OUT"),
    ) else {
        return;
    };
    let game = game().expect("needs the game");
    for s in record(Path::new(&dir), Path::new(&out), &game) {
        let t = Instant::now();
        let line = s.line(None);
        eprintln!(
            "line {:?} (left out {}) in {:.1?}",
            s.dates(&line),
            line.left_out,
            t.elapsed()
        );
        for f in find_saves(&[PathBuf::from(&dir)]) {
            let l = s.line(Some(&FileRef::from(&f)));
            eprintln!(
                "  as {}: {:?} left out {}",
                f.display_name(),
                s.dates(&l),
                l.left_out
            );
        }
        eprintln!(
            "events {} file {} KB damaged {}",
            s.events(&line).len(),
            std::fs::metadata(s.path()).unwrap().len() / 1024,
            s.damaged
        );
        let t = Instant::now();
        s.points(&line).unwrap();
        eprintln!("points read in {:.1?}", t.elapsed());
        let t = Instant::now();
        Store::of_folder(Path::new(&out), "camp");
        eprintln!("opened in {:.1?}", t.elapsed());
    }
}
