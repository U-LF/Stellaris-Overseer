use std::time::Instant;

use anyhow::{bail, Context as _, Result};
use stellaris_core::paths;
use stellaris_core::ResolvedConfig;
use stellaris_gamedata::Localisation;
use stellaris_save::extract::{country_block, detect_player, empire_header};

use crate::{context, Cli, Command, ConfigAction};

mod export;
mod tech;
mod techtree;
mod update;
mod watch;

pub fn run(cli: &Cli) -> Result<()> {
    let dashboard = Command::Ui {
        port: None,
        no_open: false,
    };
    match cli.command.as_ref().unwrap_or(&dashboard) {
        Command::Export {
            section,
            format,
            copy,
            out,
        } => export::run(cli, section, format, *copy, out.as_deref()),
        Command::Watch { copy, format, once } => watch::run(cli, *copy, format.as_deref(), *once),
        Command::Info => info(cli),
        Command::Saves { limit } => saves(cli, *limit),
        Command::Bench { runs } => bench(cli, *runs),
        Command::Tech {
            query,
            no_save,
            json,
        } => tech::run(cli, &query.join(" "), *no_save, *json),
        Command::Techtree {
            open,
            text,
            hide_researched,
            out,
            no_save,
        } => techtree::run(
            cli,
            *open,
            *text,
            *hide_researched,
            out.as_deref(),
            *no_save,
        ),
        Command::Ui { port, no_open } => ui(cli, *port, *no_open),
        Command::Update { check } => update::run(*check),
        Command::Config { action } => {
            config_cmd(cli, action.as_ref().unwrap_or(&ConfigAction::Show))
        }
    }
}

