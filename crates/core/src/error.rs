//! Error type shared across crates.

use std::path::PathBuf;

pub type Result<T, E = AdvisorError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum AdvisorError {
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

impl AdvisorError {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        AdvisorError::Io {
            path: path.into(),
            source,
        }
    }
    pub fn format(field: impl Into<String>, message: impl Into<String>) -> Self {
        AdvisorError::SaveFormat {
            field: field.into(),
            message: message.into(),
        }
    }
    pub fn missing(field: impl Into<String>) -> Self {
        AdvisorError::MissingField {
            field: field.into(),
        }
    }
}
