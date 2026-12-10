//! Economy, research and traditions from the country block.

use stellaris_core::clausewitz::{Block, Node};

use crate::model::{
    Economy, QueueEntry, Research, ResearchArea, ResearchedTech, ResourceMap, Traditions,
};

pub const AREAS: [&str; 3] = ["physics", "society", "engineering"];

pub fn resource_map(b: &Block) -> ResourceMap {
    let mut m = ResourceMap::new();
    for (k, v) in b.number_fields() {
        *m.entry(k).or_insert(0.0) += v;
    }
    m
}

/// Σ over budget categories: `{ cat_a = { energy=1 } cat_b = { energy=2 } }`.
/// Categories keep the save's order; a repeated category is merged.
fn sum_categories(b: &Block) -> (ResourceMap, Vec<(String, ResourceMap)>) {
    let mut total = ResourceMap::new();
    let mut by_cat: Vec<(String, ResourceMap)> = Vec::new();
    for f in &b.fields {
        if let Node::Block(cat) = &f.value {
            let m = resource_map(cat);
            for (k, v) in &m {
                *total.entry(k.clone()).or_insert(0.0) += v;
            }
            if m.values().any(|v| *v != 0.0) {
                let idx = match by_cat.iter().position(|(k, _)| k == &f.key) {
                    Some(i) => i,
                    None => {
                        by_cat.push((f.key.clone(), ResourceMap::new()));
                        by_cat.len() - 1
                    }
                };
                for (k, v) in m {
                    *by_cat[idx].1.entry(k).or_insert(0.0) += v;
                }
            }
        }
    }
    (total, by_cat)
}

