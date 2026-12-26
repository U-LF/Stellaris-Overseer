use super::*;

fn rules() -> Rules {
    Rules::new(&BTreeMap::new(), &[])
}

fn dig(stages: &[f64]) -> Work {
    Work::Dig {
        stages: stages.to_vec(),
        clues: 0.0,
    }
}

fn person(level: i64, xp: f64, monthly: f64, age: f64) -> Person {
    Person {
        me: 0,
        level,
        bonus_level: 0,
        xp,
        monthly,
        boost: Boost {
            clues: 1.0,
            speed: 0.0,
            exp: 0.35,
        },
        anomaly_speed: 0.2,
        age,
        old_from: 100.0,
        at: 0,
        picks: Vec::new(),
    }
}

/// Two scientists of a real save (2303.02.14) and their digs. The expected months come from
/// a separate simulation written in Python before this one.
fn two() -> World {
    let mut greg = person(2, 182.25, 5.0, 33.1);
    greg.at = 0;
    let mut jaro = person(5, 3853.0, 10.0, 86.1);
    jaro.at = 1;
    jaro.me = 1;
    // places: 0 Greg, 1 the empty ship, 2 anomaly, 3 debris, 4 fates, 5 frozen, 6 library, 7 bubble
    let mut jumps = vec![vec![Some(9.0); 8]; 8];
    for (a, b, n) in [
        (1, 2, 4.0),
        (2, 3, 7.0),
        (3, 4, 10.0),
        (0, 5, 8.0),
        (5, 6, 1.0),
        (6, 7, 1.0),
        (5, 7, 2.0),
    ] {
        jumps[a][b] = Some(n);
        jumps[b][a] = Some(n);
    }
    (0..8).for_each(|i| jumps[i][i] = Some(0.0));
    let job = |work: Work, at: usize, value: f64| Job {
        work,
        at,
        value,
        until: None,
        timed: false,
        begun: None,
        after: None,
        not: Vec::new(),
    };
    World {
        rules: rules(),
        people: vec![greg, jaro],
        givers: vec![Giver {
            boost: Boost {
                clues: 1.0,
                speed: 0.0,
                exp: 0.05,
            },
            age: 92.1,
            old_from: 100.0,
            person: None,
        }],
        jobs: vec![
            Job {
                until: Some(59.0),
                ..job(Work::Anomaly { level: 1.0 }, 2, 7.0)
            },
            job(dig(&[9.0, 8.0, 6.0, 6.0]), 3, 16.0),
            job(dig(&[4.0, 5.0, 5.0, 5.0, 6.0, 6.0]), 4, 16.0),
            job(dig(&[1.0, 1.0, 2.0]), 5, 3.0),
            job(dig(&[1.0, 2.0, 3.0, 4.0, 6.0]), 6, 7.0),
            job(dig(&[4.0, 5.0, 3.0]), 7, 3.0),
        ],
        jumps,
        months_per_jump: 1.6,
        home: 0,
        plain: Boost {
            clues: 1.0,
            speed: 0.0,
            exp: 0.35,
        },
        plain_anomaly: 0.2,
        plain_old: 80.0,
        seen: Default::default(),
    }
}

#[test]
fn levels_cost_what_the_game_says() {
    let need: Vec<f64> = (1..=9).map(|l| rules().need(l)).collect();
    assert_eq!(
        need,
        [400.0, 1100.0, 2100.0, 3400.0, 5000.0, 6900.0, 9100.0, 11600.0, 14400.0]
    );
}

#[test]
fn a_stage_needs_ten_and_the_bonus_to_reach_a_clue() {
    let w = two();
    // difficulty 9: six out of ten needs a bonus of 5 at the very least
    assert_eq!(w.rules.least(9.0), 5.0);
    assert!(w.stage(4.0 - 9.0, 0.0).is_none());
    assert!(w.stage(5.0 - 9.0, 0.0).is_some());
    // with an edge of 13 every roll finishes a stage
    let (rolls, xp) = w.stage(13.0, 0.0).unwrap();
    assert_eq!((rolls, xp), (1.0, 75.0));
    // one short of that: a 1 finds two clues, which is enough for the next roll
    let (rolls, xp) = w.stage(12.0, 0.0).unwrap();
    assert!((rolls - 1.1).abs() < 1e-9, "{rolls}");
    assert!((xp - (75.0 + 0.1 * 40.0)).abs() < 1e-9, "{xp}");
}

