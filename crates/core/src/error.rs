//! Error type shared across crates.

use std::path::PathBuf;

pub type Result<T, E = OverseerError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum OverseerError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("{}", no_save_help(dirs))]
    NoSaveFound { dirs: Vec<PathBuf> },

    #[error("could not read save {path}: {message}")]
    SaveRead { path: PathBuf, message: String },

    #[error("unexpected save structure at `{field}`: {message}")]
    SaveFormat { field: String, message: String },

    #[error("required field `{field}` not found in save")]
    MissingField { field: String },

    #[error("game data error: {0}")]
    GameData(String),

    #[error("io error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Where it looked for saves, and how to point it at the right folder.
fn no_save_help(dirs: &[PathBuf]) -> String {
    const ADD: &str = "add the folder your saves are in to save_dirs in stellaris-overseer.toml";
    if dirs.is_empty() {
        let root = if cfg!(target_os = "linux") {
            "~/.local/share"
        } else {
            "Documents"
        };
        return format!(
            "No save folders found. Stellaris keeps saves in {root}/Paradox Interactive/Stellaris/save games, \
             or in Steam/userdata/<id>/281990/remote/save games with Steam Cloud. If yours are elsewhere, {ADD}."
        );
    }
    let list = dirs
        .iter()
        .map(|d| d.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!("No saves found in {list}. Save a game in Stellaris first, or {ADD}.")
}

impl OverseerError {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        OverseerError::Io {
            path: path.into(),
            source,
        }
    }
    pub fn format(field: impl Into<String>, message: impl Into<String>) -> Self {
        OverseerError::SaveFormat {
            field: field.into(),
            message: message.into(),
        }
    }
    pub fn missing(field: impl Into<String>) -> Self {
        OverseerError::MissingField {
            field: field.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_where_it_looked_for_saves() {
        let e = OverseerError::NoSaveFound { dirs: vec![] }.to_string();
        assert!(
            e.contains("No save folders found") && e.contains("save_dirs"),
            "{e}"
        );
        let e = OverseerError::NoSaveFound {
            dirs: vec![PathBuf::from("C:/a"), PathBuf::from("D:/b")],
        }
        .to_string();
        assert!(e.contains("C:/a, D:/b") && e.contains("Save a game"), "{e}");
    }
}
