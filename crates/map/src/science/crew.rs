//! The empire's scientists as the arithmetic needs them: their level, what helps them, how
//! long they may live, and which traits are worth taking.

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_gamedata::cond::Cond;
use stellaris_gamedata::modifiers::Fields;
use stellaris_gamedata::science::{
    Slot, TraitDef, ANOMALY_SPEED, DIG_CLUES, DIG_SPEED, EXP, LIFE_ADD, LIFE_MULT,
};
use stellaris_gamedata::world::eval3;
use stellaris_save::extract::science::SLeader;
use stellaris_techtree::mods::EmpireMods;

use super::sim::{Boost, Giver, Person, Pick, Rules, Work, World};
use crate::Ctx;

/// One scientist as the page shows them.
#[derive(Debug, Clone, Serialize)]
pub struct Crew {
    pub id: u64,
    pub n: String,
    /// The name used in sentences.
    pub s: String,
    pub l: i64,
    pub xp: f64,
    pub need: f64,
    pub age: i64,
    /// Can die of old age from this age on; None for somebody who can't.
    pub old: Option<i64>,
    pub council: bool,
    /// Where they are, or where their ship waits.
    pub sys: Option<u64>,
    /// Their ship: what to do, and more about it.
    pub ship: (String, String),
    /// On the map: "Greg's ship", "The empty ship".
    pub pin: String,
    /// What they can't do, and why.
    pub no: Vec<(String, String)>,
    pub take: Vec<Take>,
}

/// A trait worth taking.
#[derive(Debug, Clone, Serialize)]
pub struct Take {
    /// The level it can first be offered at.
    pub l: i64,
    pub n: String,
    /// Per cent it cuts off a dig.
    pub cut: i64,
    /// It helps every dig of the empire, not only their own.
    pub all: bool,
    #[serde(skip)]
    pub boost: Boost,
}

/// A bonus from one block of fields.
pub fn boost_of(f: &Fields) -> Boost {
    let g = |k: &str| f.iter().filter(|(x, _)| x == k).map(|x| x.1).sum::<f64>();
    Boost {
        clues: g(DIG_CLUES),
        speed: g(DIG_SPEED),
        exp: EXP.iter().map(|k| g(k)).sum(),
    }
}

/// What the relics you hold give all the time.
fn relics(cx: &Ctx) -> Fields {
    let held = &cx.g.player.relics;
    (held.iter())
        .filter_map(|r| cx.game.science.relics.get(r))
        .flat_map(|r| r.passive.iter().cloned())
        .collect()
}

/// What the empire gives every scientist: traditions, technology, council, relics.
pub fn boost_of_mods(cx: &Ctx, m: &EmpireMods) -> Boost {
    Boost {
        clues: m.get(DIG_CLUES),
        speed: m.get(DIG_SPEED),
        exp: m.sum(EXP),
    }
    .plus(boost_of(&relics(cx)))
}

/// The age from which somebody can die, with `add` years and `mult` of their own.
pub fn lifespan(cx: &Ctx, m: &EmpireMods, rules: &Rules, add: f64, mult: f64) -> f64 {
    let relics = relics(cx);
    let all = |k: &str| {
        m.get(k)
            + relics
                .iter()
                .filter(|(x, _)| x == k)
                .map(|x| x.1)
                .sum::<f64>()
    };
    (rules.old + add + all(LIFE_ADD)) * (1.0 + mult + all(LIFE_MULT)).max(0.1)
}

/// What is known of one leader, for the conditions on their traits.
fn knows(
    cx: &Ctx,
    l: &SLeader,
    extra: &[String],
    immortal: bool,
) -> impl Fn(&str, &str) -> Option<bool> {
    let traits: Vec<String> = l.traits.iter().chain(extra).cloned().collect();
    let (council, ruler, class) = (l.council || l.ruler, l.ruler, l.class.clone());
    let dlcs = cx.snap.save.required_dlcs.clone();
    move |k: &str, v: &str| {
        let yes = v == "yes";
        Some(match k {
            "is_councilor" => council == yes,
            "is_ruler" => ruler == yes,
            "is_heir" => !yes,
            "is_immortal" => immortal == yes,
            "leader_class" => class == v,
            "has_trait" => traits.iter().any(|t| t == v),
            "has_paragon_dlc" => dlcs.iter().any(|d| d.contains("Paragons")) == yes,
            "has_astral_planes_dlc" => dlcs.iter().any(|d| d.contains("Astral")) == yes,
            _ => return None,
        })
    }
}

/// Everything about one leader's own traits and species.
pub struct Own {
    pub boost: Boost,
    pub anomaly: f64,
    pub old_from: f64,
}

fn def<'a>(cx: &'a Ctx, t: &str) -> Option<&'a TraitDef> {
    cx.game.science.traits.get(t)
}

