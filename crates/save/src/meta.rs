//! The `meta` file inside a .sav.

use serde::Serialize;
use stellaris_core::clausewitz::parse_document;
use stellaris_core::{OverseerError, Result};

use crate::version::GameVersion;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Meta {
    /// e.g. "Corona Borealis v4.6.1"
    pub version: String,
    /// The save's name as shown in the load menu (usually the empire name).
    pub name: String,
    /// In-game date, "YYYY.MM.DD".
    pub date: String,
    pub required_dlcs: Vec<String>,
    /// Names of the mods the game was played with; empty without mods.
    pub mods: Vec<String>,
}

impl Meta {
    pub fn parse(text: &str) -> Result<Self> {
        let doc = parse_document(text.as_bytes())
            .map_err(|e| OverseerError::format("meta", e.to_string()))?;
        let req = |k: &str| {
            doc.string(k)
                .ok_or_else(|| OverseerError::missing(format!("meta.{k}")))
        };
        let list = |k: &str| {
            doc.block(k)
                .map(|b| b.items_str().into_iter().map(String::from).collect())
                .unwrap_or_default()
        };
        Ok(Meta {
            version: req("version")?,
            name: req("name")?,
            date: req("date")?,
            required_dlcs: list("required_dlcs"),
            mods: list("mods"),
        })
    }

    /// "v4.6.1" from "Corona Borealis v4.6.1".
    pub fn version_number(&self) -> &str {
        self.version.rsplit(' ').next().unwrap_or(&self.version)
    }

    /// The version as numbers, if it has any.
    pub fn game_version(&self) -> Option<GameVersion> {
        GameVersion::parse(&self.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meta() {
        let m = Meta::parse("version=\"Corona Borealis v4.6.1\"\nversion_control_revision=69\nname=\"Commonwealth of Man 35\"\ndate=\"2264.06.07\"\nrequired_dlcs=\n{\n\t\"Apocalypse\"\n\t\"Megacorp\"\n}\nmeta_fleets=280\n").unwrap();
        assert_eq!(m.version_number(), "v4.6.1");
        assert_eq!(m.game_version(), Some(GameVersion::new(4, 6, 1)));
        assert_eq!(m.name, "Commonwealth of Man 35");
        assert_eq!(m.required_dlcs, vec!["Apocalypse", "Megacorp"]);
        assert!(m.mods.is_empty());
    }

    #[test]
    fn reads_the_mods_played_with() {
        let m = Meta::parse("version=\"Corona Borealis v4.6.2\"\nname=\"x\"\ndate=\"2202.01.01\"\nmods=\n{\n\t\"Better Empire Names: Revengeance 2: Electric Boogaloo\"\n\t\"More AI Personalities\"\n}\n").unwrap();
        assert_eq!(
            m.mods,
            vec![
                "Better Empire Names: Revengeance 2: Electric Boogaloo",
                "More AI Personalities"
            ]
        );
    }

    #[test]
    fn missing_field_is_clear() {
        let e = Meta::parse("name=\"x\"").unwrap_err();
        assert!(e.to_string().contains("meta.version"), "{e}");
    }
}
