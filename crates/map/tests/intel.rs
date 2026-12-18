//! The map as far as the player's intel goes (wire control's "Other empires": intel / off),
//! built from the fixture saves against the installed game. The full map must not change,
//! the fogged ones must only use what the save says the player knows.
//! Skipped when no Stellaris install is found (set STELLARIS_GAME_PATH).

use std::collections::BTreeSet;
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

/// The full map as `build` writes it, and the three views as the server sends them.
fn views(name: &str) -> Option<(String, [String; 3])> {
    let game = game()?;
    let save = stellaris_save::load_save(&root().join("tests/fixtures").join(name)).unwrap();
    let snap = stellaris_save::snapshot(&save, None).unwrap();
    let report = stellaris_export::build(&snap, game, &stellaris_export::ExportConfig::default());
    let g = stellaris_save::extract::galaxy::galaxy(&save, snap.player.country.0).unwrap();
    assert!(
        g.sight.read,
        "{name}: the player's charted systems were not read"
    );
    let full = serde_json::to_string(&stellaris_map::build(&g, &snap, &report, game)).unwrap();
    let v = [View::All, View::Intel, View::Hidden]
        .map(|v| stellaris_map::view_json(v, &g, &snap, &report, game).unwrap());
    Some((full, v))
}

fn whole_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

fn ids(d: &Value) -> BTreeSet<u64> {
    d["systems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_u64().unwrap())
        .collect()
}

fn check(name: &str) -> Option<(Value, Value, Value)> {
    let (full, [all, intel, off]) = views(name)?;
    // "All" is the map as it always was, byte for byte
    assert_eq!(all, full, "{name}: the full map changed");
    let all: Value = serde_json::from_str(&all).unwrap();
    assert!(all.get("fog").is_none(), "{name}: the full map has fog");
    let every = ids(&all);
    let mut out = Vec::new();
    for (key, text) in [("intel", intel), ("off", off)] {
        let d: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(d["fog"]["view"].as_str(), Some(key), "{name}");
        // charted + unexplored = the galaxy; lanes only between charted systems
        let known = ids(&d);
        assert!(
            known.is_subset(&every),
            "{name} {key}: a system that isn't in the galaxy"
        );
        assert_eq!(
            known.len() + d["fog"]["unknown"].as_array().unwrap().len(),
            every.len(),
            "{name} {key}: charted and unexplored don't add up"
        );
        for s in d["systems"].as_array().unwrap() {
            for b in s["l"].as_array().unwrap() {
                assert!(
                    known.contains(&b.as_u64().unwrap()),
                    "{name} {key}: lane into unexplored space"
                );
            }
        }
        for w in d["links"].as_array().unwrap() {
            for e in ["a", "b"] {
                assert!(
                    known.contains(&w[e].as_u64().unwrap()),
                    "{name} {key}: wormhole into unexplored space"
                );
            }
        }
        for k in d["sx"].as_object().unwrap().keys() {
            assert!(
                known.contains(&k.parse().unwrap()),
                "{name} {key}: details of unexplored system {k}"
            );
        }
        for st in d["fog"]["stubs"].as_array().unwrap() {
            assert!(
                known.contains(&st[0].as_u64().unwrap()),
                "{name} {key}: stub from unexplored space"
            );
        }
        // other empires: an exact fleet power only from military intel 90, a word from 30
        let me = d["me_id"].as_str().unwrap();
        for (id, e) in d["empires"].as_object().unwrap() {
            if id == me || e.get("met").is_none() {
                continue;
            }
            let intel = e["intel"].as_i64().unwrap();
            let pw = e["pw"].as_str();
            match intel {
                i if i < 30 => assert_eq!(pw, Some("Unknown"), "{name} {key} {id}"),
                i if i < 90 => assert!(
                    matches!(
                        pw,
                        Some("Pathetic" | "Inferior" | "Equivalent" | "Superior" | "Overwhelming")
                    ),
                    "{name} {key} {id}: {pw:?} at intel {i}"
                ),
                _ => assert_eq!(pw, None, "{name} {key} {id}"),
            }
            if key == "off" {
                assert_eq!(e["met"], Value::Bool(false), "{name} off {id}: met");
                assert_eq!(
                    e["name"].as_str(),
                    Some(stellaris_map::fog::HIDDEN),
                    "{name} off {id}"
                );
            }
            // an empire you haven't met has no name anywhere on the map
            if e["met"] == Value::Bool(false) {
                if let Some(n) = all["empires"][id]["name"].as_str() {
                    assert!(!whole_word(&text, n), "{name} {key}: unmet {n} named");
                }
            }
        }
        // no other empire's tech
        assert!(
            d["can"].as_object().unwrap().keys().all(|k| k == me),
            "{name} {key}: other empires' techs shown"
        );
        out.push(d);
    }
    let off = out.pop().unwrap();
    let intel = out.pop().unwrap();
    Some((all, intel, off))
}

#[test]
fn intel_map_from_the_mid_game_save() {
    let Some((all, intel, off)) = check("mid_2264_06_07.sav") else {
        return;
    };
    assert!(
        ids(&intel).len() < ids(&all).len(),
        "nothing hidden in 2264"
    );
    assert_eq!(
        ids(&intel),
        ids(&off),
        "both fogged views chart the same systems"
    );
}

#[test]
fn intel_map_from_a_new_game() {
    let Some((all, intel, _)) = check("early_2200_new_start.sav") else {
        return;
    };
    // a new empire has charted its home systems and nothing else
    let n = ids(&intel).len();
    assert!((1..=10).contains(&n), "{n} systems charted in 2200");
    assert!(ids(&all).len() > 500);
    let me = intel["me_id"].as_str().unwrap();
    assert!(intel["systems"].as_array().unwrap().iter().any(|s| s["o"]
        .as_u64()
        .map(|o| o.to_string())
        .as_deref()
        == Some(me)));
}
