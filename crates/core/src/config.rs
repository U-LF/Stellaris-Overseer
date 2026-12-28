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
    pub updates: UpdatesConfig,
    pub history: HistoryConfig,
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

/// New versions. The dashboard asks GitHub whether a newer release is out (one
/// small request every 6 hours; nothing about your saves is sent).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct UpdatesConfig {
    /// Set to false to never ask GitHub (the dashboard's update setting can't turn it back on).
    pub check: bool,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self { check: true }
    }
}

/// A campaign's history: figures from every save, kept after the game has
/// overwritten the save.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct HistoryConfig {
    /// Record the saves of the campaign the dashboard shows. What is already
    /// recorded stays when this is turned off.
    pub record: bool,
    /// Where the history files are kept.
    pub dir: Option<PathBuf>,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            record: true,
            dir: None,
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
    /// Not in the cache folder: caches get cleared, and history can't be made again.
    pub history_dir: PathBuf,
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
            OverseerError::Config(m) => {
                // the usual slip: a Windows path in double quotes, where \ starts an escape code
                let hint = if m.contains("escape") {
                    "\nIn TOML a backslash inside double quotes starts an escape code: write the path \
                     in single quotes ('D:\\Games\\Stellaris') or with forward slashes (\"D:/Games/Stellaris\")."
                } else {
                    ""
                };
                OverseerError::Config(format!("{}: {m}{hint}", path.display()))
            }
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
        let history_dir = self.history.dir.as_ref().map(abs).unwrap_or_else(|| {
            dirs::data_local_dir()
                .map(|d| d.join(APP_DIR))
                .unwrap_or_else(|| base_dir.to_path_buf())
                .join("history")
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
            history_dir,
            output_dir,
            export_config,
        }
    }
}

/// A Stellaris install folder: the game's own definitions live in common/.
fn is_install(p: &Path) -> bool {
    p.join("common").join("technology").is_dir()
}

/// The config file sets no game_path but has one behind a `#`.
fn game_path_commented_out(text: &str) -> bool {
    let set = text
        .lines()
        .any(|l| l.trim_start().starts_with("game_path"));
    !set && text.lines().any(|l| {
        l.trim_start()
            .strip_prefix('#')
            .is_some_and(|r| r.trim_start().starts_with("game_path"))
    })
}

/// Where a config file is looked for: the current folder, next to the exe and the
/// app's folder in %APPDATA%.
fn config_dirs() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from(".")];
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        v.push(dir);
    }
    if let Some(cfg) = dirs::config_dir() {
        v.push(cfg.join(APP_DIR));
    }
    v
}

/// stellaris-overseer.toml.txt files: Notepad adds .txt and Explorer hides it.
fn toml_txt_near(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in dirs {
        let p = d.join(format!("{CONFIG_FILE_NAME}.txt"));
        if p.is_file() && !out.iter().any(|x| same_path(x, &p)) {
            out.push(p);
        }
    }
    out
}

/// A game_path that isn't the install folder is usually one level off, or the
/// game's own data folder (saves, mods) in Documents.
fn bad_game_path_hint(p: &Path) -> Option<String> {
    if !p.is_dir() {
        return Some("That folder doesn't exist. Check the spelling of the path.".into());
    }
    if let Some(g) = install_inside(p) {
        return Some(format!(
            "The game is in a folder inside it: {}",
            slashed(&g)
        ));
    }
    if let Some(up) = install_above(p) {
        return Some(format!(
            "That's a folder inside the install. Use the install folder itself: {}",
            slashed(&up)
        ));
    }
    if p.join("save games").is_dir() || p.join("settings.txt").is_file() {
        return Some(
            "That's the game's own data folder (saves, mods, settings), not the folder it is installed in."
                .into(),
        );
    }
    None
}

/// The install folder inside p (p is the Steam or steamapps folder).
fn install_inside(p: &Path) -> Option<PathBuf> {
    [
        p.join("steamapps").join("common").join("Stellaris"),
        p.join("common").join("Stellaris"),
        p.join("Stellaris"),
    ]
    .into_iter()
    .find(|g| is_install(g))
}

/// The install folder p is inside (p is its common or localisation folder).
fn install_above(p: &Path) -> Option<PathBuf> {
    p.ancestors()
        .skip(1)
        .take(2)
        .find(|a| is_install(a))
        .map(Path::to_path_buf)
}

