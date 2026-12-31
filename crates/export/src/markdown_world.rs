//! Markdown for the sections built from game files and the whole galaxy:
//! game setup, megastructures, new worlds and empires.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::config::ExportConfig;
use crate::empires::{EmpireCard, EmpiresSection, Joiner, WarPreview};
use crate::world::{Colonization, GalaxySettings, MegaSite, Megastructures, StageRow};

/// Rounds for reading: whole numbers from 100, one decimal below.
pub(crate) fn num(v: f64) -> String {
    let r = if v.abs() >= 100.0 {
        v.round()
    } else {
        (v * 10.0).round() / 10.0
    };
    let s = if r.fract() == 0.0 {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    };
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

fn pct(v: f64) -> String {
    format!("{}%", (v * 100.0).round() as i64)
}

/// "3 months", "3 years", "never". Payback is an estimate, so whole years past two.
fn months(m: Option<f64>) -> String {
    match m {
        None => "never".into(),
        Some(m) if m < 1.0 => "under a month".into(),
        Some(m) if m < 24.0 => format!("{} months", m.ceil() as i64),
        Some(m) => format!("{} years", num((m / 12.0).round())),
    }
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

struct Res<'a>(&'a BTreeMap<String, String>);

impl Res<'_> {
    fn name(&self, k: &str) -> String {
        self.0
            .get(k)
            .cloned()
            .unwrap_or_else(|| k.replace('_', " "))
    }
    /// "165 Alloys, 13 Minerals", biggest first; `none` when empty.
    fn list(&self, m: &BTreeMap<String, f64>, none: &str) -> String {
        let mut v: Vec<(&String, &f64)> = m.iter().filter(|(_, x)| x.abs() >= 0.05).collect();
        v.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        if v.is_empty() {
            return none.into();
        }
        v.iter()
            .map(|(k, x)| format!("{} {}", num(**x), self.name(k)))
            .collect::<Vec<_>>()
            .join(", ")
    }
    /// Like `list` with a sign on every amount (gains and losses).
    fn signed(&self, m: &BTreeMap<String, f64>) -> String {
        let mut v: Vec<(&String, &f64)> = m.iter().filter(|(_, x)| x.abs() >= 0.05).collect();
        v.sort_by(|a, b| b.1.total_cmp(a.1));
        if v.is_empty() {
            return "nothing".into();
        }
        v.iter()
            .map(|(k, x)| {
                format!(
                    "{}{} {}",
                    if **x > 0.0 { "+" } else { "" },
                    num(**x),
                    self.name(k)
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

// ---------------------------------------------------------------- game setup

pub(crate) fn game_setup(o: &mut String, g: &GalaxySettings) {
    if g.groups.iter().all(|x| x.items.is_empty()) {
        return;
    }
    let _ = writeln!(o, "### Game setup");
    let _ = writeln!(o);
    for grp in g.groups.iter().filter(|x| !x.items.is_empty()) {
        let items: Vec<String> = grp
            .items
            .iter()
            .map(|s| format!("{} {}", s.label, s.value))
            .collect();
        let _ = writeln!(o, "- {}: {}", grp.name, items.join("; "));
    }
    if !g.dlcs.is_empty() {
        let _ = writeln!(o, "- DLC the save uses: {}", g.dlcs.join(", "));
    }
    let _ = writeln!(o);
}

// ---------------------------------------------------------------- megastructures

fn stage_table(o: &mut String, rows: &[StageRow], built: Option<usize>, res: &Res) {
    let _ = writeln!(
        o,
        "| Stage | Makes / month | Upkeep / month | Worth / month | Build cost | Pays back |"
    );
    let _ = writeln!(o, "|---|---|---|---:|---|---|");
    for s in rows {
        let state = match built {
            Some(b) if s.stage == b => " (built, current)",
            Some(b) if s.stage < b => " (built)",
            _ => "",
        };
        let name = match &s.process {
            Some(p) => format!("{}. {} [{}]{}", s.stage, s.name, p, state),
            None => format!("{}. {}{}", s.stage, s.name, state),
        };
        let pays = match built {
            Some(b) if s.stage <= b => "done".to_string(),
            _ => months(s.payback_months),
        };
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {} | {} |",
            cell(&name),
            res.list(&s.makes, "nothing"),
            res.list(&s.upkeep, "none"),
            num(s.net_value),
            if s.cost.is_empty() {
                "-".into()
            } else {
                format!("{} ({} days)", res.list(&s.cost, "-"), num(s.days))
            },
            pays
        );
    }
}

fn site_line(s: &MegaSite, nomad: bool) -> String {
    let mut t = match &s.body {
        Some(b) => format!("{b} in {}", s.system),
        None => s.system.clone(),
    };
    if let Some(ow) = &s.owner {
        t.push_str(&format!(" (held by {ow})"));
    }
    if let (Some(b), Some(st)) = (s.bodies, s.stations) {
        t.push_str(&format!(
            ", {b} bodies, {st} {}",
            if nomad { "collected" } else { "mined" }
        ));
    }
    if let Some(v) = s.full_value {
        t.push_str(&format!(
            ": worth {} a month when finished, {}",
            num(v),
            match s.payback_months {
                Some(m) => format!("pays back in {}", months(Some(m))),
                None => "never pays back".to_string(),
            }
        ));
    }
    t
}

pub(crate) fn megastructures(
    o: &mut String,
    m: &Megastructures,
    cfg: &ExportConfig,
    names: &BTreeMap<String, String>,
) {
    let res = Res(names);
    let _ = writeln!(o, "## Megastructures");
    let _ = writeln!(o);
    let prices: Vec<String> = m
        .market
        .prices
        .iter()
        .filter(|p| {
            ["energy", "minerals", "food", "consumer_goods", "alloys"]
                .contains(&p.resource.key.as_str())
        })
        .map(|p| format!("{} {}", p.resource.name.to_lowercase(), trim2(p.price)))
        .collect();
    let price_src = match m.market.source.as_str() {
        "base prices" => "the market's base prices (the save records no market)".to_string(),
        s => format!("today's prices on your {s}"),
    };
    let _ = writeln!(
        o,
        "_Monthly amounts from the game files for your empire{}. \"Worth\" is output minus upkeep, valued in trade (the market's currency) at {price_src}, before trade fees; trade per unit: {}. \"Pays back\" is how long the build cost takes to earn back from that._",
        if m.modifiers.is_empty() {
            "; you have no megastructure build speed, cost or upkeep bonuses".to_string()
        } else {
            format!(
                ", with your megastructure bonuses applied ({})",
                m.modifiers
                    .iter()
                    .map(|(k, v, src)| format!(
                        "{} {:+}%{}",
                        match k.as_str() {
                            "megastructure_build_speed_mult" => "build speed",
                            "megastructures_cost_mult" => "build cost",
                            "megastructures_unity_cost_mult" => "unity cost",
                            _ => "upkeep",
                        },
                        (v * 100.0).round(),
                        if src.is_empty() {
                            String::new()
                        } else {
                            format!(" from {}", src.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "))
                        }
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        },
        prices.join(", ")
    );
    let _ = writeln!(o);

    let _ = writeln!(o, "### Yours ({})", m.owned.len());
    let _ = writeln!(o);
    if m.owned.is_empty() {
        let _ = writeln!(o, "None.");
        let _ = writeln!(o);
    } else {
        let _ = writeln!(
            o,
            "| Megastructure | System | Stage | Makes / month | Upkeep / month | Value | Verdict |"
        );
        let _ = writeln!(o, "|---|---|---|---|---|---|---|");
        for x in &m.owned {
            let mut makes = x.produces.clone();
            for (k, v) in &x.deposit_output {
                *makes.entry(k.clone()).or_insert(0.0) += v;
            }
            let value = match x.value.multiple {
                Some(mult) => format!("worth {}× its upkeep", num(mult)),
                None if x.value.output_value > 0.0 => "no upkeep".into(),
                None => "-".into(),
            };
            let _ = writeln!(
                o,
                "| {} | {} | {} of {} | {} | {} | {} | {} |",
                cell(&x.kind.name),
                cell(x.system.as_deref().unwrap_or("-")),
                x.stage,
                x.stages,
                match (makes.is_empty(), x.stored.is_empty()) {
                    (_, true) => res.list(&makes, "nothing"),
                    (true, false) => format!(
                        "about {} into your waystation",
                        res.list(&x.stored, "nothing")
                    ),
                    (false, false) => format!(
                        "{}, and about {} into your waystation",
                        res.list(&makes, "nothing"),
                        res.list(&x.stored, "nothing")
                    ),
                },
                res.list(&x.upkeep, "none"),
                value,
                cell(&x.value.verdict)
            );
        }
        let _ = writeln!(o);
        for x in &m.owned {
            let mut parts: Vec<String> = vec![x.value.why.clone()];
            if let Some(u) = &x.upgrade {
                parts.push(format!(
                    "Upgrading to {} now{}{}",
                    u.to.name,
                    u.progress
                        .zip(u.days)
                        .map(|(p, d)| format!(" ({} of {} days)", num(p), num(d)))
                        .unwrap_or_default(),
                    if u.halted { ", halted" } else { "" }
                ));
            } else if let Some(n) = &x.next {
                let mut t = format!(
                    "Next stage, {}: {}",
                    n.to.name,
                    res.signed(&x.value.next_gain)
                );
                if !n.cost.is_empty() {
                    t.push_str(&format!(" a month for {}", res.list(&n.cost, "-")));
                }
                if x.value.next_payback_months.is_some() {
                    t.push_str(&format!(
                        ", pays back in {}",
                        months(x.value.next_payback_months)
                    ));
                }
                parts.push(t);
            }
            if let (Some(b), Some(s)) = (x.bodies, x.stations) {
                if s < b && !x.idle_gain.is_empty() {
                    parts.push(format!(
                        "{} of {} bodies have a mining station; stations on the rest would add {}",
                        s,
                        b,
                        res.list(&x.idle_gain, "nothing")
                    ));
                }
            }
            if !x.shares.is_empty() {
                let sh: Vec<String> = x
                    .shares
                    .iter()
                    .map(|(k, p)| format!("{}% of your {} income", num(*p), res.name(k)))
                    .collect();
                parts.push(format!("Gives {}", sh.join(", ")));
            }
            if !x.effects.is_empty() {
                let e: Vec<String> = x
                    .effects
                    .iter()
                    .map(|e| {
                        format!(
                            "{} {}{}",
                            e.name,
                            if e.value > 0.0 { "+" } else { "" },
                            if e.percent {
                                pct(e.value)
                            } else {
                                num(e.value)
                            }
                        )
                    })
                    .collect();
                parts.push(format!("Effects: {}", e.join(", ")));
            }
            let place = x.location.as_deref().or(x.system.as_deref()).unwrap_or("-");
            let _ = writeln!(
                o,
                "- **{}** ({}): {}",
                x.kind.name,
                place,
                parts.join(". ").replace("..", ".")
            );
        }
        let _ = writeln!(o);
        if cfg.megastructures.show_stages {
            for x in m
                .owned
                .iter()
                .filter(|x| x.ladder.iter().any(|s| !s.makes.is_empty()))
            {
                // built stages are history, and the current one is in the table above
                let next: Vec<StageRow> = x
                    .ladder
                    .iter()
                    .filter(|s| s.stage > x.stage)
                    .cloned()
                    .collect();
                if next.is_empty() {
                    continue;
                }
                let _ = writeln!(
                    o,
                    "#### {} in {}, stages still to build",
                    x.family_name,
                    x.system.as_deref().unwrap_or("-")
                );
                let _ = writeln!(o);
                stage_table(o, &next, Some(x.stage), &res);
                let _ = writeln!(o);
            }
        }
    }

    let can: Vec<_> = m.catalog.iter().filter(|c| c.rank.is_some()).collect();
    if cfg.megastructures.show_build_next {
        let _ = writeln!(
            o,
            "### What to build next ({} you can build now, best value first)",
            can.len()
        );
        let _ = writeln!(o);
        if can.is_empty() {
            let _ = writeln!(o, "Nothing you can build right now.");
            let _ = writeln!(o);
        } else {
            let _ = writeln!(o, "| # | Megastructure | Verdict | Makes when finished | Upkeep | Total cost | Pays back | Built / cap |");
            let _ = writeln!(o, "|---:|---|---|---|---|---|---|---|");
            let mut sorted = can.clone();
            sorted.sort_by_key(|c| c.rank);
            for c in &sorted {
                let makes = if c.potential.is_empty() {
                    c.gives.clone().unwrap_or_else(|| "see effects".into())
                } else {
                    res.list(&c.potential, "nothing")
                };
                // the game's build check is `counter <= limit`, so at the cap it still allows one more
                let cap = c
                    .cap
                    .map(|[cap, n]| {
                        if n == cap {
                            format!(
                                "{} / {} (the game's check still allows one more)",
                                num(n),
                                num(cap)
                            )
                        } else {
                            format!("{} / {}", num(n), num(cap))
                        }
                    })
                    .unwrap_or_else(|| "no cap".into());
                let _ = writeln!(
                    o,
                    "| {} | {} | {} | {} | {} | {} ({} days) | {} | {} |",
                    c.rank.unwrap_or(0),
                    cell(&c.name),
                    cell(&c.verdict),
                    cell(&makes),
                    res.list(&c.upkeep, "none"),
                    res.list(&c.cost, "-"),
                    num(c.days),
                    months(c.payback_months),
                    cap
                );
            }
            let _ = writeln!(o);
            for c in &sorted {
                let mut t = format!("- **{}**: {}", c.name, c.why);
                if let Some(n) = &c.potential_note {
                    t.push_str(&format!(" {n}"));
                }
                if !c.effects.is_empty() {
                    let e: Vec<String> = c
                        .effects
                        .iter()
                        .map(|e| {
                            format!(
                                "{} {}{}",
                                e.name,
                                if e.value > 0.0 { "+" } else { "" },
                                if e.percent {
                                    pct(e.value)
                                } else {
                                    num(e.value)
                                }
                            )
                        })
                        .collect();
                    t.push_str(&format!(" Effects: {}.", e.join(", ")));
                }
                let _ = writeln!(o, "{t}");
                if cfg.megastructures.show_places {
                    if let Some(p) = &c.places {
                        for (label, z) in [
                            ("your space", &p.yours),
                            ("neighbours' space", &p.neighbours),
                            ("rest of the galaxy", &p.galaxy),
                        ] {
                            if z.total == 0 {
                                continue;
                            }
                            let best: Vec<String> = z
                                .sites
                                .iter()
                                .take(3)
                                .map(|s| site_line(s, m.nomadic))
                                .collect();
                            let _ = writeln!(
                                o,
                                "  - Best in {label} ({} places): {}",
                                z.total,
                                best.join("; ")
                            );
                        }
                    }
                }
            }
            let _ = writeln!(o);
            if cfg.megastructures.show_stages {
                for c in sorted
                    .iter()
                    .filter(|c| c.ladder.len() > 1 && c.ladder.iter().any(|s| !s.makes.is_empty()))
                {
                    let _ = writeln!(o, "#### {} at your best site, stage by stage", c.name);
                    let _ = writeln!(o);
                    stage_table(o, &c.ladder, None, &res);
                    let _ = writeln!(o);
                }
            }
        }
    }
    if cfg.megastructures.show_locked {
        let locked: Vec<_> = m.catalog.iter().filter(|c| c.rank.is_none()).collect();
        if !locked.is_empty() {
            let _ = writeln!(o, "### Not available yet ({})", locked.len());
            let _ = writeln!(o);
            for c in locked {
                let _ = writeln!(
                    o,
                    "- **{}** ({}): {}{}",
                    c.name,
                    c.verdict,
                    c.blocker.clone().unwrap_or_else(|| "not available".into()),
                    if c.why.is_empty() {
                        String::new()
                    } else {
                        format!(". {}", c.why)
                    }
                );
            }
            let _ = writeln!(o);
        }
    }
}

// ---------------------------------------------------------------- new worlds

/// "Bountiful Plains ×2, Rich Mountain", in first-seen order.
fn counted<'a>(it: impl Iterator<Item = &'a str>) -> String {
    let mut v: Vec<(&str, usize)> = Vec::new();
    for x in it {
        match v.iter_mut().find(|(n, _)| *n == x) {
            Some(e) => e.1 += 1,
            None => v.push((x, 1)),
        }
    }
    if v.is_empty() {
        return "-".into();
    }
    v.iter()
        .map(|(n, c)| {
            if *c > 1 {
                format!("{n} ×{c}")
            } else {
                n.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn colonization(
    o: &mut String,
    c: &Colonization,
    cfg: &ExportConfig,
    names: &BTreeMap<String, String>,
) {
    let res = Res(names);
    let max = cfg.colonization.max_rows.max(1);
    let _ = writeln!(o, "## New worlds in your borders");
    let _ = writeln!(o);
    if let Some(sp) = &c.species {
        let pref = sp
            .preference
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "no climate preference".into());
        let _ = writeln!(
            o,
            "- Main species: {} ({}{})",
            sp.name,
            pref,
            sp.ideal_class
                .as_ref()
                .map(|x| format!(", ideal world: {}", x.name))
                .unwrap_or_default()
        );
    }
    let _ = writeln!(
        o,
        "- Searched: {} system{} you own, {} planets and moons",
        c.systems,
        if c.systems == 1 { "" } else { "s" },
        c.bodies
    );
    let bonus = if c.bonus_sources.is_empty() {
        String::new()
    } else {
        format!(
            ", including your empire's {} ({})",
            signed_pct(c.empire_bonus),
            c.bonus_sources
                .iter()
                .map(|(n, v)| format!("{n} {}", signed_pct(*v)))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let _ = writeln!(o, "- Habitability is your species' value there as the game works it out: traits, world type, the planet's own modifiers and your empire's bonuses{bonus}. It matches what the game records on your colonies.");
    let _ = writeln!(o);

    if cfg.colonization.show_settle {
        let open: Vec<_> = c.targets.iter().filter(|t| !t.pre_ftl).collect();
        let natives: Vec<_> = c.targets.iter().filter(|t| t.pre_ftl).collect();
        let _ = writeln!(o, "### You can settle now ({})", open.len());
        let _ = writeln!(o);
        if open.is_empty() {
            let _ = writeln!(o, "None.");
        } else {
            let _ = writeln!(o, "| World | System | Type | Size | District slots | Habitability | Blockers and modifiers | Features |");
            let _ = writeln!(o, "|---|---|---|---:|---:|---|---|---|");
            for t in open.iter().take(max) {
                let hab = pct(t.habitability);
                let mut bm: Vec<String> = t
                    .blockers
                    .iter()
                    .map(|x| format!("blocker: {}", x.name))
                    .collect();
                bm.extend(t.modifiers.iter().map(|x| x.name.clone()));
                let _ = writeln!(
                    o,
                    "| {} | {} | {} | {} | {} | {} | {} | {} |",
                    cell(&t.name),
                    cell(t.system.as_deref().unwrap_or("-")),
                    cell(&t.class.name),
                    t.size.map(|s| s.to_string()).unwrap_or_else(|| "-".into()),
                    t.district_slots,
                    hab,
                    cell(&if bm.is_empty() {
                        "-".into()
                    } else {
                        bm.join(", ")
                    }),
                    cell(&counted(t.features.iter().map(|x| x.name.as_str())))
                );
            }
            if open.len() > max {
                let _ = writeln!(o, "\n_{} more not listed._", open.len() - max);
            }
        }
        if !natives.is_empty() {
            let _ = writeln!(o);
            let list: Vec<String> = natives
                .iter()
                .map(|t| {
                    format!(
                        "{} ({}, {})",
                        t.name,
                        t.class.name,
                        t.system.as_deref().unwrap_or("-")
                    )
                })
                .collect();
            let _ = writeln!(
                o,
                "- Home to pre-FTL natives, so it cannot be settled: {}",
                list.join("; ")
            );
        }
        let _ = writeln!(o);
    }

    if cfg.colonization.show_terraform && !c.terraform.is_empty() {
        let _ = writeln!(o, "### Terraform first ({})", c.terraform.len());
        let _ = writeln!(o);
        let _ = writeln!(
            o,
            "| World | System | Now | Best to become | Habitability then | Cost | Status | Also possible |"
        );
        let _ = writeln!(o, "|---|---|---|---|---|---|---|---|");
        for t in c.terraform.iter().take(max) {
            let also: Vec<String> = t
                .options
                .iter()
                .skip(1)
                .take(2)
                .map(|op| format!("{} {}", op.to.name, pct(op.habitability)))
                .collect();
            for op in t.options.iter().take(1) {
                let status = match op.status.as_str() {
                    "ready" => "ready".to_string(),
                    _ => {
                        let miss: Vec<String> = op
                            .requirements
                            .iter()
                            .filter(|r| r.met == Some(false))
                            .map(|r| r.name.clone())
                            .collect();
                        if miss.is_empty() {
                            op.status.clone()
                        } else {
                            format!("needs {}", miss.join(", "))
                        }
                    }
                };
                let _ = writeln!(
                    o,
                    "| {} | {} | {} | {} | {} | {}{} | {} | {} |",
                    cell(&t.name),
                    cell(t.system.as_deref().unwrap_or("-")),
                    cell(&t.class.name),
                    cell(&op.to.name),
                    pct(op.habitability),
                    res.list(&op.cost, "-"),
                    op.days
                        .map(|d| format!(", {} days", num(d)))
                        .unwrap_or_default(),
                    cell(&status),
                    if also.is_empty() {
                        "-".to_string()
                    } else {
                        cell(&also.join(", "))
                    }
                );
            }
        }
        if c.terraform.len() > max {
            let _ = writeln!(o, "\n_{} more not listed._", c.terraform.len() - max);
        }
        let _ = writeln!(o);
    }

    if cfg.colonization.show_best
        && !c.best.is_empty()
        && cfg.colonization.show_settle
        && cfg.colonization.show_terraform
    {
        let _ = writeln!(
            o,
            "### Strongest worlds you could have (district slots × habitability)"
        );
        let _ = writeln!(o);
        let ranked: Vec<String> = c
            .best
            .iter()
            .take(max)
            .map(|b| {
                format!(
                    "{} as {} ({} slots × {}{})",
                    b.name,
                    b.class.name,
                    b.district_slots,
                    pct(b.habitability),
                    if b.ready { "" } else { ", not yet possible" }
                )
            })
            .collect();
        let _ = writeln!(o, "Strongest first: {}.", ranked.join("; "));
        let _ = writeln!(o);
    } else if cfg.colonization.show_best && !c.best.is_empty() {
        let _ = writeln!(
            o,
            "### Strongest worlds you could have (district slots × habitability)"
        );
        let _ = writeln!(o);
        let _ = writeln!(
            o,
            "| World | System | As | District slots | Habitability | How |"
        );
        let _ = writeln!(o, "|---|---|---|---:|---|---|");
        for b in c.best.iter().take(max) {
            let _ = writeln!(
                o,
                "| {} | {} | {} | {} | {} | {}{} |",
                cell(&b.name),
                cell(b.system.as_deref().unwrap_or("-")),
                cell(&b.class.name),
                b.district_slots,
                pct(b.habitability),
                cell(&b.route),
                if b.ready { "" } else { " (not yet possible)" }
            );
        }
        let _ = writeln!(o);
    }
}

// ---------------------------------------------------------------- empires

/// A fleet figure, or the game's word for it when a brief keeps to your intel.
fn power_or(p: f64, word: &Option<String>) -> String {
    word.clone().unwrap_or_else(|| num(p))
}

/// A card's field your intel on it doesn't reach.
fn locked(c: &EmpireCard, what: &str) -> bool {
    c.locked.iter().any(|l| l == what)
}

fn joiners(v: &[Joiner]) -> String {
    v.iter()
        .map(|j| format!("{} ({}, {})", j.name, power_or(j.power, &j.word), j.reason))
        .collect::<Vec<_>>()
        .join("; ")
}

fn relation(c: &EmpireCard) -> String {
    let mut r: Vec<String> = Vec::new();
    if let Some(ov) = &c.overlord {
        r.push(format!("subject of {}", ov.name));
    }
    if !c.subjects.is_empty() {
        r.push(format!("{} subject(s)", c.subjects.len()));
    }
    if let Some(f) = &c.federation {
        r.push(format!("{} of {}", f.role, f.name));
    }
    if c.declared_crisis {
        r.push("DECLARED THE CRISIS".into());
    }
    if c.at_war_with_you {
        r.push("AT WAR WITH YOU".into());
    }
    r.extend(c.ties.iter().cloned());
    if r.is_empty() {
        "-".into()
    } else {
        r.join(", ")
    }
}

pub(crate) fn empires(o: &mut String, e: &EmpiresSection, cfg: &ExportConfig) {
    let eo = &cfg.empires;
    let _ = writeln!(o, "## Empires");
    let _ = writeln!(o);
    let y = &e.you;
    let _ = writeln!(
        o,
        "- You: fleet power {}{}, {} {}{}. Met {}{} empires.",
        y.power.map(num).unwrap_or_else(|| "-".into()),
        y.power_rank
            .map(|r| format!(" (#{r} in the galaxy)"))
            .unwrap_or_default(),
        y.colonies,
        if y.colonies == 1 {
            "colony"
        } else {
            "colonies"
        },
        y.pops
            .map(|p| format!(", {} pops", num(p)))
            .unwrap_or_default(),
        e.met,
        // how many there are in all is not something your empire knows
        if e.limited {
            String::new()
        } else {
            format!(" of {}", e.listed)
        }
    );
    let _ = writeln!(o, "- Fleet power counts warships only, as the game does; starbases and defence platforms are not in it.");
    for note in crate::empires::power_notes(e) {
        let _ = writeln!(o, "- {note}");
    }
    if e.groups.is_empty() && e.limited {
        let _ = writeln!(o, "- Other empires are left out of this brief.");
    }
    let _ = writeln!(o);
    let mut noted = false;
    for g in &e.groups {
        let list: Vec<&EmpireCard> = g
            .empires
            .iter()
            .filter(|c| eo.include_unmet || c.met)
            .collect();
        if list.is_empty() {
            continue;
        }
        let _ = writeln!(o, "### {} ({})", g.name, list.len());
        let _ = writeln!(o);
        let _ = writeln!(
            o,
            "| Empire | Government | Fleet power | Warships | Colonies | Pops | Relation |"
        );
        let _ = writeln!(o, "|---|---|---:|---:|---:|---:|---|");
        for c in list.iter().copied() {
            let gov = [
                c.authority.as_ref().map(|x| x.name.clone()),
                Some(
                    c.ethics
                        .iter()
                        .map(|x| x.name.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
                .filter(|s| !s.is_empty()),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("; ");
            let q = |what: &str, v: String| if locked(c, what) { "?".to_string() } else { v };
            let _ = writeln!(
                o,
                "| {}{} | {} | {} | {} | {} | {} | {} |",
                cell(&c.name),
                if c.met { "" } else { " (not met)" },
                cell(&q(
                    "government, ethics and species",
                    if gov.is_empty() {
                        "-".into()
                    } else {
                        gov.clone()
                    }
                )),
                c.power
                    .map(num)
                    .or_else(|| c.power_word.clone())
                    .unwrap_or_else(|| "-".into()),
                q("ships and designs", c.warships.to_string()),
                q("colonies", c.colonies.to_string()),
                q(
                    "pops and economy",
                    c.pops.map(num).unwrap_or_else(|| "-".into())
                ),
                cell(&relation(c))
            );
        }
        if !noted && list.iter().any(|c| !c.locked.is_empty()) {
            noted = true;
            let _ = writeln!(o);
            let _ = writeln!(o, "_As far as your intel on each empire goes: ? is beyond it, and a fleet whose exact power is beyond it is in the game's words against yours (Pathetic, Inferior, Equivalent, Superior, Overwhelming, or Unknown)._");
        }
        let _ = writeln!(o);
    }

    // who you know: the save knows every empire, the game shows you only those met
    let known: std::collections::BTreeSet<u64> = std::iter::once(e.you.id)
        .chain(
            e.groups
                .iter()
                .flat_map(|g| g.empires.iter())
                .filter(|c| eo.include_unmet || c.met)
                .map(|c| c.id),
        )
        .collect();
    let feds: Vec<_> = e
        .federations
        .iter()
        .filter(|f| {
            f.members
                .iter()
                .chain(f.associates.iter())
                .any(|m| known.contains(&m.id))
        })
        .collect();
    if eo.show_federations && !feds.is_empty() {
        let _ = writeln!(o, "### Federations");
        let _ = writeln!(o);
        for f in feds {
            let members: Vec<String> = f.members.iter().map(|m| m.name.clone()).collect();
            let assoc: Vec<String> = f.associates.iter().map(|m| m.name.clone()).collect();
            let _ = writeln!(
                o,
                "- **{}** (fleet power {}): president {}; members {}{}",
                f.name,
                power_or(f.total_power, &f.power_word),
                f.president
                    .as_ref()
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "-".into()),
                members.join(", "),
                if assoc.is_empty() {
                    String::new()
                } else {
                    format!("; associates {} (an associate only has a non-aggression pact with the members: it does not defend them and they do not defend it)", assoc.join(", "))
                }
            );
        }
        let _ = writeln!(o);
    }

    let wars: Vec<_> = e
        .wars
        .iter()
        .filter(|w| {
            w.involves_you
                || w.attackers
                    .iter()
                    .chain(w.defenders.iter())
                    .any(|s| known.contains(&s.id))
        })
        .collect();
    if eo.show_wars && !wars.is_empty() {
        let _ = writeln!(o, "### Wars now ({})", wars.len());
        let _ = writeln!(o);
        for w in wars {
            let side = |v: &[crate::empires::WarSide]| {
                v.iter()
                    .map(|s| format!("{} ({}, {})", s.name, power_or(s.power, &s.word), s.call))
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            let ex = |v: Option<f64>| v.map(pct).unwrap_or_else(|| "-".into());
            let _ = writeln!(
                o,
                "- **{}**{}{}: attackers {} (power {}, war exhaustion {}) vs defenders {} (power {}, war exhaustion {}){}",
                w.name,
                w.start_date.as_deref().map(|d| format!(", since {d}")).unwrap_or_default(),
                w.goal.as_deref().map(|g| format!(", goal {g}")).unwrap_or_default(),
                side(&w.attackers),
                power_or(w.attacker_power, &w.attacker_word),
                ex(w.attacker_exhaustion),
                side(&w.defenders),
                power_or(w.defender_power, &w.defender_word),
                ex(w.defender_exhaustion),
                if w.involves_you { ". YOU ARE IN THIS WAR" } else { "" }
            );
        }
        let _ = writeln!(o);
    }

    let all: Vec<&EmpireCard> = e
        .groups
        .iter()
        .flat_map(|g| g.empires.iter())
        .filter(|c| eo.include_unmet || c.met)
        .collect();
    if eo.show_war_check && all.iter().any(|c| c.war.is_some()) {
        let _ = writeln!(o, "### If you declared war on each empire");
        let _ = writeln!(o);
        let _ = writeln!(o, "_Who would fight follows the game's own call-to-arms rules: federation members, defensive pacts, guarantees, overlords and subjects whose agreements say they join. Federation associates stay out. Your side: you and subjects bound to join your wars._");
        let _ = writeln!(o);
        // one line per side: declaring on any member of a bloc brings the same defenders
        type Side = (Vec<u64>, Vec<u64>, Vec<u64>, Vec<String>);
        let side_of = |w: &WarPreview| -> Side {
            let ids = |v: &[Joiner]| {
                let mut i: Vec<u64> = v.iter().map(|j| j.id).collect();
                i.sort_unstable();
                i
            };
            (
                ids(&w.enemies),
                ids(&w.allies),
                ids(&w.stays_out),
                w.notes.clone(),
            )
        };
        let mut groups: Vec<(Side, Vec<&EmpireCard>)> = Vec::new();
        for c in &all {
            let Some(w) = &c.war else { continue };
            let k = side_of(w);
            match groups.iter_mut().find(|g| g.0 == k) {
                Some(g) => g.1.push(c),
                None => groups.push((k, vec![c])),
            }
        }
        for (_, cards) in &groups {
            let c = cards[0];
            let Some(w) = &c.war else { continue };
            let mut t = if cards.len() == 1 {
                format!("- **{}**: ", c.name)
            } else {
                let names: Vec<&str> = cards.iter().map(|x| x.name.as_str()).collect();
                format!(
                    "- **{}** (the same side, whichever of them you declare on): ",
                    names.join(", ")
                )
            };
            // the reasons you can't declare now, each with the empires it holds back
            let mut blocks: Vec<(String, Vec<&str>)> = Vec::new();
            for x in cards {
                let Some(xw) = &x.war else { continue };
                if xw.blocked.is_empty() {
                    continue;
                }
                let why = xw.blocked.join("; ");
                match blocks.iter_mut().find(|b| b.0 == why) {
                    Some(b) => b.1.push(&x.name),
                    None => blocks.push((why, vec![&x.name])),
                }
            }
            for (why, who) in &blocks {
                if cards.len() == 1 {
                    t.push_str(&format!("CAN'T DECLARE NOW ({why}). "));
                } else {
                    t.push_str(&format!(
                        "CAN'T DECLARE NOW on {} ({why}). ",
                        who.join(", ")
                    ));
                }
            }
            // in a merged line nobody is "the target": each joiner's tie is still true
            let enemies = if cards.len() == 1 {
                joiners(&w.enemies)
            } else {
                w.enemies
                    .iter()
                    .map(|j| {
                        if j.reason == "Target" {
                            format!("{} ({})", j.name, power_or(j.power, &j.word))
                        } else {
                            format!("{} ({}, {})", j.name, power_or(j.power, &j.word), j.reason)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            t.push_str(&format!(
                "They fight {} (total {}). ",
                enemies,
                power_or(w.enemy_power, &w.enemy_word)
            ));
            if !w.stays_out.is_empty() {
                t.push_str(&format!("Stay out: {}. ", joiners(&w.stays_out)));
            }
            t.push_str(&format!(
                "Your side: {} (total {})",
                joiners(&w.allies),
                power_or(w.ally_power, &w.ally_word)
            ));
            if w.enemy_power > 0.0 && w.enemy_word.is_none() && w.ally_word.is_none() {
                let ratio = w.ally_power / w.enemy_power;
                t.push_str(&format!(
                    ", {}",
                    if ratio >= 1.0 {
                        format!("you outgun them {}×", num(ratio))
                    } else {
                        format!("they outgun you {}×", num(1.0 / ratio.max(1e-9)))
                    }
                ));
            }
            t.push('.');
            if !w.notes.is_empty() {
                t.push_str(&format!(" {}.", w.notes.join(". ")));
            }
            let _ = writeln!(o, "{t}");
        }
        let _ = writeln!(o);
    }

    if eo.show_species {
        let _ = writeln!(o, "### Species and climate preference");
        let _ = writeln!(o);
        for c in std::iter::once(&e.you).chain(all.iter().copied()) {
            if c.species.is_empty() {
                continue;
            }
            let sp: Vec<String> = c
                .species
                .iter()
                .take(4)
                .map(|s| {
                    let pref = s
                        .preference
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "no preference".into());
                    format!(
                        "{} ({}{}, {})",
                        s.name,
                        if s.founder { "founder, " } else { "" },
                        pct(s.share),
                        pref
                    )
                })
                .collect();
            let _ = writeln!(o, "- {}: {}", c.name, sp.join("; "));
        }
        let _ = writeln!(o);
    }

    if eo.show_economy {
        let _ = writeln!(o, "### Their economies");
        let _ = writeln!(o);
        let amt = |v: &[crate::empires::Amount]| {
            v.iter()
                .filter(|a| a.amount.abs() >= 0.05)
                .map(|a| format!("{} {}", num(a.amount), a.name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        for c in &all {
            if locked(c, "pops and economy") && c.classes.is_empty() && c.top_colonies.is_empty() {
                let _ = writeln!(o, "- **{}**: beyond your intel", c.name);
                continue;
            }
            let worlds: Vec<String> = c
                .classes
                .iter()
                .map(|k| format!("{} {}", k.count, k.name))
                .collect();
            let top: Vec<String> = c
                .top_colonies
                .iter()
                .take(3)
                .map(|t| {
                    format!(
                        "{} ({}{})",
                        t.name,
                        t.class.as_ref().map(|x| x.name.clone()).unwrap_or_default(),
                        t.pops
                            .map(|p| format!(", {} pops", num(p)))
                            .unwrap_or_default()
                    )
                })
                .collect();
            let _ = writeln!(
                o,
                "- **{}**: stock {}; net a month {}; worlds {}; biggest {}",
                c.name,
                if c.stock.is_empty() {
                    "-".into()
                } else {
                    amt(&c.stock)
                },
                if c.net.is_empty() {
                    "-".into()
                } else {
                    amt(&c.net)
                },
                if worlds.is_empty() {
                    "-".into()
                } else {
                    worlds.join(", ")
                },
                if top.is_empty() {
                    "-".into()
                } else {
                    top.join("; ")
                }
            );
        }
        let _ = writeln!(o);
    }

    if eo.show_designs {
        let _ = writeln!(o, "### Ship designs in service");
        let _ = writeln!(o);
        for c in std::iter::once(&e.you).chain(all.iter().copied()) {
            if c.designs.is_empty() {
                continue;
            }
            let _ = writeln!(o, "- **{}**", c.name);
            for d in &c.designs {
                let fit: Vec<String> = d.fit.iter().map(|g| g.line()).collect();
                let _ = writeln!(
                    o,
                    "  - {} ({}, {} in service): {}",
                    d.name,
                    d.hull,
                    d.count,
                    fit.join("; ")
                );
            }
        }
        let _ = writeln!(o);
    }
}

/// "+15%", "-5%".
fn signed_pct(v: f64) -> String {
    let p = (v * 100.0).round();
    if p >= 0.0 {
        format!("+{p}%")
    } else {
        format!("{p}%")
    }
}

/// A number to two decimals without trailing zeros (9.99, 0.6, 1).
fn trim2(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}
