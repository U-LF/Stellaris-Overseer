//! Tool configuration (`stellaris-overseer.toml`).
//!
//! Every path is optional: anything left out is auto-detected (Steam install
//! via the registry + libraryfolders.vdf, saves in Documents and Steam Cloud).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{OverseerError, Result};

pub const CONFIG_FILE_NAME: &str = "stellaris-overseer.toml";
/// The tool's earlier name ("Stellaris Advisor"): its config file and folder are still read.
pub const LEGACY_CONFIG_FILE_NAME: &str = "stellaris-advisor.toml";
const APP_DIR: &str = "stellaris-overseer";
const LEGACY_APP_DIR: &str = "stellaris-advisor";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Stellaris install folder (contains `common/` and `localisation/`).
    pub game_path: Option<PathBuf>,
    /// Save folders to search, in addition to the auto-detected ones.
    pub save_dirs: Vec<PathBuf>,
    /// Also search the standard Documents and Steam Cloud save folders.
    pub auto_detect_save_dirs: Option<bool>,
    /// Force a country ID instead of reading `player` from the save.
    pub player_country: Option<u64>,
    /// Where cached game definitions are stored.
    pub cache_dir: Option<PathBuf>,
    /// Where `watch` and `techtree` write their files.
    pub output_dir: Option<PathBuf>,
    /// Path to export.toml (sections/fields to include).
    pub export_config: Option<PathBuf>,
    pub watch: WatchConfig,
    pub ui: UiConfig,
    pub dlc: DlcConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WatchConfig {
    /// Copy the regenerated export to the clipboard.
    pub copy_to_clipboard: bool,
    /// Also regenerate the tech tree HTML when a new save appears.
    pub regenerate_techtree: bool,
    /// Format of the export file written by watch: "md" or "json".
    pub format: String,
    /// Polling interval used as a fallback to filesystem events, in ms.
    pub poll_interval_ms: u64,
}

impl Default for WatchConfig {
    fn default() -> Self {
        Self {
            copy_to_clipboard: false,
            regenerate_techtree: true,
            format: "md".into(),
            poll_interval_ms: 2000,
        }
    }
}

/// Which DLCs you own, for checking which techs your empire can get.
/// DLCs listed in a save's `required_dlcs` always count as active.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct DlcConfig {
    /// DLCs you do not own, by their in-game name (e.g. "Nomads", "Willpower").
    pub not_owned: Vec<String>,
    /// Treat every DLC not listed in `not_owned` as owned. When false, DLC
    /// checks for DLCs not recorded in the save are "unknown".
    pub assume_others_owned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiConfig {
    /// Port of the local web UI (bound to 127.0.0.1 only).
    pub port: u16,
    /// Open the browser automatically when the UI starts.
    pub open_browser: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            port: 7878,
            open_browser: true,
        }
    }
}

/// A config plus where it came from, with auto-detection applied.
#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub source: Option<PathBuf>,
    pub raw: Config,
    pub game_path: Option<PathBuf>,
    pub save_dirs: Vec<PathBuf>,
    pub cache_dir: PathBuf,
    pub output_dir: PathBuf,
    pub export_config: Option<PathBuf>,
}

impl Config {
    pub fn from_toml_str(s: &str) -> Result<Self> {
        toml::from_str(s).map_err(|e| OverseerError::Config(format!("invalid TOML: {e}")))
    }

    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| OverseerError::Config(format!("cannot read {}: {e}", path.display())))?;
        Self::from_toml_str(&text).map_err(|e| match e {
            OverseerError::Config(m) => OverseerError::Config(format!("{}: {m}", path.display())),
            other => other,
        })
    }

    /// Search order: explicit path, ./stellaris-overseer.toml, next to the exe,
    /// %APPDATA%/stellaris-overseer/stellaris-overseer.toml. In each place a
    /// config under the tool's earlier name (stellaris-advisor.toml, in
    /// %APPDATA%/stellaris-advisor/) is used when there is no new one.
    pub fn find_config_file(explicit: Option<&Path>) -> Option<PathBuf> {
        if let Some(p) = explicit {
            return Some(p.to_path_buf());
        }
        let mut candidates = vec![
            PathBuf::from(CONFIG_FILE_NAME),
            PathBuf::from(LEGACY_CONFIG_FILE_NAME),
        ];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(CONFIG_FILE_NAME));
                candidates.push(dir.join(LEGACY_CONFIG_FILE_NAME));
            }
        }
        if let Some(cfg) = dirs::config_dir() {
            candidates.push(cfg.join(APP_DIR).join(CONFIG_FILE_NAME));
            candidates.push(cfg.join(LEGACY_APP_DIR).join(LEGACY_CONFIG_FILE_NAME));
        }
        candidates.into_iter().find(|p| p.is_file())
    }

    pub fn resolve(explicit: Option<&Path>) -> Result<ResolvedConfig> {
        let source = Self::find_config_file(explicit);
        if let (Some(p), Some(_)) = (&source, explicit) {
            if !p.is_file() {
                return Err(OverseerError::Config(format!(
                    "config file {} does not exist",
                    p.display()
                )));
            }
        }
        let raw = match &source {
            Some(p) => Self::load(p)?,
            None => Config::default(),
        };
        let base_dir = source
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Ok(raw.resolve_with(source, &base_dir))
    }

    /// Apply auto-detection. Relative paths are taken relative to `base_dir`
    /// (the folder holding the config file).
    pub fn resolve_with(self, source: Option<PathBuf>, base_dir: &Path) -> ResolvedConfig {
        let abs = |p: &PathBuf| {
            if p.is_absolute() {
                p.clone()
            } else {
                base_dir.join(p)
            }
        };

        let game_path = self
            .game_path
            .as_ref()
            .map(abs)
            .or_else(crate::paths::detect_game_path);

        let mut save_dirs: Vec<PathBuf> = self.save_dirs.iter().map(abs).collect();
        if self.auto_detect_save_dirs.unwrap_or(true) {
            for d in crate::paths::detect_save_dirs() {
                if !save_dirs.iter().any(|x| same_path(x, &d)) {
                    save_dirs.push(d);
                }
            }
        }

        let cache_dir = self.cache_dir.as_ref().map(abs).unwrap_or_else(|| {
            dirs::cache_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join(APP_DIR)
                .join("cache")
        });
        let output_dir = self
            .output_dir
            .as_ref()
            .map(abs)
            .unwrap_or_else(|| base_dir.join("output"));
        let export_config = self.export_config.as_ref().map(abs).or_else(|| {
            let p = base_dir.join("export.toml");
            p.is_file().then_some(p)
        });

        ResolvedConfig {
            source,
            raw: self,
            game_path,
            save_dirs,
            cache_dir,
            output_dir,
            export_config,
        }
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    norm(a).trim_end_matches('/') == norm(b).trim_end_matches('/')
}

