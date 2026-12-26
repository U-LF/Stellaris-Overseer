//! The arithmetic of scientists at work: how long a dig takes, what it teaches, when old
//! age may end it, and the best order for several people.
//!
//! The dig rule was checked against every roll logged in real saves (docs/save-format.md,
//! "Science"): every 90 days a ten-sided die, plus the scientist's level and other bonuses,
//! plus the clues so far, less the difficulty. 14 or more finishes the stage, 11 to 13 finds
//! two clues, 6 to 10 one, anything lower nothing.

use std::collections::BTreeMap;

/// What a roll of a dig teaches, by result (nothing found, one clue, two clues).
const ROLL_XP: [f64; 3] = [10.0, 25.0, 40.0];
/// Months to survey one body, roughly; only used to compare training with digging.
const SURVEY_MONTHS: f64 = 1.0;
/// Months nobody is there after a death, before the next one starts.
const HANDOVER: f64 = 3.0;
/// A dig that would take longer than this never ends for any practical purpose.
const NEVER: f64 = 2400.0;

/// The game's own constants (`common/defines`), with the 4.6.2 values as a fallback.
#[derive(Debug, Clone)]
pub struct Rules {
    pub die: (i64, i64),
    pub score: f64,
    pub roll_months: f64,
    pub need_base: f64,
    pub need_scale: f64,
    pub post: f64,
    pub seat: f64,
    pub ruler: f64,
    pub anomaly_xp: f64,
    pub project_xp: f64,
    pub stage_xp: f64,
    pub survey_xp: f64,
    pub old: f64,
    pub old_inc: f64,
    pub very_old: f64,
    pub very_old_inc: f64,
    pub max_level: i64,
    /// Days by how far the scientist is above an anomaly, best first.
    pub anomaly_days: Vec<f64>,
}

impl Rules {
    pub fn new(d: &BTreeMap<String, f64>, anomaly_days: &[f64]) -> Rules {
        let g = |k: &str, or: f64| d.get(k).copied().unwrap_or(or);
        Rules {
            die: (
                g("ARCHAEOLOGICAL_SITE_DICE_ROLL_MIN", 1.0) as i64,
                g("ARCHAEOLOGICAL_SITE_DICE_ROLL_MAX", 10.0) as i64,
            ),
            score: g("ARCHAEOLOGICAL_SITE_DISCOVERY_SCORE", 14.0),
            roll_months: g("ARCHAEOLOGICAL_SITE_DISCOVERY_DAYS", 90.0) / 30.0,
            need_base: g("LEADER_EXPERIENCE_REQUIREMENT_BASE_VALUE", 100.0),
            need_scale: g("LEADER_EXPERIENCE_REQUIREMENT_SCALE_VALUE", 300.0),
            post: g("LEADER_ASSIGNED_MONTHLY_EXPERIENCE", 5.0),
            seat: g("LEADER_COUNCILOR_MONTHLY_EXPERIENCE", 5.0),
            ruler: g("LEADER_RULER_EXPERIENCE", 12.0),
            anomaly_xp: g(
                "LEADER_SCIENTIST_SUCCESSFUL_ANOMALY_RESEARCH_EXPERIENCE",
                50.0,
            ),
            project_xp: g(
                "LEADER_SCIENTIST_COMPLETED_SPECIAL_PROJECT_EXPERIENCE",
                100.0,
            ),
            stage_xp: g(
                "LEADER_SCIENTIST_COMPLETED_ARCHAEOLOGICAL_SITE_STAGE_EXPERIENCE",
                75.0,
            ),
            survey_xp: g("LEADER_SCIENTIST_SURVEY_EXPERIENCE", 10.0),
            old: g("LEADER_LIFESPAN_DEATH_CHANCE_AGE", 80.0),
            old_inc: g("LEADER_LIFESPAN_DEATH_CHANCE_INC", 0.002),
            very_old: g("LEADER_LIFESPAN_HIGH_DEATH_CHANCE_AGE", 1.2),
            very_old_inc: g("LEADER_LIFESPAN_HIGH_DEATH_CHANCE_INC", 0.02),
            max_level: g("LEADER_MAX_SKILL_CAP", 10.0) as i64,
            anomaly_days: if anomaly_days.is_empty() {
                [
                    20, 24, 30, 35, 45, 55, 65, 80, 100, 120, 180, 300, 540, 720, 1080, 1440, 2160,
                    2880, 5760,
                ]
                .iter()
                .map(|x| *x as f64)
                .collect()
            } else {
                anomaly_days.to_vec()
            },
        }
    }

    /// Experience to get from `level` to the next.
    pub fn need(&self, level: i64) -> f64 {
        let l = level as f64;
        self.need_base * l + self.need_scale / 2.0 * l * (l + 1.0)
    }

