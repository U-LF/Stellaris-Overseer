//! The fallen empires' record cards, built from the fixture saves against the installed game:
//! one for each empire the map's country may read, with nothing on them its intel would hide.
//! Skipped when no Stellaris install is found (set STELLARIS_GAME_PATH).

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

/// The map in each view: all, intel, off.
fn views(name: &str) -> Option<[Value; 3]> {
    let game = game()?;
    let save = stellaris_save::load_save(&root().join("tests/fixtures").join(name)).unwrap();
    let snap = stellaris_save::snapshot(&save, None).unwrap();
    let report = stellaris_export::build(&snap, game, &stellaris_export::ExportConfig::default());
    let g = stellaris_save::extract::galaxy::galaxy(&save, snap.player.country.0).unwrap();
    let of = |v: View| {
        let s = stellaris_map::view_json(v, &g, &snap, &report, game).unwrap();
        serde_json::from_str(&s).unwrap()
    };
    Some([of(View::All), of(View::Intel), of(View::Hidden)])
}

fn cards(d: &Value) -> &Vec<Value> {
    d["fallen"].as_array().unwrap()
}

/// Every sentence on a card.
fn texts<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
    match v {
        Value::String(s) => out.push(s),
        Value::Array(a) => a.iter().for_each(|x| texts(x, out)),
        Value::Object(o) => o
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "base" | "mood" | "tone" | "icon" | "pic"))
            .for_each(|(_, x)| texts(x, out)),
        _ => {}
    }
}

fn check(name: &str) {
    let Some([all, intel, off]) = views(name) else {
        return;
    };
    let pictures = game().unwrap().game_path.join("gfx/event_pictures");
    assert!(cards(&off).is_empty(), "hidden empires have no card");

    let count = all["empires"]
        .as_object()
        .unwrap()
        .values()
        .filter(|e| e["kind"] == "fallen_empire" || e["kind"] == "awakened_fallen_empire")
        .count();
    assert!(count > 0);
    assert_eq!(cards(&all).len(), count, "one card for each on the map");
    let mut kinds = std::collections::BTreeSet::new();
    for f in cards(&all).iter().chain(cards(&intel)) {
        let who = f["name"].as_str().unwrap();
        let base = f["base"].as_str().unwrap();
        kinds.insert(base.to_string());
        assert_ne!(base, "other", "{who}: its kind is known");
        assert!(["calm", "angry", "awake"].contains(&f["mood"].as_str().unwrap()));
        let pic = f["pic"].as_str().unwrap();
        assert!(
            pictures.join(format!("{pic}.dds")).is_file(),
            "{who}: the game has no picture {pic}"
        );

        // the front: three meters, one rule, and the two lines about waking
        let meters = f["meters"].as_array().unwrap();
        assert_eq!(meters.len(), 3, "{who}");
        assert!(meters.iter().all(|m| m["n"].as_u64().unwrap() <= 5));
        assert!(!f["rule"]["text"].as_str().unwrap().is_empty(), "{who}");
        assert_eq!(f["short"].as_array().unwrap().len(), 2, "{who}");

        // the waking tab says the same as the front, and never that one can't wake before a year
        let (w, early) = (&f["wake"], &f["wake"]["early"]);
        assert_eq!(w["big"].as_array().unwrap().len(), 2, "{who}");
        let word = early["w"].as_str().unwrap();
        assert!(["YES", "HARDLY", "NO"].contains(&word), "{who}: {word}");
        assert_eq!(f["short"][1]["v"], early["line"], "{who}");
        assert!(!w["then"].as_array().unwrap().is_empty(), "{who}");
        if base == "machine" {
            assert_eq!(
                (word, w["big"][0].as_str()),
                ("NO", Some("NEVER")),
                "it only wakes for the Contingency"
            );
        } else {
            assert_eq!(f["short"][0]["b"], "From 2425", "{who}");
            assert_eq!(w["big"][0], "2425", "{who}");
            assert_eq!(w["checks"][0]["ok"], false, "{who}: the year hasn't come");
        }
        if base == "spiritualist" {
            assert_eq!(word, "YES", "a ruined Holy World wakes them any year");
        }

        // the last tab always covers an order or why there is none, a fight and how they treat others
        let back = f["back"].as_array().unwrap();
        let has = |t: &str| back.iter().any(|n| n["t"] == t);
        assert!(
            has("In a fight") && (has("How they treat others") || has("How it treats others")),
            "{who}"
        );
        assert!(
            has("If you refuse") || has("No orders for now") || has("No more orders"),
            "{who}"
        );
        assert!(
            base == "xenophobe" || f["nogo"].as_array().unwrap().is_empty(),
            "{who}: only xenophobes mind their border"
        );

        let mut t = Vec::new();
        texts(f, &mut t);
        for s in t {
            assert!(!s.trim().is_empty(), "{who}: an empty line");
            assert!(
                !s.contains("opinion_") && !s.contains("personality_") && !s.contains('$'),
                "{who}: a raw key in {s:?}"
            );
            assert!(
                !s.contains("can’t wake before"),
                "{who}: something can always wake one sooner"
            );
            assert!(!s.contains("  ") && !s.contains(".."), "{who}: {s:?}");
        }
    }
    assert!(
        kinds.contains("xenophobe") && kinds.contains("machine"),
        "{kinds:?}"
    );
    // of the three that answer a crisis one is chosen, so each has a third of the 75 in 100
    let early = |base: &str| {
        cards(&all)
            .iter()
            .find(|f| f["base"] == base)
            .and_then(|f| f["wake"]["early"]["line"].as_str())
            .unwrap()
    };
    for base in ["materialist", "xenophile", "hive_war"] {
        assert!(early(base).contains("about 1 in 4"), "{}", early(base));
    }
    // only the hive fragment that leads depends on the guards at Last Thought
    let guarded = |f: &&Value| {
        f["wake"]["odds"]
            .as_str()
            .is_some_and(|o| o.contains("Destroy the guards at Last Thought"))
    };
    let lead: Vec<&Value> = cards(&all).iter().filter(guarded).collect();
    assert_eq!(lead.len(), 1);
    assert!(lead[0]["base"].as_str().unwrap().starts_with("hive"));

    // limited to intel: only the ones met, and none of what the game keeps secret
    for f in cards(&intel) {
        let id = f["id"].to_string();
        assert_eq!(
            intel["empires"][&id]["met"], true,
            "only empires you have met"
        );
        let s = f.to_string();
        assert!(
            !f["meters"][0]["v"].as_str().unwrap().contains("yours"),
            "its fleet is a word, not a number"
        );
        assert!(!s.contains("of their people are slaves"), "its pops");
        assert!(
            !s.contains("In this game it turns on everyone"),
            "the machine's secret roll"
        );
        assert!(!s.contains("Another piece leads"), "which fragment wakes");
    }
}

#[test]
fn cards_from_the_mid_game_save() {
    check("mid_2264_06_07.sav");
}

#[test]
fn cards_from_a_new_game() {
    check("early_2200_new_start.sav");
}
