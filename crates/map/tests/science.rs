//! The Science layer on real saves, against the installed game (skipped without one): every
//! number and sentence of a find, its card and the plan has to agree with the others.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::Value;
use stellaris_gamedata::GameData;
use stellaris_map::fog::View;
use stellaris_map::science::facts::{facts, Fact};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn game() -> Option<&'static GameData> {
    static G: OnceLock<Option<GameData>> = OnceLock::new();
    G.get_or_init(|| {
        let p = match std::env::var("STELLARIS_GAME_PATH") {
            Ok(p) => PathBuf::from(p),
            Err(_) => {
                stellaris_core::Config::resolve(Some(&root().join("stellaris-overseer.toml")))
                    .ok()
                    .and_then(|r| r.game_path)
                    .or_else(stellaris_core::paths::detect_game_path)?
            }
        };
        p.join("common/technology")
            .is_dir()
            .then(|| GameData::load(&p).expect("game data"))
    })
    .as_ref()
}

fn sci(name: &str, view: View) -> Option<Value> {
    sci_of(name, None, view)
}

fn sci_of(name: &str, country: Option<u64>, view: View) -> Option<Value> {
    let game = game()?;
    let path = root().join("tests/fixtures").join(name);
    if !path.is_file() {
        return None;
    }
    let save = stellaris_save::loader::load_save(&path).unwrap();
    let snap = stellaris_save::snapshot(&save, country).unwrap();
    let report = stellaris_export::build(&snap, game, &stellaris_export::ExportConfig::default());
    let g = stellaris_save::extract::galaxy::galaxy(&save, snap.player.country.0).unwrap();
    let j = stellaris_map::view_json(view, &g, &snap, &report, game).unwrap();
    let v: Value = serde_json::from_str(&j).unwrap();
    Some(v["sci"].clone())
}

const SAVES: &[&str] = &["mid_2264_06_07.sav", "early_2200_new_start.sav"];

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// Every sentence of a value, with where it stands.
fn sentences(v: &Value, at: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::String(x) => out.push((at.to_string(), x.clone())),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, x)| sentences(x, &format!("{at}[{i}]"), out)),
        Value::Object(o) => o
            .iter()
            .for_each(|(k, x)| sentences(x, &format!("{at}.{k}"), out)),
        _ => {}
    }
}

