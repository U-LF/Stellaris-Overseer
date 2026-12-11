//! Why a dangerous tech is dangerous. The game keeps no reason with the
//! `is_dangerous` flag; each risk is scripted on its own. These texts were
//! checked against the 4.6.2 game files (crisis trigger events, Machine
//! Uprising situation, L-Gate outcomes, Fallen Empire opinion rules, casus
//! belli and war goals) and are filled in with the player's own settings.

use serde::Serialize;
use stellaris_gamedata::GameData;
use stellaris_save::model::Snapshot;

#[derive(Debug, Clone, Serialize)]
pub struct DangerInfo {
    /// One-line risk.
    pub risk: String,
    /// The detail, as plain sentences.
    pub details: Vec<String>,
    /// What it means in this game (from the save's settings and state).
    pub yours: Vec<String>,
    /// The game version these rules were checked against.
    pub checked: String,
}

const CHECKED: &str = "4.6.2";

fn setting<'a>(snap: Option<&'a Snapshot>, key: &str) -> Option<&'a str> {
    snap?
        .galaxy
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn start_year(game: &GameData) -> i64 {
    game.world
        .defines
        .get("START_YEAR")
        .copied()
        .unwrap_or(2200.0) as i64
}

pub fn danger_info(key: &str, snap: Option<&Snapshot>, game: &GameData) -> Option<DangerInfo> {
    let start = start_year(game);
    let year: Option<i64> = snap
        .and_then(|s| s.save.date.get(..4))
        .and_then(|y| y.parse().ok());
    let crises_off = setting(snap, "crises").and_then(|v| v.parse::<f64>().ok()) == Some(0.0);
    let mut yours = Vec::new();
    let (risk, details): (&str, Vec<&str>) = match key {
        "tech_jump_drive_1" | "tech_psi_jump_drive_1" => {
            if crises_off {
                yours.push("Crises are turned off in your game, so this has no effect.".to_string());
            } else if let Some(end) = setting(snap, "end_game_start").and_then(|v| v.parse::<i64>().ok()) {
                let endgame = start + end;
                yours.push(format!(
                    "Your endgame starts in {endgame}: with jump drives in the galaxy the crisis can come from {}, instead of {}.",
                    endgame + 25,
                    endgame + 50
                ));
                if let Some(c) = setting(snap, "crises") {
                    yours.push(format!("Crisis strength in your game: {c}×."));
                }
            }
            (
                "Lets the endgame crisis arrive 25 years early.",
                vec![
                    "Once any regular empire owns a Jump Drive or Psi Jump Drive, the endgame crisis can start 25 years after the endgame year instead of 50.",
                    "This applies to every crisis type, not only the Unbidden; in older versions only the Unbidden came early.",
                    "It counts no matter who researches it, so avoiding it yourself only helps if no one else has it.",
                ],
            )
        }
        "tech_synthetic_workers" | "tech_combat_computers_3" => {
            if let Some(s) = snap {
                let mut robots = 0.0;
                let mut all = 0.0;
                for p in &s.planets {
                    for sp in &p.species {
                        all += sp.pops;
                        let mech = s.species.get(&sp.species).is_some_and(|x| {
                            x.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("ROBOT") || c.eq_ignore_ascii_case("MACHINE"))
                                || x.traits.iter().any(|t| t == "trait_mechanical" || t == "trait_machine_unit")
                        });
                        if mech {
                            robots += sp.pops;
                        }
                    }
                }
                if all > 0.0 {
                    let share = robots / all * 100.0;
                    yours.push(format!(
                        "Robots are {:.1}% of your pops: {}.",
                        share,
                        if share > 25.0 { "above the 25% line, so the uprising roll can happen" } else { "below the 25% line, so the uprising roll does not go ahead" }
                    ));
                }
                if let Some(mid) = setting(snap, "mid_game_start").and_then(|v| v.parse::<i64>().ok()) {
                    let from = start + mid - 10;
                    yours.push(match year {
                        Some(y) if y >= from => format!("The decade rolls started in {from} in your game."),
                        _ => format!("In your game the decade rolls start in {from}."),
                    });
                }
            }
            let mut d = vec![
                "Machine Uprising: from 10 years before the mid-game year, there is a 30% roll every 10 years.",
                "It only goes ahead if robots are more than 25% of your pops (or more than 75 robot pop groups).",
                "You are safe with the AI Rights policy at Full Rights or with robots outlawed, as a gestalt empire, or after synthetic ascension.",
            ];
            if key == "tech_combat_computers_3" {
                d.push("If the Contingency crisis arrives, ships with sapient combat computers get its Ghost Signal penalty: up to −50% fire rate and −5 tracking.");
            } else {
                d.push("If the Contingency crisis arrives, it also kills this empire's mechanical pops.");
            }
            ("Can set off a Machine Uprising.", d)
        }
        "tech_lgate_activation" | "tech_repeatable_lcluster_clue" => {
            if setting(snap, "lgate_enabled") == Some("no") {
                yours.push("L-Gates are turned off in your game.".to_string());
            }
            if setting(snap, "difficulty") == Some("civilian") {
                yours.push("On Civilian difficulty the Gray Tempest outcome cannot happen.".to_string());
            }
            (
                "Opening the L-Gates may release the Gray Tempest or L-Drakes.",
                vec![
                    "What is behind the L-Gates is rolled at game start: the Gray Tempest nanite crisis (weight 50), L-Drakes (30), a friendly Gray empire (30) or nothing special (30).",
                    "That is roughly a 36% chance of the Gray Tempest, which is a crisis-level threat.",
                    if key == "tech_repeatable_lcluster_clue" { "Each level gives an L-Gate insight; with enough insights you can research L-Gate Activation." } else { "The outcome happens when the L-Gates are opened after the special project." },
                ],
            )
        }
        "tech_akx_worm_3" => (
            "Continues the Horizon Signal chain, which can turn your capital system into a black hole.",
            vec![
                "Unlocks the Omega Alignment building. Building it continues the Worm event chain.",
                "If you accept the Worm's final offer, the system's star becomes a black hole, its planets become tomb worlds and your pops change.",
            ],
        ),
        "tech_existential_campaigns" => (
            "Unlocks crisis-style total wars.",
            vec![
                "Unlocks the Existential Expulsion casus belli and its war goal: total wars that destroy starbases and allow no surrender.",
                "The target automatically fights a total war back, and a Galactic Emperor with enough authority joins the defender.",
            ],
        ),
        "tech_cosmogenesis_thesis" => {
            if let Some(n) = setting(snap, "num_fallen_empires") {
                yours.push(format!("Your galaxy started with {n} Fallen Empires."));
            }
            (
                "Rewrites a rule of reality for the whole galaxy, and can wake the Fallen Empires.",
                vec![
                    "Each level randomly changes a rule for every empire (for example blackouts, rounding, faster or slower travel, shifts in alloys or food).",
                    "It angers the Materialist Fallen Empire, and each level has a 1% chance to awaken the Fallen Empires as guardians.",
                ],
            )
        }
        k if k.starts_with("tech_dark_matter_")
            || k == "tech_cloaking_dark_matter"
            || k.starts_with("tech_fe_")
            || k.starts_with("tech_cosmogenesis_") =>
        {
            if let Some(n) = setting(snap, "num_fallen_empires") {
                yours.push(format!("Your galaxy started with {n} Fallen Empires."));
            }
            (
                "Angers the Fallen Empires.",
                vec![
                    "Fallen Empire technology: every Fallen Empire's opinion of you drops by 10 for each such tech, or 20 for a Materialist Fallen Empire, and it stacks.",
                    "The Scion origin is exempt.",
                ],
            )
        }
        _ => return None,
    };
    let installed = game.installed_version.clone().unwrap_or_default();
    if !installed.contains("4.6") {
        yours.push(format!("These rules were checked against {CHECKED}; your game is {installed}, so they may have changed."));
    }
    Some(DangerInfo {
        risk: risk.to_string(),
        details: details.into_iter().map(String::from).collect(),
        yours,
        checked: CHECKED.to_string(),
    })
}
