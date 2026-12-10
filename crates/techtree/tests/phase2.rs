//! Phase 2 checks: tech definitions from the installed game, unlocks,
//! condition checks and per-tech status against the fixture saves.
//! Skipped when no Stellaris install is found (set STELLARIS_GAME_PATH).

mod common;

use common::*;
use stellaris_core::config::DlcConfig;
use stellaris_techtree::{analyse, State};

#[test]
fn tech_definitions_come_from_game_files() {
    let Some(g) = game() else { return };
    assert!(g.techs.len() > 600, "only {} techs", g.techs.len());
    let t = g.techs.get("tech_cold_fusion_power").unwrap();
    assert_eq!(t.name, "Cold Fusion Power");
    assert_eq!(t.area.as_deref(), Some("physics"));
    assert_eq!(t.tier, Some(2));
    assert_eq!(t.cost, Some(2500.0));
    assert_eq!(t.prerequisites, vec!["tech_fusion_power"]);
    assert_eq!(t.weight, Some(75.0));
    // tier rule from common/technology/tier
    assert_eq!(
        g.techs.tiers.get(&1).and_then(|t| t.previously_unlocked),
        Some(0)
    );
    assert_eq!(
        g.techs.tiers.get(&2).and_then(|t| t.previously_unlocked),
        Some(6)
    );
    // every tech has an English name (no raw keys)
    let unnamed: Vec<_> = g
        .techs
        .techs
        .values()
        .filter(|t| t.name == t.key)
        .map(|t| t.key.as_str())
        .collect();
    assert!(
        unnamed.len() < 10,
        "techs without localisation: {unnamed:?}"
    );
    // repeatables
    assert!(g.techs.techs.values().filter(|t| t.is_repeatable).count() > 20);
}

#[test]
fn unlocks_are_found_in_other_game_folders() {
    let Some(g) = game() else { return };
    let d = g.techs.get("tech_destroyers").unwrap();
    assert!(
        d.unlocks
            .iter()
            .any(|u| u.kind == "Ship type" && u.name == "Destroyer"),
        "{:?}",
        d.unlocks
    );
    let cap = g.techs.get("tech_planetary_government").unwrap();
    assert!(
        cap.unlocks.iter().any(|u| u.kind == "Building"),
        "{:?}",
        cap.unlocks
    );
    // show_tech_unlock_if conditions are kept for per-empire checks
    assert!(cap.unlocks.iter().any(|u| u.show_if.is_some()));
    // megastructure definitions
    let ds = g.defs.megastructures.get("dyson_swarm_1").unwrap();
    assert_eq!(ds.build_time, Some(1080.0));
    assert_eq!(ds.upkeep.get("alloys"), Some(&5.0));
    assert!(ds.use_planet_resource);
    assert!(g.triggers.contains_key("is_gestalt"));
}

#[test]
fn states_match_the_save() {
    let Some(t) = mid_tree() else { return };
    let st = |k: &str| t.get(k).unwrap_or_else(|| panic!("{k} missing")).state;
    assert_eq!(st("tech_cold_fusion_power"), State::Researching);
    assert_eq!(st("tech_starbase_4"), State::Researching);
    assert_eq!(st("tech_universal_marcophage"), State::Researching);
    assert_eq!(st("tech_gene_tailoring"), State::Option);
    assert_eq!(st("tech_destroyers"), State::Researched);
    assert_eq!(st("tech_mega_engineering"), State::Locked);
    assert!(t.get("tech_mega_engineering").unwrap().tier_locked);
    assert_eq!(
        t.get("tech_gene_tailoring").unwrap().stored_points,
        Some(1228.0)
    );
    assert_eq!(
        t.get("tech_cold_fusion_power").unwrap().progress,
        Some(1650.82958)
    );

    let total: usize = t.counts.values().sum();
    assert_eq!(total, t.techs.len());
    assert_eq!(t.counts.get(&State::Researching), Some(&3));
    assert_eq!(t.counts.get(&State::Option), Some(&17));
    assert_eq!(t.counts.get(&State::Researched), Some(&83));
}