    /// The chance to die in one month at `age`, for somebody who can die from `from` on.
    pub fn death(&self, age: f64, from: f64) -> f64 {
        if age <= from {
            return 0.0;
        }
        // the slow rise stops where the fast one starts
        let high = from * self.very_old;
        self.old_inc * (age.min(high) - from) + self.very_old_inc * (age - high).max(0.0)
    }

    /// The lowest bonus (level and everything else) with which a stage can ever move.
    pub fn least(&self, difficulty: f64) -> f64 {
        // the best die has to reach one clue, eight short of finishing
        self.score - 8.0 + difficulty - self.die.1 as f64
    }
}

/// xorshift64*: small, fast and the same everywhere, so a save always gives the same plan.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn die(&mut self, (a, b): (i64, i64)) -> f64 {
        (a + (self.unit() * (b - a + 1) as f64) as i64) as f64
    }
}

/// What a trait, a tradition or a councilor adds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Boost {
    pub clues: f64,
    pub speed: f64,
    pub exp: f64,
}

impl Boost {
    pub fn is_none(&self) -> bool {
        self.clues == 0.0 && self.speed == 0.0 && self.exp == 0.0
    }
    pub fn plus(self, o: Boost) -> Boost {
        Boost {
            clues: self.clues + o.clues,
            speed: self.speed + o.speed,
            exp: self.exp + o.exp,
        }
    }
    pub fn minus(self, o: Boost) -> Boost {
        self.plus(Boost {
            clues: -o.clues,
            speed: -o.speed,
            exp: -o.exp,
        })
    }
}

/// A trait to take at a level, and whether it helps everybody (a councilor's).
#[derive(Debug, Clone, Copy)]
pub struct Pick {
    pub level: i64,
    pub boost: Boost,
    pub all: bool,
}

/// Somebody who could work.
#[derive(Debug, Clone)]
pub struct Person {
    /// Their place in [`World::people`].
    pub me: usize,
    pub level: i64,
    /// Levels on top of the earned one.
    pub bonus_level: i64,
    pub xp: f64,
    /// Experience a month from the post and the council seat, before bonuses.
    pub monthly: f64,
    /// Own and empire-wide bonuses, as things stand today.
    pub boost: Boost,
    pub anomaly_speed: f64,
    pub age: f64,
    /// Can die of old age from here on; infinite when immortal.
    pub old_from: f64,
    /// Where they start, as an index into the distance table.
    pub at: usize,
    pub picks: Vec<Pick>,
}

