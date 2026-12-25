use std::fs;
use std::io::Write as _;
use std::path::Path;

use crate::{Added, Capture, Event, FileRef, Point, Store};

/// A save: its date, when its file was written, and two countries' logs.
fn save(date: &str, saved: u64, logs: &[(u64, &[(&str, &str)])]) -> (FileRef, Capture) {
    let mut cap = Capture {
        campaign: Some("g".into()),
        point: Point {
            date: date.into(),
            // two different saves are never exactly alike
            game: format!("{saved}"),
            ..Default::default()
        },
        ..Default::default()
    };
    for (c, log) in logs {
        let events = log.iter().map(|(d, what)| Event {
            country: *c,
            date: d.to_string(),
            what: what.to_string(),
            ..Default::default()
        });
        cap.logs.insert(*c, events.collect());
    }
    let file = FileRef {
        name: format!("autosave_{date}.sav"),
        saved,
        size: 10,
    };
    (file, cap)
}

fn open(dir: &Path) -> Store {
    Store::open(dir, "g", "camp_1", "Camp").unwrap()
}

fn add(s: &mut Store, x: &(FileRef, Capture)) -> Added {
    s.add(&x.0, x.1.clone()).unwrap()
}

const EARLY: &[(&str, &str)] = &[
    ("2210.01.01", "a"),
    ("2220.05.01", "b"),
    ("2230.02.01", "c"),
    ("2240.01.01", "d"),
    ("2250.03.01", "e"),
];

#[test]
fn saves_are_kept_once_and_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let new = save("2251.01.01", 300, &[(0, EARLY)]);
    let old = save("2225.01.01", 100, &[(0, &EARLY[..2])]);
    // the newest is recorded first, as when the app starts
    assert_eq!(add(&mut s, &new), Added::New);
    assert_eq!(add(&mut s, &old), Added::New);
    assert_eq!(add(&mut s, &old), Added::Known);
    let copy = (
        FileRef {
            name: "by hand.sav".into(),
            saved: 301,
            ..new.0.clone()
        },
        new.1.clone(),
    );
    assert_eq!(add(&mut s, &copy), Added::Same);

    let again = open(dir.path());
    assert_eq!(again.len(), 2);
    assert!(again.knows(&copy.0) && again.knows(&old.0));
    for file in [None, Some(&new.0), Some(&copy.0)] {
        let l = again.line(file);
        assert_eq!(again.dates(&l), ["2225.01.01", "2251.01.01"]);
        assert_eq!(l.left_out, 0);
        assert_eq!(again.events(&l).len(), 5, "each entry once");
    }
    assert_eq!(again.dates(&again.line(Some(&old.0))), ["2225.01.01"]);
    let points = again.points(&again.line(None)).unwrap();
    assert_eq!(points[0].1.date, "2225.01.01");
    assert_eq!(points[1].0, new.0);
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        2,
        "history and lock"
    );
}

#[test]
fn a_reload_leaves_out_what_no_longer_happened() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let peace: &[(&str, &str)] = &[EARLY[0], EARLY[1], ("2221.01.24", "peace")];
    let base = save("2221.01.01", 100, &[(0, &EARLY[..2]), (1, &[])]);
    let undone = save(
        "2221.07.01",
        200,
        &[(0, &EARLY[..2]), (1, &[("2221.03.01", "x")])],
    );
    let kept = save("2221.02.14", 300, &[(0, peace)]);
    let later = save(
        "2222.01.01",
        400,
        &[(0, peace), (1, &[("2221.09.01", "y")])],
    );
    for x in [&base, &undone, &kept, &later] {
        add(&mut s, x);
    }
    let l = s.line(None);
    assert_eq!(s.dates(&l), ["2221.01.01", "2221.02.14", "2222.01.01"]);
    assert_eq!(l.left_out, 1);
    let what: Vec<&str> = s.events(&l).iter().map(|e| e.what.as_str()).collect();
    assert_eq!(
        what,
        ["a", "b", "peace", "y"],
        "nothing from the undone game"
    );

    // going back to the game that was left: it has its own past, and the peace isn't in it
    let l = s.line(Some(&undone.0));
    assert_eq!(s.dates(&l), ["2221.01.01", "2221.07.01"]);
    assert_eq!(l.left_out, 1);
    let what: Vec<&str> = s.events(&l).iter().map(|e| e.what.as_str()).collect();
    assert_eq!(what, ["a", "b", "x"]);
}