#[test]
fn averages_and_dice_agree() {
    let mut w = two();
    // no level can be gained, so the dice have to give the exact average
    w.rules.need_base = 1e12;
    for d in [1.0, 4.0, 6.0] {
        let p = &w.people[0];
        let (rolls, _) = w.stage(3.0 - d, 0.0).unwrap();
        let played = w.alone(p, &dig(&[d]), 40_000, 5).unwrap();
        assert!(
            (played / 3.0 / rolls - 1.0).abs() < 0.02,
            "difficulty {d}: {} rolls played, {rolls} expected",
            played / 3.0
        );
    }
}

#[test]
fn old_age_follows_the_two_steps() {
    let r = rules();
    assert_eq!(r.death(100.0, 100.0), 0.0);
    assert!((r.death(110.0, 100.0) - 0.02).abs() < 1e-9);
    // the slow rise stops at 120, where the fast one starts
    assert!((r.death(125.0, 100.0) - (0.04 + 0.1)).abs() < 1e-9);
    let w = two();
    assert_eq!(w.likely_death(86.0, f64::INFINITY), None);
    // half are gone about seven and a half years after they can first die
    let m = w.likely_death(86.1, 100.0).unwrap() / 12.0;
    assert!((20.0..23.0).contains(&m), "{m}");
    assert!((w.alive(86.1, 100.0, m * 12.0) - 0.5).abs() < 0.02);
    assert_eq!(w.alive(86.1, 100.0, 60.0), 1.0);
}

#[test]
fn a_plan_matches_the_other_simulation() {
    let w = two();
    let o = w.play(&[vec![3, 4, 5], vec![0, 1, 2]], 900, 7);
    // job → months from the Python run: (start, end)
    for (job, start, end, off) in [
        (0, 6.4, 7.9, 0.2),
        (1, 19.1, 151.1, 5.0),
        (2, 167.1, 359.8, 22.0),
        (3, 12.8, 63.8, 4.0),
        (4, 65.4, 182.4, 6.0),
        (5, 184.0, 262.0, 10.0),
    ] {
        let s = &o.steps[&job];
        assert!(
            (s.start.mid - start).abs() <= off && (s.end.mid - end).abs() <= off,
            "job {job}: {:?} to {:?}, expected {start} to {end}",
            s.start,
            s.end
        );
    }
    assert!((o.ups[1][&6] - 61.1).abs() < 4.0, "{:?}", o.ups);
    assert!((o.ups[0][&3] - 51.8).abs() < 5.0, "{:?}", o.ups);
    assert!((o.dies[1].unwrap() - 254.0).abs() < 8.0, "{:?}", o.dies);
    assert!((o.givers[0].unwrap() - 183.0).abs() < 8.0);
    // he is usually gone before the long story part is done, and somebody else finishes it
    assert!(o.steps[&2].own < 0.5, "{}", o.steps[&2].own);
}

#[test]
fn the_same_save_gives_the_same_plan() {
    let w = two();
    let p = w.best(8, 14, &[]);
    assert_eq!(p, w.best(8, 14, &[]));
    let (a, b) = (w.play(&p, 200, 3), w.play(&p, 200, 3));
    assert_eq!(a.steps[&1].end, b.steps[&1].end);
}