/// Somebody whose council seat helps every scientist until they die.
#[derive(Debug, Clone)]
pub struct Giver {
    pub boost: Boost,
    pub age: f64,
    pub old_from: f64,
    /// The scientist this is, when they are one of the people of the plan.
    pub person: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum Work {
    /// Difficulty of the stages left, the clues already found in the first of them, and
    /// months until its next roll when somebody is at it.
    Dig {
        stages: Vec<f64>,
        clues: f64,
    },
    Anomaly {
        level: f64,
    },
    /// A special project: so many months, whoever does it, from level `skill` on.
    Stay {
        months: f64,
        skill: i64,
    },
}

#[derive(Debug, Clone)]
pub struct Job {
    pub work: Work,
    /// Where it is, as an index into the distance table.
    pub at: usize,
    pub value: f64,
    /// Months from now after which the way there may close.
    pub until: Option<f64>,
    /// The work has to be finished by `until`, not just begun: a project with a time limit.
    pub timed: bool,
    /// Who is at it already, and the share of the study still to do.
    pub begun: Option<(usize, f64)>,
    /// Another job that has to be finished first.
    pub after: Option<usize>,
    /// People who can't do it for a reason other than their level.
    pub not: Vec<usize>,
}

/// The whole situation: rules, people, jobs and how far everything is apart.
#[derive(Debug, Clone)]
pub struct World {
    pub rules: Rules,
    pub people: Vec<Person>,
    pub givers: Vec<Giver>,
    pub jobs: Vec<Job>,
    /// Jumps between places; None when there is no open way.
    pub jumps: Vec<Vec<Option<f64>>>,
    pub months_per_jump: f64,
    /// Where a newly hired scientist starts.
    pub home: usize,
    /// What the empire gives a scientist without traits of their own.
    pub plain: Boost,
    pub plain_anomaly: f64,
    /// Age from which a newly hired scientist can die.
    pub plain_old: f64,
    /// Averages already worked out, by edge and clues.
    pub seen: Seen,
}

/// (edge × 100, clues) → what [`World::stage`] says.
pub type Seen = std::cell::RefCell<BTreeMap<(i64, i64), Option<(f64, f64)>>>;

#[derive(Debug, Clone)]
struct State {
    t: f64,
    level: i64,
    xp: f64,
    at: usize,
    ups: Vec<(i64, f64)>,
}

/// One effect on everybody between two moments.
#[derive(Debug, Clone, Copy)]
struct Span {
    /// Whose pick it is: they count their own from the moment they take it.
    by: usize,
    from: f64,
    until: f64,
    boost: Boost,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Done {
    start: f64,
    /// When the one who finished it began.
    took: f64,
    end: f64,
    /// Who finished it; the number of people means a new hire.
    by: usize,
}

/// The middle and the spread of many tries, in months from now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spread {
    pub mid: f64,
    pub low: f64,
    pub high: f64,
}

fn spread(mut v: Vec<f64>) -> Spread {
    if v.is_empty() {
        return Spread::default();
    }
    v.sort_by(f64::total_cmp);
    let at = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    Spread {
        mid: at(0.5),
        low: at(0.1),
        high: at(0.9),
    }
}

/// One job of a plan, over many tries.
#[derive(Debug, Clone)]
pub struct Step {
    pub job: usize,
    pub start: Spread,
    pub end: Spread,
    /// Share of the tries in which the person it was given to finished it.
    pub own: f64,
    /// Who finishes it most often; the number of people means a new hire.
    pub by: usize,
    /// When they began, in those tries.
    pub took: Spread,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    /// Steps by job, in no particular order.
    pub steps: BTreeMap<usize, Step>,
    /// Per person: level → month it is reached, when most tries reach it.
    pub ups: Vec<BTreeMap<i64, f64>>,
    /// Per person: month of death, when they can die.
    pub dies: Vec<Option<f64>>,
    /// Per giver.
    pub givers: Vec<Option<f64>>,
}

impl World {
    /// Rolls until a stage is finished: the expected number, and what they teach, for a
    /// scientist `edge` above the difficulty. None when it can never move.
    pub fn stage(&self, edge: f64, clues: f64) -> Option<(f64, f64)> {
        let key = ((edge * 100.0).round() as i64, clues as i64);
        if let Some(x) = self.seen.borrow().get(&key) {
            return *x;
        }
        let x = self.stage_new(edge, clues);
        self.seen.borrow_mut().insert(key, x);
        x
    }

    fn stage_new(&self, edge: f64, clues: f64) -> Option<(f64, f64)> {
        let r = &self.rules;
        let faces = (r.die.0..=r.die.1).map(|d| d as f64);
        let n = (r.die.1 - r.die.0 + 1) as f64;
        // from many clues, where every roll finishes it, back to the clues so far
        let top = (r.score - edge - r.die.0 as f64).max(clues).max(0.0) as i64;
        let mut rolls = vec![0.0; (top + 3) as usize];
        let mut xp = vec![0.0; (top + 3) as usize];
        for c in (clues as i64..=top + 2).rev() {
            let (mut same, mut e, mut x) = (0.0, 0.0, 0.0);
            for d in faces.clone() {
                let s = d + edge + c as f64;
                if s >= r.score {
                    x += r.stage_xp;
                } else if s <= r.score - 9.0 {
                    same += 1.0;
                    x += ROLL_XP[0];
                } else {
                    let two = s > r.score - 4.0;
                    let to = ((c + 1 + two as i64) as usize).min(rolls.len() - 1);
                    e += rolls[to];
                    x += ROLL_XP[1 + two as usize] + xp[to];
                }
            }
            if same >= n {
                return None;
            }
            rolls[c as usize] = (n + e) / (n - same);
            xp[c as usize] = x / (n - same);
        }
        Some((rolls[clues as usize], xp[clues as usize]))
    }

    /// The share of a job left for `i` when it is the first they do: only the one who is at
    /// it already has less.
    fn share(&self, i: usize, j: usize, t: f64) -> f64 {
        match self.jobs[j].begun {
            Some((who, left)) if who == i && t <= 0.0 => left,
            _ => 1.0,
        }
    }

    /// Months to study an anomaly.
    pub fn study(&self, level: f64, skill: f64, speed: f64) -> f64 {
        let d = &self.rules.anomaly_days;
        let at = (d.len() / 2) as f64 + (level - skill).round();
        d[at.clamp(0.0, (d.len() - 1) as f64) as usize] / 30.0 / (1.0 + speed).max(0.1)
    }

    fn gain(&self, p: &Person, s: &mut State, x: f64, exp: f64) {
        s.xp += x * (1.0 + exp).max(0.0);
        while s.level < self.rules.max_level && s.xp >= self.rules.need(s.level) {
            s.xp -= self.rules.need(s.level);
            s.level += 1;
            s.ups.push((s.level, s.t));
        }
        let _ = p;
    }