#[test]
fn missing_entry_with_an_older_date_gives_the_other_game_away() {
    // the undone save's log is the beginning of the shown one's, but an entry
    // from before its date is missing from it
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let undone = save("2221.07.01", 200, &[(0, &EARLY[..2])]);
    let shown = save(
        "2222.01.01",
        400,
        &[(0, &[EARLY[0], EARLY[1], ("2221.01.24", "peace")])],
    );
    add(&mut s, &undone);
    add(&mut s, &shown);
    assert_eq!(s.dates(&s.line(None)), ["2222.01.01"]);
}

#[test]
fn a_reload_the_log_cannot_see_is_told_by_the_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    // nothing was logged in the weeks that were played twice
    for x in [
        save("2221.01.01", 100, &[(0, &EARLY[..2])]),
        save("2221.02.01", 200, &[(0, &EARLY[..2])]),
        save("2221.01.15", 300, &[(0, &EARLY[..2])]),
        save("2221.03.01", 400, &[(0, &EARLY[..2])]),
    ] {
        add(&mut s, &x);
    }
    let l = s.line(None);
    assert_eq!(s.dates(&l), ["2221.01.01", "2221.01.15", "2221.03.01"]);
    assert_eq!(l.left_out, 1);
}

#[test]
fn a_copied_old_save_does_not_wipe_the_years_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    for x in [
        save("2221.01.01", 900, &[(0, &EARLY[..2])]), // copied back later: a new time
        save("2235.01.01", 200, &[(0, &EARLY[..3])]),
        save("2251.01.01", 300, &[(0, EARLY)]),
        save("2260.01.01", 1000, &[(0, EARLY)]),
    ] {
        add(&mut s, &x);
    }
    // from 2221 on, 2251 shares three more entries with the shown game: it is its past
    let l = s.line(None);
    assert!(s.dates(&l).contains(&"2251.01.01"), "{:?}", s.dates(&l));
    assert!(s.dates(&l).contains(&"2221.01.01"));
}

#[test]
fn an_empire_that_is_gone_keeps_its_story() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    add(
        &mut s,
        &save(
            "2221.01.01",
            100,
            &[(0, &EARLY[..2]), (7, &[("2215.01.01", "fell")])],
        ),
    );
    add(&mut s, &save("2251.01.01", 200, &[(0, EARLY)]));
    let l = s.line(None);
    assert_eq!(s.dates(&l).len(), 2);
    assert!(s.events(&l).iter().any(|e| e.country == 7));
}

#[test]
fn a_log_that_lost_its_oldest_entries_still_fits() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    add(&mut s, &save("2241.01.01", 100, &[(0, &EARLY[..4])]));
    add(&mut s, &save("2251.01.01", 200, &[(0, &EARLY[2..])]));
    let l = s.line(None);
    assert_eq!(s.dates(&l), ["2241.01.01", "2251.01.01"]);
    assert_eq!(s.events(&l).len(), 5, "the dropped entries are kept");
}

