//! `tech <name>`: details of one technology for the player's empire.

use anyhow::{bail, Result};
use stellaris_techtree::{analyse, TechTree};

use crate::{context, Cli};

/// The tech tree for the newest save (or --save), or game data only.
pub(crate) fn load_tree(
    cli: &Cli,
    cfg: &stellaris_core::ResolvedConfig,
    no_save: bool,
) -> Result<TechTree> {
    let (snap, game) = if no_save {
        (None, context::load_game(cfg)?)
    } else {
        match context::pick_save(cli, cfg) {
            Ok(pick) => {
                let l = context::load_everything(cfg, &pick.path)?;
                (Some(l.snapshot), l.game)
            }
            Err(e) => {
                eprintln!("note: no save loaded ({e:#}); showing game-file data only");
                (None, context::load_game(cfg)?)
            }
        }
    };
    Ok(analyse(snap.as_ref(), &game, &cfg.raw.dlc))
}

pub fn run(cli: &Cli, query: &str, no_save: bool, json: bool) -> Result<()> {
    let cfg = context::config(cli)?;
    let tree = load_tree(cli, &cfg, no_save)?;
    let hits = tree.find(query);
    match hits.len() {
        0 => bail!(
            "no technology matches \"{query}\" (try part of the English name, or the tech_ key)"
        ),
        1 => {
            let t = hits[0];
            if json {
                println!("{}", serde_json::to_string_pretty(t)?);
            } else {
                if let (Some(e), Some(d)) = (&tree.empire, &tree.date) {
                    println!("For {e} ({d}):");
                }
                print!("{}", stellaris_techtree::text::detail(&tree, t));
                for n in &tree.notes {
                    println!("Note: {n}");
                }
            }
            Ok(())
        }
        n => {
            println!("{n} technologies match \"{query}\"; be more specific or use the key:");
            for t in hits.iter().take(30) {
                println!("  {} ({}), {} tier {}", t.name, t.key, t.area, t.tier);
            }
            if n > 30 {
                println!("  ... and {} more", n - 30);
            }
            Ok(())
        }
    }
}