    /// Everything that helps `p` at the moment `t`.
    fn boost(&self, p: &Person, s: &State, spans: &[Span]) -> Boost {
        let mut b = p.boost;
        for k in p.picks.iter().filter(|k| k.level <= s.level) {
            b = b.plus(k.boost);
        }
        for x in spans.iter().filter(|x| x.by != p.me) {
            if s.t >= x.from && s.t < x.until {
                b = b.plus(x.boost);
            }
        }
        b
    }

    fn wait(&self, p: &Person, s: &mut State, spans: &[Span], months: f64) {
        let b = self.boost(p, s, spans);
        s.t += months;
        self.gain(p, s, p.monthly * months, b.exp);
    }

    /// The month `age` ends a life, tried once.
    fn dies(&self, age: f64, old_from: f64, rng: &mut Rng) -> f64 {
        if !old_from.is_finite() {
            return f64::INFINITY;
        }
        let mut m = ((old_from - age) * 12.0).max(0.0).floor();
        loop {
            m += 1.0;
            let c = self.rules.death(age + m / 12.0, old_from);
            if c > 0.0 && rng.unit() < c {
                return m;
            }
            if m > 12_000.0 {
                return f64::INFINITY;
            }
        }
    }

    /// The month by which half would have died; None for somebody who can't.
    pub fn likely_death(&self, age: f64, old_from: f64) -> Option<f64> {
        if !old_from.is_finite() {
            return None;
        }
        let (mut alive, mut m) = (1.0, 0.0);
        while alive > 0.5 && m < 12_000.0 {
            m += 1.0;
            alive *= 1.0 - self.rules.death(age + m / 12.0, old_from).min(1.0);
        }
        Some(m)
    }

    /// How likely somebody is still alive after `months`.
    pub fn alive(&self, age: f64, old_from: f64, months: f64) -> f64 {
        if !old_from.is_finite() || age + months / 12.0 <= old_from {
            return 1.0;
        }
        let mut alive = 1.0;
        let from = ((old_from - age) * 12.0).max(0.0) as i64;
        for m in from..months.min(12_000.0) as i64 {
            alive *= 1.0
                - self
                    .rules
                    .death(age + (m + 1) as f64 / 12.0, old_from)
                    .min(1.0);
        }
        alive
    }

    /// Does one job, dice and all. Returns the stages left when `stop` came first.
    #[allow(clippy::too_many_arguments)]
    fn work(
        &self,
        p: &Person,
        s: &mut State,
        spans: &[Span],
        work: &Work,
        share: f64,
        stop: f64,
        rng: &mut Rng,
    ) -> Option<Work> {
        match work {
            Work::Anomaly { level } => {
                let m = self.study(*level, (s.level + p.bonus_level) as f64, p.anomaly_speed);
                self.wait(p, s, spans, m * share);
                if s.t >= stop {
                    return Some(work.clone());
                }
                let e = self.boost(p, s, spans).exp;
                self.gain(p, s, self.rules.anomaly_xp, e);
                None
            }
            Work::Stay { months, .. } => {
                self.wait(p, s, spans, *months);
                if s.t >= stop {
                    return Some(work.clone());
                }
                let e = self.boost(p, s, spans).exp;
                self.gain(p, s, self.rules.project_xp, e);
                None
            }
            Work::Dig { stages, clues } => {
                let mut c = *clues;
                for (i, d) in stages.iter().enumerate() {
                    loop {
                        let b = self.boost(p, s, spans);
                        self.wait(
                            p,
                            s,
                            spans,
                            self.rules.roll_months / (1.0 + b.speed).max(0.1),
                        );
                        if s.t >= stop || s.t > NEVER {
                            return Some(Work::Dig {
                                stages: stages[i..].to_vec(),
                                clues: c,
                            });
                        }
                        let b = self.boost(p, s, spans);
                        let r = rng.die(self.rules.die)
                            + (s.level + p.bonus_level) as f64
                            + b.clues
                            + c
                            - d;
                        if r >= self.rules.score {
                            self.gain(p, s, self.rules.stage_xp, b.exp);
                            break;
                        }
                        let k = if r <= self.rules.score - 9.0 {
                            0
                        } else if r <= self.rules.score - 4.0 {
                            1
                        } else {
                            2
                        };
                        c += k as f64;
                        self.gain(p, s, ROLL_XP[k], b.exp);
                    }
                    c = 0.0;
                }
                None
            }
        }
    }

    fn start(&self, p: &Person) -> State {
        State {
            t: 0.0,
            level: p.level,
            xp: p.xp,
            at: p.at,
            ups: Vec::new(),
        }
    }

