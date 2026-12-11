//! Plain-text views: one tech in detail (`tech <name>`) and the whole tree
//! with "what's next" (`techtree --text`).

use std::fmt::Write as _;

use crate::analysis::{State, TechNode, TechTree};

fn n(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn name_of<'a>(t: &'a TechTree, key: &'a str) -> &'a str {
    t.get(key).map(|n| n.name.as_str()).unwrap_or(key)
}

fn ordinal(i: usize) -> String {
    let n = i + 1;
    let suf = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suf}")
}

pub const WEIGHT_NOTE: &str =
    "base weight from game files, actual draw chance depends on modifiers";

/// One-line status of a tech for this empire.
pub fn status_line(t: &TechTree, x: &TechNode) -> String {
    let mut s = match x.state {
        State::Researched => match (x.is_repeatable, x.level) {
            (true, Some(l)) => format!("researched (level {l})"),
            _ => "researched".to_string(),
        },
        State::Researching => {
            let mut s = "researching now".to_string();
            match x.progress {
                Some(p) => s.push_str(&format!(" ({} points so far", n(p))),
                None => s.push_str(" (no progress recorded"),
            }
            if let Some(sp) = x.stored_points {
                s.push_str(&format!(", {} stored points for this tech", n(sp)));
            }
            s.push(')');
            s
        }
        State::Option => {
            let mut s = "current research option".to_string();
            if let Some(q) = x.queue_position {
                s.push_str(&format!(", {} in queue", ordinal(q)));
            }
            s
        }
        State::Available => "available: prerequisites met, can be offered as an option".to_string(),
        State::Locked => {
            let mut parts = Vec::new();
            if !x.missing_prereqs.is_empty() {
                parts.push(format!(
                    "needs {}",
                    x.missing_prereqs
                        .iter()
                        .map(|k| name_of(t, k))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if x.tier_locked {
                if let Some(g) = &x.tier_gate {
                    parts.push(format!(
                        "tier {} not unlocked yet ({} of {} tier {} {} techs researched)",
                        x.tier,
                        g.have_in_area,
                        g.needed,
                        x.tier - 1,
                        x.area
                    ));
                }
            }
            format!("locked: {}", parts.join("; "))
        }
        State::MaybeUnavailable => "may not be available to this empire".to_string(),
    };
    if x.state != State::Researched && x.stored_points.is_some() && x.state != State::Researching {
        s.push_str(&format!(
            " ({} stored points)",
            n(x.stored_points.unwrap_or(0.0))
        ));
    }
    s
}

/// Availability (conditions) in words.
pub fn gate_line(x: &TechNode) -> String {
    match x.gate.value {
        "none" => "no special conditions".to_string(),
        "yes" => "conditions met for this empire".to_string(),
        "no" => format!(
            "may not be available to this empire: conditions not met ({})",
            x.gate.reasons.join("; ")
        ),
        _ => format!(
            "may not be available to this empire: could not check {}",
            x.gate.reasons.join("; ")
        ),
    }
}

/// `tech <name>` output.
pub fn detail(t: &TechTree, x: &TechNode) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "{} ({})", x.name, x.key);
    let area = match x.area.as_str() {
        "physics" => "Physics",
        "society" => "Society",
        "engineering" => "Engineering",
        a => a,
    };
    let _ = writeln!(
        o,
        "  Area: {area} | Tier {} | Category: {}",
        x.tier,
        if x.categories.is_empty() {
            "none".into()
        } else {
            x.categories.join(", ")
        }
    );
    let cost = match x.cost {
        Some(c) if x.cost_scripted => format!(
            "{} (base from game files; the game adjusts it with conditions and modifiers)",
            n(c)
        ),
        Some(c) => format!("{} (game files, before modifiers)", n(c)),
        None => "not in game files".to_string(),
    };
    let _ = writeln!(o, "  Base cost: {cost}");
    if let (Some(c), Some(m)) = (x.cost, t.cost_mult) {
        let speed = t.speed.get(&x.area).copied().unwrap_or(0.0)
            + x.category_keys
                .iter()
                .filter_map(|k| t.category_speed.get(k))
                .sum::<f64>();
        let _ = writeln!(
            o,
            "  Cost for you: {} (tech cost setting and empire size); research speed {:+}%",
            n((c * m).round()),
            (speed * 100.0).round()
        );
    }
    if let Some(cpl) = x.cost_per_level {
        let _ = writeln!(o, "  Cost per level: {} (game files)", n(cpl));
    }
    match x.weight {
        Some(w) => {
            let _ = writeln!(
                o,
                "  Base weight: {} ({WEIGHT_NOTE}){}",
                n(w),
                if x.has_weight_modifiers {
                    "; has weight modifiers"
                } else {
                    ""
                }
            );
        }
        None => {
            let _ = writeln!(o, "  Base weight: not in game files");
        }
    }
    let mut flags = Vec::new();
    if x.is_rare {
        flags.push("rare".to_string());
    }
    if x.is_dangerous {
        flags.push("dangerous".to_string());
    }
    if x.is_repeatable {
        flags.push(match x.levels {
            Some(l) if l < 0 => "repeatable (unlimited levels)".to_string(),
            Some(l) => format!("repeatable ({l} levels)"),
            None => "repeatable".to_string(),
        });
    }
    if x.is_insight {
        flags.push("insight (from special sources)".to_string());
    }
    if x.is_start_tech {
        flags.push("starting tech".to_string());
    }
    if x.weight == Some(0.0) {
        flags.push("base weight 0: not drawn as a normal option".to_string());
    }
    if !flags.is_empty() {
        let _ = writeln!(o, "  Flags: {}", flags.join(", "));
    }
    if t.has_save {
        let _ = writeln!(o, "  Status: {}", status_line(t, x));
    }
    let _ = writeln!(
        o,
        "  Availability: {}",
        if t.has_save {
            gate_line(x)
        } else if x.gate.value == "none" {
            "no special conditions".into()
        } else {
            "has conditions (load a save to check them)".into()
        }
    );
    if let Some(c) = &x.gate.conditions {
        let _ = writeln!(o, "    Conditions (game files): {c}");
    }
    if x.prerequisites.is_empty() {
        let _ = writeln!(o, "  Prerequisites: none");
    } else {
        let parts: Vec<String> = x
            .prerequisites
            .iter()
            .map(|k| {
                let mark = if !t.has_save {
                    ""
                } else if x.missing_prereqs.contains(k) {
                    " [missing]"
                } else {
                    " [researched]"
                };
                format!("{}{mark}", name_of(t, k))
            })
            .collect();
        let _ = writeln!(o, "  Prerequisites: {}", parts.join(", "));
    }
    if let Some(g) = &x.tier_gate {
        let have = if t.has_save {
            format!(" (you have {})", g.have_in_area)
        } else {
            String::new()
        };
        let _ = writeln!(
            o,
            "  Tier rule: tier {} needs {} tier-{} {area} techs researched{have}",
            x.tier,
            g.needed,
            x.tier - 1
        );
    }
    if x.leads_to.is_empty() {
        let _ = writeln!(o, "  Leads to: nothing");
    } else {
        let parts: Vec<String> = x
            .leads_to
            .iter()
            .map(|k| match (t.has_save, t.get(k)) {
                (true, Some(nn)) => format!("{} [{}]", nn.name, short_state(nn.state)),
                _ => name_of(t, k).to_string(),
            })
            .collect();
        let _ = writeln!(o, "  Leads to: {}", parts.join(", "));
    }
    let shown: Vec<String> = x
        .unlocks
        .iter()
        .filter(|u| u.shown != "no")
        .map(|u| {
            format!(
                "{}: {}{}",
                u.kind,
                u.name,
                if u.shown == "unknown" {
                    " (may not apply to this empire)"
                } else {
                    ""
                }
            )
        })
        .collect();
    let hidden = x.unlocks.iter().filter(|u| u.shown == "no").count();
    if !shown.is_empty() || hidden > 0 || !x.unlock_notes.is_empty() {
        let mut line = shown.join("; ");
        for note in &x.unlock_notes {
            if !line.is_empty() {
                line.push_str("; ");
            }
            line.push_str(note);
        }
        if hidden > 0 {
            line.push_str(&format!(
                "{}{hidden} more not shown for this empire",
                if line.is_empty() { "" } else { "; " }
            ));
        }
        let _ = writeln!(o, "  Unlocks: {line}");
    } else {
        let _ = writeln!(o, "  Unlocks: none found in game files");
    }
    if !x.swaps.is_empty() {
        let alts: Vec<String> = x
            .swaps
            .iter()
            .map(|(k, nm)| {
                if *nm == x.name || nm == k {
                    format!("{nm} ({k})")
                } else {
                    nm.clone()
                }
            })
            .collect();
        let _ = writeln!(
            o,
            "  Alternative versions (replace this tech for some empires): {}",
            alts.join(", ")
        );
    }
    if let Some(d) = &x.description {
        let _ = writeln!(o, "  Description: {d}");
    }
    let _ = writeln!(o, "  Defined in: common/technology/{}", x.source_file);
    o
}

fn short_state(s: State) -> &'static str {
    match s {
        State::Researched => "researched",
        State::Researching => "researching",
        State::Option => "option",
        State::Available => "available",
        State::Locked => "locked",
        State::MaybeUnavailable => "may not be available",
    }
}