impl ResolvedConfig {
    pub fn require_game_path(&self) -> Result<&Path> {
        let p = self.game_path.as_deref().ok_or_else(|| {
            OverseerError::Config(
                "Stellaris install not found. Set game_path in stellaris-overseer.toml".into(),
            )
        })?;
        if !p.join("common").join("technology").is_dir() {
            return Err(OverseerError::Config(format!(
                "game_path {} does not look like a Stellaris install (no common/technology)",
                p.display()
            )));
        }
        Ok(p)
    }

    /// Default config text with the detected paths filled in.
    pub fn default_toml(game: Option<&Path>, saves: &[PathBuf]) -> String {
        let q = |p: &Path| format!("'{}'", p.display());
        let mut s = String::new();
        s.push_str("# Stellaris Overseer configuration. Every setting is optional.\n");
        s.push_str("# Paths left out are auto-detected.\n\n");
        match game {
            Some(g) => s.push_str(&format!("game_path = {}\n", q(g))),
            None => s.push_str(
                "# game_path = 'C:/Program Files (x86)/Steam/steamapps/common/Stellaris'\n",
            ),
        }
        s.push_str("\n# Extra save folders. The Documents and Steam Cloud folders are always\n");
        s.push_str("# checked too unless auto_detect_save_dirs = false.\n");
        s.push_str("save_dirs = [\n");
        for d in saves {
            s.push_str(&format!("  {},\n", q(d)));
        }
        s.push_str("]\nauto_detect_save_dirs = true\n\n");
        s.push_str("# player_country = 0      # override auto-detection from the save\n");
        s.push_str(
            "# cache_dir = 'cache'\n# output_dir = 'output'\n# export_config = 'export.toml'\n\n",
        );
        s.push_str("[watch]\ncopy_to_clipboard = false\nregenerate_techtree = true\nformat = 'md'\npoll_interval_ms = 2000\n\n");
        s.push_str("[ui]\nport = 7878\nopen_browser = true\n");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An absolute path on the platform running the tests.
    #[cfg(windows)]
    const GAME: &str = "D:/Games/Stellaris";
    #[cfg(not(windows))]
    const GAME: &str = "/Games/Stellaris";

    #[test]
    fn parses_full_config() {
        let c = Config::from_toml_str(&format!(
            r#"
            game_path = '{GAME}'
            save_dirs = ['saves']
            auto_detect_save_dirs = false
            player_country = 3
            [watch]
            copy_to_clipboard = true
            [ui]
            port = 9000
            "#
        ))
        .unwrap();
        assert_eq!(c.player_country, Some(3));
        assert!(c.watch.copy_to_clipboard);
        assert!(c.watch.regenerate_techtree, "unset fields keep defaults");
        assert_eq!(c.ui.port, 9000);
        let r = c.resolve_with(None, Path::new("C:/base"));
        assert_eq!(r.save_dirs, vec![PathBuf::from("C:/base").join("saves")]);
        assert_eq!(r.game_path, Some(PathBuf::from(GAME)));
    }

    #[test]
    fn rejects_unknown_keys() {
        let e = Config::from_toml_str("gmae_path = 'x'").unwrap_err();
        assert!(e.to_string().contains("gmae_path"), "{e}");
    }

    #[test]
    fn default_toml_roundtrips() {
        let t = ResolvedConfig::default_toml(Some(Path::new("D:/S")), &[PathBuf::from("E:/saves")]);
        let c = Config::from_toml_str(&t).unwrap();
        assert_eq!(c.game_path, Some(PathBuf::from("D:/S")));
        assert_eq!(c.save_dirs, vec![PathBuf::from("E:/saves")]);
    }
}