/// All the ways a layer can contradict itself; empty when it doesn't.
fn faults(v: &Value) -> Vec<String> {
    let mut bad = Vec::new();
    let t0 = v["t0"].as_f64().unwrap();
    let year = |m: f64| (t0 + m / 12.0).floor() as i64;
    let crew = arr(&v["crew"]);
    let finds: BTreeMap<&str, &Value> = arr(&v["finds"]).iter().map(|f| (s(&f["id"]), f)).collect();
    if finds.len() != arr(&v["finds"]).len() {
        bad.push("two finds share an id".into());
    }

    for (id, f) in &finds {
        let st = s(&f["st"]);
        let open: Vec<&Value> = arr(&f["miss"])
            .iter()
            .filter(|m| m["ok"] == Value::Bool(false))
            .collect();
        match st {
            "now" => {
                if !open.is_empty() || !s(&f["need"]).is_empty() {
                    bad.push(format!("{id}: can be done now, and still needs something"));
                }
                if !f["why"].is_null() {
                    bad.push(format!("{id}: can be done now, and says why not"));
                }
            }
            "unlock" if open.is_empty() => bad.push(format!("{id}: locked, but needs nothing")),
            "no" if f["why"].is_null() => bad.push(format!("{id}: can't be done, and no reason")),
            "unlock" | "no" => {}
            _ => bad.push(format!("{id}: state {st}")),
        }
        if st == "now" && f["ship"] == Value::Bool(true) && f["sys"].is_null() && f["k"] != "proj" {
            bad.push(format!("{id}: a ship has to go nowhere"));
        }
        if s(&f["line"]).is_empty() {
            bad.push(format!("{id}: says nothing about itself"));
        }
        // the road leads to the find, and what is done comes before what isn't
        let road = arr(&f["road"]["s"]);
        if road.iter().filter(|x| x["me"] == Value::Bool(true)).count() != 1 {
            bad.push(format!("{id}: isn't on its own road once"));
        }
        let ranks: Vec<i64> = road.iter().map(|x| x["st"].as_i64().unwrap()).collect();
        if ranks.windows(2).any(|w| w[1] == 2 && w[0] != 2) {
            bad.push(format!("{id}: a finished part follows an unfinished one"));
        }
    }

    let plans = arr(&v["plan"]);
    for (mode, p) in plans.iter().enumerate() {
        let mut seen: BTreeMap<&str, i64> = BTreeMap::new();
        for l in arr(&p["lanes"]) {
            let c = l["c"].as_u64().unwrap() as usize;
            let name = s(&crew[c]["s"]);
            let mut low = 0.0;
            for x in arr(&l["s"]) {
                let (a, b) = (x["a"].as_f64().unwrap(), x["b"].as_f64().unwrap());
                if a < low - 0.11 || b < a {
                    bad.push(format!("plan {mode}: {name} is in two places at {a}"));
                }
                low = b;
                let Some(id) = x["f"].as_str() else { continue };
                let Some(f) = finds.get(id) else {
                    bad.push(format!("plan {mode}: {id} doesn't exist"));
                    continue;
                };
                if f["st"] != "now" {
                    bad.push(format!("plan {mode}: {id} can't be done yet"));
                }
                if f["trap"]["skip"] == Value::Bool(true) {
                    bad.push(format!("plan {mode}: {id} is a trap"));
                }
                if x["part"] != "starts it" {
                    if seen.insert(id, year(b)).is_some() {
                        bad.push(format!("plan {mode}: {id} is done twice"));
                    }
                    let done = p["who"][id]["done"].as_i64();
                    if done != Some(year(b)) {
                        bad.push(format!(
                            "plan {mode}: {id} ends in {} on the timeline, {done:?} on its card",
                            year(b)
                        ));
                    }
                }
            }
            let ups = arr(&l["ups"]);
            let mut last = crew[c]["l"].as_i64().unwrap();
            for u in ups {
                let n = u[0].as_i64().unwrap();
                if n != last + 1 {
                    bad.push(format!(
                        "plan {mode}: {name} jumps from level {last} to {n}"
                    ));
                }
                last = n;
            }
        }

        for (id, w) in p["who"].as_object().unwrap() {
            let f = finds[id.as_str()];
            let rows = arr(&w["rows"]);
            let cant: Vec<&str> = arr(&w["cant"]).iter().map(|x| s(&x[0])).collect();
            let can: Vec<&str> = rows
                .iter()
                .map(|r| s(&crew[r["c"].as_u64().unwrap() as usize]["s"]))
                .collect();
            for n in &can {
                if cant.contains(n) {
                    bad.push(format!("{id}: {n} can and can't"));
                }
            }
            if !rows.is_empty() && f["st"] != "now" {
                bad.push(format!("{id}: somebody is sent to what isn't open"));
            }
            if f["st"] == "now"
                && f["ship"] == Value::Bool(true)
                && !f["sys"].is_null()
                && can.len() + cant.len() != crew.len()
            {
                bad.push(format!("{id}: somebody is left out"));
            }
            // "needs level 5, and Sophie is level 3"
            for x in arr(&w["cant"]) {
                let t = s(&x[1]);
                if let Some(rest) = t.strip_prefix("This dig needs level ") {
                    let n: i64 = rest.split(',').next().unwrap().parse().unwrap();
                    let c = crew.iter().find(|c| c["s"] == x[0]).unwrap();
                    let l = c["l"].as_i64().unwrap();
                    if n <= l {
                        bad.push(format!("{id}: level {l} is too low for level {n}"));
                    }
                    if !t.contains(&format!("is level {l}.")) {
                        bad.push(format!("{id}: the wrong level in \"{t}\""));
                    }
                }
            }
            let chips: Vec<&str> = rows
                .iter()
                .map(|r| s(&r["chip"]))
                .filter(|c| !c.is_empty())
                .collect();
            let pair =
                chips.len() == 2 && chips.contains(&"Starts it") && chips.contains(&"Finishes it");
            if chips.len() > 1 && !pair {
                bad.push(format!("{id}: two people get it in the plan"));
            }
            for r in rows {
                let path = arr(&r["path"]);
                if path.len() as u64 != r["j"].as_u64().unwrap() + 1 {
                    bad.push(format!("{id}: the way isn't as long as it says"));
                }
                if path.last() != Some(&f["sys"]) {
                    bad.push(format!("{id}: the way leads elsewhere"));
                }
                if r["all"]
                    .as_f64()
                    .is_some_and(|a| a + 0.11 < r["go"].as_f64().unwrap())
                {
                    bad.push(format!("{id}: done before the ship is there"));
                }
            }
            // the table's first line is the same trip as the row above it
            let fast = arr(&w["fast"]);
            if let Some(b) = fast.first() {
                let who = rows.iter().find(|r| {
                    s(&b["n"]).contains(s(&crew[r["c"].as_u64().unwrap() as usize]["s"]))
                });
                if who.and_then(|r| r["all"].as_f64()) != b["v"].as_f64() {
                    bad.push(format!(
                        "{id}: \"{}\" takes {} there and not above",
                        s(&b["n"]),
                        b["v"]
                    ));
                }
            }
            for x in fast {
                let (k, val, base) = (
                    s(&x["k"]),
                    x["v"].as_f64().unwrap(),
                    fast[0]["v"].as_f64().unwrap(),
                );
                if k == "y" && val > base || k == "n" && val < base - 1.0 {
                    bad.push(format!(
                        "{id}: \"{}\" is marked the wrong way round",
                        s(&x["n"])
                    ));
                }
                if s(&x["n"]).contains("in the plan") && x["y"] != w["done"] {
                    bad.push(format!(
                        "{id}: the plan's year is {} and {}",
                        x["y"], w["done"]
                    ));
                }
            }
            if let (Some(d), true) = (w["done"].as_i64(), s(&w["lead"]).contains("done ")) {
                if !s(&w["lead"]).ends_with(&format!("done {d}")) {
                    bad.push(format!(
                        "{id}: the list says \"{}\", the plan {d}",
                        s(&w["lead"])
                    ));
                }
            }
        }
        // whoever the plan gives something to can do it, or the card says what they wait for
        for l in arr(&p["lanes"]) {
            let c = l["c"].as_u64().unwrap();
            let name = s(&crew[c as usize]["s"]);
            for x in arr(&l["s"])
                .iter()
                .filter(|x| s(&x["part"]) != "finishes it")
            {
                let Some(w) = x["f"].as_str().map(|f| &p["who"][f]) else {
                    continue;
                };
                let row = arr(&w["rows"]).iter().any(|r| r["c"].as_u64() == Some(c));
                let waits = arr(&w["cant"])
                    .iter()
                    .any(|k| s(&k[0]) == name && s(&k[1]).contains("The plan waits"));
                if !row && !waits {
                    bad.push(format!(
                        "plan {mode}: {name} does {}, and its card says they can't",
                        x["n"]
                    ));
                }
            }
        }
        for f in finds.values().filter(|f| f["st"] == "now") {
            if p["who"][s(&f["id"])].is_null() {
                bad.push(format!("{}: nothing about who does it", s(&f["id"])));
            }
        }
    }

    let mut prized = BTreeSet::new();
    for p in arr(&v["prizes"]) {
        match finds.get(s(&p["f"])) {
            None => bad.push(format!("a prize without a find: {}", p["f"])),
            Some(_) if !prized.insert(s(&p["f"])) => bad.push(format!("{} twice", p["f"])),
            Some(_) => {}
        }
    }
    let r = &v["rift"];
    if !r.is_null() {
        for id in arr(&r["doors"])
            .iter()
            .chain(arr(&r["rungs"]).iter().flat_map(|x| arr(&x[1])))
            .chain([&r["split"], &r["throne"]])
            .filter_map(Value::as_str)
        {
            if !finds.contains_key(id) {
                bad.push(format!("the rifts name {id}, which doesn't exist"));
            }
        }
    }

    // ---- what the words themselves must not do
    let mut all = Vec::new();
    sentences(v, "", &mut all);
    for (at, t) in &all {
        let key = [
            ".id", ".f", ".img", ".icon", ".ri", ".i", ".k", ".st", ".doors", ".rungs", ".split",
            ".throne", ".need", ".grp",
        ];
        if key.iter().any(|k| {
            let last = at.rsplit(['.']).next().unwrap_or("");
            last.split('[').next().unwrap_or("") == &k[1..]
        }) || at.contains(".cost")
            || at.contains(".who.") && at.ends_with(".k")
        {
            continue;
        }
        for w in [
            "  ",
            " ,",
            "..",
            "$",
            "§",
            "£",
            "undefined",
            "NaN",
            "inf ",
            " – ",
            "—",
            "_",
            "{",
            "}",
            " .",
            ". .",
            " 0 jumps",
        ] {
            // a name in the game may trail off
            if t.replace("...", "").contains(w) {
                bad.push(format!("{at}: {w:?} in {t:?}"));
            }
        }
        if t.trim() != t {
            bad.push(format!("{at}: loose spaces in {t:?}"));
        }
    }
    bad
}