/// `active_policies= { { policy="x" selected="y" date="..." } ... }`
pub fn policies(c: &Block) -> Vec<crate::model::Policy> {
    c.block("active_policies")
        .map(|b| {
            b.item_blocks()
                .filter_map(|p| {
                    Some(crate::model::Policy {
                        policy: p.string("policy")?,
                        selected: p.string("selected").unwrap_or_default(),
                        date: p.string("date"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `edicts= { { edict="x" date="..." perpetual=yes start_date="..." } ... }`
pub fn edicts(c: &Block) -> Vec<crate::model::Edict> {
    c.block("edicts")
        .map(|b| {
            b.item_blocks()
                .filter_map(|e| {
                    let perpetual = e.bool("perpetual").unwrap_or(false);
                    Some(crate::model::Edict {
                        edict: e.string("edict")?,
                        perpetual,
                        start_date: e.string("start_date"),
                        end_date: if perpetual { None } else { e.string("date") },
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn economy(c: &Block) -> Economy {
    let mut e = Economy {
        stockpile: c
            .path_block(&["modules", "standard_economy_module", "resources"])
            .map(resource_map),
        empire_size: c.f64("empire_size"),
        colonies: c
            .block("owned_planets")
            .map(|b| b.items_u64().len())
            .unwrap_or(0),
        naval_capacity_used: c.f64("used_naval_capacity"),
        naval_capacity_max: None,
        starbase_capacity_used: c.f64("starbase_capacity_used"),
        starbase_capacity_max: c.f64("starbase_capacity"),
        num_pops: c.f64("num_pops"),
        military_power: c.f64("military_power"),
        economy_power: c.f64("economy_power"),
        tech_power: c.f64("tech_power"),
        ..Default::default()
    };
    if let Some(cur) = c.path_block(&["budget", "current_month"]) {
        e.budget_found = true;
        if let Some(inc) = cur.block("income") {
            let (t, by) = sum_categories(inc);
            e.income = t;
            e.income_by_category = by;
        }
        if let Some(exp) = cur.block("expenses") {
            let (t, by) = sum_categories(exp);
            e.expenses = t;
            e.expenses_by_category = by;
        }
        if let Some(bal) = cur.block("balance") {
            e.net = sum_categories(bal).0;
        }
    }
    if let Some(bal) = c.path_block(&["budget", "last_month", "balance"]) {
        e.last_month_net = sum_categories(bal).0;
        e.last_month_found = true;
    }
    e
}

pub fn research(c: &Block) -> Research {
    let Some(ts) = c.block("tech_status") else {
        return Research::default();
    };
    let mut r = Research {
        tech_status_found: true,
        ..Default::default()
    };

    // technology="x" level=N pairs, in order.
    let mut pending: Option<String> = None;
    for f in &ts.fields {
        match f.key.as_str() {
            "technology" => {
                if let Some(prev) = pending.take() {
                    r.researched.push(ResearchedTech {
                        tech: prev,
                        level: 1,
                    });
                }
                pending = f.value.as_str().map(String::from);
            }
            "level" => {
                if let Some(t) = pending.take() {
                    r.researched.push(ResearchedTech {
                        tech: t,
                        level: f.value.as_i64().unwrap_or(1),
                    });
                }
            }
            _ => {}
        }
    }
    if let Some(prev) = pending.take() {
        r.researched.push(ResearchedTech {
            tech: prev,
            level: 1,
        });
    }

    for area in AREAS {
        let queue_block = ts.block(&format!("{area}_queue"));
        let queue = queue_block
            .map(|q| {
                q.item_blocks()
                    .filter_map(|it| {
                        Some(QueueEntry {
                            tech: it.string("technology")?,
                            progress: it.f64("progress"),
                            date: it.string("date"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let options = ts
            .path_block(&["alternatives", area])
            .map(|b| b.items_str().into_iter().map(String::from).collect())
            .unwrap_or_default();
        r.areas.push(ResearchArea {
            area: area.to_string(),
            queue_found: queue_block.is_some(),
            queue,
            options,
            auto_research: ts.bool(&format!("auto_researching_{area}")),
        });
    }

    if let Some(st) = ts.block("stored_techpoints_for_tech") {
        r.stored_points_for_tech = st.number_fields().into_iter().collect();
    }
    r.always_available = ts
        .get_all("always_available_tech")
        .filter_map(|n| n.as_str().map(String::from))
        .collect();
    if let Some(p) = ts.block("potential") {
        r.potential = p
            .fields
            .iter()
            .map(|f| {
                (
                    f.key.clone(),
                    f.value.as_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
    }
    r
}

pub fn traditions(c: &Block) -> Traditions {
    let strs = |k: &str| -> Vec<String> {
        c.block(k)
            .map(|b| b.items_str().into_iter().map(String::from).collect())
            .unwrap_or_default()
    };
    Traditions {
        categories: strs("tradition_categories"),
        picks: strs("traditions"),
        ascension_perks: strs("ascension_perks"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellaris_core::clausewitz::parse_document;

    #[test]
    fn budget_sums_categories() {
        let c = parse_document(
            b"budget={ current_month={ income={ a={ energy=20 minerals=5 } b={ energy=1.5 } } expenses={ s={ energy=10 } } balance={ a={ energy=20 minerals=5 } b={ energy=1.5 } s={ energy=-10 } } } }
              used_naval_capacity=280 starbase_capacity=8 starbase_capacity_used=7 owned_planets={ 1 2 3 }",
        )
        .unwrap();
        let e = economy(&c);
        assert!(e.budget_found);
        assert_eq!(e.income["energy"], 21.5);
        assert_eq!(e.expenses["energy"], 10.0);
        assert_eq!(e.net["energy"], 11.5);
        assert_eq!(e.net["minerals"], 5.0);
        assert_eq!(e.colonies, 3);
        assert_eq!(e.naval_capacity_max, None);
        assert_eq!(e.stockpile, None);
    }

    #[test]
    fn research_pairs_and_queues() {
        let c = parse_document(
            br#"tech_status={ technology="a" level=1 technology="rep" level=4 physics_queue={ { progress=10.5 technology="x" date="2200.01.01" } } alternatives={ physics={ "x" "y" } society={ } engineering={ "z" } } auto_researching_physics=no }"#,
        )
        .unwrap();
        let r = research(&c);
        assert_eq!(
            r.researched,
            vec![
                ResearchedTech {
                    tech: "a".into(),
                    level: 1
                },
                ResearchedTech {
                    tech: "rep".into(),
                    level: 4
                }
            ]
        );
        assert!(r.areas[0].queue_found);
        assert_eq!(r.areas[0].queue[0].progress, Some(10.5));
        assert!(!r.areas[1].queue_found);
        assert_eq!(r.areas[0].options, vec!["x", "y"]);
        assert_eq!(r.areas[0].auto_research, Some(false));
    }
}