/// What a leader's traits and species give them while they lead a ship, and until what age
/// they are safe from old age.
pub fn own(cx: &Ctx, l: &SLeader, mods: &EmpireMods, rules: &Rules) -> Own {
    let species: Vec<String> = l
        .species
        .and_then(|s| {
            cx.snap
                .species
                .iter()
                .find(|(k, _)| k.0 == s)
                .map(|(_, v)| v.traits.clone())
        })
        .unwrap_or_default();
    let all: Vec<&TraitDef> = l
        .traits
        .iter()
        .chain(&species)
        .filter_map(|t| def(cx, t))
        .collect();
    let immortal = all.iter().any(|t| t.immortal);
    let leaf = knows(cx, l, &[], immortal);
    let mut f: Fields = Vec::new();
    for t in &all {
        f.extend(t.ship.iter().cloned());
        f.extend(t.own.iter().cloned());
        for (slot, w) in &t.when {
            if *slot != Slot::Council && eval3(&w.potential, &leaf) == Some(true) {
                // a multiplier a script works out counts as one: that is what it starts from
                let by = w.mult.unwrap_or(1.0);
                f.extend(w.fields.iter().map(|(k, v)| (k.clone(), v * by)));
            }
        }
    }
    let g = |k: &str| f.iter().filter(|(x, _)| x == k).map(|x| x.1).sum::<f64>();
    // the Eternal Throne: "none of your leaders dies"
    let throne = cx.g.player.relics.iter().any(|r| r == "r_eternal_throne");
    Own {
        boost: boost_of(&f),
        anomaly: g(ANOMALY_SPEED),
        old_from: if immortal || throne {
            f64::INFINITY
        } else {
            lifespan(cx, mods, rules, g(LIFE_ADD), g(LIFE_MULT))
        },
    }
}

/// Age today: the age the save gives them, and the years since that day.
pub fn age(cx: &Ctx, l: &SLeader) -> f64 {
    l.since
        .as_deref()
        .and_then(crate::year_of)
        .map(|b| l.age + (cx.year - b).max(0.0))
        .unwrap_or(40.0)
}

/// Council members whose place helps every scientist, and is lost with them.
pub fn givers(
    cx: &Ctx,
    mods: &EmpireMods,
    rules: &Rules,
    leaders: &[SLeader],
    person: &dyn Fn(u64) -> Option<usize>,
) -> Vec<(u64, Giver)> {
    let mut seat: BTreeMap<&str, u64> = cx
        .snap
        .council
        .iter()
        .filter_map(|c| Some((c.position.as_str(), c.leader?.0)))
        .collect();
    if let Some(r) = cx.snap.ruler {
        if !seat.values().any(|v| *v == r.0) {
            seat.insert("ruler", r.0);
        }
    }
    let mut by: BTreeMap<u64, Boost> = BTreeMap::new();
    for s in mods.sources.iter().filter(|s| s.kind == "council") {
        let pos = s.key.split(':').next().unwrap_or(&s.key);
        let Some(id) = seat.get(pos) else { continue };
        let b = boost_of(&s.fields);
        let b = Boost {
            clues: b.clues * s.times,
            speed: b.speed * s.times,
            exp: b.exp * s.times,
        };
        if !b.is_none() {
            let e = by.entry(*id).or_default();
            *e = e.plus(b);
        }
    }
    by.into_iter()
        .filter_map(|(id, boost)| {
            let l = leaders.iter().find(|l| l.id == id)?;
            Some((
                id,
                Giver {
                    boost,
                    age: age(cx, l),
                    old_from: own(cx, l, mods, rules).old_from,
                    person: person(id),
                },
            ))
        })
        .collect()
}

/// A trait that could be offered to somebody, and what it would do.
struct Offer {
    key: String,
    boost: Boost,
    all: bool,
    tier: Option<String>,
    needs: Option<Cond>,
}

fn offers(cx: &Ctx, l: &SLeader) -> Vec<Offer> {
    let has = |t: &String| l.traits.contains(t);
    cx.game
        .science
        .traits
        .iter()
        .filter(|(k, t)| {
            t.scientist
                && !has(k)
                && !t.not_with.iter().any(has)
                // the next step of a trait they have is offered without a weight of its own
                && if t.replaces.is_empty() {
                    t.offered || t.tier.as_deref() == Some("subclass")
                } else {
                    t.replaces.iter().any(has)
                }
        })
        .filter_map(|(k, t)| {
            let before = t
                .replaces
                .iter()
                .filter(|r| has(r))
                .filter_map(|r| def(cx, r))
                .fold((Boost::default(), Boost::default()), |a, r| {
                    (
                        a.0.plus(boost_of(&r.ship)).plus(boost_of(&r.own)),
                        a.1.plus(boost_of(&r.council)),
                    )
                });
            let mine = boost_of(&t.ship).plus(boost_of(&t.own)).minus(before.0);
            let seat = if l.council {
                boost_of(&t.council).minus(before.1)
            } else {
                Boost::default()
            };
            let (boost, all) = if !seat.is_none() {
                (seat, true)
            } else {
                (mine, false)
            };
            (boost.clues > 0.0 || boost.speed > 0.0 || boost.exp > 0.0).then(|| Offer {
                key: k.clone(),
                boost,
                all,
                tier: t.tier.clone(),
                needs: t.potential.clone(),
            })
        })
        .collect()
}

