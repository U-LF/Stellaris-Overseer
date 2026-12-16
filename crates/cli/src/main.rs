//! `stellaris-overseer`: read-only Stellaris save exporter and tech tree viewer.

mod commands;
mod context;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "stellaris-overseer",
    version,
    about = "Read-only Stellaris companion: a live dashboard, status brief and tech tree from your saves",
    after_help = "Run it without a command (or double-click it) to open the dashboard."
)]
pub struct Cli {
    /// Path to stellaris-overseer.toml (default: ./stellaris-overseer.toml, next to the program, or your user config folder)
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,

    /// Use this .sav instead of the newest one found
    #[arg(long, global = true)]
    pub save: Option<PathBuf>,

    /// More logging (-v info, -vv debug)
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// What to do; without one it opens the dashboard, as `ui` does
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Show the newest save: date, game version, empire name, player country
    Info,
    /// List all saves found, newest first
    Saves {
        /// Show at most this many
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Measure load/parse time (defaults to the largest save found)
    Bench {
        #[arg(long, default_value_t = 3)]
        runs: usize,
    },
    /// Export the empire status as Markdown (default) or JSON
    Export {
        /// all, or a comma-separated list of: economy, megastructures, research, planets,
        /// colonization, fleets, starbases, empires
        #[arg(default_value = "all")]
        section: String,
        /// md or json
        #[arg(long, default_value = "md")]
        format: String,
        /// Copy the output to the clipboard
        #[arg(long)]
        copy: bool,
        /// Write the output to this file instead of the terminal
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Watch the save folders and regenerate the export when a new save appears
    Watch {
        /// Copy each new export to the clipboard (overrides config)
        #[arg(long)]
        copy: bool,
        /// md or json (overrides config)
        #[arg(long)]
        format: Option<String>,
        /// Process the newest save once and exit (for testing)
        #[arg(long)]
        once: bool,
    },
    /// Look up a technology: cost, tier, prerequisites, what it leads to and unlocks,
    /// and whether your empire can get it
    Tech {
        /// Tech name or key, e.g. "cold fusion" or tech_cold_fusion_power
        #[arg(required = true, num_args = 1..)]
        query: Vec<String>,
        /// Do not read a save (static game-file data only)
        #[arg(long)]
        no_save: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Build the tech tree: an offline HTML page (default) or a text view
    Techtree {
        /// Open the page in your browser afterwards
        #[arg(long)]
        open: bool,
        /// Print a text version instead of writing the HTML page
        #[arg(long)]
        text: bool,
        /// With --text: list researched techs as a count only
        #[arg(long)]
        hide_researched: bool,
        /// Write to this file (default: <output_dir>/techtree.html)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Do not read a save (static game-file data only)
        #[arg(long)]
        no_save: bool,
    },
    /// Open the local web UI (overview, economy, planets, fleets, starbases,
    /// research, tech tree) that refreshes when a new save appears
    Ui {
        /// Port on 127.0.0.1 (default from config: [ui] port)
        #[arg(long)]
        port: Option<u16>,
        /// Do not open the browser
        #[arg(long)]
        no_open: bool,
    },
    /// Check GitHub for a newer version and install it (Windows and macOS release downloads)
    Update {
        /// Only show what's new; don't install it
        #[arg(long)]
        check: bool,
    },
    /// Show or create the config file
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },
}

#[derive(Subcommand, Debug)]
pub enum ConfigAction {
    /// Print the resolved configuration (default)
    Show,
    /// Write stellaris-overseer.toml with detected paths to the current folder
    Init {
        #[arg(long)]
        force: bool,
    },
}

fn main() -> ExitCode {
    // Started without arguments, as a double-click from Explorer does: open the
    // dashboard, and keep the window open on an error so it can be read.
    let double_clicked = std::env::args_os().len() <= 1;
    let cli = Cli::parse();
    let level = match cli.verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| level.into()),
        )
        .with_writer(std::io::stderr)
        .without_time()
        .init();

    match commands::run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            if double_clicked {
                eprintln!("\nPress Enter to close this window.");
                let _ = std::io::stdin().read_line(&mut String::new());
            }
            ExitCode::FAILURE
        }
    }
}
