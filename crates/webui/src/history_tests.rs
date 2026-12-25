use super::*;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn history(dir: &Path, saves: &Path, record: bool) -> History {
    History {
        dir: dir.to_path_buf(),
        record,
        save_dirs: vec![saves.to_path_buf()],
        state: Mutex::default(),
    }
}

/// The dashboard's state for a save, or None without a game to read names from.
fn bundle(save: &Path) -> Option<Bundle> {
    let cfg = stellaris_core::Config::default().resolve_with(None, Path::new("."));
    if cfg.game_path.is_none() {
        eprintln!("skipping: no game installed");
        return None;
    }
    Some(super::super::build(&cfg, &super::super::file_info(save).unwrap(), None).unwrap())
}

fn build_for(save: &Path, country: u64) -> Bundle {
    let cfg = stellaris_core::Config::default().resolve_with(None, Path::new("."));
    super::super::build(&cfg, &super::super::file_info(save).unwrap(), Some(country)).unwrap()
}

#[test]
fn folders_are_compared_the_way_the_system_does() {
    let p = Path::new;
    assert!(inside(p("/a/b/camp"), p("/a/b")) && inside(p("/a/b"), p("/a/b")));
    assert!(!inside(p("/a/bc"), p("/a/b")) && !inside(p("/a"), p("/a/b")));
    assert!(!inside(p(""), p("/a/b")));
    if cfg!(windows) {
        assert!(inside(
            p(r"c:\users\me\Save Games\camp_1"),
            p(r"C:/Users/Me/save games")
        ));
    }
}

#[test]
fn nothing_is_written_into_the_games_folders() {
    let t = tempfile::tempdir().unwrap();
    let mut raw = stellaris_core::Config {
        save_dirs: vec![t.path().to_path_buf()],
        ..Default::default()
    };
    raw.history.dir = Some(t.path().join("camp_1").join("history"));
    let h = History::new(&raw.clone().resolve_with(None, Path::new(".")));
    assert!(!h.records(&t.path().join("camp_1")));
    assert!(h.pulse()["trouble"]
        .as_str()
        .unwrap()
        .contains("own folders"));
    let elsewhere = tempfile::tempdir().unwrap();
    raw.history.dir = Some(elsewhere.path().to_path_buf());
    let h = History::new(&raw.resolve_with(None, Path::new(".")));
    assert!(h.records(&t.path().join("camp_1")));
    assert_eq!(h.pulse()["trouble"], json!(null));
}