#[test]
fn a_power_cut_costs_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let a = save("2221.01.01", 100, &[(0, &EARLY[..2])]);
    let b = save("2235.01.01", 200, &[(0, &EARLY[..3])]);
    let c = save("2251.01.01", 300, &[(0, EARLY)]);
    add(&mut s, &a);
    let path = s.path().to_path_buf();
    let good = fs::read(&path).unwrap();
    // half a line, then a block the disk never got to write
    for tail in [&b"{\"point\":{\"id\":\"12"[..], &[0u8; 300][..]] {
        fs::write(&path, &good).unwrap();
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(tail).unwrap();
        drop(f);
        let mut s = open(dir.path());
        assert_eq!(
            (s.len(), s.damaged),
            (1, 0),
            "not counted before it is ended"
        );
        assert_eq!(add(&mut s, &b), Added::New);
        assert_eq!(add(&mut s, &c), Added::New);
        let s = open(dir.path());
        assert_eq!((s.len(), s.damaged), (3, 1));
        assert_eq!(s.dates(&s.line(None)).len(), 3);
        s.points(&s.line(None)).unwrap();
    }
    // the very first line: the campaign is still found, and named again
    let mut broken = good.clone();
    broken[..20].fill(0);
    fs::write(&path, &broken).unwrap();
    let mut s = open(dir.path());
    assert_eq!(s.damaged, 1);
    add(&mut s, &b);
    assert_eq!(Store::of_folder(dir.path(), "camp_1").len(), 1);
}

#[test]
fn a_lost_entry_is_written_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    add(&mut s, &save("2235.01.01", 100, &[(0, &EARLY[..3])]));
    let path = s.path().to_path_buf();
    let text = fs::read_to_string(&path).unwrap();
    let cut: String = text
        .lines()
        .map(|l| {
            if l.contains("\"what\":\"b\"") {
                "x\n".into()
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    fs::write(&path, cut).unwrap();
    let mut s = open(dir.path());
    assert_eq!(s.damaged, 1);
    add(&mut s, &save("2251.01.01", 200, &[(0, EARLY)]));
    let l = s.line(None);
    assert_eq!(s.dates(&l).len(), 2);
    assert_eq!(s.events(&l).len(), 5);
}

#[test]
fn a_file_from_a_newer_version_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    add(&mut s, &save("2235.01.01", 100, &[(0, &EARLY[..3])]));
    let path = s.path().to_path_buf();
    // a new kind of line is skipped
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str("{\"mood\":{\"x\":1}}\n");
    fs::write(&path, &text).unwrap();
    let s = open(dir.path());
    assert_eq!((s.len(), s.damaged), (1, 0));
    // a new layout is refused, and nothing is written to it
    let newer = text.replace("\"format\":1", "\"format\":2");
    fs::write(&path, &newer).unwrap();
    let e = Store::open(dir.path(), "g", "camp_1", "Camp")
        .err()
        .unwrap();
    assert!(e.to_string().contains("newer version"), "{e}");
    assert_eq!(fs::read_to_string(&path).unwrap(), newer);
}

#[test]
fn two_windows_can_record_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let run = |odd: u64| {
        let dir = dir.path().to_path_buf();
        std::thread::spawn(move || {
            let mut s = open(&dir);
            for i in 0..40u64 {
                // half of the saves are seen by both
                if i % 4 == odd || i % 2 == 0 {
                    let date = format!("{}.01.01", 2200 + i);
                    add(&mut s, &save(&date, 100 + i, &[(0, &[])]));
                }
            }
        })
    };
    let (a, b) = (run(1), run(3));
    a.join().unwrap();
    b.join().unwrap();
    let s = open(dir.path());
    assert_eq!((s.len(), s.damaged), (40, 0));
    assert_eq!(s.dates(&s.line(None)).len(), 40);
    let text = fs::read_to_string(s.path()).unwrap();
    assert_eq!(text.lines().count(), 41, "one campaign line, forty saves");
}

/// What a story is made from: the dates whose figures could be read.
fn told(s: &Store, file: &FileRef) -> Vec<String> {
    let points = s.reading(file).points();
    points.into_iter().map(|p| p.date).collect()
}