#[test]
fn offered_and_researched_techs_never_fail_their_conditions() {
    // If the evaluator said "no" for something the game offered or let us
    // research, the evaluator would be wrong.
    let Some(t) = mid_tree() else { return };
    for n in &t.techs {
        if matches!(
            n.state,
            State::Researched | State::Researching | State::Option
        ) {
            assert_ne!(
                n.gate.value, "no",
                "{} is {:?} but conditions say no: {:?}",
                n.key, n.state, n.gate.reasons
            );
        }
    }
    let early = analyse(
        Some(&snap("early_2200_new_start.sav")),
        game().unwrap(),
        &dlc(),
    );
    for n in &early.techs {
        if matches!(n.state, State::Researched | State::Option) {
            assert_ne!(n.gate.value, "no", "early: {} {:?}", n.key, n.gate.reasons);
        }
    }
    // every currently offered tech of tier >= 2 meets the per-area tier rule
    for n in t.techs.iter().filter(|n| n.state == State::Option) {
        if let Some(g) = &n.tier_gate {
            assert!(
                g.have_in_area as i64 >= g.needed,
                "{} offered with {} of {}",
                n.key,
                g.have_in_area,
                g.needed
            );
        }
    }
}

#[test]
fn gated_techs_are_marked_with_reasons() {
    let Some(t) = mid_tree() else { return };
    let gestalt = t.techs.iter().filter(|n| n.gate.value == "no").find(|n| {
        n.gate
            .conditions
            .as_deref()
            .is_some_and(|c| c.contains("ethic_gestalt_consciousness") && !c.contains("NOT {"))
    });
    if let Some(n) = gestalt {
        assert_eq!(n.state, State::MaybeUnavailable);
        assert!(!n.gate.reasons.is_empty());
    }
    let maybe = t.counts.get(&State::MaybeUnavailable).copied().unwrap_or(0);
    assert!(
        maybe > 50,
        "expected many gated techs for a regular empire, got {maybe}"
    );
    // a Nomads/Willpower-only tech fails because those DLCs are not owned
    let dlc_gated: Vec<_> = t
        .techs
        .iter()
        .filter(|n| {
            n.gate.reasons.iter().any(|r| {
                r.contains("Willpower") || r.contains("force_of_will") || r.contains("nomad")
            })
        })
        .collect();
    for n in dlc_gated {
        assert_ne!(n.gate.value, "yes");
    }
}

#[test]
fn whats_next_lists_follow_from_states() {
    let Some(t) = mid_tree() else { return };
    assert_eq!(t.areas.len(), 3);
    let phys = &t.areas[0];
    assert_eq!(phys.researching.as_deref(), Some("tech_cold_fusion_power"));
    assert_eq!(phys.options.len(), 5);
    for k in &phys.could_be_offered {
        let n = t.get(k).unwrap();
        assert_eq!(n.state, State::Available);
        assert!(n.missing_prereqs.is_empty());
    }
    for (target, via) in &phys.one_step_away {
        assert_eq!(t.get(target).unwrap().missing_prereqs, vec![via.clone()]);
    }
    assert!(phys
        .one_step_away
        .iter()
        .any(|(target, via)| target == "tech_antimatter_power" && via == "tech_cold_fusion_power"));
}

#[test]
fn find_by_name_or_key() {
    let Some(t) = mid_tree() else { return };
    assert_eq!(t.find("tech_lasers_3").len(), 1);
    assert_eq!(t.find("UV Lasers")[0].key, "tech_lasers_3");
    assert_eq!(t.find("cold fusion")[0].key, "tech_cold_fusion_power");
    assert!(t.find("lasers").len() > 3);
    assert!(t.find("zzzz no such").is_empty());
    assert!(t.find("   ").is_empty());
}

#[test]
fn detail_text_snapshot() {
    let Some(t) = mid_tree() else { return };
    let mut out = String::new();
    for k in [
        "tech_cold_fusion_power",
        "tech_gene_tailoring",
        "tech_mega_engineering",
        "tech_destroyers",
    ] {
        out.push_str(&stellaris_techtree::text::detail(t, t.get(k).unwrap()));
        out.push('\n');
    }
    insta::assert_snapshot!("tech_details_mid", out);
}

#[test]
fn without_a_save_only_static_data_is_shown() {
    let Some(g) = game() else { return };
    let t = analyse(None, g, &DlcConfig::default());
    assert!(!t.has_save);
    let d = stellaris_techtree::text::detail(&t, t.get("tech_destroyers").unwrap());
    assert!(!d.contains("Status:"));
    assert!(d.contains("load a save to check them"));
}
