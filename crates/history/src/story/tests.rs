use std::collections::BTreeMap;

use super::*;
use crate::{Colony, Empire, Own, Thing, War};

fn empire(name: &str, kind: &str) -> Empire {
    Empire {
        name: name.into(),
        kind: kind.into(),
        pops: Some(100.4),
        colonies: 1,
        ..Default::default()
    }
}

/// A save: its date, the empires in it and the systems each holds.
fn point(date: &str, held: &[(u64, &[u64])]) -> Point {
    Point {
        date: date.into(),
        empires: held
            .iter()
            .map(|(c, _)| (*c, empire(&format!("E{c}"), "default")))
            .collect(),
        systems: held.iter().map(|(c, s)| (*c, s.to_vec())).collect(),
        ..Default::default()
    }
}

fn log(country: u64, date: &str, what: &str, about: &[(&str, u64)]) -> Event {
    Event {
        country,
        date: date.into(),
        what: what.into(),
        about: about
            .iter()
            .map(|(k, i)| Thing {
                kind: k.to_string(),
                id: *i,
                system: (*k == "planet").then_some(i + 1000),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn origins(who: &[u64]) -> Vec<Event> {
    who.iter()
        .map(|c| log(*c, "2200.01.01", "origin_default", &[]))
        .collect()
}

fn tell(me: u64, points: &[Point], events: &[Event]) -> Story {
    story(me, points, &events.iter().collect::<Vec<_>>())
}

const WHO: fn(u64, u64) -> [(&'static str, u64); 2] = |a, b| [("country", a), ("country", b)];

#[test]
fn a_war_is_told_once_however_many_logged_it() {
    let mut a = point("2221.01.01", &[(0, &[1]), (1, &[2, 3]), (2, &[4])]);
    a.wars = vec![War {
        since: Some("2220.05.01".into()),
        attackers: vec![0],
        defenders: vec![1, 2],
        ..Default::default()
    }];
    let b = point("2226.01.01", &[(0, &[1, 2]), (1, &[3]), (2, &[4])]);
    let mut ev = origins(&[0, 1, 2]);
    ev.extend([
        log(0, "2220.05.01", "first_war_declared", &WHO(0, 1)),
        log(1, "2220.05.01", "war_declared_defender", &WHO(0, 1)),
        // the ally came in three weeks later
        log(2, "2220.05.20", "war_declared_defender", &WHO(0, 2)),
        log(0, "2225.03.01", "first_war_won", &WHO(0, 1)),
        log(1, "2225.03.01", "first_war_lost", &WHO(1, 0)),
        log(2, "2225.03.01", "first_war_lost", &WHO(2, 0)),
        log(1, "2225.03.01", "vassalized", &WHO(0, 1)),
        log(0, "2225.03.01", "first_vassal", &WHO(0, 1)),
    ]);
    let s = tell(0, &[a, b], &ev);
    assert_eq!(s.wars.len(), 1, "{:#?}", s.wars);
    let w = &s.wars[0];
    assert_eq!((w.a.as_slice(), w.d.as_slice()), (&[0][..], &[1, 2][..]));
    assert_eq!((w.res, w.win, w.subject), (End::Won, Some(0), true));
    assert_eq!(w.lost, [1, 2]);
    assert_eq!(w.e.as_deref(), Some("2225.03.01"));
    // the save before is more than three years older than the end: it can't say what changed
    assert!(w.gains.is_empty());
    let told: Vec<_> = s
        .events
        .iter()
        .map(|e| (e.k, e.lv, e.who.clone()))
        .collect();
    assert_eq!(
        told,
        [("war", 1, vec![0, 1]), ("warend", 1, vec![0, 1])],
        "becoming a subject is part of how the war ended"
    );
}

#[test]
fn a_treaty_nobody_won_ends_where_its_truce_begins() {
    let war = War {
        since: Some("2291.12.23".into()),
        attackers: vec![0],
        defenders: vec![1],
        ..Default::default()
    };
    let mut a = point("2303.01.01", &[(0, &[1]), (1, &[2, 3, 4])]);
    a.wars = vec![war];
    let mut b = point("2303.02.14", &[(0, &[1, 2, 3]), (1, &[4])]);
    b.truces = vec![
        ("2280.01.01".into(), vec![0, 1]),
        ("2303.01.24".into(), vec![0, 1]),
    ];
    let col = |name: &str, system, pops| Colony {
        name: name.into(),
        system: Some(system),
        pops: Some(pops),
        ..Default::default()
    };
    b.own.insert(
        0,
        Own {
            colonies: vec![
                col("Home", 1, 900.0),
                col("Spring", 2, 100.0),
                col("Earth", 3, 800.0),
            ],
            ..Default::default()
        },
    );
    let s = tell(0, &[a, b], &origins(&[0, 1]));
    let w = &s.wars[0];
    assert_eq!((w.res, w.e.as_deref()), (End::Peace, Some("2303.01.24")));
    let gain = Gain {
        to: 0,
        from: 1,
        systems: 2,
        colonies: vec!["Earth".into(), "Spring".into()],
    };
    assert_eq!(w.gains, [gain]);
    // the systems that changed hands, and the one that didn't
    assert_eq!(s.systems[&2], [(0, Some(1)), (1, Some(0))]);
    assert_eq!(s.systems[&4], [(0, Some(1))]);
}

#[test]
fn a_truce_belongs_to_the_last_war_before_it() {
    let mut p = point("2303.02.14", &[(0, &[1]), (1, &[2])]);
    p.truces = vec![("2303.01.24".into(), vec![0, 1])];
    let mut ev = origins(&[0, 1]);
    ev.push(log(0, "2244.07.05", "first_war_declared", &WHO(0, 1)));
    ev.push(log(0, "2291.12.23", "war_declared_attacker", &WHO(0, 1)));
    // an empire that was gone before the first save
    ev.push(log(0, "2210.01.01", "war_declared_attacker", &WHO(0, 77)));
    let s = tell(0, &[p], &ev);
    let res: Vec<_> = s.wars.iter().map(|w| (w.s.as_deref(), w.res)).collect();
    assert_eq!(
        res,
        [
            (Some("2244.07.05"), End::Unknown),
            (Some("2291.12.23"), End::Peace)
        ]
    );
}

#[test]
fn a_war_in_the_last_save_goes_on_and_an_unseen_end_stays_unknown() {
    let war = |s: &str, a, d| War {
        since: Some(s.into()),
        attackers: vec![a],
        defenders: vec![d],
        ..Default::default()
    };
    let all: &[(u64, &[u64])] = &[(0, &[1]), (1, &[2]), (2, &[3])];
    let mut a = point("2230.01.01", all);
    a.wars = vec![war("2229.01.01", 0, 1)];
    let mut b = point("2260.01.01", all);
    b.wars = vec![war("2259.01.01", 1, 2)];
    let s = tell(0, &[a, b], &origins(&[0, 1, 2]));
    let res: Vec<_> = s.wars.iter().map(|w| (w.res, w.e.clone())).collect();
    assert_eq!(res, [(End::Unknown, None), (End::On, None)]);
    assert_eq!(s.wars[0].seen.as_deref(), Some("2230.01.01"));
}

#[test]
fn empires_are_born_and_fall() {
    let a = point(
        "2220.01.01",
        &[(0, &[1]), (1, &[2, 3]), (3, &[7]), (4, &[8])],
    );
    let b = point("2240.01.01", &[(0, &[1, 7]), (1, &[2]), (2, &[3])]);
    let mut ev = origins(&[0, 1, 3, 4]);
    ev.extend([
        log(
            1,
            "2235.11.01",
            "first_rebellion",
            &[("country", 1), ("planet", 5)],
        ),
        log(2, "2235.11.01", "origin_separatists", &[]),
        log(0, "2230.01.01", "first_war_declared", &WHO(0, 3)),
        log(0, "2232.01.01", "first_war_won", &WHO(0, 3)),
    ]);
    let s = tell(0, &[a, b], &ev);
    assert_eq!(s.empires[&0].born, None);
    assert_eq!(s.empires[&2].born.as_deref(), Some("2235.11.01"));
    assert_eq!(s.empires[&3].gone.as_deref(), Some("2232.01.01"));
    assert!(s.wars[0].fell);
    let e = s.events.iter().find(|e| e.k == "rebellion").unwrap();
    assert_eq!((e.who.as_slice(), e.sys), (&[1, 2][..], Some(1005)));
    // nobody logged the end of 4: it is somewhere between the two saves
    let e = s.events.iter().find(|e| e.k == "fall").unwrap();
    assert_eq!(
        (e.d.as_str(), e.until.as_deref()),
        ("2240.01.01", Some("2220.01.01"))
    );
    assert_eq!(s.empires[&0].systems, [Some(1.0), Some(2.0)]);
    assert_eq!(s.empires[&4].pops, [Some(100.0), None]);
    // a birth is told by the revolt, not twice
    assert!(s.events.iter().all(|e| e.k != "birth"));
}

#[test]
fn a_fallen_empire_wakes_up() {
    let a = point("2300.01.01", &[(0, &[1])]);
    let mut b = point("2350.01.01", &[(0, &[1])]);
    let mut old = empire("Old Ones", "fallen_empire");
    let mut a = a;
    a.empires.insert(9, old.clone());
    old.kind = "awakened_fallen_empire".into();
    old.kind_since = Some("2341.06.01".into());
    b.empires.insert(9, old);
    let s = tell(0, &[a, b], &origins(&[0]));
    let e = s.events.iter().find(|e| e.k == "awakening").unwrap();
    assert_eq!((e.d.as_str(), e.who.as_slice()), ("2341.06.01", &[9][..]));
    assert_eq!(s.empires[&9].born, None, "it was there all along");
}

#[test]
fn repeated_trouble_is_one_story_and_galaxy_news_is_told_once() {
    let p = point("2300.01.01", &[(0, &[1]), (1, &[2])]);
    let mut ev = origins(&[0, 1]);
    for d in [
        "2210.01.01",
        "2212.01.01",
        "2219.01.01",
        "2250.01.01",
        "2280.01.01",
    ] {
        ev.push(log(1, d, "deficit", &[("country", 1)]));
    }
    for c in [0, 1] {
        ev.push(log(c, "2270.01.01", "galactic_community", &[]));
        ev.push(log(c, "2290.01.01", "great_khan", &[]));
    }
    let mut mega = log(
        1,
        "2260.01.01",
        "megastructure",
        &[("country", 1), ("megastructure", 4)],
    );
    mega.about[1].name = Some("dyson_swarm_3".into());
    let mut relay = log(
        1,
        "2261.01.01",
        "megastructure",
        &[("country", 1), ("megastructure", 5)],
    );
    relay.about[1].name = Some("hyper_relay".into());
    ev.extend([mega, relay]);
    let s = tell(0, &[p], &ev);
    let told: Vec<_> = s.events.iter().map(|e| (e.k, e.lv, e.n)).collect();
    assert_eq!(
        told,
        [
            ("broke", 1, Some(3)),
            ("mega", 1, None),
            ("community", 1, None),
            ("crisis", 1, None),
        ],
        "later single slips and everyday building are left out"
    );
    assert_eq!(s.events[0].until.as_deref(), Some("2219.01.01"));
}

#[test]
fn what_the_viewer_knew_is_kept_by_date() {
    let mut a = point("2220.01.01", &[(0, &[1]), (1, &[2])]);
    let mut b = point("2240.01.01", &[(0, &[1]), (1, &[2]), (2, &[3])]);
    let own = |met: &[u64], intel: &[(u64, i64)]| Own {
        met: met.to_vec(),
        intel: intel.iter().copied().collect::<BTreeMap<_, _>>(),
        ..Default::default()
    };
    a.own.insert(0, own(&[], &[]));
    b.own.insert(0, own(&[1], &[(1, 45), (2, 10)]));
    let s = tell(0, &[a, b], &origins(&[0, 1, 2]));
    assert!(s.empires[&1].met && !s.empires[&2].met && s.empires[&0].met);
    assert_eq!(s.empires[&1].intel, [None, Some(45)]);
    assert_eq!(
        s.empires[&2].intel,
        [None, None],
        "not met, whatever the save says"
    );
}