#[test]
fn a_damaged_point_costs_its_date_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let a = save("2221.01.01", 100, &[(0, &EARLY[..2])]);
    let b = save("2235.01.01", 200, &[(0, &EARLY[..3])]);
    for x in [&a, &b] {
        add(&mut s, x);
    }
    assert_eq!(told(&s, &b.0), ["2221.01.01", "2235.01.01"]);
    // the first point's figures are spoilt, its line is still a line
    let text = fs::read_to_string(s.path()).unwrap();
    let at = text.find("\"data\":\"").unwrap() + 8;
    let broken = format!("{}!!!!{}", &text[..at], &text[at + 4..]);
    fs::write(s.path(), &broken).unwrap();
    let s = open(dir.path());
    assert_eq!(s.len(), 2);
    assert_eq!(told(&s, &b.0), ["2235.01.01"]);
    assert_eq!(s.reading(&b.0).events.len(), 3, "the log is whole");
    // the file is gone while the app runs: nothing to tell, and nothing breaks
    fs::remove_file(s.path()).unwrap();
    assert!(told(&s, &b.0).is_empty());
}

#[test]
fn one_date_is_one_point() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let a = save("2221.01.01", 100, &[(0, &EARLY[..2])]);
    let auto = save("2251.01.01", 300, &[(0, EARLY)]);
    // saved by hand on the same paused day, with more in the log
    let more: Vec<_> = EARLY
        .iter()
        .copied()
        .chain([("2251.01.01", "f"), ("2251.01.01", "g")])
        .collect();
    let hand = save("2251.01.01", 310, &[(0, &more)]);
    for x in [&a, &auto, &hand] {
        add(&mut s, x);
    }
    for shown in [&auto.0, &hand.0] {
        let l = s.line(Some(shown));
        assert_eq!(s.dates(&l), ["2221.01.01", "2251.01.01"]);
        assert_eq!(s.points(&l).unwrap()[1].0, *shown, "the shown one");
    }
}

#[test]
fn a_deleted_file_starts_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let a = save("2235.01.01", 100, &[(0, &EARLY[..3])]);
    add(&mut s, &a);
    fs::remove_file(s.path()).unwrap();
    assert_eq!(add(&mut s, &a), Added::New);
    assert_eq!(open(dir.path()).len(), 1);
}

#[test]
fn going_back_twice_leaves_both_games_out() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let with =
        |n: usize, extra: &[(&'static str, &'static str)]| -> Vec<(&'static str, &'static str)> {
            EARLY[..n].iter().chain(extra).copied().collect()
        };
    // played to 2239, back to 2221, played to 2241 on another path, back to
    // 2235 of that one, and on to today
    let a = with(2, &[]);
    let first = with(2, &[("2222.01.01", "p"), ("2230.01.01", "q")]);
    let mid = with(3, &[]);
    let second = with(3, &[("2236.01.01", "r")]);
    let today = with(5, &[]);
    for (i, (d, log)) in [
        ("2221.01.01", &a),
        ("2230.06.01", &first),
        ("2239.01.01", &first),
        ("2235.01.01", &mid),
        ("2241.01.01", &second),
        ("2251.01.01", &today),
    ]
    .iter()
    .enumerate()
    {
        add(&mut s, &save(d, 100 * (i as u64 + 1), &[(0, log)]));
    }
    assert_eq!(
        s.dates(&s.line(None)),
        ["2221.01.01", "2235.01.01", "2251.01.01"]
    );
}

#[test]
fn a_split_inside_a_game_that_was_left_is_left_out_whole() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let x1: &[(&str, &str)] = &[EARLY[0], ("2215.01.01", "x")];
    let x2: &[(&str, &str)] = &[EARLY[0], ("2215.01.01", "x"), ("2217.01.01", "y")];
    let z: &[(&str, &str)] = &[EARLY[0], ("2215.01.01", "x"), ("2216.06.01", "z")];
    add(&mut s, &save("2211.01.01", 100, &[(0, &EARLY[..1])]));
    add(&mut s, &save("2216.01.01", 200, &[(0, x1)]));
    add(&mut s, &save("2219.01.01", 300, &[(0, x2)]));
    add(&mut s, &save("2218.01.01", 400, &[(0, z)])); // back to 2216 of the same game
    add(&mut s, &save("2251.01.01", 500, &[(0, EARLY)])); // and then to 2211 after all
    let l = s.line(None);
    assert_eq!(s.dates(&l), ["2211.01.01", "2251.01.01"]);
    let what: Vec<&str> = s.events(&l).iter().map(|e| e.what.as_str()).collect();
    assert_eq!(what, ["a", "b", "c", "d", "e"], "nothing from either");
}