#[test]
fn the_best_order_puts_the_right_person_on_each_dig() {
    let w = two();
    let p = w.best(8, 14, &[]);
    // the hard dig needs the experienced one, and the way to the anomaly closes in 59 months
    assert!(p[1].contains(&1), "{p:?}");
    assert!(!p[0].contains(&1), "{p:?}");
    assert_eq!(p[1][0], 0, "{p:?}");
    // every job has a place exactly once
    let mut all: Vec<usize> = p.concat();
    all.sort();
    assert_eq!(all, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn parts_of_a_story_stay_in_order() {
    let mut w = two();
    w.jobs[5].after = Some(4);
    w.jobs[4].after = Some(2);
    let p = w.best(8, 14, &[]);
    let o = w.play(&p, 300, 1);
    assert!(o.steps[&4].start.mid >= o.steps[&2].end.mid - 1.0);
    assert!(o.steps[&5].start.mid >= o.steps[&4].end.mid - 1.0);
}

#[test]
fn nobody_and_nothing_are_fine() {
    let mut w = two();
    w.jobs.clear();
    assert_eq!(w.best(8, 14, &[]), vec![Vec::<usize>::new(); 2]);
    assert!(w.play(&[vec![], vec![]], 10, 1).steps.is_empty());
    w.people.clear();
    assert!(w.best(8, 14, &[]).is_empty());
}

#[test]
fn old_age_follows_the_games_own_example() {
    // common/leader_classes/00_README.txt: 2% at 90, 3.2% at 96, 11.2% at 100 with a lifespan of 80
    let r = rules();
    for (age, chance) in [(80.0, 0.0), (90.0, 0.02), (96.0, 0.032), (100.0, 0.112)] {
        assert!(
            (r.death(age, 80.0) - chance).abs() < 1e-9,
            "at {age}: {}",
            r.death(age, 80.0)
        );
    }
}

#[test]
fn what_is_learnt_on_the_way_counts() {
    let w = two();
    let mut p = w.people[0].clone();
    (p.level, p.xp, p.boost.clues) = (1, 0.0, 0.0);
    // the last stage needs level 2, which the first four teach
    let library = dig(&[1.0, 2.0, 3.0, 4.0, 6.0]);
    assert!(w.able(&p, &library) && w.moves(&p, &library));
    assert_eq!(w.need(&p, &library), Some(1));
    // the same stage at once: nothing moves
    assert!(!w.able(&p, &dig(&[6.0])) && !w.moves(&p, &dig(&[6.0])));
    assert_eq!(w.need(&p, &dig(&[6.0])), Some(2));
    // an easy start doesn't help with what is far too hard
    let steep = dig(&[1.0, 9.0]);
    assert!(w.moves(&p, &steep) && !w.able(&p, &steep));
    assert!(w.need(&p, &steep) > Some(3));
}

#[test]
fn a_time_limit_covers_the_work_too() {
    let mut w = two();
    let work = Work::Stay {
        months: 6.0,
        skill: 0,
    };
    let at = w.people[1].at;
    w.jobs = vec![Job {
        work,
        at,
        value: 7.0,
        until: Some(3.0),
        timed: false,
        begun: None,
        after: None,
        not: Vec::new(),
    }];
    // borders that close after three months don't end the work of somebody who is in
    assert_eq!(w.best(8, 14, &[]).concat(), [0]);
    w.jobs[0].timed = true;
    assert!(w.best(8, 14, &[]).concat().is_empty());
    w.jobs[0].until = Some(7.0);
    assert_eq!(w.best(8, 14, &[]).concat(), [0]);
}

#[test]
fn a_project_can_ask_for_a_level() {
    let w = two();
    let work = |skill| Work::Stay { months: 6.0, skill };
    let p = &w.people[0];
    assert!(w.able(p, &work(p.level)) && !w.able(p, &work(p.level + 1)));
    assert_eq!(w.need(p, &work(4)), Some(4));
}

#[test]
fn a_study_under_way_only_takes_the_rest() {
    let mut w = two();
    let at = w.people[1].at;
    w.jobs.truncate(1);
    (w.jobs[0].at, w.jobs[0].until) = (at, None);
    let ends = |w: &World, i: usize| {
        let mut plan = vec![Vec::new(), Vec::new()];
        plan[i].push(0);
        w.play(&plan, 40, 1).steps[&0].end.mid
    };
    let whole = ends(&w, 1);
    w.jobs[0].begun = Some((1, 0.25));
    assert!((ends(&w, 1) - whole * 0.25).abs() < 1e-6);
    // somebody else starts from nothing
    w.jobs[0].begun = Some((0, 0.25));
    assert!((ends(&w, 1) - whole).abs() < 1e-6);
}

#[test]
fn nobody_is_sent_where_they_cannot_go() {
    let mut w = two();
    w.jobs.truncate(2);
    w.jobs.iter_mut().for_each(|j| j.not = vec![0, 1]);
    assert!(w.best(8, 14, &[]).concat().is_empty());
}

#[test]
fn work_that_never_ends_still_gives_numbers() {
    let mut w = two();
    for p in &mut w.people {
        (p.old_from, p.monthly) = (f64::INFINITY, 0.0);
        p.boost.exp = -1.0;
    }
    w.jobs = vec![w.jobs[1].clone(), w.jobs[3].clone()];
    w.jobs[0].work = dig(&[30.0]);
    let o = w.play(&[vec![0, 1], vec![]], 20, 1);
    assert!(o
        .steps
        .values()
        .all(|s| s.end.mid.is_finite() && s.start.mid.is_finite()));
}
