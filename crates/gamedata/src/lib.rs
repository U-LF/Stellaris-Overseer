//! Game definitions read from the installed game: localisation, technologies
//! and the few lookup tables the export needs.

pub mod cache;
pub mod cond;
pub mod defs;
pub mod icons;
pub mod loc;
pub mod script;
pub mod tech;
pub mod unlocks;

use std::path::{Path, PathBuf};

pub use defs::Defs;
pub use loc::Localisation;
use stellaris_core::Result;
pub use tech::{Tech, TechDb};

/// Everything read from the game install.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GameData {
    pub game_path: PathBuf,
    pub installed_version: Option<String>,
    pub loc: Localisation,
    pub defs: Defs,
    pub techs: TechDb,
    /// Scripted triggers (name → condition), for evaluating tech potentials.
    pub triggers: std::collections::BTreeMap<String, cond::Cond>,
    /// Every tech's icon, packed into one JPEG sheet.
    pub tech_icons: icons::IconSheet,
    /// Problems met while reading game files (shown with -v and in notes).
    pub warnings: Vec<String>,
    /// How this was obtained this run (not stored in the cache).
    #[serde(skip)]
    pub source: LoadSource,
}

/// Whether game data came from the cache or was rebuilt from game files.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum LoadSource {
    #[default]
    GameFiles,
    Cache(PathBuf),
    /// Rebuilt from game files and written to this cache file.
    Rebuilt {
        cache: PathBuf,
        reason: String,
    },
}

impl GameData {
    pub fn load(game: &Path) -> Result<Self> {
        let mut warnings = Vec::new();
        let loc = Localisation::load_english(game)?;
        let vars = script::ScriptVars::load_global(game, &mut warnings);
        let defs = Defs::load(game, &vars, &mut warnings);
        let techs = TechDb::load(game, &loc, &vars, &mut warnings);
        let triggers = cond::load_scripted_triggers(game, &mut warnings);
        let tech_icons = icons::build_sheet(game, &techs.techs, &mut warnings);
        Ok(GameData {
            game_path: game.to_path_buf(),
            installed_version: stellaris_core::paths::installed_game_version(game),
            loc,
            defs,
            techs,
            triggers,
            tech_icons,
            warnings,
            source: LoadSource::GameFiles,
        })
    }
}
