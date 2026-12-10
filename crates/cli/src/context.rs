//! Shared setup: config, picking a save, loading game data.

use std::path::Path;

use anyhow::{Context as _, Result};
use stellaris_core::ResolvedConfig;
use stellaris_save::{find_saves, load_save, newest_save, LoadedSave, SaveFileInfo};

use crate::Cli;

pub fn config(cli: &Cli) -> Result<ResolvedConfig> {
    Ok(stellaris_core::Config::resolve(cli.config.as_deref())?)
}

pub fn pick_save(cli: &Cli, cfg: &ResolvedConfig) -> Result<SaveFileInfo> {
    if let Some(p) = &cli.save {
        let md =
            std::fs::metadata(p).with_context(|| format!("cannot open --save {}", p.display()))?;
        return Ok(SaveFileInfo {
            path: p.clone(),
            modified: md.modified()?,
            size: md.len(),
        });
    }
    Ok(newest_save(&cfg.save_dirs)?)
}

pub fn load(path: &Path) -> Result<LoadedSave> {
    load_save(path).with_context(|| format!("loading {}", path.display()))
}

pub fn largest_save(cfg: &ResolvedConfig) -> Option<SaveFileInfo> {
    find_saves(&cfg.save_dirs)
        .into_iter()
        .max_by_key(|s| s.size)
}

/// A loaded save with its snapshot and the game data.
pub struct Loaded {
    pub snapshot: stellaris_save::Snapshot,
    pub game: stellaris_gamedata::GameData,
}

/// Game data for a save of `meta_version` (None: no save involved), from the
/// cache when it is current.
pub fn load_game_for(
    cfg: &ResolvedConfig,
    meta_version: Option<&str>,
) -> Result<stellaris_gamedata::GameData> {
    let game = cfg.require_game_path()?;
    let t = std::time::Instant::now();
    let g = stellaris_gamedata::cache::load_cached(game, &cfg.cache_dir, meta_version)?;
    match &g.source {
        stellaris_gamedata::LoadSource::Cache(p) => {
            tracing::info!("game data from cache {} in {:?}", p.display(), t.elapsed())
        }
        stellaris_gamedata::LoadSource::Rebuilt { cache, reason } => {
            tracing::info!(
                "game data rebuilt ({reason}) in {:?}; cached at {}",
                t.elapsed(),
                cache.display()
            )
        }
        stellaris_gamedata::LoadSource::GameFiles => tracing::info!(
            "game data read from game files in {:?} (cache not written)",
            t.elapsed()
        ),
    }
    for w in &g.warnings {
        tracing::info!("game data: {w}");
    }
    Ok(g)
}

pub fn load_game(cfg: &ResolvedConfig) -> Result<stellaris_gamedata::GameData> {
    load_game_for(cfg, None)
}

pub fn load_everything(cfg: &ResolvedConfig, path: &Path) -> Result<Loaded> {
    let save = load(path)?;
    let snapshot = stellaris_save::snapshot(&save, cfg.raw.player_country)
        .with_context(|| format!("extracting empire data from {}", path.display()))?;
    let game = load_game_for(cfg, Some(&save.meta.version))?;
    Ok(Loaded { snapshot, game })
}

pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut cb = arboard::Clipboard::new().context("opening the clipboard")?;
    cb.set_text(text.to_string())
        .context("copying to the clipboard")?;
    Ok(())
}