    /// Plays a plan through once.
    fn once(
        &self,
        plan: &[Vec<usize>],
        rng: &mut Rng,
    ) -> (BTreeMap<usize, Done>, Vec<State>, Vec<f64>, Vec<f64>) {
        let n = self.people.len();
        let dies: Vec<f64> = self
            .people
            .iter()
            .map(|p| self.dies(p.age, p.old_from, rng))
            .collect();
        let gone: Vec<f64> = self
            .givers
            .iter()
            .map(|g| match g.person {
                Some(i) => dies[i],
                None => self.dies(g.age, g.old_from, rng),
            })
            .collect();
        // a councilor's help is part of everybody's bonus today, and is lost with them
        let mut spans: Vec<Span> = self
            .givers
            .iter()
            .zip(&gone)
            .map(|(g, &d)| Span {
                by: usize::MAX,
                from: d,
                until: f64::INFINITY,
                boost: Boost::default().minus(g.boost),
            })
            .collect();

        let mut done: BTreeMap<usize, Done> = BTreeMap::new();
        let mut left: Vec<(usize, Work, f64, f64)> = Vec::new();
        let mut states: Vec<State> = self.people.iter().map(|p| self.start(p)).collect();
        // people whose picks help everybody go first, so the others can count on them
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| !self.people[i].picks.iter().any(|k| k.all));
        let mut at = vec![0usize; n];
        let mut hire: Option<State> = None;
        let new = Person {
            me: usize::MAX - 1,
            level: 1,
            bonus_level: 0,
            xp: 0.0,
            monthly: self.rules.post,
            boost: self.plain,
            anomaly_speed: self.plain_anomaly,
            age: 35.0,
            old_from: self.plain_old,
            at: self.home,
            picks: Vec::new(),
        };
        let ready = |j: usize, done: &BTreeMap<usize, Done>| {
            self.jobs[j].after.is_none_or(|a| done.contains_key(&a))
        };
        loop {
            // everybody goes down their own list for as long as nothing on it waits for others
            let mut moved = false;
            for &i in &order {
                let p = &self.people[i];
                let list = plan.get(i).map(Vec::as_slice).unwrap_or(&[]);
                while at[i] < list.len() && ready(list[at[i]], &done) {
                    let j = list[at[i]];
                    at[i] += 1;
                    moved = true;
                    let job = &self.jobs[j];
                    let s = &mut states[i];
                    let ups = s.ups.len();
                    if let Some(d) = job.after.and_then(|a| done.get(&a)) {
                        let w = (d.end - s.t).max(0.0);
                        self.wait(p, s, &spans, w);
                    }
                    let go = self.jumps[s.at][job.at].unwrap_or(0.0) * self.months_per_jump;
                    self.wait(p, s, &spans, go);
                    s.at = job.at;
                    let begun = s.t;
                    let share = self.share(i, j, s.t);
                    let rest = if s.t >= dies[i] {
                        Some(job.work.clone())
                    } else {
                        self.work(p, s, &spans, &job.work, share, dies[i], rng)
                    };
                    let won: Vec<(i64, f64)> = s.ups[ups..].to_vec();
                    match rest {
                        None => {
                            let end = s.t;
                            done.insert(
                                j,
                                Done {
                                    start: begun,
                                    took: begun,
                                    end,
                                    by: i,
                                },
                            );
                        }
                        Some(w) => {
                            // dead, or at something that never ends
                            let end = dies[i].min(s.t.max(begun));
                            left.push((j, w, end, begun.min(end)));
                            for &q in &list[at[i]..] {
                                left.push((q, self.jobs[q].work.clone(), end, f64::INFINITY));
                            }
                            at[i] = list.len();
                        }
                    }
                    for k in p.picks.iter().filter(|k| k.all) {
                        if let Some((_, from)) = won.iter().find(|(l, _)| *l == k.level) {
                            spans.push(Span {
                                by: i,
                                from: *from,
                                until: dies[i],
                                boost: k.boost,
                            });
                        }
                    }
                }
            }
            if moved {
                continue;
            }
            // what the dead left goes to whoever is free first, else to somebody new
            let Some(k) = left.iter().position(|x| ready(x.0, &done)) else {
                break;
            };
            let (j, work, from, begun) = left.remove(k);
            let job = &self.jobs[j];
            let mut from = from + HANDOVER;
            if let Some(d) = job.after.and_then(|a| done.get(&a)) {
                from = from.max(d.end);
            }
            let next = (0..n)
                .filter(|i| {
                    !job.not.contains(i)
                        && at[*i] >= plan.get(*i).map_or(0, Vec::len)
                        && states[*i].t.max(from) < dies[*i] - 24.0
                })
                .min_by(|a, b| states[*a].t.max(from).total_cmp(&states[*b].t.max(from)));
            let (p, s, by) = match next {
                Some(i) => (&self.people[i], &mut states[i], i),
                None => {
                    let s = hire.get_or_insert_with(|| {
                        let mut s = self.start(&new);
                        s.t = from;
                        s
                    });
                    (&new, s, n)
                }
            };
            let w = (from - s.t).max(0.0);
            self.wait(p, s, &spans, w);
            let go = self.jumps[s.at][job.at].unwrap_or(0.0) * self.months_per_jump;
            self.wait(p, s, &spans, go);
            s.at = job.at;
            let took = s.t;
            let start = begun.min(took);
            let _ = self.work(p, s, &spans, &work, 1.0, f64::INFINITY, rng);
            let end = s.t;
            done.insert(
                j,
                Done {
                    start,
                    took,
                    end,
                    by,
                },
            );
        }
        (done, states, dies, gone)
    }

