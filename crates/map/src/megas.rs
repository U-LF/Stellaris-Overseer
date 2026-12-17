//! Every megastructure in the galaxy with what it makes and whether it is worth having.
//! Yours use the exact numbers of the Megastructures view; Dyson Swarms and Arc Furnaces
//! elsewhere are valued at their own star and bodies; the rest by the game's stage table.

use std::collections::BTreeMap;

use serde::Serialize;
use stellaris_export::world::StageRow;

use crate::systems::SystemInfo;
use crate::Ctx;

#[derive(Debug, Clone, Serialize, Default)]
pub struct MegaRow {
    pub id: u64,
    pub sys: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub o: Option<String>,
    pub fam: String,
    pub stage: Option<usize>,
    /// best, good, ok, waste, utility, unfinished or ruined.
    pub verdict: String,
    pub why: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub makes: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub upkeep: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ladder: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub building: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bodies: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub stage: usize,
    pub net: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Next {
    /// Yours: what the next stage adds a month and when its cost is paid back.
    Exact {
        gain: BTreeMap<String, f64>,
        payback: Option<f64>,
    },
    Model {
        net: f64,
        gain_net: f64,
    },
}

/// "dyson_swarm_2" → ("dyson_swarm", Some(2)); "gateway_ruined" → ("gateway_ruined", None).
pub fn split_stage(kind: &str) -> (String, Option<usize>) {
    match kind.rsplit_once('_') {
        Some((fam, st)) if !st.is_empty() && st.chars().all(|c| c.is_ascii_digit()) => {
            (fam.to_string(), st.parse().ok())
        }
        _ => (kind.to_string(), None),
    }
}

fn round1(m: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    m.iter()
        .map(|(k, v)| (k.clone(), (v * 10.0).round() / 10.0))
        .collect()
}

pub fn mega_rows(cx: &Ctx, sx: &BTreeMap<u64, SystemInfo>) -> Vec<MegaRow> {
    let ms = cx.report.megastructures.as_ref();
    let owned: BTreeMap<u64, &stellaris_export::world::OwnedMega> = ms
        .map(|m| m.owned.iter().map(|o| (o.id, o)).collect())
        .unwrap_or_default();
    let catalog: BTreeMap<&str, &Vec<StageRow>> = ms
        .map(|m| {
            m.catalog
                .iter()
                .map(|c| (c.key.as_str(), &c.ladder))
                .collect()
        })
        .unwrap_or_default();
    let mut rows = Vec::new();
    for m in &cx.g.megastructures {
        let Some(sys) = m.system else { continue };
        if m.kind == "hyper_relay" {
            continue;
        }
        let (fam, stage) = split_stage(&m.kind);
        let mut row = MegaRow {
            id: m.id,
            sys,
            kind: m.kind.clone(),
            name: cx.game.loc.display(&m.kind),
            o: m.owner.map(|o| o.to_string()),
            fam: fam.clone(),
            stage,
            ..Default::default()
        };
        if m.kind.ends_with("_ruined") || m.kind.ends_with("_destroyed") {
            row.verdict = "ruined".into();
            row.why = "Ruined. Someone with the right tech can repair it.".into();
            rows.push(row);
            continue;
        }
        if let Some(o) = owned.get(&m.id) {
            let v = &o.value;
            row.makes = round1(if o.produces.is_empty() {
                &o.deposit_output
            } else {
                &o.produces
            });
            row.upkeep = round1(&o.upkeep);
            row.net = Some((v.output_value - v.upkeep_value).round());
            row.verdict = v.cls.clone();
            row.why = v.why.clone();
            row.exact = Some(1);
            row.ladder = o
                .ladder
                .iter()
                .map(|s| Step {
                    stage: s.stage,
                    net: s.net_value.round(),
                })
                .collect();
            if !v.next_gain.is_empty() {
                row.next = Some(Next::Exact {
                    gain: round1(&v.next_gain),
                    payback: v.next_payback_months.map(f64::round),
                });
            }
            row.bodies = o.bodies;
            if stage == Some(0) {
                row.building = Some(1);
            }
            rows.push(row);
            continue;
        }
        // not yours: this site's own ladder (swarm, furnace) or the game's stage table
        let ladder: Option<&Vec<StageRow>> = ms
            .and_then(|x| x.site_ladders.get(&(fam.clone(), sys)))
            .or_else(|| catalog.get(fam.as_str()).copied());
        if fam == "orbital_arc_furnace" {
            row.bodies = sx.get(&sys).map(|x| x.station_bodies);
        }
        if let (Some(ladder), Some(st)) = (ladder, stage) {
            let cur = ladder.iter().find(|s| s.stage == st);
            row.ladder = ladder
                .iter()
                .map(|s| Step {
                    stage: s.stage,
                    net: s.net_value.round(),
                })
                .collect();
            if let Some(cur) = cur {
                let mk = cx.value(&cur.makes);
                let up = cx.value(&cur.upkeep);
                row.makes = round1(&cur.makes);
                row.upkeep = round1(&cur.upkeep);
                row.net = Some(cur.net_value.round());
                let (v, why) = if cur.makes.values().all(|x| *x <= 0.0) {
                    (
                        "utility",
                        "Makes no resources; kept for what it does".to_string(),
                    )
                } else if mk >= 1.5 * up {
                    (
                        "good",
                        format!("Output worth {:.1}× its upkeep", mk / up.max(0.01)),
                    )
                } else if mk >= up {
                    ("ok", "Pays its way, just".to_string())
                } else {
                    ("waste", "Costs more to run than it makes".to_string())
                };
                row.verdict = v.into();
                row.why = why;
                if let Some(n) = ladder.iter().find(|s| s.stage == st + 1) {
                    row.next = Some(Next::Model {
                        net: n.net_value.round(),
                        gain_net: (n.net_value - cur.net_value).round(),
                    });
                }
            }
        }
        if stage == Some(0) {
            row.building = Some(1);
        }
        if row.verdict.is_empty() {
            row.verdict = "utility".into();
            row.why = "Makes no resources; kept for what it does".into();
        }
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_stage_off_a_megastructure_key() {
        assert_eq!(
            split_stage("dyson_swarm_2"),
            ("dyson_swarm".into(), Some(2))
        );
        assert_eq!(
            split_stage("ring_world_ruined"),
            ("ring_world_ruined".into(), None)
        );
        assert_eq!(split_stage("gateway_final"), ("gateway_final".into(), None));
    }
}
