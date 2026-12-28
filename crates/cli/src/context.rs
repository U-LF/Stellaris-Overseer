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

/// Game data for a save (None: no save involved), from the cache when it is
/// current, with the names added by the mods the save was played with.
pub fn load_game_for(
    cfg: &ResolvedConfig,
    save: Option<&stellaris_save::Meta>,
) -> Result<stellaris_gamedata::GameData> {
    let game = cfg.require_game_path()?;
    let t = std::time::Instant::now();
    let mut g = stellaris_gamedata::cache::load_cached(
        game,
        &cfg.cache_dir,
        save.map(|m| m.version.as_str()),
    )?;
    if let Some(m) = save {
        stellaris_gamedata::mods::add_text(&mut g.loc, &cfg.mod_dirs(), &m.mods);
    }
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
    let game = load_game_for(cfg, Some(&save.meta))?;
    Ok(Loaded { snapshot, game })
}

pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut cb = arboard::Clipboard::new().context("opening the clipboard")?;
    cb.set_text(text.to_string())
        .context("copying to the clipboard")?;
    #[cfg(target_os = "linux")]
    clipboard_holder::start(text).context("keeping the text on the clipboard")?;
    Ok(())
}

/// Linux has no clipboard that keeps things: the program that copied hands the text over
/// when something is pasted. Desktops such as GNOME and KDE take it over when that program
/// ends; plain window managers don't, and the text would be gone with this command. So a
/// second copy of this program stays behind to hand it over, as `xclip` and `wl-copy` do,
/// until something else is copied.
#[cfg(target_os = "linux")]
pub mod clipboard_holder {
    use std::io::{Read as _, Write as _};
    use std::os::unix::process::CommandExt as _;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use anyhow::{Context as _, Result};
    use arboard::SetExtLinux as _;

    /// Set for the program that stays behind; it reads the text from its input.
    const HOLD_ENV: &str = "STELLARIS_OVERSEER_HOLD_CLIPBOARD";
    /// It ends by then at the latest, so none outlives the desktop session for long.
    const LONGEST: Duration = Duration::from_secs(3600);

    pub(super) fn start(text: &str) -> Result<()> {
        let mut child = Command::new(std::env::current_exe()?)
            .env(HOLD_ENV, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Ctrl+C in this terminal isn't meant for it
            .process_group(0)
            .spawn()?;
        let mut input = child.stdin.take().context("no input to write to")?;
        input.write_all(text.as_bytes())?;
        drop(input);
        // `watch` copies again and again: clear up after each one that ended
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// In the program that stays behind: holds the text and returns true. False in any other.
    pub fn run() -> bool {
        if std::env::var_os(HOLD_ENV).is_none() {
            return false;
        }
        let mut text = String::new();
        if std::io::stdin().read_to_string(&mut text).is_ok() {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set().wait_until(Instant::now() + LONGEST).text(text);
            }
        }
        true
    }
}
