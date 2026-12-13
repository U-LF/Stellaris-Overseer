//! Error type shared across crates.

use std::path::PathBuf;

pub type Result<T, E = OverseerError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum OverseerError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("no .sav files found in: {}", dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", "))]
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