#[test]
fn the_same_dates_played_twice_are_two_games() {
    // autosaves of both games have the same dates and names
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let old: &[(&str, &str)] = &[EARLY[0], ("2210.09.01", "lost")];
    let new: &[(&str, &str)] = &[EARLY[0], ("2210.08.01", "won")];
    add(&mut s, &save("2210.07.01", 100, &[(0, &EARLY[..1])]));
    add(&mut s, &save("2211.01.01", 200, &[(0, old)]));
    add(&mut s, &save("2211.07.01", 210, &[(0, old)]));
    add(&mut s, &save("2211.01.01", 300, &[(0, new)]));
    add(&mut s, &save("2211.07.01", 310, &[(0, new)]));
    let l = s.line(None);
    assert_eq!(s.dates(&l), ["2210.07.01", "2211.01.01", "2211.07.01"]);
    assert!(s.events(&l).iter().any(|e| e.what == "won"));
    assert!(s.events(&l).iter().all(|e| e.what != "lost"));
    let files: Vec<u64> = s.points(&l).unwrap().iter().map(|(f, _)| f.saved).collect();
    assert_eq!(files, [100, 300, 310], "the figures are the new game's");
}

#[test]
fn going_back_to_the_game_that_was_left_swaps_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let old: &[(&str, &str)] = &[EARLY[0], ("2215.01.01", "x")];
    let old2: &[(&str, &str)] = &[EARLY[0], ("2215.01.01", "x"), ("2219.01.01", "y")];
    let new: &[(&str, &str)] = &[EARLY[0], ("2214.01.01", "z")];
    add(&mut s, &save("2211.01.01", 100, &[(0, &EARLY[..1])]));
    add(&mut s, &save("2218.01.01", 200, &[(0, old)]));
    add(&mut s, &save("2216.01.01", 300, &[(0, new)]));
    assert_eq!(s.dates(&s.line(None)), ["2211.01.01", "2216.01.01"]);
    // the 2218 save is loaded after all, and played on
    add(&mut s, &save("2220.01.01", 400, &[(0, old2)]));
    assert_eq!(
        s.dates(&s.line(None)),
        ["2211.01.01", "2218.01.01", "2220.01.01"]
    );
}

#[test]
fn an_older_save_and_a_second_copy_leave_nothing_out() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    let old = save("2225.01.01", 100, &[(0, &EARLY[..2])]);
    add(&mut s, &old);
    add(&mut s, &save("2251.01.01", 300, &[(0, EARLY)]));
    // the same moment saved again by hand, a policy changed
    add(&mut s, &save("2251.01.01", 301, &[(0, EARLY)]));
    let l = s.line(None);
    assert_eq!(s.dates(&l), ["2225.01.01", "2251.01.01"]);
    assert_eq!(l.left_out, 0);
    // from the older save its own future is not in its past
    let l = s.line(Some(&old.0));
    assert_eq!(s.dates(&l), ["2225.01.01"]);
    assert_eq!(l.left_out, 0);
}

/// A small, repeatable random number generator.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

type Log = Vec<(u64, String, String)>;

struct Played {
    month: u64,
    log: Log,
    parent: Option<usize>,
}

