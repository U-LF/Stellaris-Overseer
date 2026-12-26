//! On-disk cache of parsed game definitions.
//!
//! The cache file is named after the installed game version and a fingerprint
//! of every game file that is read (path, size, modified time). It also
//! records the game version from the save (`meta.version`) it was built for;
//! when a save from a different game version is loaded, the cache is rebuilt.
//! A changed install (patch, verify, mod files under the game folder) changes
//! the fingerprint, which also rebuilds it.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use stellaris_core::{OverseerError, Result};

use crate::{GameData, LoadSource};

/// Bump when the cached data layout or parsing logic changes.
const CACHE_FORMAT: u32 = 34;

/// Folders whose files feed GameData.
const COMMON_DIRS: &[&str] = &[
    "technology",
    "scripted_variables",
    "scripted_triggers",
    "megastructures",
    "starbase_levels",
    "tradition_categories",
    "buildings",
    "districts",
    "component_templates",
    "ship_sizes",
    "section_templates",
    "edicts",
    "decisions",
    "armies",
    "traits",
    "deposits",
    "strategic_resources",
    "country_types",
    "bypass",
    "policies",
    "ethics",
    "governments",
    "traditions",
    "ascension_perks",
    "planet_classes",
    "static_modifiers",
    "terraform",
    "defines",
    "inline_scripts",
    "megastructure_overclock_types",
    "pop_jobs",
    "starbase_modules",
    "starbase_buildings",
    "federation_perks",
    "federation_laws",
    "pop_faction_types",
    "council_agendas",
    "colony_types",
    "archaeological_site_types",
    "anomalies",
    "astral_rifts",
    "astral_actions",
    "relics",
    "special_projects",
];

#[derive(Serialize, Deserialize)]
struct CacheFile {
    format: u32,
    tool_version: String,
    fingerprint: u64,
    /// `meta.version` of the save this was built for (None: built without a save).
    meta_version: Option<String>,
    data: GameData,
}

fn hash_dir(dir: &Path, root: &Path, h: &mut DefaultHasher, files: &mut usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            hash_dir(&p, root, h, files);
        } else {
            p.strip_prefix(root).unwrap_or(&p).hash(h);
            md.len().hash(h);
            md.modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .hash(h);
            *files += 1;
        }
    }
}

/// Fingerprint of every game file GameData reads.
pub fn fingerprint(game: &Path) -> (u64, usize) {
    let mut h = DefaultHasher::new();
    let mut files = 0;
    CACHE_FORMAT.hash(&mut h);
    hash_dir(
        &game.join("localisation").join("english"),
        game,
        &mut h,
        &mut files,
    );
    hash_dir(
        &game.join("localisation").join("replace"),
        game,
        &mut h,
        &mut files,
    );
    for d in COMMON_DIRS {
        hash_dir(&game.join("common").join(d), game, &mut h, &mut files);
    }
    hash_dir(
        &game
            .join("gfx")
            .join("interface")
            .join("icons")
            .join("technologies"),
        game,
        &mut h,
        &mut files,
    );
    // sprite definitions (icon lookup) and flag colours
    hash_dir(&game.join("interface"), game, &mut h, &mut files);
    for f in [
        game.join("flags").join("colors.txt"),
        game.join("launcher-settings.json"),
    ] {
        let Ok(md) = std::fs::metadata(&f) else {
            continue;
        };
        md.len().hash(&mut h);
        md.modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .hash(&mut h);
    }
    (h.finish(), files)
}

fn file_name(version: Option<&str>, fp: u64) -> String {
    let v: String = version
        .unwrap_or("unknown")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("gamedata-{v}-{fp:016x}.bin")
}

fn read(path: &Path) -> Option<CacheFile> {
    let bytes = std::fs::read(path).ok()?;
    bincode::deserialize::<CacheFile>(&bytes).ok()
}

/// Loads game data from the cache in `cache_dir`, rebuilding (and rewriting
/// the cache) when the game files, the tool, or the save's game version
/// changed. Falls back to reading game files if the cache cannot be used.
pub fn load_cached(game: &Path, cache_dir: &Path, meta_version: Option<&str>) -> Result<GameData> {
    let installed = stellaris_core::paths::installed_game_version(game);
    let (fp, _) = fingerprint(game);
    let path = cache_dir.join(file_name(installed.as_deref(), fp));
    let tool = env!("CARGO_PKG_VERSION");

    let reason = match read(&path) {
        Some(c) if c.format == CACHE_FORMAT && c.tool_version == tool && c.fingerprint == fp => {
            if meta_version.is_none() || c.meta_version.as_deref() == meta_version {
                let mut d = c.data;
                d.game_path = game.to_path_buf();
                d.source = LoadSource::Cache(path);
                return Ok(d);
            }
            format!(
                "save game version changed ({} -> {})",
                c.meta_version.as_deref().unwrap_or("none"),
                meta_version.unwrap_or("none")
            )
        }
        Some(_) => "cache from another tool version or format".to_string(),
        None if path.exists() => "cache file unreadable".to_string(),
        None => "no cache for this game version and files".to_string(),
    };

    let mut data = GameData::load(game)?;
    let file = CacheFile {
        format: CACHE_FORMAT,
        tool_version: tool.to_string(),
        fingerprint: fp,
        meta_version: meta_version.map(String::from),
        data,
    };
    match write(cache_dir, &path, &file) {
        Ok(()) => {
            data = file.data;
            data.source = LoadSource::Rebuilt {
                cache: path,
                reason,
            };
        }
        Err(e) => {
            tracing::warn!("could not write game data cache: {e}");
            data = file.data;
            data.source = LoadSource::GameFiles;
        }
    }
    Ok(data)
}

fn write(cache_dir: &Path, path: &Path, file: &CacheFile) -> Result<()> {
    std::fs::create_dir_all(cache_dir).map_err(|e| OverseerError::io(cache_dir, e))?;
    let bytes = bincode::serialize(file)
        .map_err(|e| OverseerError::GameData(format!("serializing cache: {e}")))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| OverseerError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| OverseerError::io(path, e))?;
    // Remove caches for other versions/fingerprints (only our own files).
    if let Ok(rd) = std::fs::read_dir(cache_dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p != path && name.starts_with("gamedata-") && name.ends_with(".bin") {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    Ok(())
}

/// Path the cache would use right now (for `info`).
pub fn cache_path(game: &Path, cache_dir: &Path) -> PathBuf {
    let installed = stellaris_core::paths::installed_game_version(game);
    cache_dir.join(file_name(installed.as_deref(), fingerprint(game).0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_changes_with_files() {
        let dir = tempfile::tempdir().unwrap();
        let tech = dir.path().join("common/technology");
        std::fs::create_dir_all(&tech).unwrap();
        std::fs::write(tech.join("a.txt"), "tech_a = { area = physics }").unwrap();
        let (a, n) = fingerprint(dir.path());
        assert_eq!(n, 1);
        std::fs::write(tech.join("a.txt"), "tech_a = { area = physics tier = 1 }").unwrap();
        let (b, _) = fingerprint(dir.path());
        assert_ne!(a, b);
    }
}
