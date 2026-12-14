//! Auto-detection of the Steam install, the Stellaris folder and save folders.

use std::path::{Path, PathBuf};

pub const STELLARIS_APP_ID: &str = "281990";

/// Steam's install folder, from the registry (Windows) or common defaults
/// (`~/Library/Application Support/Steam` on macOS).
pub fn detect_steam_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        for (hive, value) in [
            (r"HKCU\Software\Valve\Steam", "SteamPath"),
            (r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
            (r"HKLM\SOFTWARE\Valve\Steam", "InstallPath"),
        ] {
            if let Some(p) = reg_query(hive, value) {
                let p = PathBuf::from(p.replace('/', "\\"));
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(p) = dirs::data_dir().map(|d| d.join("Steam")) {
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let defaults = [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"];
    defaults.iter().map(PathBuf::from).find(|p| p.is_dir())
}

/// Where [`detect_steam_path`] looks, in words, for a "Steam wasn't found" message.
/// `None` where Steam isn't looked for at all.
pub fn steam_places() -> Option<String> {
    if cfg!(windows) {
        Some("the registry or C:/Program Files (x86)/Steam".into())
    } else if cfg!(target_os = "macos") {
        Some(
            dirs::data_dir()
                .map(|d| d.join("Steam").display().to_string())
                .unwrap_or_else(|| "~/Library/Application Support/Steam".into()),
        )
    } else {
        None
    }
}

/// Where Steam installs Stellaris by default on this system, as an example path.
pub fn example_game_path() -> String {
    if cfg!(windows) {
        return "C:/Program Files (x86)/Steam/steamapps/common/Stellaris".into();
    }
    dirs::data_dir()
        .map(|d| {
            d.join("Steam/steamapps/common/Stellaris")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .unwrap_or_else(|| "/path/to/Steam/steamapps/common/Stellaris".into())
}

#[cfg(windows)]
fn reg_query(key: &str, value: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args(["query", key, "/v", value])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(value) {
            // "SteamPath    REG_SZ    c:/program files (x86)/steam"
            let rest = rest.trim_start();
            if let Some(idx) = rest.find("REG_") {
                let after = &rest[idx..];
                let val = after.split_once(char::is_whitespace).map(|x| x.1.trim())?;
                return Some(val.to_string());
            }
        }
    }
    None
}

/// All Steam library folders listed in steamapps/libraryfolders.vdf.
pub fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(vdf) {
        libs.extend(parse_libraryfolders(&text));
    }
    libs.dedup();
    libs
}

/// Extracts `"path"  "D:\\SteamLibrary"` entries from libraryfolders.vdf.
pub fn parse_libraryfolders(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('"').collect();
        // ["\t\t", "path", "\t\t", "D:\\\\SteamLibrary", ""]
        if parts.len() >= 4 && parts[1].eq_ignore_ascii_case("path") {
            out.push(PathBuf::from(parts[3].replace("\\\\", "\\")));
        }
    }
    out
}

pub fn detect_game_path() -> Option<PathBuf> {
    let steam = detect_steam_path()?;
    steam_libraries(&steam)
        .into_iter()
        .map(|lib| lib.join("steamapps").join("common").join("Stellaris"))
        .find(|p| p.join("common").join("technology").is_dir())
}

/// Documents/Paradox Interactive/Stellaris/save games and every
/// Steam/userdata/<id>/281990/remote/save games that exists.
pub fn detect_save_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(docs) = dirs::document_dir() {
        let p = docs
            .join("Paradox Interactive")
            .join("Stellaris")
            .join("save games");
        if p.is_dir() {
            out.push(p);
        }
    }
    if let Some(steam) = detect_steam_path() {
        if let Ok(rd) = std::fs::read_dir(steam.join("userdata")) {
            for e in rd.flatten() {
                let p = e
                    .path()
                    .join(STELLARIS_APP_ID)
                    .join("remote")
                    .join("save games");
                if p.is_dir() {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Reads `rawVersion` from launcher-settings.json in the install folder.
pub fn installed_game_version(game: &Path) -> Option<String> {
    let text = std::fs::read_to_string(game.join("launcher-settings.json")).ok()?;
    for key in ["\"rawVersion\"", "\"version\""] {
        if let Some(idx) = text.find(key) {
            let rest = &text[idx + key.len()..];
            let rest = rest.trim_start().strip_prefix(':')?.trim_start();
            let rest = rest.strip_prefix('"')?;
            let end = rest.find('"')?;
            return Some(rest[..end].to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vdf_paths() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"281990\"\t\t\"123\"\n\t\t}\n\t}\n}";
        let p = parse_libraryfolders(vdf);
        assert_eq!(
            p,
            vec![
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
    }
}
