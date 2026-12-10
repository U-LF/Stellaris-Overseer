//! `watch`: regenerate outputs whenever a new save appears.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, Result};
use notify::{RecursiveMode, Watcher};
use stellaris_core::ResolvedConfig;
use stellaris_export::{ExportConfig, Format};
use stellaris_save::{find_saves, SaveFileInfo};

use crate::{context, Cli};

pub struct WatchOutputs {
    pub export_file: PathBuf,
    pub techtree_file: Option<PathBuf>,
}

pub fn run(cli: &Cli, copy_flag: bool, format_flag: Option<&str>, once: bool) -> Result<()> {
    let cfg = context::config(cli)?;
    let copy = copy_flag || cfg.raw.watch.copy_to_clipboard;
    let format: Format = format_flag
        .unwrap_or(&cfg.raw.watch.format)
        .parse()
        .map_err(anyhow::Error::msg)?;
    std::fs::create_dir_all(&cfg.output_dir)
        .with_context(|| format!("creating {}", cfg.output_dir.display()))?;
    let ext = match format {
        Format::Markdown => "md",
        Format::Json => "json",
    };
    let outputs = WatchOutputs {
        export_file: cfg.output_dir.join(format!("empire_status.{ext}")),
        techtree_file: cfg
            .raw
            .watch
            .regenerate_techtree
            .then(|| cfg.output_dir.join("techtree.html")),
    };

    let mut game = context::load_game(&cfg)?;
    let mut last: Option<(PathBuf, SystemTime, u64)> = None;

    // Returns the file info as it was when the save was actually read.
    let mut last_sig: Option<u64> = None;
    let process = |pick: &SaveFileInfo,
                   game: &mut stellaris_gamedata::GameData,
                   last_sig: &mut Option<u64>|
     -> Result<SaveFileInfo> {
        let started = std::time::Instant::now();
        // Reload game definitions if the install changed (patch while watching).
        let save = context::load(&pick.path)?;
        // Game files patched while watching, or a save from another game version:
        // the cache layer decides whether a rebuild is needed.
        *game = context::load_game_for(&cfg, Some(&save.meta.version))?;
        // Windows bumps the modified time again when the game closes the file;
        // skip a save whose content we already processed.
        let sig = content_signature(&save);
        if *last_sig == Some(sig) {
            tracing::debug!("{} unchanged, skipped", pick.display_name());
            return Ok(save.info.clone());
        }
        *last_sig = Some(sig);
        let snap = stellaris_save::snapshot(&save, cfg.raw.player_country)?;
        let export_cfg = ExportConfig::load_or_default(cfg.export_config.as_deref())?;
        let text = stellaris_export::render(&snap, game, &export_cfg, format);
        write_atomic(&outputs.export_file, text.as_bytes())?;
        let mut done = vec![format!(
            "export -> {}",
            crate::commands::show_path(&outputs.export_file)
        )];
        if let Some(tt) = &outputs.techtree_file {
            match crate::commands::techtree_hook(&snap, game, &cfg.raw.dlc, tt) {
                Ok(true) => done.push(format!("tech tree -> {}", crate::commands::show_path(tt))),
                Ok(false) => {}
                Err(e) => eprintln!("  tech tree failed: {e:#}"),
            }
        }
        if copy {
            match context::copy_to_clipboard(&text) {
                Ok(()) => done.push("copied to clipboard".into()),
                Err(e) => eprintln!("  clipboard failed: {e:#}"),
            }
        }
        eprintln!(
            "[{}] {} ({}) processed in {:.0} ms: {}",
            crate::commands::fmt_time(SystemTime::now()),
            pick.display_name(),
            snap.save.date,
            started.elapsed().as_secs_f64() * 1000.0,
            done.join(", ")
        );
        Ok(save.info.clone())
    };

    let newest = |cfg: &ResolvedConfig| find_saves(&cfg.save_dirs).into_iter().next();

    if once {
        let pick = match &cli.save {
            Some(_) => context::pick_save(cli, &cfg)?,
            None => newest(&cfg).context("no saves found")?,
        };
        return process(&pick, &mut game, &mut last_sig).map(|_| ());
    }

    let (tx, rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = notify::recommended_watcher(move |ev| {
        let _ = tx.send(ev);
    })
    .context("starting the file watcher")?;
    let mut watched = 0;
    for d in &cfg.save_dirs {
        if d.is_dir() {
            match watcher.watch(d, RecursiveMode::Recursive) {
                Ok(()) => watched += 1,
                Err(e) => eprintln!("cannot watch {}: {e}", d.display()),
            }
        }
    }
    eprintln!(
        "watching {watched} save folder(s); writing {}{}. Press Ctrl+C to stop.",
        crate::commands::show_path(&outputs.export_file),
        if copy {
            " and copying to the clipboard"
        } else {
            ""
        }
    );

    // Process the current newest save right away.
    if let Some(pick) = newest(&cfg) {
        last = Some(match process(&pick, &mut game, &mut last_sig) {
            Ok(read) => (read.path, read.modified, read.size),
            Err(e) => {
                eprintln!("error: {e:#}");
                (pick.path.clone(), pick.modified, pick.size)
            }
        });
    }

    let poll = Duration::from_millis(cfg.raw.watch.poll_interval_ms.max(250));
    // Wake on a filesystem event or after the poll interval (fallback);
    // stop if the watcher goes away.
    while let Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(poll) {
        // Drain bursts of events.
        while rx.try_recv().is_ok() {}
        let Some(pick) = newest(&cfg) else { continue };
        let key = (pick.path.clone(), pick.modified, pick.size);
        if last.as_ref() == Some(&key) {
            continue;
        }
        // Let the game finish writing before reading.
        std::thread::sleep(Duration::from_millis(400));
        let Some(pick) = newest(&cfg) else { continue };
        if last.as_ref() == Some(&(pick.path.clone(), pick.modified, pick.size)) {
            continue;
        }
        match process(&pick, &mut game, &mut last_sig) {
            Ok(read) => last = Some((read.path, read.modified, read.size)),
            Err(e) => {
                eprintln!("error processing {}: {e:#}", pick.display_name());
                last = Some((pick.path.clone(), pick.modified, pick.size));
            }
        }
    }
    drop(watcher);
    Ok(())
}

/// Same path + same meta + same gamestate size = same save.
fn content_signature(save: &stellaris_save::LoadedSave) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    save.info.path.hash(&mut h);
    save.meta_text.hash(&mut h);
    save.gamestate.len_bytes().hash(&mut h);
    h.finish()
}

/// Writes via a temp file + rename so readers never see a half-written file.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(())
}