/// Players who load old saves again and again, go back to games they left, save
/// by hand, and whose autosaves are partly lost before they are recorded. What
/// comes out is compared with what was really played.
#[test]
fn whatever_the_player_does_the_past_is_the_one_that_was_played() {
    let when = |m: u64, d: u64| format!("{}.{:02}.{:02}", 2200 + m / 12, m % 12 + 1, d + 1);
    let (mut points, mut wrong, mut splits) = (0, 0, 0);
    // a few campaigns each time; OVERSEER_GAMES=400 for many more
    let games = std::env::var("OVERSEER_GAMES").map_or(24, |n| n.parse().unwrap());
    for game in 0..games {
        let mut dice = Dice(game * 7919 + 1);
        // from a crowded galaxy (an event a month) to a nearly empty one (two a year)
        let quiet = 1 + dice.roll(6);
        let mut all = vec![Played {
            month: 0,
            log: Vec::new(),
            parent: None,
        }];
        let mut at = 0;
        for _ in 0..40 {
            // a third of the time an older save is loaded first
            if dice.roll(3) == 0 {
                at = dice.roll(all.len() as u64) as usize;
                splits += 1;
            }
            let months = 1 + dice.roll(8);
            let mut log = all[at].log.clone();
            for m in all[at].month..all[at].month + months {
                if dice.roll(quiet) == 0 {
                    let what = format!("kind{}", dice.roll(12));
                    log.push((dice.roll(4), when(m, dice.roll(30)), what));
                }
            }
            all.push(Played {
                month: all[at].month + months,
                log,
                parent: Some(at),
            });
            at = all.len() - 1;
        }
        // the last save is always there; one in five of the others was overwritten
        let mut seen: Vec<usize> = (0..all.len())
            .filter(|&i| i + 1 == all.len() || dice.roll(5) != 0)
            .collect();
        for i in (1..seen.len()).rev() {
            seen.swap(i, dice.roll(i as u64 + 1) as usize);
        }
        let dir = tempfile::tempdir().unwrap();
        let mut s = open(dir.path());
        let file = |i: usize| FileRef {
            name: format!("{i}.sav"),
            saved: 1000 + i as u64,
            size: 1,
        };
        for &i in &seen {
            let mut cap = Capture::default();
            cap.point.date = when(all[i].month, 0);
            cap.point.game = i.to_string();
            // all four empires are there, whether anything happened to them or not
            cap.logs = (0..4).map(|c| (c, Vec::new())).collect();
            for (c, date, what) in &all[i].log {
                cap.logs.entry(*c).or_default().push(Event {
                    country: *c,
                    date: date.clone(),
                    what: what.clone(),
                    ..Default::default()
                });
            }
            s.add(&file(i), cap).unwrap();
        }
        // from a few places in the campaign, not only its end
        for tip in [all.len() - 1, seen[0], seen[1]] {
            let mut truth = Vec::new();
            let mut p = Some(tip);
            while let Some(i) = p {
                truth.push(i);
                p = all[i].parent;
            }
            let line = s.line(Some(&file(tip)));
            for (f, point) in s.points(&line).unwrap() {
                let i = (f.saved - 1000) as usize;
                points += 1;
                if truth.contains(&i) {
                    continue;
                }
                // a save of another game may only stand in where the two games
                // had still gone exactly alike
                let month = all[i].month;
                let real: Log = all[tip]
                    .log
                    .iter()
                    .filter(|e| crate::day(&e.1) < crate::day(&when(month, 0)))
                    .cloned()
                    .collect();
                assert_eq!(all[i].log, real, "game {game}, tip {tip}, save {i}");
                assert_eq!(point.date, when(month, 0));
                wrong += 1;
            }
            // nothing that was really played and recorded goes missing, unless an
            // identical save of the same stretch took its place
            let dates = s.dates(&line);
            for &i in truth.iter().filter(|i| seen.contains(i)) {
                let had = dates.contains(&when(all[i].month, 0).as_str());
                let alike = seen.iter().any(|&q| {
                    q > i && all[q].month <= all[i].month && {
                        let n = all[q].log.len();
                        all[i].log.len() < n + 3
                            && all[i].log[..n.min(all[i].log.len())]
                                == all[q].log[..n.min(all[i].log.len())]
                    }
                });
                assert!(had || alike, "game {game}: save {i} was dropped");
            }
        }
    }
    eprintln!("{points} points, {splits} reloads, {wrong} stand-ins");
    // where nothing was logged in between, a save of the other game can stand in
    assert!(points > 100 && wrong * 10 < points, "{wrong} of {points}");
}