    /// Plays a plan through `tries` times.
    pub fn play(&self, plan: &[Vec<usize>], tries: usize, seed: u64) -> Outcome {
        let mut rng = Rng::new(seed);
        let n = self.people.len();
        #[derive(Default)]
        struct Tally {
            start: Vec<f64>,
            end: Vec<f64>,
            /// By who finished it: when they began.
            by: BTreeMap<usize, Vec<f64>>,
        }
        let mut at: BTreeMap<usize, Tally> = BTreeMap::new();
        let mut ups: Vec<BTreeMap<i64, Vec<f64>>> = vec![BTreeMap::new(); n];
        let mut dies: Vec<Vec<f64>> = vec![Vec::new(); n];
        let mut gone: Vec<Vec<f64>> = vec![Vec::new(); self.givers.len()];
        let owner: BTreeMap<usize, usize> = plan
            .iter()
            .enumerate()
            .flat_map(|(i, l)| l.iter().map(move |&j| (j, i)))
            .collect();
        for _ in 0..tries {
            let (done, states, d, g) = self.once(plan, &mut rng);
            for (j, x) in done {
                let e = at.entry(j).or_default();
                e.start.push(x.start);
                e.end.push(x.end);
                e.by.entry(x.by).or_default().push(x.took);
            }
            for (i, s) in states.iter().enumerate() {
                for &(l, m) in &s.ups {
                    if m < d[i] {
                        ups[i].entry(l).or_default().push(m);
                    }
                }
            }
            (0..n).for_each(|i| dies[i].push(d[i]));
            (0..g.len()).for_each(|i| gone[i].push(g[i]));
        }
        let mid = |v: Vec<f64>| Some(spread(v).mid).filter(|x| x.is_finite());
        Outcome {
            steps: at
                .into_iter()
                .map(|(job, x)| {
                    let own = owner
                        .get(&job)
                        .and_then(|o| x.by.get(o))
                        .map_or(0, Vec::len);
                    let (by, took) =
                        x.by.into_iter()
                            .max_by_key(|(_, v)| v.len())
                            .unwrap_or_default();
                    (
                        job,
                        Step {
                            job,
                            start: spread(x.start),
                            end: spread(x.end),
                            own: own as f64 / tries as f64,
                            by,
                            took: spread(took),
                        },
                    )
                })
                .collect(),
            ups: ups
                .into_iter()
                .map(|m| {
                    m.into_iter()
                        .filter(|(_, v)| v.len() as f64 > 0.6 * tries as f64)
                        .map(|(l, v)| (l, spread(v).mid))
                        .collect()
                })
                .collect(),
            dies: dies.into_iter().map(mid).collect(),
            givers: gone.into_iter().map(mid).collect(),
        }
    }

    /// Mean months one person needs for one job starting today, without the trip, and the
    /// share of tries that finish it at all. Nobody dies here: this is about the work.
    pub fn alone(&self, person: &Person, work: &Work, tries: usize, seed: u64) -> Option<f64> {
        let mut rng = Rng::new(seed);
        let mut sum = 0.0;
        for _ in 0..tries {
            let mut s = self.start(person);
            if self
                .work(person, &mut s, &[], work, 1.0, f64::INFINITY, &mut rng)
                .is_some()
            {
                return None;
            }
            sum += s.t;
        }
        Some(sum / tries as f64)
    }

    /// Whether somebody could start today and get to the end: what they learn on the way
    /// counts, exactly as in a plan.
    pub fn able(&self, person: &Person, work: &Work) -> bool {
        self.average(person, &mut self.start(person), work, 1.0)
    }

    /// Whether the work can move at all for them today, even if a later stage can't.
    pub fn moves(&self, person: &Person, work: &Work) -> bool {
        match work {
            Work::Dig { stages, clues } => stages.first().is_none_or(|d| {
                (person.level + person.bonus_level) as f64 + person.boost.clues + *clues
                    >= self.rules.least(*d)
            }),
            _ => self.able(person, work),
        }
    }