#[test]
fn a_campaign_is_caught_up_and_answered() {
    let saves = tempfile::tempdir().unwrap();
    let camp = saves.path().join("camp_1");
    std::fs::create_dir_all(camp.join("inner")).unwrap();
    for f in ["early_2200_new_start.sav", "mid_2264_06_07.sav"] {
        std::fs::copy(fixtures().join(f), camp.join(f)).unwrap();
    }
    std::fs::write(camp.join("broken.sav"), b"not a save").unwrap();
    std::fs::write(camp.join("inner/other.sav"), b"another folder's").unwrap();
    let before: Vec<Vec<u8>> = saves_in(&camp)
        .iter()
        .map(|f| std::fs::read(&f.path).unwrap())
        .collect();
    let Some(b) = bundle(&camp.join("mid_2264_06_07.sav")) else {
        return;
    };

    let out = tempfile::tempdir().unwrap();
    let h = history(out.path(), saves.path(), true);
    assert_eq!(h.status(&b)["saves"], 0, "nothing yet");
    // even so, the shown save tells what its own log says
    let early: Value = serde_json::from_str(&h.story(&b).unwrap()).unwrap();
    assert_eq!(early["dates"], json!(["2264.06.07"]));
    assert_eq!(early["recorded"], json!(false));
    assert!(early["events"].as_array().unwrap().len() > 50);
    let before_reading = h.pulse();
    let first = h.next(&b).unwrap();
    assert!(first.path.ends_with("mid_2264_06_07.sav"), "the shown save");
    let mut failed = 0;
    while let Some(f) = h.next(&b) {
        if let Err(e) = h.read(&b, &f) {
            failed += 1;
            assert!(matches!(e, Fault::Save(_)));
            h.lock().went_wrong(&f, e);
        }
    }
    assert_eq!(failed, 1, "the broken save, left for later");
    assert_eq!(
        h.pulse()["trouble"],
        json!(null),
        "no reason to worry anyone"
    );
    // it gets another two tries, a while apart, and is left alone then
    let broken = h.lock().failed.keys().next().unwrap().clone();
    for n in 2..=TRIES {
        h.lock().failed.get_mut(&broken).unwrap().1 = Instant::now();
        let f = h.next(&b).unwrap();
        h.lock()
            .went_wrong(&f, Fault::Save(anyhow::anyhow!("still broken")));
        assert_eq!(h.lock().failed[&broken].0, n);
    }
    h.lock().failed.get_mut(&broken).unwrap().1 = Instant::now();
    assert!(h.next(&b).is_none());
    let a = h.status(&b);
    assert_eq!(a["dates"], json!(["2200.01.01", "2264.06.07"]));
    assert_eq!((&a["saves"], &a["waiting"]), (&json!(2), &json!(0)));
    assert_ne!(h.pulse()["at"], before_reading["at"], "the page is told");
    let told = h.story(&b).unwrap();
    let v: Value = serde_json::from_str(&told).unwrap();
    assert_eq!(v["dates"], a["dates"]);
    assert_eq!(v["recorded"], json!(true));
    let you = &v["empires"]["0"];
    assert_eq!(you["pops"].as_array().unwrap().len(), 2);
    assert!(you["pops"][1].as_f64() > you["pops"][0].as_f64());
    assert_eq!(you["here"], json!(true));
    assert!(
        you["color"][0].as_u64() > Some(120),
        "red, as the map prints it"
    );
    // every system somebody ever held has a shape, and only those
    let held = v["systems"].as_object().unwrap();
    let shape = |s: &str| !v["stars"][s][3].is_null();
    assert!(held.len() > 300 && held.keys().all(|s| shape(s)));
    let shaped = v["stars"].as_object().unwrap().keys().filter(|s| shape(s));
    assert_eq!(shaped.count(), held.len());
    assert!(v["gaps"].as_array().unwrap().len() > 100);
    assert!(Arc::ptr_eq(&told, &h.story(&b).unwrap()), "told once, kept");

    // the saves are as they were, and nothing was put beside them
    let after: Vec<Vec<u8>> = saves_in(&camp)
        .iter()
        .map(|f| std::fs::read(&f.path).unwrap())
        .collect();
    assert!(before == after);
    assert_eq!(std::fs::read_dir(&camp).unwrap().count(), 4);

    // another empire's side: nobody recorded its intel, so the shown save says whom it knows
    let other = build_for(&camp.join("mid_2264_06_07.sav"), 32);
    let v: Value = serde_json::from_str(&h.story(&other).unwrap()).unwrap();
    assert_eq!((&v["me"], &v["own_intel"]), (&json!(32), &json!(false)));
    let met = |v: &Value| {
        let all = v["empires"].as_object().unwrap().values();
        all.filter(|e| e["met"] == json!(true)).count()
    };
    assert!(met(&v) > 3, "{}", met(&v));
    let known = v["empires"].as_object().unwrap().values();
    let intel: Vec<_> = known.filter_map(|e| e["intel"].as_array()).collect();
    let last = |a: &&&Vec<Value>| !a.last().unwrap().is_null();
    assert!(intel.iter().filter(last).count() > 3);
    let earlier = intel.iter().filter(|a| a.len() == 2);
    assert!(earlier.clone().count() > 3 && earlier.clone().all(|a| a[0].is_null()));

    // the history can't be written: nothing is given up on, and the page is told why
    let blocked = tempfile::tempdir().unwrap();
    let wall = blocked.path().join("wall");
    std::fs::write(&wall, b"a file where the folder should be").unwrap();
    let h = history(&wall, saves.path(), true);
    let f = h.next(&b).unwrap();
    let e = h.read(&b, &f).unwrap_err();
    assert!(matches!(e, Fault::File(_)));
    h.lock().went_wrong(&f, e);
    assert!(h.next(&b).is_none(), "a pause first");
    assert_eq!(h.pulse()["waiting"], json!(3));
    assert!(h.pulse()["trouble"].is_string());
    std::fs::remove_file(&wall).unwrap();
    h.lock().paused = Some(Instant::now());
    let f = h.next(&b).unwrap();
    assert!(
        f.path.ends_with("mid_2264_06_07.sav"),
        "the same save again"
    );
    assert!(h.read(&b, &f).is_ok());
    assert_eq!(h.pulse()["trouble"], json!(null));

    // the file is deleted while the app runs: the page tells the save's own story, and
    // what is still in the folder is read again
    std::fs::remove_dir_all(&wall).unwrap();
    let v: Value = serde_json::from_str(&h.story(&b).unwrap()).unwrap();
    assert_eq!(v["dates"], json!(["2264.06.07"]));
    assert!(h.next(&b).unwrap().path.ends_with("mid_2264_06_07.sav"));

    // after a restart only the broken one is looked at again
    let h = history(out.path(), saves.path(), true);
    assert!(h.next(&b).unwrap().path.ends_with("broken.sav"));

    // switched off: nothing is read, or written
    let none = tempfile::tempdir().unwrap();
    let h = history(none.path(), saves.path(), false);
    assert!(h.next(&b).is_none());
    let s = h.status(&b);
    assert_eq!(
        (&s["recording"], &s["switched_off"]),
        (&json!(false), &json!(true))
    );
    assert!(h.story(&b).is_ok());
    // what was recorded before stays to be seen
    let h = history(out.path(), saves.path(), false);
    assert_eq!(h.status(&b)["dates"], a["dates"]);
    assert!(h.next(&b).is_none());
    // a save opened from outside the save folders is not your campaign
    let h = history(none.path(), &saves.path().join("elsewhere"), true);
    assert!(h.next(&b).is_none());
    assert_eq!(std::fs::read_dir(none.path()).unwrap().count(), 0);
}
