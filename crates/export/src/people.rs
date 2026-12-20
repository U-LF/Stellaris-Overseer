//! The People section: your pops by stratum and species, each species' rights,
//! the ethics your pops hold and the split they drift toward, your factions
//! with what their approval does to members, and the factions about to form.
//!
//! Everything is read from the save, and the rules come from the game files:
//! approval thresholds and faction limits from `common/defines`, what each
//! approval level does from `common/static_modifiers`, and which side of an
//! axis an ethic sits on from `common/ethics`.

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_core::ids::SpeciesRef;
use stellaris_gamedata::GameData;
use stellaris_save::model::*;

use crate::report::{Named, Names};

#[derive(Debug, Clone, Serialize)]
pub struct PeopleSection {
    /// Σ `num_pops` of your colonies.
    pub pops: f64,
    /// Σ last month's growth on the colonies that record it (net: births,
    /// assembly, migration, purges and deaths together).
    pub growth_last_month: Option<f64>,
    pub strata: Vec<StratumRow>,
    pub species: Vec<SpeciesRow>,
    /// Ethics your pops hold now, and the split their attraction points to.
    pub ethics: Vec<EthicRow>,
    /// Factions you suppress or promote, and what that does to their ethic's attraction.
    pub attraction_choices: Vec<AttractionChoice>,
    /// Colonies whose pops are pulled toward ethics opposed to your government's.
    pub pulled_away: Vec<ColonyPull>,
    pub factions: Vec<FactionRow>,
    /// Faction types the game lists as able to form, with the pops wanting each.
    pub forming: Vec<FormingRow>,
    pub rules: PeopleRules,
    /// Pops under Recently Conquered: less happy, and less drawn to your ethics.
    pub conquered: Option<ConqueredNote>,
    /// Why each faction approves as it does, fixes and attraction levers.
    pub politics: Option<crate::politics::Politics>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConqueredNote {
    pub pops: f64,
    pub planets: Vec<String>,
    /// Days left on `pop_recently_conquered`, the longest.
    pub days_left: Option<f64>,
    /// Its `pop_government_ethic_attraction` (−0.25: a quarter less pull to your ethics).
    pub attraction_mult: Option<f64>,
    /// Its `pop_happiness`.
    pub happiness: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StratumRow {
    pub stratum: Named,
    pub pops: f64,
    /// Pop-weighted over the groups that record happiness.
    pub happiness: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpeciesRow {
    pub id: u64,
    pub name: String,
    pub pops: f64,
    /// Share of all pops on your colonies, 0–1.
    pub share: f64,
    pub happiness: Option<f64>,
    pub strata: Vec<(Named, f64)>,
    /// The rights you set for it, in the game's order (living standard first).
    pub rights: Vec<RightRow>,
    /// Whether it has its own rights entry; otherwise the default applies.
    pub own_rights: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RightRow {
    /// `living_standard`, `citizenship`, `military_service`, `slavery`, `purge`,
    /// `population_control`, `colonization_control` or `migration_control`.
    pub kind: String,
    pub value: Named,
}

#[derive(Debug, Clone, Serialize)]
pub struct EthicRow {
    pub ethic: Named,
    pub pops: f64,
    /// Share of the pops holding an ethic, 0–1.
    pub share: f64,
    /// Share their attraction points to, 0–1 (None: no group records attraction).
    pub heading: Option<f64>,
    /// `with` your government's ethic on its axis, `against` it, or `neutral`.
    pub stance: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct AttractionChoice {
    /// `suppressed` or `promoted`.
    pub choice: &'static str,
    pub ethic: Named,
    /// The static modifier's `pop_ethic_<ethic>_attraction_mult`.
    pub attraction_mult: Option<f64>,
    /// The faction of that ethic, when you have one.
    pub faction: Option<Named>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ColonyPull {
    pub colony_id: u64,
    pub planet: String,
    /// Pops in groups that record attraction.
    pub pops: f64,
    /// Share now holding ethics opposed to your government's, 0–1.
    pub against_now: f64,
    /// Share their attraction points to.
    pub against_heading: f64,
    /// The opposed ethic pulling hardest here.
    pub top: Named,
}

#[derive(Debug, Clone, Serialize)]
pub struct FactionRow {
    pub id: u64,
    /// The faction type's name.
    pub kind: Named,
    pub name: String,
    pub ethic: Option<Named>,
    pub support: Option<f64>,
    pub approval: Option<f64>,
    /// `very_low`, `low`, `average`, `high` or `very_high`, by the defines.
    pub band: Option<&'static str>,
    /// What that band does to members' happiness (`faction_approval_<band>`).
    pub member_happiness: Option<f64>,
    pub members: Option<f64>,
    pub change: Option<f64>,
    pub suppressed: bool,
    pub promoted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FormingRow {
    pub kind: Named,
    pub ethic: Option<Named>,
    /// Pops on your colonies that want it.
    pub pops: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct PeopleRules {
    /// `POP_FACTION_APPROVAL_*`: below very_low/low, above high/very_high.
    pub approval_very_low: Option<f64>,
    pub approval_low: Option<f64>,
    pub approval_high: Option<f64>,
    pub approval_very_high: Option<f64>,
    /// `POP_FACTION_MIN_POTENTIAL_MEMBERS`.
    pub min_members: Option<f64>,
    /// `POP_FACTION_MIN_POTENTIAL_MEMBERS_FRACTION` × the empire's potential members.
    pub min_members_share: Option<f64>,
    pub potential_members: Option<f64>,
    /// `POP_FACTION_CREATION_COOLDOWN`, days between two new factions.
    pub cooldown_days: Option<f64>,
    pub last_created: Option<String>,
}

const RIGHT_ORDER: [&str; 8] = [
    "living_standard",
    "citizenship",
    "military_service",
    "slavery",
    "purge",
    "population_control",
    "colonization_control",
    "migration_control",
];

fn right_value<'a>(r: &'a SpeciesRights, kind: &str) -> Option<&'a String> {
    match kind {
        "living_standard" => r.living_standard.as_ref(),
        "citizenship" => r.citizenship.as_ref(),
        "military_service" => r.military_service.as_ref(),
        "slavery" => r.slavery.as_ref(),
        "purge" => r.purge.as_ref(),
        "population_control" => r.population_control.as_ref(),
        "colonization_control" => r.colonization_control.as_ref(),
        "migration_control" => r.migration_control.as_ref(),
        _ => None,
    }
}

/// Pop-weighted happiness accumulator.
#[derive(Default)]
struct Hap {
    pops: f64,
    w: f64,
    sum: f64,
}
impl Hap {
    fn add(&mut self, size: f64, h: Option<f64>) {
        self.pops += size;
        if let Some(h) = h {
            self.w += size;
            self.sum += h * size;
        }
    }
    fn get(&self) -> Option<f64> {
        (self.w > 0.0).then(|| self.sum / self.w)
    }
}

pub fn people(snap: &Snapshot, game: &GameData) -> Option<PeopleSection> {
    if snap.planets.is_empty() {
        return None;
    }
    let n = Names { game };
    let m = &game.modifiers;
    let def = |k: &str| game.world.defines.get(k).copied();
    let sm = |k: &str, f: &str| {
        game.world
            .static_modifiers
            .get(k)
            .and_then(|v| v.iter().find(|(x, _)| x == f).map(|(_, v)| *v))
    };

    let pops: f64 = snap.planets.iter().filter_map(|p| p.num_pops).sum();
    let growth: Vec<f64> = snap
        .planets
        .iter()
        .filter_map(|p| p.growth_last_month)
        .collect();

    // which side of each axis your government is on
    let neutral = def("ETHIC_NEUTRAL_CATEGORY").unwrap_or(3.0);
    let gov: Vec<(String, f64)> = snap
        .empire
        .ethics
        .iter()
        .filter_map(|e| m.ethic_axes.get(e).cloned())
        .collect();
    let stance = |e: &str| -> &'static str {
        let Some((cat, v)) = m.ethic_axes.get(e) else {
            return "neutral";
        };
        match gov.iter().find(|(c, _)| c == cat) {
            Some((_, g)) if (g - neutral) * (v - neutral) > 0.0 => "with",
            Some((_, g)) if (g - neutral) * (v - neutral) < 0.0 => "against",
            _ => "neutral",
        }
    };

    // the slot order of the per-ethic arrays: the installed game's ethics in file order.
    // Saves from before 4.6 have no absolute ethics (17 slots, checked against a 4.5.4
    // save's named counts), so their arrays follow the same order without them.
    let order_now: Vec<&String> = m.ethics_order.iter().collect();
    let order_old: Vec<&String> = m
        .ethics_order
        .iter()
        .filter(|k| !k.starts_with("ethic_absolute_"))
        .collect();
    let order_for = |len: usize| -> Option<&Vec<&String>> {
        if len == order_now.len() {
            Some(&order_now)
        } else if len == order_old.len() {
            Some(&order_old)
        } else {
            None
        }
    };
    let mut strata: BTreeMap<String, Hap> = BTreeMap::new();
    let mut species: BTreeMap<SpeciesRef, (Hap, BTreeMap<String, f64>)> = BTreeMap::new();
    let mut now: BTreeMap<String, f64> = BTreeMap::new();
    let mut heading: BTreeMap<String, f64> = BTreeMap::new();
    let mut wanted: BTreeMap<String, f64> = BTreeMap::new();
    let mut pulled = Vec::new();
    // Pops conquered in the last ten years: Recently Conquered lowers their happiness and
    // their pull toward your ethics (static_modifiers: pop_recently_conquered).
    let is_conquered = |g: &PopGroup| {
        g.modifiers
            .iter()
            .any(|(k, _)| k == "pop_recently_conquered")
    };
    let (mut cq_pops, mut cq_planets, mut cq_days) = (0.0, Vec::<String>::new(), None::<f64>);
    for p in &snap.planets {
        let (mut c_pops, mut c_now, mut c_head) = (0.0, 0.0, 0.0);
        let mut c_pull: BTreeMap<String, f64> = BTreeMap::new();
        for g in &p.pop_groups {
            if g.size <= 0.0 {
                continue;
            }
            let st = g.stratum.clone().unwrap_or_default();
            strata
                .entry(st.clone())
                .or_default()
                .add(g.size, g.happiness);
            if let Some(sp) = g.species {
                let e = species.entry(sp).or_default();
                e.0.add(g.size, g.happiness);
                *e.1.entry(st).or_default() += g.size;
            }
            for (k, v) in &g.ethics {
                *now.entry(k.clone()).or_default() += v;
            }
            for (k, v) in &g.wanted_new {
                *wanted.entry(k.clone()).or_default() += v;
            }
            if is_conquered(g) {
                cq_pops += g.size;
                let name = n.template(&p.name);
                if !cq_planets.contains(&name) {
                    cq_planets.push(name);
                }
                let days = g
                    .modifiers
                    .iter()
                    .find(|(k, _)| k == "pop_recently_conquered")
                    .and_then(|(_, d)| *d);
                if let Some(d) = days {
                    cq_days = Some(cq_days.map_or(d, |c: f64| c.max(d)));
                }
            }
            // the split this group drifts toward: each attraction over the total
            let total = g.total_attraction.unwrap_or(0.0);
            if let (true, Some(order)) = (total > 0.0, order_for(g.attraction.len())) {
                c_pops += g.size;
                for (k, v) in &g.ethics {
                    if stance(k) == "against" {
                        c_now += v;
                    }
                }
                for (i, a) in g.attraction.iter().enumerate() {
                    if *a <= 0.0 {
                        continue;
                    }
                    let k = order[i];
                    let share = g.size * a / total;
                    *heading.entry(k.clone()).or_default() += share;
                    if stance(k) == "against" {
                        c_head += share;
                        *c_pull.entry(k.clone()).or_default() += share;
                    }
                }
            }
        }
        if c_pops > 0.0 && c_head / c_pops >= 0.10 {
            let top = c_pull
                .iter()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, _)| n.key(k));
            if let Some(top) = top {
                pulled.push(ColonyPull {
                    colony_id: p.colony_id.0,
                    planet: n.template(&p.name),
                    pops: c_pops,
                    against_now: c_now / c_pops,
                    against_heading: c_head / c_pops,
                    top,
                });
            }
        }
    }
    pulled.sort_by(|a, b| (b.against_heading * b.pops).total_cmp(&(a.against_heading * a.pops)));

    let strata_rows: Vec<StratumRow> = {
        let mut v: Vec<StratumRow> = strata
            .iter()
            .map(|(k, h)| StratumRow {
                stratum: n.stratum(k),
                pops: h.pops,
                happiness: h.get(),
            })
            .collect();
        v.sort_by(|a, b| b.pops.total_cmp(&a.pops));
        v
    };
    let total_group_pops: f64 = strata.values().map(|h| h.pops).sum();
    let p = &snap.people;
    let mut species_rows: Vec<SpeciesRow> = species
        .iter()
        .map(|(id, (h, st))| {
            let own = p.rights.get(id);
            let r = own.or(p.rights_default.as_ref());
            let mut strata: Vec<(Named, f64)> =
                st.iter().map(|(k, v)| (n.stratum(k), *v)).collect();
            strata.sort_by(|a, b| b.1.total_cmp(&a.1));
            SpeciesRow {
                id: id.0,
                name: snap
                    .species
                    .get(id)
                    .map(|s| n.template(&s.name))
                    .unwrap_or_else(|| format!("species {}", id.0)),
                pops: h.pops,
                share: if total_group_pops > 0.0 {
                    h.pops / total_group_pops
                } else {
                    0.0
                },
                happiness: h.get(),
                strata,
                rights: r
                    .map(|r| {
                        RIGHT_ORDER
                            .iter()
                            .filter_map(|k| {
                                right_value(r, k).map(|v| RightRow {
                                    kind: k.to_string(),
                                    value: n.key(v),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                own_rights: own.is_some(),
            }
        })
        .collect();
    species_rows.sort_by(|a, b| b.pops.total_cmp(&a.pops));
    // same-named species: a subspecies gets the traits it has beyond its base species
    let dup: std::collections::BTreeSet<String> = {
        let mut seen = std::collections::BTreeSet::new();
        species_rows
            .iter()
            .filter(|r| !seen.insert(r.name.clone()))
            .map(|r| r.name.clone())
            .collect()
    };
    for r in species_rows.iter_mut().filter(|r| dup.contains(&r.name)) {
        let Some(sp) = snap.species.get(&SpeciesRef(r.id)) else {
            continue;
        };
        let Some(base) = sp.base.and_then(|b| snap.species.get(&b)) else {
            continue;
        };
        let extra: Vec<String> = sp
            .traits
            .iter()
            .filter(|t| !base.traits.contains(t))
            .map(|t| n.key(t).name)
            .collect();
        if !extra.is_empty() {
            r.name = format!("{} ({})", r.name, extra.join(", "));
        }
    }

    let now_total: f64 = now.values().sum();
    let head_total: f64 = heading.values().sum();
    let mut ethics: Vec<EthicRow> = now
        .keys()
        .chain(heading.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|k| {
            let v = now.get(k).copied().unwrap_or(0.0);
            EthicRow {
                ethic: n.key(k),
                pops: v,
                share: if now_total > 0.0 { v / now_total } else { 0.0 },
                heading: (head_total > 0.0)
                    .then(|| heading.get(k).copied().unwrap_or(0.0) / head_total),
                stance: stance(k),
            }
        })
        .filter(|e| e.pops > 0.0 || e.heading.unwrap_or(0.0) > 0.0)
        .collect();
    ethics.sort_by(|a, b| b.pops.total_cmp(&a.pops));

    // faction type → its ethic, and the faction you have of that type
    let faction_of_ethic = |e: &str| {
        p.factions
            .iter()
            .find(|f| m.faction_ethics.get(&f.kind).map(String::as_str) == Some(e))
    };
    let type_name = |k: &str| Named {
        key: k.to_string(),
        name: game.loc.display_any(&[&format!("pft_{k}"), k]),
    };
    let mut attraction_choices = Vec::new();
    for key in &snap.country_modifiers {
        let (choice, ethic) = if let Some(e) = key.strip_prefix("suppressed_") {
            ("suppressed", e)
        } else if let Some(e) = key.strip_prefix("promoted_") {
            ("promoted", e)
        } else {
            continue;
        };
        let ethic_key = format!("ethic_{ethic}");
        if !m.ethic_axes.contains_key(&ethic_key) {
            continue;
        }
        attraction_choices.push(AttractionChoice {
            choice,
            ethic: n.key(&ethic_key),
            attraction_mult: sm(key, &format!("pop_ethic_{ethic}_attraction_mult")),
            faction: faction_of_ethic(&ethic_key).map(|f| type_name(&f.kind)),
        });
    }

    let (vlow, low, high, vhigh) = (
        def("POP_FACTION_APPROVAL_VERY_LOW"),
        def("POP_FACTION_APPROVAL_LOW"),
        def("POP_FACTION_APPROVAL_HIGH"),
        def("POP_FACTION_APPROVAL_VERY_HIGH"),
    );
    let band = |a: f64| -> Option<&'static str> {
        let (vlow, low, high, vhigh) = (vlow?, low?, high?, vhigh?);
        Some(if a < vlow {
            "very_low"
        } else if a < low {
            "low"
        } else if a >= vhigh {
            "very_high"
        } else if a >= high {
            "high"
        } else {
            "average"
        })
    };
    let factions = p
        .factions
        .iter()
        .map(|f| {
            let ethic = m.faction_ethics.get(&f.kind);
            let b = f.approval.and_then(band);
            FactionRow {
                id: f.id,
                kind: type_name(&f.kind),
                name: f
                    .name
                    .as_ref()
                    .map(|t| game.loc.name(t))
                    .unwrap_or_else(|| type_name(&f.kind).name),
                ethic: ethic.map(|e| n.key(e)),
                support: f.support,
                approval: f.approval,
                band: b,
                member_happiness: b
                    .and_then(|b| sm(&format!("faction_approval_{b}"), "pop_happiness")),
                members: f.members,
                change: f.change,
                suppressed: f.suppressed,
                promoted: ethic.is_some_and(|e| {
                    let e = e.trim_start_matches("ethic_");
                    snap.country_modifiers
                        .iter()
                        .any(|k| k == &format!("promoted_{e}"))
                }),
            }
        })
        .collect();
    let mut forming: Vec<FormingRow> = p
        .potential_factions
        .iter()
        .map(|k| FormingRow {
            kind: type_name(k),
            ethic: m.faction_ethics.get(k).map(|e| n.key(e)),
            pops: wanted.get(k).copied().unwrap_or(0.0),
        })
        .collect();
    forming.sort_by(|a, b| b.pops.total_cmp(&a.pops));

    // A gestalt consciousness has no ethics of its own to push and no factions: the only pops
    // holding ethics are ones it hasn't absorbed yet (in a 4.6.2 save, a hive mind's 330
    // assimilation pops of 35,018), so an ethics split or drift would only mislead.
    let gestalt = snap
        .empire
        .ethics
        .iter()
        .any(|e| e == "ethic_gestalt_consciousness");
    if gestalt {
        ethics.clear();
        pulled.clear();
    }

    Some(PeopleSection {
        pops,
        growth_last_month: (!growth.is_empty()).then(|| growth.iter().sum()),
        strata: strata_rows,
        species: species_rows,
        ethics,
        attraction_choices,
        pulled_away: pulled,
        factions,
        forming,
        conquered: (cq_pops > 0.0).then(|| ConqueredNote {
            pops: cq_pops,
            planets: cq_planets,
            days_left: cq_days,
            attraction_mult: sm("pop_recently_conquered", "pop_government_ethic_attraction"),
            happiness: sm("pop_recently_conquered", "pop_happiness"),
        }),
        politics: {
            let naval = stellaris_techtree::naval::naval_capacity(snap, game);
            let used = snap.economy.naval_capacity_used.or(naval.used);
            let max = snap.economy.naval_capacity_max.or(Some(naval.max));
            crate::politics::politics(snap, game, used.zip(max))
        },
        rules: PeopleRules {
            approval_very_low: vlow,
            approval_low: low,
            approval_high: high,
            approval_very_high: vhigh,
            min_members: def("POP_FACTION_MIN_POTENTIAL_MEMBERS"),
            min_members_share: def("POP_FACTION_MIN_POTENTIAL_MEMBERS_FRACTION")
                .zip(p.potential_members)
                .map(|(f, t)| f * t),
            potential_members: p.potential_members,
            cooldown_days: def("POP_FACTION_CREATION_COOLDOWN"),
            last_created: p.last_faction_created.clone(),
        },
    })
}

// ---------------------------------------------------------------- Markdown

fn num(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v);
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}
fn signed(v: f64, d: usize) -> String {
    if v > 0.0 {
        format!("+{}", num(v, d))
    } else {
        num(v, d)
    }
}
fn pct(v: Option<f64>) -> String {
    match v {
        Some(x) if x > 0.0 && x < 0.005 => "<1%".into(),
        Some(x) => format!("{}%", num(x * 100.0, 0)),
        None => stellaris_core::NOT_FOUND.to_string(),
    }
}
/// Approval as a whole percent that never contradicts its band: 59.999% sits
/// below the 60% line, so it reads 59%, not 60%.
fn approval_pct(v: f64, r: &PeopleRules) -> String {
    let lines = [
        r.approval_very_low,
        r.approval_low,
        r.approval_high,
        r.approval_very_high,
    ];
    let rounded = (v * 100.0).round();
    let crosses = lines
        .iter()
        .flatten()
        .any(|l| (v < *l) != (rounded / 100.0 < *l));
    let shown = if crosses {
        (v * 100.0).floor()
    } else {
        rounded
    };
    format!("{shown}%")
}
fn band_words(b: &str) -> &'static str {
    match b {
        "very_low" => "very low",
        "low" => "low",
        "high" => "high",
        "very_high" => "very high",
        _ => "average",
    }
}
fn right_label(k: &str) -> &'static str {
    match k {
        "living_standard" => "Living standard",
        "citizenship" => "Citizenship",
        "military_service" => "Military service",
        "slavery" => "Slavery type",
        "purge" => "Purge type",
        "population_control" => "Population control",
        "colonization_control" => "Colonization",
        "migration_control" => "Migration",
        _ => "Right",
    }
}
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub(crate) fn markdown(o: &mut String, p: &PeopleSection, cfg: &crate::config::ExportConfig) {
    use std::fmt::Write as _;
    let po = &cfg.people;
    let _ = writeln!(o, "## People");
    let _ = writeln!(o);
    let growth = p
        .growth_last_month
        .map(|g| format!(" (last month: {})", signed(g, 0)))
        .unwrap_or_default();
    let _ = writeln!(o, "- Pops on your colonies: {}{growth}", num(p.pops, 0));
    let _ = writeln!(o);
    let _ = writeln!(o, "| Stratum | Pops | Happiness |");
    let _ = writeln!(o, "|---|---:|---:|");
    for s in &p.strata {
        let _ = writeln!(
            o,
            "| {} | {} | {} |",
            cell(&s.stratum.name),
            num(s.pops, 0),
            pct(s.happiness)
        );
    }
    let _ = writeln!(o);

    if po.show_species && !p.species.is_empty() {
        let _ = writeln!(o, "### Species");
        let _ = writeln!(o);
        let kinds: Vec<&str> = if po.show_rights {
            RIGHT_ORDER.to_vec()
        } else {
            vec!["living_standard", "citizenship"]
        };
        let _ = write!(o, "| Species | Pops | Share | Happiness |");
        for k in &kinds {
            let _ = write!(o, " {} |", right_label(k));
        }
        let _ = writeln!(o);
        let _ = writeln!(o, "|---|---:|---:|---:|{}", "---|".repeat(kinds.len()));
        for s in &p.species {
            let _ = write!(
                o,
                "| {} | {} | {} | {} |",
                cell(&s.name),
                num(s.pops, 0),
                pct(Some(s.share)),
                pct(s.happiness)
            );
            for k in &kinds {
                let v = s
                    .rights
                    .iter()
                    .find(|r| r.kind == *k)
                    .map(|r| r.value.name.as_str())
                    .unwrap_or("–");
                let _ = write!(o, " {} |", cell(v));
            }
            let _ = writeln!(o);
        }
        if p.species.iter().any(|s| !s.own_rights) {
            let _ = writeln!(o);
            let _ = writeln!(
                o,
                "_Species without their own rights entry follow the empire's default rights._"
            );
        }
        let _ = writeln!(o);
    }

    if po.show_ethics && !p.ethics.is_empty() {
        let _ = writeln!(o, "### Ethics");
        let _ = writeln!(o);
        let _ = writeln!(o, "_Now: the ethics your pops hold. Heading: the split their ethics attraction points to, as of each pop group's last shift. A group shifts about once a year, moving 5–10% of the way there. Your government's ethics never change from this on their own; that takes embracing a faction._");
        let _ = writeln!(o);
        let _ = writeln!(o, "| Ethic | Your government | Pops | Now | Heading |");
        let _ = writeln!(o, "|---|---|---:|---:|---:|");
        for e in &p.ethics {
            let gov = match e.stance {
                "with" => "holds it",
                "against" => "opposes it",
                _ => "–",
            };
            let _ = writeln!(
                o,
                "| {} | {gov} | {} | {} | {} |",
                cell(&e.ethic.name),
                num(e.pops, 0),
                pct(Some(e.share)),
                pct(e.heading)
            );
        }
        let _ = writeln!(o);
        for c in &p.attraction_choices {
            let by = c
                .faction
                .as_ref()
                .map(|f| format!("the {}", f.name))
                .unwrap_or_else(|| "a faction".into());
            let eff = c
                .attraction_mult
                .map(|m| format!(": {} attraction {}%", c.ethic.name, signed(m * 100.0, 0)))
                .unwrap_or_default();
            let _ = writeln!(
                o,
                "- You {} {by}{eff}.",
                if c.choice == "suppressed" {
                    "suppress"
                } else {
                    "promote"
                }
            );
        }
        for c in p.pulled_away.iter().take(8) {
            let _ = writeln!(
                o,
                "- {}: {} pops, {} hold ethics your government opposes, heading {} (mostly {}).",
                c.planet,
                num(c.pops, 0),
                pct(Some(c.against_now)),
                pct(Some(c.against_heading)),
                c.top.name
            );
        }
        if let Some(c) = p.conquered.as_ref().filter(|c| c.pops > 0.0) {
            let mut eff = Vec::new();
            if let Some(m) = c.attraction_mult.filter(|m| m.abs() > 0.001) {
                eff.push(format!(
                    "pull {}% {} toward your government's ethics",
                    num(m.abs() * 100.0, 0),
                    if m < 0.0 { "less" } else { "more" }
                ));
            }
            if let Some(h) = c.happiness.filter(|h| h.abs() > 0.001) {
                eff.push(format!(
                    "are {}% {} happy",
                    num(h.abs() * 100.0, 0),
                    if h < 0.0 { "less" } else { "more" }
                ));
            }
            let left = c
                .days_left
                .map(|d| {
                    format!(
                        " for {} more",
                        crate::years_months((d / 30.0).round() as i64)
                    )
                })
                .unwrap_or_default();
            let what = if eff.is_empty() {
                String::new()
            } else {
                format!(": they {}{left}", eff.join(" and "))
            };
            let _ = writeln!(
                o,
                "- Recently conquered: {} pops on {}{what}.",
                num(c.pops, 0),
                c.planets.join(", ")
            );
        }
        if !p.attraction_choices.is_empty() || !p.pulled_away.is_empty() || p.conquered.is_some() {
            let _ = writeln!(o);
        }
    }

    if po.show_factions && (!p.factions.is_empty() || !p.forming.is_empty()) {
        let _ = writeln!(o, "### Factions");
        let _ = writeln!(o);
        if !p.factions.is_empty() {
            let _ = writeln!(o, "| Faction | Type | Ethic | Support | Approval | Members' happiness | Members | Last month |");
            let _ = writeln!(o, "|---|---|---|---:|---:|---:|---:|---:|");
            for f in &p.factions {
                let tag = match (f.suppressed, f.promoted) {
                    (true, _) => " (suppressed)",
                    (_, true) => " (promoted)",
                    _ => "",
                };
                let appr = match (f.approval, f.band) {
                    (Some(a), Some(b)) => {
                        format!("{} ({})", approval_pct(a, &p.rules), band_words(b))
                    }
                    (Some(a), None) => approval_pct(a, &p.rules),
                    (None, _) => pct(None),
                };
                let _ = writeln!(
                    o,
                    "| {}{tag} | {} | {} | {} | {appr} | {} | {} | {} |",
                    cell(&f.name),
                    cell(&f.kind.name),
                    f.ethic.as_ref().map(|e| e.name.as_str()).unwrap_or("–"),
                    pct(f.support),
                    f.member_happiness
                        .map(|h| format!("{}%", signed(h * 100.0, 0)))
                        .unwrap_or_else(|| "–".into()),
                    f.members.map(|m| num(m, 0)).unwrap_or_else(|| "–".into()),
                    f.change.map(|c| signed(c, 0)).unwrap_or_else(|| "–".into()),
                );
            }
            let r = &p.rules;
            if let (Some(vl), Some(l), Some(h), Some(vh)) = (
                r.approval_very_low,
                r.approval_low,
                r.approval_high,
                r.approval_very_high,
            ) {
                let _ = writeln!(o);
                let _ = writeln!(o, "_Approval bands (game defines): very low under {}, low under {}, high from {}, very high from {}._", pct(Some(vl)), pct(Some(l)), pct(Some(h)), pct(Some(vh)));
            }
            let _ = writeln!(o);
        }
        if !p.forming.is_empty() {
            let r = &p.rules;
            let list: Vec<String> = p
                .forming
                .iter()
                .map(|f| format!("{} ({} pops want it)", f.kind.name, num(f.pops, 0)))
                .collect();
            let _ = writeln!(o, "- Able to form: {}.", list.join(", "));
            // the larger of the two minimums is the one that counts
            let need = match (r.min_members, r.min_members_share) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            let mut tail = String::new();
            if let Some(c) = r.cooldown_days {
                tail.push_str(&format!(
                    " New factions form one at a time, {} days apart",
                    num(c, 0)
                ));
                if let Some(l) = &r.last_created {
                    tail.push_str(&format!("; the last formed on {l}"));
                }
                tail.push('.');
            }
            if let Some(need) = need {
                let _ = writeln!(o, "  _A faction forms once at least {} pops want it (the game's minimum: {} pops, and 3% of everyone who could join a faction).{tail}_", num(need, 0), r.min_members.map(|m| num(m, 0)).unwrap_or_else(|| "–".into()));
            }
            let _ = writeln!(o);
        }
        if let Some(pol) = p
            .politics
            .as_ref()
            .filter(|pol| po.show_demands && !pol.checks.is_empty())
        {
            demands_md(o, p, pol);
        }
    }
    if let Some(pol) = &p.politics {
        if po.show_fixes && !pol.fixes.is_empty() {
            fixes_md(o, p, pol);
        }
        if po.show_levers && !pol.levers.is_empty() {
            levers_md(o, pol);
        }
    }
}

/// Each faction's approval as base + demands + modifiers (unmet ones first).
fn demands_md(o: &mut String, p: &PeopleSection, pol: &crate::politics::Politics) {
    use std::fmt::Write as _;
    let pts = |v: f64| signed(v, 0);
    let _ = writeln!(o, "#### Why each faction approves");
    let _ = writeln!(o);
    let _ = writeln!(o, "_Approval = 50 base + the points of each demand (met or not) + faction modifiers, read from the game files and checked against the saved approval. \"Inferred\": the save doesn't say, but the saved approval only adds up this way._");
    let _ = writeln!(o);
    for c in &pol.checks {
        let Some(f) = p.factions.iter().find(|f| f.id == c.id) else {
            continue;
        };
        let line = |l: &crate::politics::DemandLine| {
            let inf = if l.state.starts_with("inferred") {
                ", inferred"
            } else {
                ""
            };
            format!("{} {}{inf}", l.title, pts(l.value))
        };
        let unmet: Vec<String> = c
            .lines
            .iter()
            .filter(|l| l.state != "unknown" && l.value <= -0.5)
            .map(line)
            .collect();
        let met: Vec<String> = c
            .lines
            .iter()
            .filter(|l| l.state != "unknown" && l.value >= 0.5)
            .map(line)
            .collect();
        let open: Vec<&str> = c
            .lines
            .iter()
            .filter(|l| l.state == "unknown")
            .map(|l| l.title.as_str())
            .collect();
        let appr = match f.approval {
            Some(a) => approval_pct(a, &p.rules),
            None => format!(
                "just formed, no approval saved yet; the game files give {}",
                approval_pct(c.computed, &p.rules)
            ),
        };
        let mut parts = vec![format!("{} base", num(c.base, 0))];
        if !unmet.is_empty() {
            parts.push(format!("not met: {}", unmet.join(", ")));
        }
        if !met.is_empty() {
            parts.push(format!("met: {}", met.join(", ")));
        }
        for m in &c.mods {
            parts.push(format!("{} {}", m.name, pts(m.points)));
        }
        if !open.is_empty() {
            let u = if c.unexplained.abs() >= 0.5 {
                format!(" (together {})", pts(c.unexplained))
            } else {
                String::new()
            };
            parts.push(format!("couldn't check: {}{u}", open.join(", ")));
        } else if c.unexplained.abs() >= 0.5 {
            parts.push(format!("unexplained {}", pts(c.unexplained)));
        }
        let _ = writeln!(o, "- {} ({appr}): {}.", f.name, parts.join("; "));
    }
    let _ = writeln!(o);
}

/// What is costing your factions approval and unity, biggest payoff first.
fn fixes_md(o: &mut String, p: &PeopleSection, pol: &crate::politics::Politics) {
    use std::fmt::Write as _;
    let _ = writeln!(o, "### What to fix");
    let _ = writeln!(o);
    let mut head = Vec::new();
    if let (Some(a), Some(b)) = (pol.unity_now, pol.unity_after) {
        head.push(format!(
            "Faction unity {} a month now, {} with every fix below that has a candidate",
            num(a, 1),
            num(b, 1)
        ));
    }
    if let Some(t) = &pol.top {
        head.push(format!(
            "{}: {} → {} with its {} fixes",
            t.name,
            approval_pct(t.from, &p.rules),
            approval_pct(t.to, &p.rules),
            t.fixes
        ));
    }
    if !head.is_empty() {
        let _ = writeln!(o, "_Biggest payoff first. {}._", head.join(". "));
        let _ = writeln!(o);
    }
    for (i, x) in pol.fixes.iter().enumerate() {
        let mut g = vec![format!("{} approval", signed(x.points, 0))];
        g.push(format!(
            "{} → {}",
            approval_pct(x.approval_from, &p.rules),
            approval_pct(x.approval_to, &p.rules)
        ));
        if let (Some(a), Some(b)) = (x.happiness_from, x.happiness_to) {
            if (b - a).abs() >= 0.005 {
                g.push(format!(
                    "members {}% → {}% happiness",
                    signed(a * 100.0, 0),
                    signed(b * 100.0, 0)
                ));
            }
        }
        if let Some(u) = x.unity.filter(|u| *u >= 0.05) {
            g.push(format!("+{} unity a month", num(u, 1)));
        }
        if let Some(a) = &x.attraction {
            g.push(a.clone());
        }
        let cost = match x.cost {
            "free" => " (free)",
            "policy" => " (a policy change)",
            "seat" => " (a council seat)",
            "recruit" => " (recruit a leader)",
            "rights" => " (species rights)",
            "edict" => " (an edict)",
            _ => "",
        };
        let blocked = if x.blocked {
            " No candidate for it right now."
        } else {
            ""
        };
        let why = x
            .why
            .as_deref()
            .map(|w| format!(" {w}"))
            .unwrap_or_default();
        let _ = writeln!(
            o,
            "{}. {}{cost}, for the {}: {}.{why}{blocked}",
            i + 1,
            x.title,
            x.faction_name,
            g.join(", ")
        );
        for h in &x.how {
            let _ = writeln!(o, "   - {h}");
        }
    }
    let _ = writeln!(o);
}

/// Every lever that pushes pops toward your government's ethics, by whether you can use it.
fn levers_md(o: &mut String, pol: &crate::politics::Politics) {
    use std::fmt::Write as _;
    let _ = writeln!(o, "### Pushing your ethics");
    let _ = writeln!(o);
    let _ = writeln!(o, "_Every source in the game files that raises your pops' attraction to your government's ethics. Effect: on that ethic's attraction (a % multiplies it, a number adds to it)._");
    let _ = writeln!(o);
    let _ = writeln!(o, "| Lever | Pushes | Effect | State | Cost | Note |");
    let _ = writeln!(o, "|---|---|---:|---|---|---|");
    let rank = |s: &str| match s {
        "fix" => 0,
        "open" => 1,
        "on" => 2,
        "later" => 3,
        _ => 4,
    };
    let mut ls: Vec<&crate::politics::Lever> = pol.levers.iter().collect();
    ls.sort_by_key(|l| rank(l.state));
    for l in ls {
        let state = match l.state {
            "fix" => "fix: costs you now",
            "open" => "open to you",
            "on" => "in use",
            "later" => "not yet",
            _ => "not for you",
        };
        let ethics: Vec<String> = l
            .ethics
            .iter()
            .map(|e| {
                let mut c = e.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            })
            .collect();
        let _ = writeln!(
            o,
            "| {} | {} | {} | {state} | {} | {} |",
            cell(&l.name),
            ethics.join(", "),
            cell(&l.value),
            l.cost.as_deref().map(cell).unwrap_or_else(|| "–".into()),
            cell(&l.note)
        );
    }
    let _ = writeln!(o);
}