    /// The level from which `person` could do it, starting fresh at that level: the next one
    /// that will do for somebody who can't yet, the lowest that still would for the others.
    pub fn need(&self, person: &Person, work: &Work) -> Option<i64> {
        let at = |l: i64| {
            let mut p = person.clone();
            (p.level, p.xp) = (l, 0.0);
            self.able(&p, work)
        };
        if !self.able(person, work) {
            return (person.level + 1..=self.rules.max_level).find(|&l| at(l));
        }
        let mut low = person.level;
        while low > 1 && at(low - 1) {
            low -= 1;
        }
        Some(low)
    }

    /// Training first: months of surveying to the next level, then the whole wait.
    pub fn trained(
        &self,
        person: &Person,
        work: &Work,
        tries: usize,
        seed: u64,
    ) -> Option<(f64, f64)> {
        if person.level >= self.rules.max_level {
            return None;
        }
        let mut s = self.start(person);
        while s.level == person.level && s.t < NEVER {
            self.wait(person, &mut s, &[], SURVEY_MONTHS);
            let e = person.boost.exp;
            self.gain(person, &mut s, self.rules.survey_xp, e);
        }
        let mut later = person.clone();
        (later.level, later.xp) = (s.level, s.xp);
        Some((s.t, s.t + self.alone(&later, work, tries, seed)?))
    }

    // ------------------------------------------------------------------ the best order

    /// One job without dice: averages for each stage, levels gained on the way. False when
    /// it can't be finished.
    fn average(&self, p: &Person, s: &mut State, work: &Work, share: f64) -> bool {
        match work {
            Work::Anomaly { level } => {
                let m = self.study(*level, (s.level + p.bonus_level) as f64, p.anomaly_speed);
                self.wait(p, s, &[], m * share);
                let e = self.boost(p, s, &[]).exp;
                self.gain(p, s, self.rules.anomaly_xp, e);
            }
            Work::Stay { months, skill } => {
                if s.level + p.bonus_level < *skill {
                    return false;
                }
                self.wait(p, s, &[], *months);
                let e = self.boost(p, s, &[]).exp;
                self.gain(p, s, self.rules.project_xp, e);
            }
            Work::Dig { stages, clues } => {
                for (k, d) in stages.iter().enumerate() {
                    let b = self.boost(p, s, &[]);
                    let edge = (s.level + p.bonus_level) as f64 + b.clues - d;
                    let Some((rolls, xp)) = self.stage(edge, if k == 0 { *clues } else { 0.0 })
                    else {
                        return false;
                    };
                    let m = rolls * self.rules.roll_months / (1.0 + b.speed).max(0.1);
                    self.wait(p, s, &[], m);
                    self.gain(p, s, xp, b.exp);
                }
            }
        }
        true
    }

    /// Expected month a list of jobs is finished, one by one, without dice. Used to compare
    /// orders, never shown.
    fn expect(&self, i: usize, list: &[usize], ends: &mut BTreeMap<usize, f64>) -> f64 {
        let p = &self.people[i];
        let mut s = self.start(p);
        let mut worth = 0.0;
        for &j in list {
            let job = &self.jobs[j];
            let Some(jumps) = self.jumps[s.at][job.at] else {
                return -1.0;
            };
            if job.not.contains(&i) {
                return -1.0;
            }
            if let Some(a) = job.after {
                match ends.get(&a) {
                    Some(&e) => {
                        if e > s.t {
                            let w = e - s.t;
                            self.wait(p, &mut s, &[], w);
                        }
                    }
                    None => return -1.0,
                }
            }
            self.wait(p, &mut s, &[], jumps * self.months_per_jump);
            s.at = job.at;
            let late = |t: f64| job.until.is_some_and(|u| t > u);
            let share = self.share(i, j, s.t);
            if late(s.t) || !self.average(p, &mut s, &job.work, share) || job.timed && late(s.t) {
                return -1.0;
            }
            ends.insert(j, s.t);
            // when they are likely gone by then, somebody else has to come and finish it
            let alive = self.alive(p.age, p.old_from, s.t);
            worth += job.value * (0.3 + 0.7 * alive) * (-s.t / PATIENCE).exp();
        }
        worth
    }