/// A path the way the config file takes it.
fn slashed(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

/// The closing advice, with the right folder as the example when it was found.
fn set_game_path_line(source: Option<&Path>, found: Option<&Path>) -> String {
    let file = match source {
        Some(p) => p.display().to_string(),
        None => format!(
            "a new {CONFIG_FILE_NAME} next to stellaris-overseer{}",
            std::env::consts::EXE_SUFFIX
        ),
    };
    let (lead, example) = match found {
        Some(g) => ("", slashed(g)),
        None => (", for example", crate::paths::example_game_path()),
    };
    // the game's own program is stellaris.exe only on Windows
    let holds = if cfg!(windows) {
        "stellaris.exe and the common and localisation folders"
    } else {
        "the game's common and localisation folders"
    };
    format!("To fix it, set game_path in {file} to the folder that holds {holds}{lead}:\n  game_path = '{example}'")
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    norm(a).trim_end_matches('/') == norm(b).trim_end_matches('/')
}

impl ResolvedConfig {
    /// The game's `mod` folders: each sits next to a `save games` folder.
    pub fn mod_dirs(&self) -> Vec<PathBuf> {
        self.save_dirs
            .iter()
            .filter_map(|d| Some(d.parent()?.join("mod")))
            .filter(|d| d.is_dir())
            .collect()
    }

    pub fn require_game_path(&self) -> Result<&Path> {
        match self.game_path.as_deref() {
            Some(p) if is_install(p) => Ok(p),
            Some(p) => Err(OverseerError::Config(self.bad_game_path_help(p))),
            None => Err(OverseerError::Config(self.no_game_path_help())),
        }
    }

    /// What to tell someone whose Stellaris install wasn't found: where it looked,
    /// the usual slips it can spot, and the line to add.
    fn no_game_path_help(&self) -> String {
        let mut s = String::from("Stellaris install not found.\n");
        let installs = crate::paths::detect_steam_installs();
        if installs.is_empty() {
            match crate::paths::steam_places() {
                Some(places) => s.push_str(&format!(
                    "Steam wasn't found either (looked in {places}).\n"
                )),
                None => s.push_str("Steam isn't found automatically on this system.\n"),
            }
        } else {
            s.push_str("Looked for steamapps/common/Stellaris in these Steam libraries:\n");
            for lib in installs
                .iter()
                .flat_map(|steam| crate::paths::steam_libraries(steam))
            {
                s.push_str(&format!("  {}\n", lib.display()));
            }
        }
        let mut hints = Vec::new();
        if let Some(src) = &self.source {
            if game_path_commented_out(&std::fs::read_to_string(src).unwrap_or_default()) {
                hints.push(format!(
                    "game_path is commented out in {}: delete the # at the start of that line and put your install folder in it.",
                    src.display()
                ));
            }
        }
        let hidden = if cfg!(windows) {
            "Windows hid its .txt ending"
        } else if cfg!(target_os = "macos") {
            "Finder hid its .txt ending"
        } else {
            "it ends in .txt"
        };
        for txt in toml_txt_near(&config_dirs()) {
            hints.push(format!(
                "Found {}: {hidden}, so it isn't read. Rename it to {CONFIG_FILE_NAME}.",
                txt.display()
            ));
        }
        let stores = if cfg!(windows) {
            "GOG, Microsoft Store/Xbox app, a standalone copy"
        } else {
            "GOG, a standalone copy"
        };
        hints.push(format!(
            "Not playing through Steam ({stores})? Set game_path to wherever that copy is installed."
        ));
        for h in hints {
            s.push_str(&format!("- {h}\n"));
        }
        s.push_str(&set_game_path_line(self.source.as_deref(), None));
        s
    }

    fn bad_game_path_help(&self, p: &Path) -> String {
        let mut s = format!(
            "game_path {} is not a Stellaris install folder: it has no common/technology folder.\n",
            p.display()
        );
        if let Some(h) = bad_game_path_hint(p) {
            s.push_str(&format!("- {h}\n"));
        }
        let found = install_inside(p).or_else(|| install_above(p));
        s.push_str(&set_game_path_line(
            self.source.as_deref(),
            found.as_deref(),
        ));
        s
    }

    /// Default config text with the detected paths filled in.
    pub fn default_toml(game: Option<&Path>, saves: &[PathBuf]) -> String {
        let q = |p: &Path| format!("'{}'", p.display());
        let mut s = String::new();
        s.push_str("# Stellaris Overseer configuration. Every setting is optional.\n");
        s.push_str("# Paths left out are auto-detected.\n\n");
        match game {
            Some(g) => s.push_str(&format!("game_path = {}\n", q(g))),
            None => s.push_str(&format!(
                "# game_path = '{}'\n",
                crate::paths::example_game_path()
            )),
        }
        s.push_str(
            "\n# Extra save folders. The game's own and Steam Cloud save folders are always\n",
        );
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
        s.push_str("[ui]\nport = 7878\nopen_browser = true\n\n");
        s.push_str("# Check GitHub for new versions: one small request every 6 hours, and nothing\n# about your saves is sent. Set to false to never check.\n");
        s.push_str("[updates]\ncheck = true\n\n");
        s.push_str("# Keep figures from every save of the campaign you play, for history and charts.\n# The game overwrites old autosaves; what is recorded stays.\n");
        s.push_str("[history]\nrecord = true\n# dir = 'history'\n");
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

    /// A fresh folder under the system temp dir, removed when dropped.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let p =
                std::env::temp_dir().join(format!("overseer-cfg-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Scratch(p)
        }
        fn install(&self, rel: &str) -> PathBuf {
            let g = rel.split('/').fold(self.0.clone(), |p, c| p.join(c));
            std::fs::create_dir_all(g.join("common").join("technology")).unwrap();
            g
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn spots_a_commented_out_game_path() {
        assert!(game_path_commented_out(
            "# game_path = 'C:/x'\nsave_dirs = []\n"
        ));
        assert!(game_path_commented_out("  #game_path='C:/x'"));
        assert!(!game_path_commented_out(
            "# game_path = 'C:/x'\ngame_path = 'D:/y'"
        ));
        assert!(!game_path_commented_out("save_dirs = []"));
    }

    #[test]
    fn points_one_level_off_paths_at_the_install() {
        let t = Scratch::new("hint");
        let game = t.install("Steam/steamapps/common/Stellaris");
        let steam = t.0.join("Steam");
        let h = bad_game_path_hint(&steam).unwrap();
        assert!(h.contains(&slashed(&game)), "{h}");
        let h = bad_game_path_hint(&steam.join("steamapps")).unwrap();
        assert!(h.contains("inside it"), "{h}");
        let inner = game.join("localisation");
        std::fs::create_dir_all(&inner).unwrap();
        let h = bad_game_path_hint(&inner).unwrap();
        assert!(
            h.contains("folder inside the install") && h.contains(&slashed(&game)),
            "{h}"
        );
        let data = t.0.join("Documents/Paradox Interactive/Stellaris");
        std::fs::create_dir_all(data.join("save games")).unwrap();
        assert!(bad_game_path_hint(&data).unwrap().contains("data folder"));
        assert!(bad_game_path_hint(&t.0.join("nope"))
            .unwrap()
            .contains("doesn't exist"));
        assert_eq!(bad_game_path_hint(&t.0), None);
    }

    #[test]
    fn finds_a_config_saved_as_txt() {
        let t = Scratch::new("txt");
        assert!(toml_txt_near(std::slice::from_ref(&t.0)).is_empty());
        std::fs::write(t.0.join("stellaris-overseer.toml.txt"), "game_path = 'x'").unwrap();
        assert_eq!(toml_txt_near(&[t.0.clone(), t.0.clone()]).len(), 1);
    }

    #[test]
    fn explains_a_wrong_game_path() {
        let t = Scratch::new("bad");
        t.install("Steam/steamapps/common/Stellaris");
        let cfg = Config {
            game_path: Some(t.0.join("Steam")),
            auto_detect_save_dirs: Some(false),
            ..Config::default()
        }
        .resolve_with(Some(t.0.join(CONFIG_FILE_NAME)), &t.0);
        let e = cfg.require_game_path().unwrap_err().to_string();
        assert!(e.contains("not a Stellaris install folder"), "{e}");
        assert!(e.contains("inside it"), "{e}");
        assert!(e.contains("set game_path in"), "{e}");
        assert!(
            e.contains("game_path = '") && e.contains("steamapps/common/Stellaris'"),
            "{e}"
        );
    }

    #[test]
    fn advice_fits_the_system() {
        let line = set_game_path_line(None, None);
        // the example is where Steam puts the game on this system, and the program has its own name
        assert!(line.contains(&crate::paths::example_game_path()), "{line}");
        assert!(
            line.contains(&format!(
                "stellaris-overseer{}",
                std::env::consts::EXE_SUFFIX
            )),
            "{line}"
        );
        assert_eq!(line.contains("stellaris.exe"), cfg!(windows), "{line}");
        assert!(crate::paths::example_game_path().ends_with("steamapps/common/Stellaris"));
        let toml = ResolvedConfig::default_toml(None, &[]);
        assert!(toml.contains(&format!(
            "# game_path = '{}'",
            crate::paths::example_game_path()
        )));
    }

    #[test]
    fn hints_at_backslashes_in_double_quotes() {
        let t = Scratch::new("toml");
        let f = t.0.join(CONFIG_FILE_NAME);
        std::fs::write(&f, "game_path = \"D:\\Games\\Stellaris\"\n").unwrap();
        let e = Config::load(&f).unwrap_err().to_string();
        assert!(e.contains("single quotes"), "{e}");
    }

    #[test]
    fn default_toml_roundtrips() {
        let t = ResolvedConfig::default_toml(Some(Path::new("D:/S")), &[PathBuf::from("E:/saves")]);
        let c = Config::from_toml_str(&t).unwrap();
        assert_eq!(c.game_path, Some(PathBuf::from("D:/S")));
        assert_eq!(c.save_dirs, vec![PathBuf::from("E:/saves")]);
    }
}