pub(crate) fn fmt_time(t: std::time::SystemTime) -> String {
    let local: chrono::DateTime<chrono::Local> = t.into();
    local.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn info(cli: &Cli) -> Result<()> {
    let cfg = context::config(cli)?;
    let pick = context::pick_save(cli, &cfg)?;
    let t0 = Instant::now();
    let save = context::load(&pick.path)?;
    let load_time = t0.elapsed();
    let player = detect_player(&save.gamestate, cfg.raw.player_country)?;
    let country = country_block(&save.gamestate, player.country)?;
    let header = empire_header(player.country, &country);

    let game = cfg.require_game_path()?;
    let t1 = Instant::now();
    let mut loc = Localisation::load_english(game)?;
    stellaris_gamedata::mods::add_text(&mut loc, &cfg.mod_dirs(), &save.meta.mods);
    let loc_time = t1.elapsed();

    let empire_name = header
        .name
        .as_ref()
        .map(|n| loc.name(n))
        .unwrap_or_else(|| stellaris_core::NOT_FOUND.into());
    let installed = paths::installed_game_version(game);
    println!("Save file      : {}", pick.path.display());
    println!(
        "Saved at       : {} ({:.1} MB)",
        fmt_time(pick.modified),
        pick.size as f64 / 1_048_576.0
    );
    println!("Game version   : {} (from save meta)", save.meta.version);
    if let Some(v) = &installed {
        let note =
            if v.trim_start_matches('v') != save.meta.version_number().trim_start_matches('v') {
                "  <- differs from the save's version; tech data is read from the installed game"
            } else {
                ""
            };
        println!("Installed game : {v}{note}");
    }
    println!("In-game date   : {}", save.meta.date);
    println!("Empire         : {empire_name}");
    println!(
        "Player country : {}{}",
        player.country,
        if player.overridden {
            " (from config)"
        } else {
            " (auto-detected from save)"
        }
    );
    println!(
        "Load time      : {:.0} ms (copy {:.0} ms, unzip {:.0} ms, index {:.0} ms, attempts {}); localisation {:.0} ms ({} keys)",
        load_time.as_secs_f64() * 1000.0,
        save.timings.copy.as_secs_f64() * 1000.0,
        save.timings.unzip.as_secs_f64() * 1000.0,
        save.timings.index.as_secs_f64() * 1000.0,
        save.timings.attempts,
        loc_time.as_secs_f64() * 1000.0,
        loc.len()
    );
    Ok(())
}

fn saves(cli: &Cli, limit: usize) -> Result<()> {
    let cfg = context::config(cli)?;
    let all = stellaris_save::find_saves(&cfg.save_dirs);
    if all.is_empty() {
        bail!("no saves found in: {:?}", cfg.save_dirs);
    }
    let mut t = comfy_table::Table::new();
    t.load_style(comfy_table::presets::UTF8_FULL_CONDENSED);
    t.set_header(vec!["#", "Save", "Size (MB)", "Modified"]);
    for (i, s) in all.iter().take(limit).enumerate() {
        t.add_row(vec![
            (i + 1).to_string(),
            s.display_name(),
            format!("{:.1}", s.size as f64 / 1_048_576.0),
            fmt_time(s.modified),
        ]);
    }
    println!("{t}");
    println!("{} save(s) in {} folder(s)", all.len(), cfg.save_dirs.len());
    Ok(())
}

fn bench(cli: &Cli, runs: usize) -> Result<()> {
    let cfg = context::config(cli)?;
    let pick = match &cli.save {
        Some(_) => context::pick_save(cli, &cfg)?,
        None => context::largest_save(&cfg).context("no saves found")?,
    };
    println!(
        "Benchmarking {} ({:.1} MB compressed), {runs} run(s)",
        pick.path.display(),
        pick.size as f64 / 1_048_576.0
    );
    let mut totals = Vec::new();
    for run in 1..=runs.max(1) {
        let t0 = Instant::now();
        let save = context::load(&pick.path)?;
        let load = t0.elapsed();
        let t1 = Instant::now();
        let player = detect_player(&save.gamestate, cfg.raw.player_country)?;
        let country = country_block(&save.gamestate, player.country)?;
        let _ = empire_header(player.country, &country);
        let extract = t1.elapsed();
        let total = t0.elapsed();
        totals.push(total.as_secs_f64());
        println!(
            "run {run}: total {:>6.0} ms | copy {:>4.0} | unzip {:>4.0} | index {:>4.0} | extract {:>4.0} ms | gamestate {:.1} MB",
            total.as_secs_f64() * 1000.0,
            save.timings.copy.as_secs_f64() * 1000.0,
            save.timings.unzip.as_secs_f64() * 1000.0,
            save.timings.index.as_secs_f64() * 1000.0,
            extract.as_secs_f64() * 1000.0,
            save.gamestate.len_bytes() as f64 / 1_048_576.0,
        );
        let _ = load;
    }
    let best = totals.iter().cloned().fold(f64::INFINITY, f64::min);
    println!("best: {:.0} ms", best * 1000.0);
    Ok(())
}

fn config_cmd(cli: &Cli, action: &ConfigAction) -> Result<()> {
    match action {
        ConfigAction::Show => {
            let cfg = context::config(cli)?;
            print_config(&cfg);
            Ok(())
        }
        ConfigAction::Init { force } => {
            let target = std::path::PathBuf::from(stellaris_core::config::CONFIG_FILE_NAME);
            if target.exists() && !force {
                bail!(
                    "{} already exists (use --force to overwrite)",
                    target.display()
                );
            }
            let game = paths::detect_game_path();
            let saves = paths::detect_save_dirs();
            std::fs::write(
                &target,
                ResolvedConfig::default_toml(game.as_deref(), &saves),
            )?;
            println!("wrote {}", target.display());
            Ok(())
        }
    }
}

fn print_config(cfg: &ResolvedConfig) {
    println!(
        "Config file : {}",
        cfg.source
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(none, using auto-detection)".into())
    );
    println!(
        "Game path   : {}",
        cfg.game_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "NOT FOUND".into())
    );
    if let Some(g) = &cfg.game_path {
        if let Some(v) = paths::installed_game_version(g) {
            println!("Game version: {v}");
        }
    }
    println!("Save folders:");
    for d in &cfg.save_dirs {
        println!(
            "  {} {}",
            d.display(),
            if d.is_dir() { "" } else { "(missing)" }
        );
    }
    println!("Cache dir   : {}", cfg.cache_dir.display());
    println!("Output dir  : {}", cfg.output_dir.display());
    println!(
        "export.toml : {}",
        cfg.export_config
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(built-in defaults)".into())
    );
    println!(
        "Player      : {}",
        cfg.raw
            .player_country
            .map(|c| format!("country {c} (override)"))
            .unwrap_or_else(|| "auto-detect from save".into())
    );
}

fn ui(cli: &Cli, port: Option<u16>, no_open: bool) -> Result<()> {
    let cfg = context::config(cli)?;
    // the whole path: which campaign it is goes by its folder
    let pinned = (cli.save.as_ref()).map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()));
    let opts = stellaris_webui::Options {
        port: port.unwrap_or(cfg.raw.ui.port),
        open_browser: !no_open && cfg.raw.ui.open_browser,
        pinned,
    };
    stellaris_webui::serve(cfg, opts)
}

/// Regenerates the tech tree page in watch mode.
pub(crate) fn techtree_hook(
    snap: &stellaris_save::Snapshot,
    game: &stellaris_gamedata::GameData,
    dlc: &stellaris_core::config::DlcConfig,
    out: &std::path::Path,
) -> Result<bool> {
    let tree = stellaris_techtree::analyse(Some(snap), game, dlc);
    watch::write_atomic(out, stellaris_techtree::html::render(&tree).as_bytes())?;
    Ok(true)
}

/// A path for display, with Windows-style separators throughout.
pub(crate) fn show_path(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    if cfg!(windows) {
        s.replace('/', "\\")
    } else {
        s
    }
}