    fn worth(&self, plan: &[Vec<usize>]) -> f64 {
        // parts of a story can be in different hands: go round until everybody's list fits
        let mut ends = BTreeMap::new();
        let mut order: Vec<usize> = (0..plan.len()).collect();
        let mut sum = 0.0;
        for _ in 0..plan.len().max(1) {
            let mut again = Vec::new();
            for &i in &order {
                let mut e = ends.clone();
                let w = self.expect(i, &plan[i], &mut e);
                if w < 0.0 {
                    again.push(i);
                } else {
                    sum += w;
                    ends = e;
                }
            }
            if again.is_empty() {
                return sum;
            }
            if again.len() == order.len() {
                return -1.0;
            }
            order = again;
        }
        -1.0
    }

    /// Who should do what, in which order: the most worth, the soonest. Jobs nobody can do
    /// are left out. The first `core` jobs are shuffled until nothing helps; the rest find
    /// their place in between. `stay` is what somebody is at already: leaving it has to be
    /// clearly better.
    pub fn best(&self, most: usize, core: usize, stay: &[Option<usize>]) -> Vec<Vec<usize>> {
        let worth = |p: &[Vec<usize>]| {
            let w = self.worth(p);
            let at = (stay.iter().enumerate())
                .filter(|(i, s)| s.is_some() && p[*i].first() == s.as_ref())
                .count();
            if w < 0.0 {
                w
            } else {
                w * (1.0 + 0.05 * at as f64)
            }
        };
        let n = self.people.len();
        let mut plan: Vec<Vec<usize>> = vec![Vec::new(); n];
        if n == 0 {
            return plan;
        }
        let mut jobs: Vec<usize> = (0..self.jobs.len()).collect();
        // a part that follows another comes after it
        jobs.sort_by(|&a, &b| {
            let depth = |mut j: usize| {
                let mut d = 0;
                while let Some(x) = self.jobs[j].after {
                    d += 1;
                    j = x;
                    if d > 20 {
                        break;
                    }
                }
                d
            };
            depth(a)
                .cmp(&depth(b))
                .then(self.jobs[b].value.total_cmp(&self.jobs[a].value))
                .then(a.cmp(&b))
        });
        let mut now = 0.0;
        // every job in the place where it adds the most. What nobody can do yet may fit in
        // later, once the others have taught somebody enough, so what is left tries again
        let place = |plan: &mut Vec<Vec<usize>>, now: &mut f64, mut left: Vec<usize>| loop {
            let before = left.len();
            left.retain(|&j| {
                let mut top: Option<(f64, usize, usize)> = None;
                for i in 0..n {
                    if plan[i].len() >= most {
                        continue;
                    }
                    for k in 0..=plan[i].len() {
                        plan[i].insert(k, j);
                        let w = worth(plan);
                        plan[i].remove(k);
                        if w > *now + 1e-9 && top.is_none_or(|t| w > t.0 + 1e-9) {
                            top = Some((w, i, k));
                        }
                    }
                }
                if let Some((w, i, k)) = top {
                    plan[i].insert(k, j);
                    *now = w;
                }
                top.is_none()
            });
            if left.is_empty() || left.len() == before {
                return left;
            }
        };
        let (first, rest): (Vec<usize>, Vec<usize>) = jobs.into_iter().partition(|j| *j < core);
        let left = place(&mut plan, &mut now, first);
        // move one job, or swap two, for as long as that helps
        for _ in 0..40 {
            let mut top: Option<(f64, Vec<Vec<usize>>)> = None;
            let mut see = |p: Vec<Vec<usize>>, w: f64| {
                if w > now + 1e-6 && top.as_ref().is_none_or(|t| w > t.0 + 1e-9) {
                    top = Some((w, p));
                }
            };
            for i in 0..n {
                for k in 0..plan[i].len() {
                    let mut p = plan.clone();
                    let j = p[i].remove(k);
                    for i2 in 0..n {
                        if i2 != i && p[i2].len() >= most {
                            continue;
                        }
                        for k2 in 0..=p[i2].len() {
                            if (i2, k2) == (i, k) {
                                continue;
                            }
                            p[i2].insert(k2, j);
                            let w = worth(&p);
                            see(p.clone(), w);
                            p[i2].remove(k2);
                        }
                    }
                    for i2 in i..n {
                        for k2 in 0..plan[i2].len() {
                            if (i2, k2) <= (i, k) {
                                continue;
                            }
                            let mut p = plan.clone();
                            let a = p[i][k];
                            p[i][k] = p[i2][k2];
                            p[i2][k2] = a;
                            let w = worth(&p);
                            see(p, w);
                        }
                    }
                }
            }
            match top {
                Some((w, p)) => (now, plan) = (w, p),
                None => break,
            }
        }
        place(&mut plan, &mut now, left.into_iter().chain(rest).collect());
        plan
    }
}

/// Months after which a prize counts for about a third: sooner is better, but a relic in
/// twenty years still beats a small sum today.
const PATIENCE: f64 = 180.0;

#[cfg(test)]
mod tests;