#[test]
fn nothing_contradicts_anything_else() {
    for name in SAVES {
        for view in [View::All, View::Intel, View::Hidden] {
            let Some(v) = sci(name, view) else { return };
            let bad = faults(&v);
            assert!(bad.is_empty(), "{name} {view:?}:\n{}", bad.join("\n"));
        }
    }
}

/// The same on saves of your own: `SCIENCE_SAVES="a.sav;b.sav@3"`, with a country after the @.
#[test]
fn nor_on_other_saves() {
    let Ok(list) = std::env::var("SCIENCE_SAVES") else {
        return;
    };
    let mut bad = Vec::new();
    for x in list.split(';').filter(|x| !x.is_empty()) {
        let (path, c) = match x.split_once('@') {
            Some((p, c)) => (p, c.parse().ok()),
            None => (x, None),
        };
        for view in [View::All, View::Intel, View::Hidden] {
            let Some(v) = sci_of(path, c, view) else {
                continue;
            };
            let n = arr(&v["finds"]).len();
            let f = faults(&v);
            eprintln!("{x} {view:?}: {n} finds, {} faults", f.len());
            bad.extend(f.into_iter().map(|b| format!("{x} {view:?} {b}")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The check above has to notice each kind of fault, or it proves nothing.
#[test]
fn the_check_finds_planted_faults() {
    let Some(v) = sci(SAVES[0], View::All) else {
        return;
    };
    let id = |st: &str, dig: bool| {
        let i = arr(&v["finds"]).iter().position(|f| {
            f["st"] == st
                && (!dig
                    || f["k"] == "dig"
                        && !arr(&v["plan"][0]["who"][s(&f["id"])]["fast"]).is_empty())
        });
        i.unwrap()
    };
    let (now, no) = (id("now", true), id("no", false));
    let name = s(&v["finds"][now]["id"]).to_string();
    let plant = |edit: &dyn Fn(&mut Value)| {
        let mut w = v.clone();
        edit(&mut w);
        faults(&w).len()
    };
    let lane = (0..arr(&v["plan"][0]["lanes"]).len())
        .find(|i| arr(&v["plan"][0]["lanes"][*i]["s"]).len() > 1)
        .unwrap();
    for (what, n) in [
        (
            "a wrong year on the card",
            plant(&|w| w["plan"][0]["who"][&name]["done"] = 1.into()),
        ),
        ("no reason", plant(&|w| w["finds"][no]["why"] = Value::Null)),
        (
            "two places at once",
            plant(&|w| w["plan"][0]["lanes"][lane]["s"][1]["a"] = 0.0.into()),
        ),
        (
            "another trip time",
            plant(&|w| w["plan"][0]["who"][&name]["fast"][0]["v"] = 1.0.into()),
        ),
        (
            "left-over game code",
            plant(&|w| w["finds"][now]["line"] = "§Yx$KEY$".into()),
        ),
        (
            "a plan for somebody who can't",
            plant(&|w| {
                let f = s(&w["plan"][0]["lanes"][lane]["s"][0]["f"]).to_string();
                w["plan"][0]["who"][&f]["rows"] = Value::Array(Vec::new());
            }),
        ),
        (
            "a prize of nothing",
            plant(&|w| w["prizes"][0]["f"] = "d999999".into()),
        ),
        (
            "open and locked",
            plant(&|w| w["finds"][now]["st"] = "unlock".into()),
        ),
        (
            "a wrong way",
            plant(&|w| w["plan"][0]["who"][&name]["rows"][0]["j"] = 99.into()),
        ),
    ] {
        assert!(n > 0, "not noticed: {what}");
    }
}

/// With your intel only, the layer knows nothing the full one doesn't, and hides what others found.
#[test]
fn intel_only_takes_away() {
    for name in SAVES {
        let (Some(all), Some(intel)) = (sci(name, View::All), sci(name, View::Intel)) else {
            return;
        };
        let ids = |v: &Value| -> BTreeSet<String> {
            arr(&v["finds"])
                .iter()
                .map(|f| s(&f["id"]).to_string())
                .collect()
        };
        let (a, i) = (ids(&all), ids(&intel));
        assert!(
            i.is_subset(&a),
            "{:?}",
            i.difference(&a).collect::<Vec<_>>()
        );
        assert!(arr(&intel["finds"])
            .iter()
            .all(|f| f["k"] != "anom" || f["st"] != "no" || s(&f["grp"]).is_empty()));
        // what can be done now stays the same: it is what the empire has found itself
        let now = |v: &Value| -> BTreeSet<String> {
            arr(&v["finds"])
                .iter()
                .filter(|f| f["st"] == "now")
                .map(|f| s(&f["id"]).to_string())
                .collect()
        };
        assert_eq!(now(&all), now(&intel), "{name}");
    }
}

/// The built-in facts name only things the game has, and keep to their own rules.
#[test]
fn the_facts_fit_the_game() {
    let Some(g) = game() else { return };
    let f = facts();
    let d = &g.science;
    let mut bad: Vec<String> = Vec::new();
    let mut check = |kind: &str, l: &BTreeMap<String, Fact>, has: &dyn Fn(&str) -> bool| {
        for (k, x) in l {
            if !has(k) {
                bad.push(format!("{kind} {k}: not in the game"));
            }
            if x.w > 4 || x.line.is_empty() || x.line.chars().count() > 110 {
                bad.push(format!("{kind} {k}: rating or line"));
            }
            for p in &x.pays {
                let ok = match p.t.as_str() {
                    "relic" => d.relics.contains_key(&p.k),
                    "tech" => g.techs.get(&p.k).is_some(),
                    "lump" => p.months.is_some() && !p.r.is_empty(),
                    "amount" | "month" => p.n.is_some() && !p.r.is_empty(),
                    "buff" | "other" => !p.s.is_empty(),
                    _ => false,
                };
                if !ok {
                    bad.push(format!("{kind} {k}: {p:?}"));
                }
                if p.c.is_some_and(|c| !(0.0..=1.0).contains(&c)) {
                    bad.push(format!("{kind} {k}: chance {:?}", p.c));
                }
                if let Some([a, b]) = p.n.or(p.months) {
                    if a > b {
                        bad.push(format!("{kind} {k}: {a} to {b}"));
                    }
                }
            }
            if let Some(n) = &x.next {
                if !d.sites.contains_key(n) {
                    bad.push(format!("{kind} {k}: leads to {n}"));
                }
            }
            if x.pick.iter().filter(|p| p.2).count() > 1 {
                bad.push(format!("{kind} {k}: two answers to take"));
            }
        }
    };
    check("dig", &f.digs, &|k| d.sites.contains_key(k));
    check("anomaly", &f.anomalies, &|k| d.anomalies.contains_key(k));
    check("rift", &f.rifts, &|k| d.rifts.contains_key(k));
    check("action", &f.actions, &|k| d.actions.contains_key(k));
    check("relic", &f.relics, &|k| d.relics.contains_key(k));
    // some projects are built from inline scripts, which only the game can list
    check("project", &f.projects, &|_| true);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // and nothing in the game is without a fact, but the placeholder
    let none: Vec<&String> = d
        .sites
        .keys()
        .filter(|k| !f.digs.contains_key(*k))
        .collect();
    assert_eq!(none, ["random"]);
    assert!(d.anomalies.keys().all(|k| f.anomalies.contains_key(k)));
    assert!(d.relics.keys().all(|k| f.relics.contains_key(k)));
}

/// The numbers the arithmetic rests on, as the 4.6 game files have them.
#[test]
fn the_rules_match_the_game_files() {
    let Some(g) = game() else { return };
    let r = stellaris_map::science::sim::Rules::new(&g.world.defines, &g.science.anomaly_days);
    assert_eq!((r.die, r.score, r.roll_months), ((1, 10), 14.0, 3.0));
    assert_eq!(
        (r.post, r.seat, r.stage_xp, r.anomaly_xp),
        (5.0, 5.0, 75.0, 50.0)
    );
    assert_eq!(
        (r.old, r.old_inc, r.very_old, r.very_old_inc),
        (80.0, 0.002, 1.2, 0.02)
    );
    assert_eq!(r.anomaly_days.len(), 19);
    let t = &g.science.traits;
    let clues = |f: &Vec<(String, f64)>| {
        f.iter()
            .find(|x| x.0 == "ship_archaeological_site_clues_add")
            .map(|x| x.1)
    };
    assert_eq!(
        clues(&t["leader_trait_science_communicator"].council),
        Some(1.0)
    );
    assert_eq!(
        clues(&t["leader_trait_academic_dig_site_expert"].ship),
        Some(1.0)
    );
}