/// The traits worth taking as a scientist levels up: at each level the one that shortens
/// their digs the most among those the game may offer then.
pub fn takes(
    cx: &Ctx,
    l: &SLeader,
    w: &World,
    p: &Person,
    digs: &[Work],
    rules: &Rules,
) -> Vec<Take> {
    if digs.is_empty() {
        return Vec::new();
    }
    let d = &cx.game.world.defines;
    let at = |k: &str, or: i64| d.get(k).map(|v| *v as i64).unwrap_or(or);
    let sub_at = at("LEADER_SUBCLASS_CHOICE_LEVEL", 4);
    let destiny_at = at("LEADER_DESTINY_CHOICE_LEVEL", 8);
    let paragon = cx
        .snap
        .save
        .required_dlcs
        .iter()
        .any(|x| x.contains("Paragons"));
    let is_sub = |t: &String| t.starts_with("subclass_");
    let time = |p: &Person| -> Option<f64> {
        let mut sum = 0.0;
        for x in digs {
            sum += w.alone(p, x, 160, 11)?;
        }
        Some(sum)
    };
    // compared at the level they have, or the lowest at which every dig can be done
    let mut p = p.clone();
    p.picks.clear();
    while !digs.iter().all(|x| w.able(&p, x)) && p.level < rules.max_level {
        p.level += 1;
        p.xp = 0.0;
    }
    let Some(base) = time(&p) else {
        return Vec::new();
    };
    let mut pool: Vec<(Offer, i64)> = offers(cx, l)
        .into_iter()
        .filter_map(|o| {
            let mut q = p.clone();
            q.boost = q.boost.plus(o.boost);
            let cut = (100.0 * (base - time(&q)?) / base).round() as i64;
            (cut >= 3).then_some((o, cut))
        })
        .collect();
    pool.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.key.cmp(&b.0.key)));

    let mut have: Vec<String> = Vec::new();
    let mut out: Vec<Take> = Vec::new();
    // common traits, each counted once however many steps it has gone up
    let basics = |l: &SLeader, have: &[String]| {
        let all: Vec<&String> = l.traits.iter().chain(have).collect();
        let gone =
            |t: &String| (all.iter().filter_map(|x| def(cx, x))).any(|d| d.replaces.contains(t));
        all.iter()
            .filter(|t| {
                t.starts_with("leader_trait_")
                    && def(cx, t).is_none_or(|d| d.tier.is_none())
                    && !gone(t)
            })
            .count()
    };
    let most_basic = at("MAX_BASIC_TRAITS", 2) as usize;
    for level in (l.level + 1)..=rules.max_level {
        if out.len() >= 3 {
            break;
        }
        let subbed = l.traits.iter().chain(&have).any(is_sub);
        let leaf = knows(cx, l, &have, false);
        let fits = |o: &Offer| {
            let when = match o.tier.as_deref() {
                Some("subclass") => paragon && level == sub_at && !subbed,
                Some("destiny") => paragon && level == destiny_at,
                Some("veteran") => paragon && level > sub_at && subbed && level != destiny_at,
                Some(_) => false,
                None => {
                    (!paragon || (level != sub_at && level != destiny_at))
                        && (o.key.ends_with(|c: char| c.is_ascii_digit())
                            || basics(l, &have) < most_basic
                            || !paragon)
                }
            };
            when && o
                .needs
                .as_ref()
                .is_none_or(|c| eval3(c, &leaf) != Some(false))
        };
        if let Some(i) = pool.iter().position(|(o, _)| fits(o)) {
            let (o, cut) = pool.remove(i);
            have.push(o.key.clone());
            out.push(Take {
                l: level,
                n: cx.game.loc.display(&o.key),
                cut,
                all: o.all,
                boost: o.boost,
            });
        }
    }
    out
}

/// The picks as the arithmetic wants them.
pub fn picks(t: &[Take]) -> Vec<Pick> {
    t.iter()
        .map(|t| Pick {
            level: t.l,
            boost: t.boost,
            all: t.all,
        })
        .collect()
}
