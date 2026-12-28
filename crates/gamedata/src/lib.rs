//! Game definitions read from the installed game: localisation, technologies
//! and the few lookup tables the export needs.

pub mod art;
pub mod cache;
pub mod cond;
pub mod defs;
pub mod icons;
pub mod loc;
pub mod modifiers;
pub mod mods;
pub mod politics;
pub mod science;
pub mod script;
pub mod tech;
pub mod unlocks;
pub mod world;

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
    /// Sprite name → texture file, for finding icons (`interface/**/*.gfx`).
    pub sprites: std::collections::BTreeMap<String, String>,
    /// Flag colour name → RGB (`flags/colors.txt`).
    pub flag_colors: std::collections::BTreeMap<String, [u8; 3]>,
    /// Flag colour name → the RGB the galaxy map uses for it (`flags/colors.txt`, `map`).
    #[serde(default)]
    pub map_colors: std::collections::BTreeMap<String, [u8; 3]>,
    /// Game rules that react to dangerous techs (policies, ethics, ...).
    pub danger_rules: Vec<tech::DangerRule>,
    /// Planet classes, habitability traits, deposits, terraforming, defines.
    #[serde(default)]
    pub world: world::WorldDefs,
    /// Empire-level modifier sources (techs, traditions, civics, ...).
    #[serde(default)]
    pub modifiers: modifiers::ModifierDefs,
    /// Faction demands, council agendas and the other ways to steer ethics.
    #[serde(default)]
    pub politics: politics::PoliticsDefs,
    /// Dig sites, anomalies, rifts, relics, special projects and leader traits.
    #[serde(default)]
    pub science: science::ScienceDefs,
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
        let sprites = art::load_sprites(game, &mut warnings);
        let flag_colors = art::load_flag_colors(game, &mut warnings);
        let map_colors = art::load_map_colors(game, &mut Vec::new());
        let danger_rules = tech::load_danger_rules(game, &vars, &loc, &mut warnings);
        let world = world::WorldDefs::load(game, &vars, &mut warnings);
        let modifiers = modifiers::ModifierDefs::load(game, &vars, &mut warnings);
        let politics = politics::PoliticsDefs::load(game, &vars, &mut warnings);
        let science = science::ScienceDefs::load(game, &vars, &mut warnings);
        Ok(GameData {
            game_path: game.to_path_buf(),
            installed_version: stellaris_core::paths::installed_game_version(game),
            loc,
            defs,
            techs,
            triggers,
            tech_icons,
            sprites,
            flag_colors,
            map_colors,
            danger_rules,
            world,
            modifiers,
            politics,
            science,
            warnings,
            source: LoadSource::GameFiles,
        })
    }
}
