//! Reading Stellaris saves: temp-copy + unzip, indexed gamestate access and
//! typed extractors for the player's empire.

pub mod extract;
pub mod gamestate;
pub mod loader;
pub mod meta;
pub mod model;
pub mod version;

pub use extract::snapshot;
pub use gamestate::{Database, Gamestate};
pub use loader::{
    find_saves, load_save, load_save_with, newest_save, LoadOptions, LoadedSave, SaveFileInfo,
};
pub use meta::Meta;
pub use model::Snapshot;
pub use version::{GameVersion, Layout};
