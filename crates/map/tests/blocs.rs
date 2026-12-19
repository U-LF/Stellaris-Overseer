//! The map's blocs (empires that fight together) and who defends whom, built from the
//! fixture saves against the installed game. The defending sides must be the Empires
//! view's war check exactly, every bloc must hold whole sides, and with your intel only
//! no bloc may use a link your intel doesn't show.
//! Skipped when no Stellaris install is found (set STELLARIS_GAME_PATH).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::Value;
use stellaris_gamedata::GameData;
use stellaris_map::fog::View;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn game() -> Option<&'static GameData> {
    static G: OnceLock<Option<GameData>> = OnceLock::new();
    G.get_or_init(|| {
        let p = std::env::var("STELLARIS_GAME_PATH")
            .ok()
            .map(PathBuf::from)
            .or_else(|| {
                stellaris_core::Config::resolve(Some(&root().join("stellaris-overseer.toml")))
                    .ok()
                    .and_then(|r| r.game_path)
            })
            .or_else(stellaris_core::paths::detect_game_path)
            .filter(|p| p.join("common/technology").is_dir())?;
        Some(GameData::load(&p).expect("game data"))
    })
    .as_ref()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn check(name: &str) -> Option<()> {
    let game = game()?;
    let save = stellaris_save::load_save(&root().join("tests/fixtures").join(name)).unwrap();
    let snap = stellaris_save::snapshot(&save, None).unwrap();
    let report = stellaris_export::build(&snap, game, &stellaris_export::ExportConfig::default());
    let g = stellaris_save::extract::galaxy::galaxy(&save, snap.player.country.0).unwrap();
    let me = snap.player.country.0.to_string();
    let maps = [View::All, View::Intel, View::Hidden].map(|v| {
        let t = stellaris_map::view_json(v, &g, &snap, &report, game).unwrap();
        serde_json::from_str::<Value>(&t).unwrap()
    });

    // the war check, as the Empires view shows it
    let e = report.empires.as_ref().expect("empires");
    let war: BTreeMap<String, Vec<String>> = e
        .groups
        .iter()
        .flat_map(|g| g.empires.iter())
        .filter_map(|c| {
            c.war.as_ref().map(|w| {
                (
                    c.id.to_string(),
                    w.enemies.iter().map(|j| j.id.to_string()).collect(),
                )
            })
        })
        .collect();

    for (key, d) in ["all", "intel", "off"].iter().zip(&maps) {
        let pol = &d["pol"];
        let defends = pol["defends"].as_object().unwrap();
        let blocs: Vec<BTreeSet<String>> = pol["blocs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| strs(&b["members"]).into_iter().collect())
            .collect();
        eprintln!(
            "{name} {key}: {} sides, {} blocs {:?}",
            defends.len(),
            blocs.len(),
            blocs.iter().map(BTreeSet::len).collect::<Vec<_>>()
        );
        // you, and everyone you could declare war on
        assert!(defends.contains_key(&me), "{name} {key}: no side for you");
        for t in war.keys() {
            assert!(defends.contains_key(t), "{name} {key}: no side for {t}");
        }
        let side = |t: &str| -> Vec<String> {
            defends[t]["side"]
                .as_array()
                .unwrap()
                .iter()
                .map(|j| j["id"].as_str().unwrap().to_string())
                .collect()
        };
        for (t, enemies) in &war {
            let s = side(t);
            assert_eq!(s[0], *t, "{name} {key}: {t} isn't first on its own side");
            if *key == "all" {
                // exactly the war check
                assert_eq!(&s, enemies, "{name}: {t}'s side differs from the war check");
            } else {
                // as far as your intel knows the links: never someone the war check leaves out
                for x in &s {
                    assert!(enemies.contains(x), "{name} {key}: {x} joins {t} unasked");
                }
            }
        }
        // a bloc holds whole sides, and each side lies in one bloc
        let mut seen = BTreeSet::new();
        for b in &blocs {
            assert!(b.len() > 1, "{name} {key}: a bloc of one");
            for m in b {
                assert!(seen.insert(m.clone()), "{name} {key}: {m} in two blocs");
            }
        }
        for t in defends.keys() {
            let s = side(t);
            if s.len() > 1 {
                assert!(
                    blocs.iter().any(|b| s.iter().all(|x| b.contains(x))),
                    "{name} {key}: {t}'s side is split across blocs"
                );
            }
        }
        for b in pol["blocs"].as_array().unwrap() {
            let members = strs(&b["members"]);
            assert_eq!(
                b["lead"].as_str(),
                Some(members[0].as_str()),
                "{name} {key}"
            );
            assert!(
                !strs(&b["ties"]).is_empty(),
                "{name} {key}: a bloc with no tie"
            );
        }
        // with your intel only, no bloc takes in an empire you haven't met
        if *key != "all" {
            for m in blocs.iter().flatten() {
                if *m != me {
                    assert_ne!(
                        d["empires"][m]["met"],
                        Value::Bool(false),
                        "{name} {key}: unmet {m} in a bloc"
                    );
                }
            }
        }
        if *key == "off" {
            assert!(
                blocs.iter().all(|b| b.contains(&me)),
                "{name}: blocs of hidden empires"
            );
        }
    }
    Some(())
}

#[test]
fn blocs_from_the_mid_game_save() {
    check("mid_2264_06_07.sav");
}

#[test]
fn blocs_from_a_new_game() {
    check("early_2200_new_start.sav");
}
