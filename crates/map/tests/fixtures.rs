//! The galaxy map built from the fixture saves against the installed game: the shapes the
//! map page relies on, and no raw game keys in the words it shows.
//! Skipped when no Stellaris install is found (set STELLARIS_GAME_PATH).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::Value;
use stellaris_gamedata::GameData;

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

fn brief(name: &str) -> Option<Value> {
    let game = game()?;
    let save = stellaris_save::load_save(&root().join("tests/fixtures").join(name)).unwrap();
    let snap = stellaris_save::snapshot(&save, None).unwrap();
    let report = stellaris_export::build(&snap, game, &stellaris_export::ExportConfig::default());
    let g = stellaris_save::extract::galaxy::galaxy(&save, snap.player.country.0).unwrap();
    Some(serde_json::to_value(stellaris_map::build(&g, &snap, &report, game)).unwrap())
}

fn area2(p: &[Value]) -> f64 {
    let pt = |v: &Value| (v[0].as_f64().unwrap(), v[1].as_f64().unwrap());
    (0..p.len())
        .map(|i| {
            let (a, b) = (pt(&p[i]), pt(&p[(i + 1) % p.len()]));
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// Every string under a key the page shows as words.
fn words<'a>(v: &'a Value, key: &str, out: &mut Vec<(String, &'a str)>) {
    const TEXT: &[&str] = &[
        "facts",
        "do",
        "why",
        "one",
        "title",
        "label",
        "note",
        "when",
        "odds",
        "act",
        "verdict_why",
        "gives",
        "risk",
        "quirk",
        "what",
        "card",
        "worm",
        "lgate",
        "gateway",
        "short",
        "vs",
        "how",
        "name",
        "goal",
        "since",
        "date",
        "kind_name",
    ];
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                words(x, k, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| words(x, key, out)),
        Value::String(s) if TEXT.contains(&key) => out.push((key.to_string(), s)),
        _ => {}
    }
}

fn check(name: &str) {
    let Some(d) = brief(name) else { return };
    let systems = d["systems"].as_array().unwrap();
    assert!(systems.len() > 100, "{name}: {} systems", systems.len());
    let ids: BTreeSet<u64> = systems.iter().map(|s| s["id"].as_u64().unwrap()).collect();
    assert_eq!(ids.len(), systems.len(), "{name}: duplicate system ids");
    // lanes join known systems, both ways
    let mut lanes = BTreeSet::new();
    for s in systems {
        let a = s["id"].as_u64().unwrap();
        for b in s["l"].as_array().unwrap() {
            let b = b.as_u64().unwrap();
            assert!(ids.contains(&b), "{name}: lane to unknown system {b}");
            lanes.insert((a, b));
        }
    }
    assert!(
        lanes.iter().all(|&(a, b)| lanes.contains(&(b, a))),
        "{name}: one-way lane"
    );
    // the shown empire is "you", owns space and every owner is listed
    let me = d["me_id"].as_str().unwrap();
    assert_eq!(d["you"]["id"].as_str(), Some(me));
    assert_eq!(d["empires"][me]["level"].as_str(), Some("you"));
    assert!(systems
        .iter()
        .any(|s| s["o"].as_u64().map(|o| o.to_string()).as_deref() == Some(me)));
    for s in systems {
        if let Some(o) = s["o"].as_u64() {
            assert!(
                d["empires"].get(o.to_string()).is_some(),
                "{name}: owner {o} not listed"
            );
        }
    }
    // cells and gap fills wind the same way, or the territory shows holes
    for s in systems {
        if let Some(c) = s["cell"].as_array() {
            assert!(
                area2(c) > 0.0,
                "{name}: cell of {} winds the wrong way",
                s["id"]
            );
        }
    }
    for f in d["fills"].as_array().unwrap() {
        assert!(
            area2(f["p"].as_array().unwrap()) > 0.0,
            "{name}: fill winds the wrong way"
        );
    }
    // events, moves and the timeline point at real things
    let ev: Vec<&str> = d["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ev.iter().collect::<BTreeSet<_>>().len(),
        ev.len(),
        "{name}: duplicate events"
    );
    for e in d["events"].as_array().unwrap() {
        for s in e["spots"].as_array().into_iter().flatten() {
            assert!(
                ids.contains(&s["sys"].as_u64().unwrap()),
                "{name}: event spot off the map"
            );
        }
    }
    let mv: Vec<&str> = d["moves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        mv.iter().collect::<BTreeSet<_>>().len(),
        mv.len(),
        "{name}: duplicate moves"
    );
    for t in d["timeline"].as_array().unwrap() {
        if let Some(r) = t["ref"].as_str() {
            assert!(
                mv.contains(&r) || ev.contains(&r),
                "{name}: timeline points at {r}"
            );
        }
    }
    for k in ["khan", "raids", "voidworms"] {
        if let Some(e) = d["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == k)
        {
            assert!(
                e["odds"].as_str().is_some_and(|o| !o.is_empty()),
                "{name}: {k} has no odds"
            );
        }
    }
    assert!(d["prices"]["energy"].as_f64().unwrap() > 0.0);
    // no raw game keys or script markup in anything the page shows as words
    let mut w = Vec::new();
    words(&d, "", &mut w);
    assert!(w.len() > 50, "{name}: only {} texts", w.len());
    let bad: Vec<_> = w
        .iter()
        .filter(|(_, s)| {
            s.contains("tech_")
                || s.contains('$')
                || s.contains('§')
                || s.contains('@')
                || s.contains("£")
        })
        .collect();
    assert!(bad.is_empty(), "{name}: raw keys in texts: {bad:?}");

    // marauders are empires (they have diplomacy), so they are never listed as monsters
    let list = |k: &str| d[k].as_array().cloned().unwrap_or_default();
    for c in list("creatures") {
        assert_ne!(
            c["type"], "dormant_marauders",
            "{name}: marauder clan among monsters"
        );
    }
    for c in list("marauders") {
        assert_eq!(
            c["type"], "dormant_marauders",
            "{name}: {} among clans",
            c["name"]
        );
    }
    // fleet power is warships only, as the game counts it: starbases and platforms apart
    for c in list("creatures").iter().chain(&list("marauders")) {
        let sum = |station: bool| -> f64 {
            c["fleets"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| f["station"].as_bool().unwrap_or(false) == station)
                .map(|f| f["power"].as_f64().unwrap())
                .sum()
        };
        let near = |a: f64, b: f64| (a - b).abs() <= 0.01 * a.abs().max(1.0);
        assert!(
            near(c["power"].as_f64().unwrap(), sum(false)),
            "{name}: {} power",
            c["name"]
        );
        assert!(
            near(c["stations"].as_f64().unwrap_or(0.0), sum(true)),
            "{name}: {} stations",
            c["name"]
        );
    }
}

#[test]
fn map_from_the_mid_game_save() {
    check("mid_2264_06_07.sav");
}

#[test]
fn map_from_a_new_game() {
    check("early_2200_new_start.sav");
}