/// `techtree --text`.
pub fn render(t: &TechTree, hide_researched: bool) -> String {
    let mut o = String::new();
    let _ = writeln!(
        o,
        "Tech tree: {} ({})",
        t.empire.as_deref().unwrap_or("no save"),
        t.date.as_deref().unwrap_or("-")
    );
    if let Some(v) = &t.installed_version {
        let _ = writeln!(o, "Tech data from installed game {v}");
    }
    for note in &t.notes {
        let _ = writeln!(o, "Note: {note}");
    }
    let counts: Vec<String> = t
        .counts
        .iter()
        .map(|(s, c)| format!("{} {c}", short_state(*s)))
        .collect();
    let _ = writeln!(o, "{}", counts.join(" | "));
    let _ = writeln!(o);
    let _ = writeln!(o, "Legend: [x] researched  [>] researching  [O] current option  [+] available  [ ] locked  [?] may not be available");
    let _ = writeln!(o);

    let _ = writeln!(o, "=== What's next ===");
    for a in &t.areas {
        let _ = writeln!(o, "{}:", a.name);
        match &a.researching {
            Some(k) => {
                let x = t.get(k);
                let _ = writeln!(
                    o,
                    "  Researching: {}{}",
                    name_of(t, k),
                    x.map(|x| format!(
                        " {}",
                        status_line(t, x).trim_start_matches("researching now ")
                    ))
                    .unwrap_or_default()
                );
            }
            None => {
                let _ = writeln!(o, "  Researching: nothing");
            }
        }
        if !a.queued.is_empty() {
            let _ = writeln!(
                o,
                "  Queued: {}",
                a.queued
                    .iter()
                    .map(|k| name_of(t, k))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        // The game keeps the tech being researched among the alternatives; it is listed above.
        let opts: Vec<String> = a
            .options
            .iter()
            .filter(|k| a.researching.as_ref() != Some(*k))
            .map(|k| tech_brief(t, k))
            .collect();
        let _ = writeln!(
            o,
            "  Options now: {}",
            if opts.is_empty() {
                "none recorded".into()
            } else {
                opts.join(", ")
            }
        );
        if !a.one_step_away.is_empty() {
            let parts: Vec<String> = a
                .one_step_away
                .iter()
                .map(|(target, via)| format!("{} (after {})", name_of(t, target), name_of(t, via)))
                .collect();
            let _ = writeln!(o, "  Opens up next: {}", parts.join(", "));
        }
        let could: Vec<String> = a
            .could_be_offered
            .iter()
            .take(10)
            .map(|k| tech_brief(t, k))
            .collect();
        if !could.is_empty() {
            let more = a.could_be_offered.len().saturating_sub(10);
            let _ = writeln!(
                o,
                "  Could be offered (prerequisites met, base weight in brackets): {}{}",
                could.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            );
        }
        if let Some((tier, need)) = next_tier(t, a) {
            let _ = writeln!(o, "  {}", need.replace("{tier}", &tier.to_string()));
        }
    }
    let _ = writeln!(o);
    let _ = writeln!(o, "(Base weights are {WEIGHT_NOTE}.)");
    let _ = writeln!(o);

    for area in crate::analysis::AREAS {
        let in_area: Vec<&TechNode> = t.techs.iter().filter(|x| x.area == area).collect();
        if in_area.is_empty() {
            continue;
        }
        let _ = writeln!(o, "=== {} ===", area[..1].to_uppercase() + &area[1..]);
        let mut tiers: Vec<i64> = in_area.iter().map(|x| x.tier).collect();
        tiers.sort();
        tiers.dedup();
        for tier in tiers {
            let rows: Vec<&&TechNode> = in_area
                .iter()
                .filter(|x| x.tier == tier && !x.is_repeatable)
                .collect();
            let researched: Vec<&str> = rows
                .iter()
                .filter(|x| x.state == State::Researched)
                .map(|x| x.name.as_str())
                .collect();
            let _ = writeln!(o, "Tier {tier}:");
            if !researched.is_empty() {
                if hide_researched {
                    let _ = writeln!(o, "  [x] {} researched (hidden)", researched.len());
                } else {
                    let _ = writeln!(o, "  [x] {}", researched.join(", "));
                }
            }
            for x in rows.iter().filter(|x| x.state != State::Researched) {
                let _ = writeln!(o, "  {} {}{}", mark(x.state), x.name, detail_suffix(t, x));
            }
        }
        let reps: Vec<&&TechNode> = in_area.iter().filter(|x| x.is_repeatable).collect();
        if !reps.is_empty() {
            let done: Vec<String> = reps
                .iter()
                .filter(|x| x.level.is_some())
                .map(|x| format!("{} lvl {}", x.name, x.level.unwrap_or(0)))
                .collect();
            let _ = writeln!(
                o,
                "Repeatable: {} techs{}",
                reps.len(),
                if done.is_empty() {
                    String::new()
                } else {
                    format!("; researched: {}", done.join(", "))
                }
            );
        }
        let _ = writeln!(o);
    }
    o
}

fn mark(s: State) -> &'static str {
    match s {
        State::Researched => "[x]",
        State::Researching => "[>]",
        State::Option => "[O]",
        State::Available => "[+]",
        State::Locked => "[ ]",
        State::MaybeUnavailable => "[?]",
    }
}

fn detail_suffix(t: &TechTree, x: &TechNode) -> String {
    let mut parts = Vec::new();
    if x.is_rare {
        parts.push("rare".to_string());
    }
    if x.is_dangerous {
        parts.push("dangerous".to_string());
    }
    match x.state {
        State::Locked => {
            if !x.missing_prereqs.is_empty() {
                parts.push(format!(
                    "needs {}",
                    x.missing_prereqs
                        .iter()
                        .map(|k| name_of(t, k))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if x.tier_locked {
                parts.push("tier not unlocked".into());
            }
        }
        State::MaybeUnavailable => parts.push(if x.gate.value == "no" {
            format!("conditions not met: {}", x.gate.reasons.join("; "))
        } else {
            format!("could not check: {}", x.gate.reasons.join("; "))
        }),
        State::Researching => {
            if let Some(p) = x.progress {
                parts.push(format!("{} points", n(p)));
            }
        }
        _ => {}
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join("; "))
    }
}

fn tech_brief(t: &TechTree, k: &str) -> String {
    match t.get(k) {
        Some(x) => {
            let mut s = format!("{} (T{}", x.name, x.tier);
            if let Some(w) = x.weight {
                s.push_str(&format!(", w{}", n(w)));
            }
            if x.is_rare {
                s.push_str(", rare");
            }
            if x.is_dangerous {
                s.push_str(", dangerous");
            }
            s.push(')');
            s
        }
        None => k.to_string(),
    }
}

/// "Tier N: X of Y tier N−1 techs researched" for the lowest tier not yet unlocked.
fn next_tier(t: &TechTree, a: &crate::analysis::AreaSummary) -> Option<(i64, String)> {
    for (tier, need) in &t.tiers {
        if *need <= 0 {
            continue;
        }
        let have = a.researched_by_tier.get(&(tier - 1)).copied().unwrap_or(0) as i64;
        if have < *need {
            return Some((
                *tier,
                format!(
                    "Tier {{tier}} unlocks after {need} tier-{} {} techs ({have} researched)",
                    tier - 1,
                    a.area
                ),
            ));
        }
    }
    None
}
