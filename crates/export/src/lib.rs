//! Status export: Markdown (for pasting into an LLM chat) and JSON.

pub mod config;
pub mod markdown;
pub mod report;

pub use config::ExportConfig;
pub use report::{build, Report};

use stellaris_gamedata::GameData;
use stellaris_save::Snapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Json,
}

impl std::str::FromStr for Format {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Ok(Format::Markdown),
            "json" => Ok(Format::Json),
            other => Err(format!("unknown format `{other}` (use md or json)")),
        }
    }
}

/// Renders the export in the requested format.
pub fn render(snap: &Snapshot, game: &GameData, cfg: &ExportConfig, format: Format) -> String {
    let report = build(snap, game, cfg);
    match format {
        Format::Markdown => markdown::render(&report, cfg),
        Format::Json => serde_json::to_string_pretty(&report).expect("report serialises") + "\n",
    }
}
