//! Shared configuration, typed IDs and errors for Stellaris Overseer.

pub mod clausewitz;
pub mod config;
pub mod error;
pub mod ids;
pub mod name;
pub mod paths;

pub use config::{Config, ResolvedConfig};
pub use error::{OverseerError, Result};

/// The text used wherever a value could not be found in the save.
pub const NOT_FOUND: &str = "not found in save";
